"""A feeling that waited is shown though a newer step had already said something else. usage: feelflip.py RUN…"""
import json,sys,collections,time,statistics
T=lambda ms:time.strftime('%H:%M:%S',time.localtime(ms/1000)); tot=collections.Counter(); ex=[]; held=[]
for R in sys.argv[1:]:
    st=[]; last=None; n=collections.Counter(); t0=None; at=0
    for l in open(R+'/bus.jsonl',errors='replace'):
        h=l[:60]
        if '"thought/step"' in h:
            d=json.loads(l); b=d['b']; st.append((d['at'],str(b.get('id')),str((b.get('answers') or {}).get('mood') or '')))
        elif '"world/state"' in h:
            d=json.loads(l); f=((d['b'].get('self') or {}).get('mood') or {}).get('felt') or {}; t0=t0 or d['at']; at=d['at']
            k=(f.get('kind'),f.get('step'))
            if f.get('kind') and last and k[0]!=last[0][0]:
                n['changes']+=1; held.append((d['at']-last[1])/1000)
                i=next((j for j,s in enumerate(st) if s[1]==str(f.get('step'))),None)
                if i is None: n['by the talk']+=1
                else:
                    wait=d['at']-st[i][0]; later=[s for s in st[i+1:] if s[0]<=d['at']]
                    n['waited over 1 s']+=wait>1000
                    if later:
                        w=later[-1][2]; n['a newer step had spoken']+=1
                        if w.startswith('still') or not w.startswith(str(f['kind'])): n['and said something else']+=1; ex.append((R,T(d['at']),f['kind'],round(wait/1000,1),'newer:',w[:40]))
            if last is None or k[0]!=last[0][0]: last=(k,d['at'])
    print(f"{R:14s} {(at-t0)/60000:5.1f} min",dict(n))
    for k,v in n.items(): tot[k]+=v
print('ALL',dict(tot),'· held: middle',statistics.median(held) if held else None,'s, under 10 s',sum(x<10 for x in held),'of',len(held))
for e in ex[:14]: print('  ',*e)
