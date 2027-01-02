"""Where the lamp's voice stood still within an answer: whose was the word that had just been heard?   its_own_word.py DAY [BUILDS.json]   (folder of a day's record; BUILDS: [["1 Jan 18:28", "name"], …], each from then on) numbers alone
Its own: the verdict says so for good, or 2 and more of its words, 6 in 10 at least, are among those the lamp said within 20 s."""
import sys,os,re,json,time,bisect,collections,statistics as st; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from who_was_it_for import rows
w=lambda s:set(re.findall(r'[a-z]{3,}',str(s).lower()))
SEG=json.load(open(sys.argv[2])) if len(sys.argv)>2 else None
for D in sys.argv[1:2]:
    f=lambda n:next(p for p in(D+'/'+n+x for x in('','.gz','.xz')) if os.path.exists(p)); P=collections.defaultdict(list);first={};txt={};V={};S=[];Z=[]
    for h,b in rows(f('speaker_played.jsonl')):
        Z.append((h['at_us']/1e6,h.get('at_unix_ms')))
        if (b.get('level') or 0)>.001 and b.get('of'): P[b['of']].append(h['at_us']/1e6)
    for h,b in rows(f('hearing_line.jsonl')):
        if (b.get('words') or '').strip(): first.setdefault(b['line'],h['at_us']/1e6); txt[b['line']]=b['words']
    for h,b in rows(f('hearing_turn.jsonl')):
        if b.get('words'): t=h['at_us']/1e6; first[b['line']]=min(first.get(b['line'],t),t)
    for h,b in rows(f('call_verdict.jsonl')):
        if b.get('line') and b.get('settled'): V[b['line']]=(b.get('said_to') or b.get('to'),bool((b.get('called') or {}).get('open')))
    for h,b in rows(f('voice_line.jsonl')):
        if b.get('words') or b.get('text'): S.append((h['at_us']/1e6,w(b.get('words') or b.get('text'))))
    F=sorted((t,l) for l,t in first.items()); T=[x[0] for x in F]; off=st.median(u/1e3-a for a,u in Z if u) if SEG else 0; G=[(time.mktime(time.strptime('2027 '+t,'%Y %d %b %H:%M'))-off,n) for t,n in SEG or [['1 Jan 00:00','all']]]; C=collections.defaultdict(lambda:[collections.Counter(),0,[]])
    for t in P.values():
        t.sort(); N=C[next((n for g,n in reversed(G) if g<=t[0]),'before' if SEG else 'all')]; N[1]+=t[-1]-t[0]; N[0]['answers']+=1
        for x,y in zip(t,t[1:]):
            if not .7<=y-x<=20: continue
            n=[l for _,l in F[bisect.bisect(T,x-.5):bisect.bisect(T,x+.3)]]; N[2].append(y-x)
            if not n: N[0]['no word just before']+=1; continue
            l=n[-1]; own=set().union(*[s for a,s in S if x-60<=a<=x+60] or [set()]); ww=w(txt.get(l,'')); v=V.get(l,('?',False))
            N[0]['its own word' if v[0]=='own' or len(ww)>=2 and len(ww&own)/len(ww)>=.6 and not v[1] else 'somebody, for it' if v[1] else 'somebody, not for it']+=1
    for n,(c,sp,H) in C.items(): print(f"{n:34} {c['answers']:4} answers {sp/60:6.1f} min, stood still {len(H):3} |",{a:b for a,b in c.items() if a!='answers'})
