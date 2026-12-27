"""The lamp's own remarks (voice/line app = mind) said in more than one part, and whether somebody answered right after. python3 -B twoparts.py RUN..."""
import json,sys,os,re,collections,datetime
H=lambda ms: datetime.datetime.fromtimestamp(ms/1000).strftime('%H:%M:%S')
T=collections.Counter()
for run in [a for a in sys.argv[1:] if not a.startswith('-')]:
    P=collections.defaultdict(list)
    for l in open(os.path.join(run,'bus.jsonl'),errors='replace'):
        if '"voice/line"' in l[:80]:
            e=json.loads(l); b=e['b']; m=re.match(r'(.*?)(-p\d+)?-s(\d+)$',b.get('ask') or '')
            if m: P[m.group(1)].append((e['at'],int(m.group(3)),b.get('app') or b.get('own'),(b.get('text') or '')))
    n=collections.Counter()
    for k,x in P.items():
        kind='own' if x[0][2] else 'answer'; parts=len({(i[1],i[3][:30]) for i in x}); n[(kind,'1' if parts==1 else '2+')]+=1
        if kind=='own' and parts>1 and '-v' in sys.argv: print(run,H(x[0][0]),[i[3][:60] for i in x])
    T.update(n)
print(dict(T))
