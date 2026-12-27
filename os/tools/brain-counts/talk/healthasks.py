"""How often somebody asks the lamp whether it is well, broken or online, and what robot/health, robot/online said then. Counts only; -v prints my own played line and the lamp's answer (local).
python3 -B healthasks.py RUN... [-v]   (packed runs through z.py)"""
import json,sys,os,re,collections,datetime
H=lambda ms: datetime.datetime.fromtimestamp(ms/1000).strftime('%H:%M:%S')
v='-v' in sys.argv
ASK=re.compile(r"(is|are) (something|anything|everything|you) .{0,20}(wrong|broken|ok\b|okay|alright|all right|working|online|connected|fine)|how are you|are you (ok|okay|online|connected|working|broken|well)|what'?s wrong with you|do you have internet",re.I)
T=collections.Counter()
for run in [a for a in sys.argv[1:] if not a.startswith('-')]:
    last={}; asks=[]; says=collections.defaultdict(list)
    for l in open(os.path.join(run,'bus.jsonl'),errors='replace'):
        h=l[:90]
        if '"robot/health"' in h or '"robot/online"' in h:
            e=json.loads(l); last[e['t']]=e['b']
        elif '"hearing/line"' in h:
            e=json.loads(l); b=e['b']
            if b.get('final') and ASK.search(b.get('words') or ''): asks.append((e['at'],b.get('line'),b.get('words'),json.dumps(last.get('robot/online'))[:160],json.dumps(last.get('robot/health'))[:200]))
        elif '"voice/line"' in h:
            e=json.loads(l); b=e['b']; says[b.get('answers')].append(b.get('text') or '')
    seen=set()
    for at,k,w,on,he in asks:
        if k in seen: continue
        seen.add(k); T['asked']+=1; T['answered']+=bool(says.get(k))
        if v: print(run,H(at),'|',w[:90],'|',' '.join(says.get(k,[]))[:200],'| online',on,'| health',he)
print(dict(T))
