#!/usr/bin/env python3
"""wifi_late.py RUN FROM TO …: how late the lamp's messages reached the Mac that recorded RUN, in the spans FROM..TO (H:MM:SS, the lamp's clock) and in all the rest. The wire is the lamp's wireless, so a stall of it stands here. Numbers alone."""
import sys,os,json,gzip,statistics as st,datetime as D
r=os.path.expanduser(sys.argv[1]); p=r+'/bus.jsonl'; f=open(p) if os.path.exists(p) else gzip.open(p+'.gz','rt')
X=[]
for l in f:
    x=json.loads(l); b=x['b']
    if isinstance(b,dict) and b.get('at_us') and x['t'] in('hearing/turn','call/open','call/verdict','body/now','body/joint_states','voice/line','act/now','hearing/line','speaker/played','call/pause','world/state','mind/state'): X.append((x['at'],x['at']-b['at_us']/1e3,x['t']))
base={}
for t in {x[2] for x in X}: base[t]=st.median(d for _,d,k in X if k==t)
Y=[(a,d-base[t]) for a,d,t in X]; off=json.load(open(r+'/run.json')).get('offset_ms') or 0
day=D.datetime.fromtimestamp(Y[0][0]/1e3).replace(hour=0,minute=0,second=0,microsecond=0).timestamp()
s=lambda v:(day+sum(int(a)*b for a,b in zip(v.split(':'),(3600,60,1))))*1e3-off
W=[(sys.argv[i],s(sys.argv[i]),s(sys.argv[i+1])) for i in range(2,len(sys.argv),2)]
def say(n,g):
    d=sorted(x[1] for x in g); ts=sorted(x[0] for x in g); gap=max((b-a for a,b in zip(ts,ts[1:])),default=0)
    print(f'{n}: {len(d)} messages, late beyond the usual: 9 in 10 {d[int(.9*len(d))]:.0f} ms, 99 in 100 {d[int(.99*len(d))]:.0f}, most {d[-1]:.0f}; over 1 s {sum(x>1000 for x in d)}; longest silence {gap/1e3:.1f} s' if d else f'{n}: none')
for n,a,b in W: say(n,[y for y in Y if a<=y[0]<=b])
say('the rest',[y for y in Y if not any(a<=y[0]<=b for _,a,b in W)])
