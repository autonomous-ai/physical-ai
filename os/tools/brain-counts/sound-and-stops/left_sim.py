"""left_sim.py BUS : the `Describer`'s kept picture of one place over a day's world/state, as before and as in brain-loop/who-sits-there: how often the older picture is let go, and why. One look a world line, a description every 10 s, each written down, the lamp never moves. Counts only."""
import gzip,json,sys
from collections import Counter
W=[]
for l in gzip.open(sys.argv[1],'rt'):
    if '"world/state"' not in l[:40]: continue
    x=json.loads(l);b=x['b']
    bd=(b.get('signals') or {}).get('body')
    W.append((x['at'],bool((b.get('here') or {}).get('someone')),b.get('people_in_view') or 0,(bd or {}).get('score'),[((p.get('face') or {}).get('n'),p.get('person')) for p in b.get('people') or [] if (p.get('face') or {}).get('n') is not None or p.get('person')]))
W.sort()
def has(A,q): return any((a[0] is not None and a[0]==q[0]) or (a[1] and a[1]==q[1]) for a in A)
def gave(a,b): return any(not has(b,q) for q in a) and any(not has(a,q) for q in b)
sc=[w[3] for w in W if w[3] is not None and not w[1] and not w[2]]; s2=[w[3] for w in W if w[3] is not None and w[1]]
q=lambda v:[round(sorted(v)[int(len(v)*p)],2) for p in(.1,.5,.9)] if v else None
print('body score, nobody here',len(sc),q(sc),'| somebody here',len(s2),q(s2))
# a body appears with nobody here: does the world say somebody is here within 5 s / 60 s ?
c=Counter();pb=True
for i,w in enumerate(W):
    b=w[3] is not None or w[2]>0
    if b and not pb and not w[1]:
        d=next((v[0]-w[0] for v in W[i:i+90] if v[1]),None);c['here within 5 s' if d is not None and d<=5000 else 'within 60 s' if d is not None and d<=60000 else 'not within 60 s']+=1
    pb=b
print('a body comes up, nobody here:',dict(c))
for rule in('before','now','only once the world says somebody'):
    beside=0
    P=None;last=-1e18;n=alone=0;why=Counter()
    for at,here,ppl,score,who in W:
        some=ppl>0 or score is not None;nob=not here and ppl==0
        if P:
            if rule!='before':
                P['left']|=P['some'] and nob and not some
                again=bool(P['who']) and all(has(who,q) for q in P['who'])
                if P['left'] and some and not again and (rule=='now' or not nob):
                    why['left, then '+('a face' if who else 'a body, the world says somebody' if here else 'a body, the world says nobody')]+=1;P=None
                    if at-last<10000: pass
            if P and gave(P['who'],who): why['another face']+=1;P=None
        if P and rule!='before' and (rule=='now' or not nob): P['left']&=not some
        if at-last>=10000:
            n+=1;beside+=bool(P and P['left'] and some);alone+=P is None;last=at;P={'who':who,'some':some,'left':False}
    print(rule,'| described',n,'| alone, with nothing beside it',alone,'| let go',dict(why),'| beside one who left, a body in view',beside)
