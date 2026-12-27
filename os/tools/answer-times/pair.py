import json,os,gzip,glob,statistics as st
from steps import answers
def cases(run):
    o=[]
    for f in glob.glob(os.path.expanduser(f'~/lamp-camera/{run}/cases.jsonl*')):
        for l in (gzip.open(f,'rt') if f.endswith('gz') else open(f)): o.append(json.loads(l))
    return o
def m(run):
    off=json.load(open(os.path.expanduser(f'~/lamp-camera/{run}/run.json')))['offset_ms']
    # map each played line to the answer whose line closed soonest after its end; monotonic: relate by order of names
    A=answers(run); W={a['words'].lower():a for a in A}
    out={}
    for c in cases(run):
        for i,s in enumerate(c['said']):
            w=s['words'].lower().strip(' .?!')
            key=w.replace('hey lamp, ','').replace('hey lamp. ','')
            for a in A:
                if key in a['words'].lower().strip(' .?!').replace('hey, lamp. ','').replace('hey lamp. ',''):
                    out.setdefault((c['id'],i),a); break
    return out
import sys
F=m(sys.argv[1]);G=m(sys.argv[2])
f=lambda a:[round((a[y]-a[x])/1e6,2) if a[x] and a[y] else None for x,y in(('last','closed'),('closed','judged'),('judged','given'),('given','sound'),('last','sound'))]
D=[]
for k in sorted(set(F)&set(G)):
    a,b=f(F[k]),f(G[k]); D.append((a,b))
for i,n in enumerate(('close','judge','model','sound','all')):
    x=[a[i] for a,b in D if a[i] is not None and b[i] is not None]; y=[b[i] for a,b in D if a[i] is not None and b[i] is not None]
    print(n,len(x),round(st.median(x),2),round(st.median(y),2))
