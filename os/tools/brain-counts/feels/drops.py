"""How often a feeling ends while the lamp still speaks, and whose line had just begun. A line near in time needn't be the cause.
Asks no model, prints nobody's words.
"""
import json,gzip,os,glob,collections
from concurrent.futures import ProcessPoolExecutor
def go(d):
    p=(glob.glob(d+'/bus.jsonl')+glob.glob(d+'/bus.jsonl.gz'))[0]; op=gzip.open if p.endswith('.gz') else open
    last=None;new={};sp=None;D=[];W=set();V={};back=[];pend=None
    for l in op(p,'rt',errors='replace'):
        h=l[:56]
        if '"speaker/played"' in h: sp=json.loads(l)['at']; continue
        if not any(x in h for x in('"world/state"','"hearing/turn"','"call/verdict"')): continue
        try: r=json.loads(l)
        except Exception: continue
        t,b,at=r['t'],r['b'],r['at']
        if t=='hearing/turn':
            new.setdefault(b['line'],at)
            if b.get('words'): W.add(b['line'])
        elif t=='call/verdict':
            if b.get('settled'): V[b['line']]=b['called'].get('open')
        else:
            f=((b.get('self') or {}).get('mood') or {}).get('felt'); k=f and f['kind']
            if last and not k and sp and at-sp<150:
                ln=[x for x,a in new.items() if at-600<=a<=at]; D.append(ln[-1] if ln else None); pend=at
            elif k and pend: back.append(at-pend); pend=None
            last=k
    return ['no line' if x is None else 'for the lamp' if V.get(x) else 'words, not for it' if x in W else 'no words' for x in D],back
if __name__=='__main__':
    D=[os.path.expanduser('~/lamp-camera/'+x) for x in 'i1-askskills28 i1-feels24long i1-feels24m i1-first18v i1-goon6 i1-habits10 i1-habits20 i1-persons24 i1-skillswitch18 i1-timers12 j1-feels24m'.split()]
    with ProcessPoolExecutor(5) as x: Q=list(x.map(go,D))
    c=collections.Counter(k for q,_ in Q for k in q); b=sorted(x for _,y in Q for x in y); print(sum(c.values()),'drops while it sounds:',dict(c),'| until a feeling is up again, middle',b[len(b)//2] if b else None,'ms of',len(b))
