"""Around lines whose words never came: did anything else that goes over the net still come (thoughts, the voice's words, a reader's words), and what did the lamp say or show? offline.py RUN HH:MM:SS..."""
import json,os,sys,gzip,time,collections
NET=('"thought/step"','"voice/phrase"','"mind/decision"'); SHOW=('"voice/line"','"act/request"','"output/','"light/state"','"voice/state"','"thought/step"','"air/state"','"net')
r=sys.argv[1]; d=os.path.expanduser(f'~/lamp-camera/{r}/'); f=d+'bus.jsonl'
T=[time.mktime((2026,12,int(x.split('@')[0]) if '@' in x else 28,*map(int,x.split('@')[-1].split(':')),0,0,-1))*1000 for x in sys.argv[2:]]
net=[]; show=collections.defaultdict(list); called=[]; topics=collections.Counter()
for l in (open(f,errors='replace') if os.path.exists(f) else gzip.open(f+'.gz','rt',errors='replace')):
    h=l[:70]
    if not any(x in h for x in NET+('"hearing/line"','"voice/line"','"act/request"','"call/verdict"','"voice/state"','"light/state"')): continue
    e=json.loads(l); b=e['b'] or {}; at=e['at']; t=next((x for x in T if x-60000<=at<=x+90000),None)
    if t is None: continue
    k=e['t']
    if any(x in h for x in NET): net.append((at,k))
    if k=='hearing/line' and b.get('words') and (b.get('sound') or {}).get('heard_by'): net.append((at,'words '+b['sound']['heard_by']))
    if k=='call/verdict' and b.get('settled') and (b['called'] or {}).get('open'): called.append((at,b['line'][-3:],b['called'].get('why')))
    if k=='voice/line': show[t].append((at,'says',(b.get('text') or '')[:90]))
    if k=='light/state': show[t].append((at,'light',json.dumps(b)[:120]))
    if k=='voice/state': show[t].append((at,'voice',b.get('state')))
for t in T:
    n=sorted(x for x,_ in net if t-60000<=x<=t+90000); g=max(((b-a)/1000,a) for a,b in zip([t-60000]+n,n+[t+90000])); lo,hi=g[1],g[1]+g[0]*1000
    print(r,time.strftime('%H:%M:%S',time.localtime(t/1000)),'nothing from the net for',round(g[0],1),'s from',time.strftime('%H:%M:%S',time.localtime(lo/1000)),'| called meanwhile',[(time.strftime('%M:%S',time.localtime(a/1000)),k,w) for a,k,w in called if lo<=a<=hi+500])
    last={}
    for a,k,x in show[t]:
        if lo<=a<=hi+4000 and last.get(k)!=x: last[k]=x; print('    +%.1f'%((a-lo)/1000),k,x)
