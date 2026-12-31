"""From a pause's last sound to the words settled up to it, near and far, by hearing/turn and hearing/line alone. Numbers only."""
import gzip,json,re,sys,os,statistics as st
from datetime import datetime,timezone,timedelta
from concurrent.futures import ProcessPoolExecutor
Z=timezone(timedelta(hours=7))
def one(run):
    fails=[]
    for l in gzip.open(run+'/journal.txt.gz','rt',errors='replace'):
        if 'pai-hear' in l and 'nearer server failed' in l:
            m=re.match(r'(\w+) +(\d+) +(\d+:\d+:\d+)(\.\d+)?',l)
            if m: fails.append(int(datetime.strptime(f'2026 {m[1]} {m[2]} {m[3]}','%Y %b %d %H:%M:%S').replace(tzinfo=Z).timestamp()*1000))
    P={};out=[];has=False;first=None
    for l in gzip.open(run+'/bus.jsonl.gz','rt',errors='replace'):
        h=l[:70]
        if '"relay/near"' in h: has=True
        if '"hearing/turn"' in h:
            m=json.loads(l);b=m['b']; first=first or m['at']
            if b.get('state')=='pausing' and b.get('since_us'): P[b.get('line')]=(m['at'],b['since_us'],b.get('at_us'))
            elif b.get('state')=='speaking': P.pop(b.get('line'),None)
        elif '"hearing/line"' in h:
            m=json.loads(l);b=m['b']; p=P.get(b.get('line'))
            if p and b.get('until_us') and b['until_us']>=p[1]-50_000 and b.get('words'):
                P.pop(b['line']); out.append((p[0],m['at']-p[0]))
    res=[]
    for at,ms in out:
        b=max((f for f in fails if f<=at),default=None); a=min((f for f in fails if f>at),default=None)
        if a and a-at<3000: k='broke'
        elif b is None: k='no failure before in this list'
        elif at-b<60_000: k='0-60 s after'
        elif at-b<300_000: k='1-5 min after'
        elif at-b<600_000: k='5-10 min after'
        else: k='over 10 min after'
        res.append((k,ms))
    return res,len(fails),has
if __name__=='__main__':
    R=open(sys.argv[1]).read().split(); C={};F=0;H=0
    with ProcessPoolExecutor(3) as e:
        for r,f,h in e.map(one,R):
            F+=f;H+=h
            for k,ms in r: C.setdefault(k,[]).append(ms)
    print(len(R),'runs, failures',F,'runs with relay/near',H)
    for k,v in sorted(C.items()): v.sort(); print(k,len(v),'middle',v[len(v)//2],'nine in ten',v[len(v)*9//10])
