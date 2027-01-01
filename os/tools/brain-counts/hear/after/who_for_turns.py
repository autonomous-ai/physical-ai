#!/usr/bin/env python3
"""who_for_turns.py JOURNAL(pai-mind) ZERO_S SECONDS: every answer to "who is this line said to", line by line: how often "Lamp" came, and how often it was the last one. No words."""
import re,sys,collections
p,z,n=sys.argv[1],float(sys.argv[2]),float(sys.argv[3]); A=collections.defaultdict(list)
for l in open(p,errors='replace'):
    m=re.match(r'(\d+\.\d+)',l); q=m and re.search(r'-line-(\d+) was said to: (\w+) \(',l)
    if q and 0<=float(m[1])-z<=n+10: A[q[1]].append((float(m[1])-z,q[2]))
Q=[x for v in A.values() for x in v]; L=[(k,v) for k,v in A.items() if any(a=='Lamp' for _,a in v)]
print('lines asked about',len(A),'| questions',len(Q),'| answered Lamp',sum(a=='Lamp' for _,a in Q),'| lines with a Lamp',len(L),'| where it was the last',sum(v[-1][1]=='Lamp' for _,v in L))
for k,v in L: print('   line',k,'%d:%02d'%divmod(int(v[-1][0]),60),''.join(a[0] for _,a in v))
