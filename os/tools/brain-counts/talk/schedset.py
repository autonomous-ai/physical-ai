"""Every timer or reminder the talk asked for: is it kept by the schedule? By decision and by what stands newly on the list (set_unix_ms). usage: schedset.py RUN… [-v]"""
import json,sys,collections,time
runs=[a for a in sys.argv[1:] if a!='-v']; V='-v' in sys.argv; tot=collections.Counter(); T=lambda ms:time.strftime('%H:%M:%S',time.localtime(ms/1000))
for R in runs:
    dec={}; items={}; t0=None
    for l in open(R+'/bus.jsonl',errors='replace'):
        h=l[:100]
        if '"mind/decision"' in h:
            d=json.loads(l); b=d['b']; k=[a for a in b.get('acts') or [] if a.get('actor')=='schedule' and str(a.get('verb') or '').startswith('set')]
            if k and (b['id'] not in dec or len(k)>dec[b['id']][1]): dec[b['id']]=(dec.get(b['id'],(d['at'],))[0],len(k),b.get('cause_id'))
        elif '"world/state"' in h:
            d=json.loads(l); t0=t0 or d['at']
            for it in (((d['b'].get('self') or {}).get('timers') or {}).get('items') or []):
                if it.get('set_unix_ms'): items[str(it['id'])+'|'+str(it['set_unix_ms'])]=it['set_unix_ms']
    new=sorted(x for x in items.values() if t0 and x>=t0-2000); ask=sum(n for _,n,_ in dec.values())
    # each decision: as many new items set within 12 s before its first word to 8 s after
    miss=0; used=set()
    for i,(t,n,c) in sorted(dec.items(),key=lambda q:q[1][0]):
        got=[x for x in new if x not in used and t-15000<=x<=t+9000][:n]; used.update(got)
        if len(got)<n: miss+=n-len(got); print('   ',R,'missing',n-len(got),'of',n,T(t),c) if V else None
    tot['asked']+=ask; tot['kept']+=ask-miss; tot['new on the list']+=len(new)
    print(R,'asked for',ask,'kept',ask-miss,'new on the list',len(new))
print(dict(tot))
