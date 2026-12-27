"""The hard moments (fear, surprise, tiredness, pride) in which the talk asked for no feeling in time: was there an answer at all? Looks 30 s past the words.
Asks no model, prints nobody's words."""
import json,os,gzip,glob,collections
from concurrent.futures import ProcessPoolExecutor
B=os.path.expanduser('~/lamp-camera/')
def rd(p): return (gzip.open if p.endswith('.gz') else open)(p,'rt',errors='replace')
def go(run):
    d=B+run; rows=[json.loads(l) for l in rd(glob.glob(d+'/cases.jsonl*')[0])]; F=[]; W=[]
    for l in rd(glob.glob(d+'/bus.jsonl*')[0]):
        h=l[:60]
        if '"act/request"' in h or '"voice/line"' in h:
            r=json.loads(l); b=r['b']
            if r['t']=='voice/line':
                if b.get('by')=='lamp': W.append(r['at'])
            elif b.get('from')=='talk' and b['action'].get('kind')=='feel': F.append((r['at'],b['action']['what']))
    out=[]
    for r in rows:
        if r['kind'] not in ('fear','surprise','tiredness','pride'): continue
        last=max((s['to'] for s in r['said']),default=r['e'])
        if any(last<=at<=r['z'] for at,_ in F): continue
        late=[(round((at-last)/1000,1),w) for at,w in F if r['z']<at<=last+30000][:1]
        words=any(last<=at<=last+30000 for at in W)
        out.append((run,r['id'],f'a feeling late {late[0]}' if late else 'an answer with no feeling' if words else 'no answer'))
    return out
if __name__=='__main__':
    R=[x for x in sorted(os.listdir(B)) if 'feels24' in x and os.path.isdir(B+x) and glob.glob(B+x+'/cases.jsonl*')]
    with ProcessPoolExecutor(5) as x: A=[o for q in x.map(go,R) for o in q]
    for o in A: print(*o)
    print(dict(collections.Counter(o[2].split(' (')[0] for o in A)))
