"""What of the room changed between a wish of the lamp's own and its first sound. Asks no model, prints nobody's words.

    python3 -I room.py OUT.json     every recording in ~/lamp-camera since 27 Dec 2026, 12:00
"""
import json,os,gzip,glob,collections,sys,time
from concurrent.futures import ProcessPoolExecutor
def go(d):
    p=(glob.glob(d+'/bus.jsonl.gz')+glob.glob(d+'/bus.jsonl'))[0]; op=gzip.open if p.endswith('.gz') else open
    ask={};dec={};first={};W=[];why=collections.Counter()
    try:
        for l in op(p,'rt',errors='replace'):
            h=l[:48]
            if not('"world/state"' in h or '"act/request"' in h or '"mind/decision"' in h or '"speaker/played"' in h): continue
            if '"act/request"' in h and '"thought"' not in l: continue
            try:r=json.loads(l)
            except Exception: continue
            t,b,at=r['t'],r['b'],r['at']
            if t=='world/state':
                here=b.get('here') or {}; seen=b.get('seen') or {}; call=any('call' in str(k) or (isinstance(v,(str,dict)) and 'call' in json.dumps(v)) for k,v in seen.items())
                W.append((at,b.get('people_in_view'),here.get('someone'),here.get('nobody_since_us') is not None,call,b.get('room'),b.get('privacy'),b.get('muted')))
            elif t=='act/request':
                a=b['action']
                if a.get('kind')=='talk':
                    c=(a.get('args') or {}).get('chosen_us'); ask.setdefault(b['id'],(at,at-(b['at_us']-c)/1000 if c else None))
            elif t=='mind/decision':
                if b.get('cause')=='moment' and b.get('cause_id'):
                    dec[b['cause_id']]=(at,b.get('said'),b.get('quiet'),(b.get('says') or [None])[0]); why[b.get('quiet') or 'said']+=1
            elif b.get('of'): first.setdefault(b['of'],at)
    except (EOFError,OSError): pass
    import bisect; T=[w[0] for w in W]; out=[]
    def at(t):
        i=bisect.bisect_right(T,t)-1; return W[i] if i>=0 and t-T[i]<5000 else None
    for i,(asked,chosen) in ask.items():
        x=dec.get(i)
        if not x or not x[1] or x[3] not in first: continue
        f=first[x[3]]; a=at(chosen or asked); m=at(x[0]); z=at(f)
        out.append(dict(d=os.path.basename(d),id=i,chosen=chosen or asked,asked=asked,dec=x[0],first=f,a=a,m=m,z=z))
    return out,why,len(ask)
if __name__=='__main__':
    since=time.mktime((2026,12,27,12,0,0,0,0,-1)); R=os.path.expanduser('~/lamp-camera/')
    D=[p for p in glob.glob(R+'*') if os.path.isdir(p) and glob.glob(p+'/bus.jsonl*') and os.path.getmtime(p)>since and 'names48' not in p]
    with ProcessPoolExecutor(6) as x: Q=list(x.map(go,sorted(D)))
    A=[a for q,_,_ in Q for a in q]; why=sum((w for _,w,_ in Q),collections.Counter())
    json.dump(A,open(sys.argv[1],'w')); q=lambda v,p:sorted(v)[int(p*(len(v)-1))]
    print(len(D),'recordings;',sum(n for *_,n in Q),'wishes;',len(A),'heard;',dict(why))
    g=[(a['first']-a['chosen'])/1000 for a in A]; print('chosen -> first sound: middle %.1f, 9/10 %.1f, most %.1f'%(q(g,.5),q(g,.9),max(g)))
    g=[(a['first']-a['dec'])/1000 for a in A]; print('decided -> first sound: middle %.1f, 9/10 %.1f, most %.1f'%(q(g,.5),q(g,.9),max(g)))
    B=[a for a in A if a['a'] and a['z']]; print('with the room known at both ends',len(B))
    c=lambda f:[a for a in B if f(a)]
    for n,f in {'someone here, then nobody':lambda a:a['a'][2] is True and a['z'][2] is False,'somebody in view, then nobody in view':lambda a:(a['a'][1] or 0)>0 and not a['z'][1],'nobody here already when chosen':lambda a:a['a'][2] is False and a['z'][2] is False,'somebody more in view':lambda a:(a['z'][1] or 0)>(a['a'][1] or 0)>0,'a call begun':lambda a:not a['a'][4] and a['z'][4],'on a call all along':lambda a:a['a'][4] and a['z'][4]}.items():
        r=c(f); print(f'{n}: {len(r)}',[(a['d'],round((a['first']-a['chosen'])/1000,1)) for a in r][:8])
