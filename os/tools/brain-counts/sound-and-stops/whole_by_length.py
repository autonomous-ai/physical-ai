"""whole_by_length.py FOLDER…: each of the lamp's answers whole or not, by its length: a hole in its sound, or a line of nobody's that began over it. No words."""
import gzip,json,sys,time
tot={}
for d in sys.argv[1:]:
    B=[json.loads(l) for l in gzip.open(d+'/bus.jsonl.gz','rt')];C=[json.loads(l) for l in gzip.open(d+'/cases.jsonl.gz','rt')]
    play=[(s['from'],s['to']) for c in C for s in c['said']]
    A={}
    for x in B:
        if x['t']=='speaker/played': A.setdefault(x['b']['of'],[]).append(x)
    line={}
    for x in B:
        if x['t']=='hearing/turn' and x['b']['line'] not in line: line[x['b']['line']]=x['at']
    for k,p in A.items():
        p.sort(key=lambda x:x['b']['start_us'])
        if max(x['b']['level'] for x in p)<=.02: continue
        why=[]
        if any(5000<b['b']['start_us']-a['b']['end_us']<100000 and a['b']['to']==b['b']['from'] for a,b in zip(p,p[1:])): why.append('hole')
        for l,t in line.items():
            i=[n for n,x in enumerate(p) if x['at']<=t+30]
            if not i or t>p[-1]['at']: continue
            n=i[-1]
            if t-p[n]['at']>200 or p[n]['b']['level']<=0 and n==0: continue
            if any(a-200<=t<=b+1500 for a,b in play): continue
            why.append('own line at %.1f s'%((t-p[0]['at'])/1000)); break
        n=(p[-1]['at']-p[0]['at'])/1000;side='>=20 s' if n>=20 else '10-20 s' if n>=10 else '<10 s'
        q=tot.setdefault((d,side),[0,0,[]]);q[0]+=1;q[1]+=not why
        if why:q[2].append(why)
for k,v in tot.items(): print(*k,'whole',v[1],'of',v[0],v[2])
