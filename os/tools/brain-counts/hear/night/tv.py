import json,glob,os,re,gzip,collections
# television lists: seconds of television played, sure names in them, and what the case was
T=0; n=0; out=[]
for d in sorted(glob.glob(os.path.expanduser('~/lamp-camera/*tv*/'))+glob.glob(os.path.expanduser('~/lamp-camera/*radio*/'))+glob.glob(os.path.expanduser('~/lamp-camera/*noname*/'))+glob.glob(os.path.expanduser('~/lamp-camera/*others*/'))+glob.glob(os.path.expanduser('~/lamp-camera/*pair*/'))+glob.glob(os.path.expanduser('~/lamp-camera/*noisy*/'))):
    f=d+'cases.jsonl'
    if not os.path.exists(f): f+='.gz'
    if not os.path.exists(f): continue
    t=0; k=0; s=0
    for l in (gzip.open if f.endswith('gz') else open)(f,'rt',errors='replace'):
        try: c=json.loads(l)
        except Exception: continue
        ev=c.get('events') or []
        if not ev: continue
        calls=[(x['from'],x.get('to') or x['from']+4000) for x in c.get('said') or [] if x.get('from') and re.search(r'lamp',x.get('words') or '',re.I)]
        t+=(c['z']-c['a'])/1000 if c.get('z') else (ev[-1]['at']-ev[0]['at'])/1000; k+=1
        H={}
        for e in ev:
            if e['t']=='name/heard': H[e['b'].get('hearing')]=max(H.get(e['b'].get('hearing'),(0,0)),(e['b']['score'],e['at']))
        for y,at in H.values():
            if y>=.9 and not any(a-800<=at<=z+2500 for a,z in calls): s+=1; w=[e['b'].get('words') for e in ev if e['t']=='hearing/line' and e['b'].get('words') and abs(e['at']-at)<2500][:1]; out.append((d.split('/')[-2],c['id'],round(y,2),(w or [''])[0][:80]))
    print(d.split('/')[-2],k,'cases',round(t/60,1),'min, sure names nobody called:',s); T+=t; n+=s
print(round(T/60,1),'min',n)
for o in out: print(*o)
