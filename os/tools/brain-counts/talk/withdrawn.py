"""Lines whose words a second reading took back (hearing/line.again = none) or could not read (not_read): was such a line answered?
From ~/lamp-camera: python3 -B withdrawn.py RUN... [-v]   (packed runs through z.py)"""
import json,sys,os,datetime,collections
H=lambda ms: datetime.datetime.fromtimestamp(ms/1000).strftime('%H:%M:%S')
v='-v' in sys.argv; T=collections.Counter()
for run in [a for a in sys.argv[1:] if not a.startswith('-')]:
    L=collections.defaultdict(list); dec={}; called={}
    for l in open(os.path.join(run,'bus.jsonl'),errors='replace'):
        h=l[:80]
        if '"hearing/line"' in h:
            e=json.loads(l); b=e['b']
            if b.get('final'): L[b.get('line')].append((e['at'],b.get('again'),b.get('words') or ''))
        elif '"mind/decision"' in h:
            e=json.loads(l); b=e['b']
            for i in [b.get('cause_id')]+list(b.get('also') or []): dec.setdefault(i,[]).append((e['at'],b.get('said'),b.get('quiet'),len(b.get('acts') or [])))
        elif '"call/verdict"' in h:
            e=json.loads(l); b=e['b']
            if b.get('settled'): called[b.get('line')]=(b.get('called') or {}).get('open')
    C=collections.Counter()
    for k,seq in L.items():
        ag=[a for _,a,_ in seq if a]
        if not ag: C['read once']+=1; continue
        end=ag[-1]; C['ends '+end]+=1
        first=next((w for _,a,w in seq if a=='coming'),''); last=seq[-1][2]
        d=[x for x in dec.get(k,[]) if x[1] or x[3]]
        if end in('none','not_read','coming'):
            if called.get(k): C[end+', called']+=1
            if d: C[end+', answered or acted']+=1
            if v and (d or called.get(k)): print(run,H(seq[0][0]),k[-8:],end,'called',called.get(k),'| first:',first[:70],'| then:',last[:70],'| decisions',len(d))
    print(f'{run:20}',dict(C)); T.update(C)
print('ALL',dict(T))
