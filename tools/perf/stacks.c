// Where the game's threads are, awake or waiting: every millisecond by the wall clock, the main
// and render threads write down their stacks (Linux; nothing to install, no privilege).
// `perf` and a trace show work; this shows waits, and who waits for what.
//
//   gcc -O2 -shared -fPIC -o target/stacks.so tools/perf/stacks.c
//   export STACKS=target/out.stacks STACKS_AFTER=11 STACKS_FOR=4
//   LD_PRELOAD=$PWD/target/stacks.so target/iter/voxmar --capture target/x.png --no-vsync --wait 9
//   python3 tools/perf/stacks.py target/out.stacks target/iter/voxmar
//
// AFTER and FOR are seconds from the start; STACKS_POOL=1 samples Bevy's pool threads too. A
// thread that gives far fewer samples than the others is inside one long system call: it
// answers only when that ends (so the driver's 25 ms submissions were found).
#define _GNU_SOURCE
#include <dirent.h>
#include <execinfo.h>
#include <link.h>
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <time.h>
#include <unistd.h>

#define SAMPLES 400000
#define DEPTH 60
#define THREADS 64

struct sample {
    int thread, depth;
    double at, on_cpu; // milliseconds
    void *stack[DEPTH];
};
static struct sample *samples;
static volatile int count, armed;

static double now(clockid_t clock) {
    struct timespec t;
    clock_gettime(clock, &t);
    return t.tv_sec * 1e3 + t.tv_nsec / 1e6;
}

static void take(int signal) {
    if (!armed) return;
    int i = __atomic_fetch_add(&count, 1, __ATOMIC_RELAXED);
    if (i >= SAMPLES) return;
    samples[i].thread = syscall(SYS_gettid);
    samples[i].at = now(CLOCK_MONOTONIC);
    samples[i].on_cpu = now(CLOCK_THREAD_CPUTIME_ID);
    samples[i].depth = backtrace(samples[i].stack, DEPTH);
}

static int module(struct dl_phdr_info *info, size_t size, void *out) {
    fprintf(out, "M %lx %s\n", (long)info->dlpi_addr, info->dlpi_name[0] ? info->dlpi_name : "/proc/self/exe");
    return 0;
}

static void name_of(const char *path, char *name) {
    FILE *f = fopen(path, "r");
    if (!f) return;
    if (!fgets(name, 32, f)) name[0] = 0;
    fclose(f);
}

static double setting(const char *name, double otherwise) {
    const char *value = getenv(name);
    return value ? atof(value) : otherwise;
}

static void *run(void *unused) {
    usleep(setting("STACKS_AFTER", 10) * 1e6);
    samples = calloc(SAMPLES, sizeof *samples);
    void *warm[4];
    backtrace(warm, 4); // loads what it needs outside a signal
    struct sigaction action = {.sa_handler = take, .sa_flags = SA_RESTART};
    sigaction(SIGPROF, &action, 0);
    FILE *out = fopen(getenv("STACKS"), "w");
    if (!out) return 0;
    // The main and render threads bear the program's own name.
    char own[32] = "", name[32];
    name_of("/proc/self/comm", own);
    int threads[THREADS], found = 0, self = syscall(SYS_gettid);
    DIR *tasks = opendir("/proc/self/task");
    for (struct dirent *entry; (entry = readdir(tasks)) && found < THREADS;) {
        int id = atoi(entry->d_name);
        if (!id || id == self) continue;
        char path[64];
        snprintf(path, sizeof path, "/proc/self/task/%d/comm", id);
        name[0] = 0;
        name_of(path, name);
        fprintf(out, "T %d %s", id, name);
        if (!strcmp(name, own) || (getenv("STACKS_POOL") && !strncmp(name, "Compute Task", 12))) threads[found++] = id;
    }
    closedir(tasks);
    armed = 1;
    for (double end = now(CLOCK_MONOTONIC) + setting("STACKS_FOR", 4) * 1e3; now(CLOCK_MONOTONIC) < end; usleep(900))
        for (int i = 0; i < found; i++) syscall(SYS_tgkill, getpid(), threads[i], SIGPROF);
    usleep(50000);
    armed = 0;
    dl_iterate_phdr(module, out);
    int taken = count < SAMPLES ? count : SAMPLES;
    for (int i = 0; i < taken; i++) {
        fprintf(out, "S %d %.3f %.3f", samples[i].thread, samples[i].at, samples[i].on_cpu);
        for (int k = 2; k < samples[i].depth; k++) fprintf(out, " %lx", (long)samples[i].stack[k]);
        fputc('\n', out);
    }
    fclose(out);
    return 0;
}

__attribute__((constructor)) static void start(void) {
    char program[256] = "";
    if (!getenv("STACKS") || readlink("/proc/self/exe", program, sizeof program - 1) < 0 || !strstr(program, "voxmar")) return;
    pthread_t thread;
    pthread_create(&thread, 0, run, 0);
}
