// Where the game's threads are, awake or waiting: every millisecond by the wall clock, the main
// and render threads write down their stacks (Linux; nothing to install, no privilege).
// `perf` and a trace show work; this shows waits, and who waits for what.
//
//   gcc -O2 -shared -fPIC -o target/stacks.so tools/perf/stacks.c
//   STACKS=target/out.stacks STACKS_AFTER=11 STACKS_FOR=4 LD_PRELOAD=$PWD/target/stacks.so \
//     target/iter/voxmar --capture target/x.png --no-vsync --wait 9
//   python3 tools/perf/stacks.py target/out.stacks target/iter/voxmar
//
// AFTER and FOR are seconds from the start; STACKS_POOL=1 samples Bevy's pool threads too. A
// thread that gives far fewer samples than the others is inside one long system call: it
// answers only when that ends (so the driver's 25 ms submissions were found).
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <signal.h>
#include <dirent.h>
#include <unistd.h>
#include <pthread.h>
#include <execinfo.h>
#include <time.h>
#include <sys/syscall.h>
#include <link.h>
#define N 400000
#define D 60
struct S { int tid; short n; double t, cpu; void *pc[D]; };
static struct S *s; static volatile int count; static volatile int armed;
static double now(clockid_t c){struct timespec t;clock_gettime(c,&t);return t.tv_sec*1e3+t.tv_nsec/1e6;}
static void h(int sig){ if(!armed)return; int i=__atomic_fetch_add(&count,1,__ATOMIC_RELAXED); if(i>=N)return;
  s[i].tid=syscall(SYS_gettid); s[i].t=now(CLOCK_MONOTONIC); s[i].cpu=now(CLOCK_THREAD_CPUTIME_ID); s[i].n=backtrace(s[i].pc,D); }
static int mod(struct dl_phdr_info*i,size_t z,void*f){ fprintf(f,"M %lx %s\n",(long)i->dlpi_addr,i->dlpi_name[0]?i->dlpi_name:"/proc/self/exe"); return 0; }
static void*run(void*p){ char*o=getenv("STACKS"); double after=atof(getenv("STACKS_AFTER")?:"10"), dur=atof(getenv("STACKS_FOR")?:"4");
  usleep(after*1e6); s=calloc(N,sizeof*s); void*w[4]; backtrace(w,4);
  struct sigaction a={.sa_handler=h,.sa_flags=SA_RESTART}; sigaction(SIGPROF,&a,0);
  char self[32]={0},c[32]; FILE*f=fopen("/proc/self/comm","r"); fgets(self,32,f); fclose(f);
  int t[64],n=0,me=syscall(SYS_gettid),pid=getpid(); DIR*d=opendir("/proc/self/task"); struct dirent*e;
  FILE*out=fopen(o,"w");
  while((e=readdir(d))&&n<64){int id=atoi(e->d_name); if(!id||id==me)continue; char q[64]; sprintf(q,"/proc/self/task/%d/comm",id); f=fopen(q,"r"); if(!f)continue; fgets(c,32,f); fclose(f); fprintf(out,"T %d %s",id,c);
    if(!strcmp(c,self)|| (getenv("STACKS_POOL")&&!strncmp(c,"Compute Task",12))) t[n++]=id;}
  armed=1; double end=now(CLOCK_MONOTONIC)+dur*1e3;
  while(now(CLOCK_MONOTONIC)<end){ for(int i=0;i<n;i++) syscall(SYS_tgkill,pid,t[i],SIGPROF); usleep(900);} 
  usleep(50000); armed=0; dl_iterate_phdr(mod,out);
  int m=count<N?count:N; for(int i=0;i<m;i++){ fprintf(out,"S %d %.3f %.3f",s[i].tid,s[i].t,s[i].cpu); for(int k=2;k<s[i].n;k++) fprintf(out," %lx",(long)s[i].pc[k]); fputc('\n',out);} fclose(out); return 0; }
__attribute__((constructor)) static void init(){ if(getenv("STACKS")){ char l[8]={0}; char x[256]={0}; readlink("/proc/self/exe",x,255); if(strstr(x,"voxmar")){pthread_t p; pthread_create(&p,0,run,0);} } }
