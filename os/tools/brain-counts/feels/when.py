"""When a reply's feeling is asked for, against its first sound, and for how much of it the lamp showed it.

    python3 -I when.py LIST...     names of folders in ~/lamp-camera
Asks no model, prints nobody's words.
"""
import json,os,gzip,glob,sys,collections,bisect
from concurrent.futures import ProcessPoolExecutor
def go(d):
    p=(glob.glob(d+'/bus.jsonl.gz')+glob.glob(d+'/bus.jsonl'))[0]; op=gzip.open if p.endswith('.gz') else open
    talk={};feel=[];play={};M=[];ex=None
    for l in op(p,'rt',errors='replace'):
        h=l[:56]
        if not any(x in h for x in('"act/turns"','"act/request"','"speaker/played"','"world/state"')): continue
        try:r=json.loads(l)
        except Exception: continue
        t,b,at=r['t'],r['b'],r['at']
        if t=='act/request':
            if b['action'].get('kind')=='feel': feel.append((at,b.get('from'),b['action'].get('what'),b.get('id') or ''))
        elif t=='act/turns':
            if b.get('kind')=='talk' and b.get('from')=='talk' and b['turn']=='given': talk.setdefault(b['id'],b.get('cause'))
        elif t=='speaker/played':
            if b.get('of'):
                x=play.setdefault(b['of'],[at,at]); x[1]=at
        else:
            m=(b.get('self') or {}).get('mood'); ex=ex or (m if m and m.get('felt') else None); f=(m or {}).get('felt') or None
            M.append((at,(f.get('kind') or f.get('feeling') or f.get('name') or f.get('what')) if isinstance(f,dict) else f))
    out=[]
    for i,c in talk.items():
        if i not in play: continue
        a,z=play[i]; fs=[f for f in feel if c and f[3]==c+'-feel']; s=[m for t,m in M if a<=t<=z]
        out.append((os.path.basename(d),i[-8:],a,z,[(f[2],round((f[0]-a)/1000,2)) for f in fs],collections.Counter(map(str,s)),[(round((t-a)/1000,1),m) for k,(t,m) in enumerate(M) if a-1500<=t<=z and (k==0 or M[k-1][1]!=m)]))
    return out,ex
if __name__=='__main__':
    D=[os.path.expanduser('~/lamp-camera/'+x) for x in sys.argv[1:]]
    with ProcessPoolExecutor(5) as x: Q=list(x.map(go,D))
    print('shape',json.dumps(next((e for _,e in Q if e),None))[:400]); R=[r for q,_ in Q for r in q]
    if len(D)==1:
        for r in R: print(r[1],f"{(r[3]-r[2])/1000:.1f}s asked {r[4]} shown {dict(r[5])} changes {r[6]}")
    q=lambda v,p:sorted(v)[int(p*(len(v)-1))] if v else float('nan')
    N=[r for r in R if r[4]]; first=[r[4][0][1] for r in N]
    print(len(R),'replies;',len(N),'name a feeling; asked before the first sound',sum(f<=0 for f in first),'after',sum(f>0 for f in first),'middle %.2f 9/10 %.2f'%(q(first,.5),q(first,.9)))
    sh=[(sum(v for k,v in r[5].items() if k==r[4][0][0])/max(1,sum(r[5].values()))) for r in N if r[4][0][0]!='calm']; print('share of the reply its own feeling was up: middle %.2f; never %d of %d'%(q(sh,.5),sum(x==0 for x in sh),len(sh)))
    k=collections.defaultdict(list)
    for r in N:
        if r[4][0][0]!='calm': k[r[4][0][0]].append(sum(v for kk,v in r[5].items() if kk==r[4][0][0])>0)
    print({a:f'{sum(b)}/{len(b)}' for a,b in k.items()})
