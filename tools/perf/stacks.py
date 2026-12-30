"""Reads what tools/perf/stacks.c wrote: stacks.py OUT BINARY [LINES]. For each thread, the share
of samples each function was on the stack of, and the share of the time it had a processor."""
import sys,bisect,subprocess,collections,re
f,exe=sys.argv[1],sys.argv[2]; mods=[];S=[];T={}
for l in open(f):
    p=l.split()
    if p[0]=='T': T[int(p[1])]=' '.join(p[2:])
    elif p[0]=='M': mods.append((int(p[1],16),p[2] if len(p)>2 else '?'))
    elif p[0]=='S': S.append((int(p[1]),float(p[2]),float(p[3]),[int(x,16) for x in p[4:]]))
mods.sort(); tabs={}
def tab(m):
    if m not in tabs:
        path=exe if m=='/proc/self/exe' else m
        try: out=subprocess.run(['nm','-C','-D' if m!='/proc/self/exe' else '-n',path],capture_output=True,text=True).stdout
        except Exception: out=''
        r=[]
        for l in out.splitlines():
            q=l.split(' ',2)
            if len(q)==3 and q[0] and q[1] in 'tTwWiuV':
                r.append((int(q[0],16),q[2]))
        r.sort(); tabs[m]=([x[0] for x in r],[x[1] for x in r])
    return tabs[m]
bases=[m[0] for m in mods]; cache={}
def name(pc):
    if pc in cache: return cache[pc]
    i=bisect.bisect_right(bases,pc)-1
    if i<0: return '?'
    b,m=mods[i]; a,n=tab(m); j=bisect.bisect_right(a,pc-b-1)-1
    r=n[j] if j>=0 else '?'
    r=re.sub(r'::h[0-9a-f]{16}$','',r); short=m.split('/')[-1]
    if m!='/proc/self/exe': r=short+'!'+r
    cache[pc]=r; return r
out=[(t,w,c,[name(x) for x in st]) for t,w,c,st in S]
by=collections.defaultdict(list)
for r in out: by[r[0]].append(r)
for t,rs in by.items():
    if len(rs)<10: continue
    cpu=(rs[-1][2]-rs[0][2])/(rs[-1][1]-rs[0][1])
    print(f'== {t} {T.get(t)} samples {len(rs)} cpu {cpu:.0%}')
    inc=collections.Counter()
    for r in rs:
        for x in set(r[3]): inc[x]+=1
    for x,k in inc.most_common(int(sys.argv[3]) if len(sys.argv)>3 else 45): print(f'  {k/len(rs):6.1%} {x[:170]}')
