"""People's own lines to the lamp: how long is the sound, how many are long enough to compare a voice with (1.2 s), and was another line open beside?  how_long_people.py WHOSE.jsonl DAY...    numbers alone"""
import sys,os,json,statistics as st; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from who_was_it_for import rows
W={r['line']:r['whose'] for r in map(json.loads,open(sys.argv[1]))}
for D in sys.argv[2:]:
    f=lambda n:next(p for p in(D+'/'+n+x for x in('','.gz','.xz')) if os.path.exists(p)); V={};L={}
    for h,b in rows(f('call_verdict.jsonl')):
        if b.get('line') and b.get('settled'): V[b['line']]=bool((b.get('called') or {}).get('open'))
    for h,b in rows(f('hearing_line.jsonl')):
        if b.get('final') and (b.get('sound') or {}).get('for_ms') is not None: L[b['line']]=(b['start_us']/1e6,b['sound']['for_ms']/1e3)
    X=[(s,d) for l,(s,d) in L.items() if V.get(l) and W.get(l)=='nobody of ours']; O=sorted(L.values())
    near=sum(any(s+d<=s2<=s+d+3 for s2,d2 in O if abs(s2-s)<60) for s,d in X)
    print(os.path.basename(D),'lines to it by people',len(X),'· 1.2 s and more',sum(d>=1.2 for s,d in X),'· middle',round(st.median([d for s,d in X]),1) if X else '','s · another line begins within 3 s of its end',near)
