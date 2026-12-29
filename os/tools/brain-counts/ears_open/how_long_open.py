"""How long the ears of a sleeping lamp stood open after a sound like its name, and what the sound scored. Counts and times, no words."""
import sys,gzip,json,os,bisect
from concurrent.futures import ProcessPoolExecutor
def one(p):
    out=[];names=[];op=None;last=None
    try:
        with gzip.open(p,'rt',errors='replace') as f:
            for l in f:
                h=l[:900]
                if '"gate/senses"' in h:
                    r=json.loads(l)
                    if r.get('t')!='gate/senses': continue
                    b=r['b'];at=int(r['at'])
                    if last is not None and not 0<=at-last<=10_000: op=None  # a hole in the record: how long it stood open isn't known
                    last=at
                    like=b.get('open') is True and b.get('why')=='like_its_name'
                    if like and op is None: op=at
                    if not like and op is not None:
                        out.append((op,at,b.get('open') is True)); op=None
                elif '"name/heard"' in h:
                    r=json.loads(l)
                    if r.get('t')=='name/heard' and not r['b'].get('rising'): names.append((int(r['at']),r['b']['score']))
    except (EOFError,ValueError,KeyError,OSError) as e: pass
    c=[a for a,_ in names];res=[]
    for a,z,woke in out:
        i=bisect.bisect_right(c,a+300)-1
        res.append(((z-a)/1000,woke,names[i][1] if i>=0 and a-c[i]<2000 else None))
    return os.path.basename(os.path.dirname(p)),res
if __name__=='__main__':
    ps=sys.argv[1:]
    alls=[]
    with ProcessPoolExecutor(4) as ex:
        for n,r in ex.map(one,ps):
            if r: print(n,len(r),'woke',sum(w for _,w,_ in r)); alls+=r
    for woke in (False,True):
        d=sorted(s for s,w,_ in alls if w==woke)
        if d: print('ended awake' if woke else 'ended asleep',len(d),'middle %.1f'%d[len(d)//2],'9 of 10 %.1f'%d[int(len(d)*.9)],'longest %.1f'%d[-1],'sum %.0f s'%sum(d))
    for lo,hi in ((.8,.9),(.9,1.01)):
        d=sorted(s for s,w,x in alls if not w and x and lo<=x<hi)
        if d: print('scored',lo,len(d),'middle %.1f'%d[len(d)//2])
