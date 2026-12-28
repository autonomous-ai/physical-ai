"""A name heard at 0.9 or more, by whether our Mac played a call just then: does any reading of that line have the name, and did the judge take the line as said to the lamp? second_witness.py FILES.txt HOUR.jsonl"""
import json,os,sys,re,gzip,collections,statistics
from concurrent.futures import ProcessPoolExecutor
from lines import messages
NAME=re.compile(r"\b(lamp|lamb|lam|lamps)\b",re.I)
def of(path):
    d=os.path.dirname(path); c=d+'/cases.jsonl'; c=c if os.path.exists(c) else c+'.gz'; S=[]
    if os.path.exists(c) and 'hour-people' not in path:
        for l in (gzip.open(c,'rt') if c.endswith('.gz') else open(c)): S+=[(s['from'],s['to'],s['words'],s.get('voice')) for s in json.loads(l).get('said') or [] if isinstance(s,dict) and s.get('from') and s.get('to')]
    N={}; L={}; off=[]; end=[None,None]
    for at,t,b in messages(path,('hearing/line','call/verdict','name/heard')):
        end=[end[0] or at,at]
        if t=='name/heard': x=N.setdefault(b['hearing'],dict(at=at,s=0)); x['s']=max(x['s'],b.get('score') or 0)
        elif t=='hearing/line':
            x=L.setdefault(b['line'],dict(start=None,end=0,w=[],yes=None)); x['start']=x['start'] or b.get('start_us'); x['end']=max(x['end'],b.get('until_us') or 0,(b.get('start_us') or 0)+(b.get('sound') or {}).get('for_ms',0)*1000)
            if b.get('words'): x['w'].append((at,b['words'],b.get('until_us')))
        else:
            off.append(at-b['at_us']/1000)
            if b.get('settled') and b.get('line') in L and L[b['line']]['yes'] is None: L[b['line']]['yes']=(b['called'].get('open'),b['called'].get('why'),b.get('said_to')); L[b['line']]['vat']=at
    if not off: return []
    o=statistics.median(off); out=[]
    for h,x in N.items():
        if x['s']<.9: continue
        ms=h/1000+o; p=[s for s in S if s[0]-300<=ms<=s[1]+300 and re.search(r'\bhey,? lamp',s[2],re.I)]; near=[s for s in S if s[0]-1500<=ms<=s[1]+1500]
        l=[y for y in L.values() if y['start'] and y['start']-1_500_000<=h<=max(y['end'],y['start']+500_000)+300_000]
        w=[t for y in l for a,t,_ in y['w'] if a<=ms+8000]; out.append(('the office' if 'hour-people' in path else 'played, a call' if p else 'played, something else' if near else 'nothing played',any(NAME.search(t) for t in w),any((y['yes'] or [0])[0] for y in l),bool(l),any((y['yes'] or [0,0])[1]=='name' for y in l),next(((y['vat']-ms)/1000 for y in l if y['yes'] and y['yes'][0]),None),round(x['s'],2),min([(a-x['at'])/1000 for y in l for a,t,_ in y['w'] if a<=ms+8000 and NAME.search(t)],default=None)))
    return out
if __name__=='__main__':
    with ProcessPoolExecutor(5) as e: R=[x for v in e.map(of,open(sys.argv[1]).read().split()+[sys.argv[2]]) for x in v]
    for g in dict.fromkeys(x[0] for x in R):
        Z=[x for x in R if x[0]==g]; q=sorted(x[5] for x in Z if x[5] is not None)
        r=sorted(x[7] for x in Z if x[7] is not None); print(f"   the name in words, after the first sign of its sound: middle {r[len(r)//2]:.1f} s, 9 in 10 {r[int(.9*len(r))]:.1f} s") if r else 0
        print(f"{g:24} {len(Z):4} | a reading has the name {sum(x[1] for x in Z)} | the judge took the line {sum(x[2] for x in Z)} | both {sum(x[1] and x[2] for x in Z)} | either {sum(x[1] or x[2] for x in Z)} | no line at all {sum(not x[3] for x in Z)} | verdict after the name, middle {q[len(q)//2] if q else 0:.1f} s, 9 in 10 {q[int(.9*len(q))] if q else 0:.1f}")
