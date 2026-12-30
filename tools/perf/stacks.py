"""Reads what tools/perf/stacks.c wrote: stacks.py OUT BINARY [LINES]. For each thread, the share
of its samples each function was on the stack of, and the share of the time it had a processor."""
import bisect
import collections
import re
import subprocess
import sys

out, binary = sys.argv[1:3]
lines = int(sys.argv[3]) if len(sys.argv) > 3 else 45
modules, samples, threads = [], [], {}
for line in open(out):
    parts = line.split()
    if parts[0] == "T":
        threads[int(parts[1])] = " ".join(parts[2:])
    elif parts[0] == "M":
        modules.append((int(parts[1], 16), parts[2]))
    else:
        samples.append((int(parts[1]), float(parts[2]), float(parts[3]), [int(x, 16) for x in parts[4:]]))
modules.sort()
bases = [base for base, _ in modules]
tables, names = {}, {}


def table(module):
    """A module's functions by address."""
    if module not in tables:
        ours = module == "/proc/self/exe"
        listed = subprocess.run(["nm", "-C", "-n" if ours else "-D", binary if ours else module], capture_output=True, text=True).stdout
        found = []
        for line in listed.splitlines():
            fields = line.split(" ", 2)
            if len(fields) == 3 and fields[0] and fields[1] in "tTwWiuV":
                found.append((int(fields[0], 16), fields[2]))
        found.sort()
        tables[module] = ([a for a, _ in found], [n for _, n in found])
    return tables[module]


def name(address):
    if address not in names:
        i = bisect.bisect_right(bases, address) - 1
        base, module = modules[max(i, 0)]
        starts, functions = table(module)
        j = bisect.bisect_right(starts, address - base - 1) - 1
        function = re.sub(r"::h[0-9a-f]{16}$", "", functions[j]) if j >= 0 else "?"
        names[address] = function if module == "/proc/self/exe" else module.split("/")[-1] + "!" + function
    return names[address]


by_thread = collections.defaultdict(list)
for thread, at, on_cpu, stack in samples:
    by_thread[thread].append((at, on_cpu, stack))
for thread, taken in by_thread.items():
    if len(taken) < 10:
        continue
    had = (taken[-1][1] - taken[0][1]) / (taken[-1][0] - taken[0][0])
    print(f"== {thread} {threads.get(thread)}: {len(taken)} samples, on a processor {had:.0%}")
    on_stack = collections.Counter()
    for _, _, stack in taken:
        on_stack.update({name(address) for address in stack})
    for function, times in on_stack.most_common(lines):
        print(f"  {times / len(taken):6.1%} {function[:170]}")
