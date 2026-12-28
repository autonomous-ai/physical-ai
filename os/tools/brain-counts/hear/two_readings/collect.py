"""Every line on this Mac's recordings that was read twice: its first and its second reading, into FILE.

    python3 -B collect.py FILE
"""
import os,glob,subprocess,json,re,sys
from concurrent.futures import ThreadPoolExecutor
B=os.path.expanduser('~/lamp-camera/')
F=sorted(set(glob.glob(B+'*/bus.jsonl*')+glob.glob(B+'*/*/bus.jsonl*')))
def go(f):
    c='gzip -dc' if f.endswith('.gz') else 'cat'
    o=subprocess.run(f"{c} '{f}' | grep -aE '^.{{0,20}}\"hearing/line\"' | grep -aE '\"again\"'",shell=True,capture_output=True,text=True).stdout
    L={}
    for l in o.splitlines():
        try:d=json.loads(l)
        except: continue
        b=d['b']; e=L.setdefault(b['line'],{})
        k=b['again']; e.setdefault(k,(b.get('words') or '',(b.get('sound')or{}).get('heard_by'),d['at']))
    return f[len(B):],L
with ThreadPoolExecutor(5) as x: R=list(x.map(go,F))
json.dump(R,open(sys.argv[1],'w'))
import collections
C=collections.Counter()
for f,L in R:
    for e in L.values(): C[tuple(sorted(e))]+=1
print(len(F),C)
