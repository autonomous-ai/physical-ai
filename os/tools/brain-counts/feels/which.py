"""The first feeling the talk names in each reply of a feelings list, by the kind of moment.

    python3 -I which.py LIST...     names of folders in ~/lamp-camera
Asks no model, prints nobody's words.
"""
import json,os,gzip,glob,collections,sys
def rd(p): return (gzip.open if p.endswith('.gz') else open)(p,'rt',errors='replace')
def one(run):
    d=os.path.expanduser('~/lamp-camera/'+run); cs=(glob.glob(d+'/cases.jsonl*'))[0]; bs=(glob.glob(d+'/bus.jsonl*'))[0]
    rows=[json.loads(l) for l in rd(cs)]
    feels=[];words={}
    for l in rd(bs):
        h=l[:56]
        if '"act/request"' in h:
            r=json.loads(l); b=r['b']
            if b.get('from')=='talk' and b['action'].get('kind')=='feel': feels.append((r['at'],b['action']['what'],b.get('cause')))
    out=[]
    for r in rows:
        last=max((s['to'] for s in r['said']),default=r['e'])
        f=[x[1] for x in feels if last<=x[0]<=r['z']]
        out.append((r['kind'],r['id'],f[:1]))
    return out
A=collections.defaultdict(collections.Counter);per=collections.defaultdict(list)
for run in sys.argv[1:]:
    for k,i,f in one(run): A[k][f[0] if f else '-']+=1; per[i].append(f[0] if f else '-')
for k,c in A.items(): print(k,dict(c.most_common()))
print()
for i,v in per.items(): print(i,v)
