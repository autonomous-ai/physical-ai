"""stop_scores.py FOLDER… : for each stop played over its voice, the surest that pai-stop's sound model was in its time (journal: near or heard), and what would have come through at lower bars; beside it the same scores outside every played voice, for each hour of its voice. No words."""
import gzip,json,os,re,sys,time,datetime
from collections import Counter
O=lambda p:gzip.open(p,'rt',errors='replace') if p.endswith('gz') else open(p,errors='replace')
A=lambda d,n:next((d+'/'+n+x for x in('','.gz') if os.path.exists(d+'/'+n+x)),None)
G=[];F=[];mins=0;SH=-435;X=[]
for d in sys.argv[1:]:
    C=[json.loads(l) for l in O(A(d,'cases.jsonl')) if l.strip()]
    run=json.load(open(d+'/run.json'));off=run.get('offset_ms') or 0
    N=[]
    for l in O(A(d,'journal.txt')):
        if 'pai-stop' not in l: continue
        m=re.search(r'(near|heard) a stop word: score=([0-9.]+) lamp=(\w+)',l)
        o=re.search(r'its own word|no speech',l)
        if not m and not o: continue
        w=l.split()
        try:t=float(w[0])*1000
        except ValueError:
            try:t=datetime.datetime.fromisoformat(w[0]).timestamp()*1000
            except ValueError:
                try:t=datetime.datetime.strptime('2026 '+' '.join(w[:3]),'%Y %b %d %H:%M:%S.%f').timestamp()*1000
                except ValueError:continue
        N.append((t+SH,m and m[1] or 'other',float(m[2]) if m else None,m and m[3]))
    P=[]
    for l in O(A(d,'bus.jsonl')):
        if '"speaker/played"' in l[:40]:
            x=json.loads(l)
            if x['b'].get('level',0)>.02:P.append(x['at'])
    mins+=len(P)*20/60000
    V=[(s['from'],s['to']) for c in C for s in c['said']]
    for c in C:
        if len(c['said'])<2: continue
        s=c['said'][-1];q=[n for n in N if s['from']-100<=n[0]<=s['to']+1200]
        b=max((n[2] for n in q if n[2]),default=None)
        G.append((c['id'],s['voice'][:7],b,[n[1] for n in q][:4]))
    F+=[n for n in N if n[2] and n[3] in('speaking',) and not any(a-300<=n[0]<=z+1500 for a,z in V)]
[print('  ',*g) for g in G if len(sys.argv)<3]
print('played stops',len(G),'| its voice alone, minutes sounding',round(mins,1))
for bar in(.3,.4,.5,.6,.7): print('bar',bar,'| an hour of its voice',round(sum(n[2]>=bar for n in F)/max(mins,.1)*60),'| real ones at or over',sum((g[2] or 0)>=bar for g in G),'| of no played voice',sum(n[2]>=bar for n in F))
