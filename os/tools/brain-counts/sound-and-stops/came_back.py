"""came_back.py BUS : how `Describer::in_view` of brain-loop/who-sits-there would go by the day's world/state: after nobody was here, who is there in the first look with somebody. Counts only."""
import gzip,json,sys,time
from collections import Counter
last=None;here=None;n=0;c=Counter();S=Counter();prev=None;gone=None;rows=[];lastwho=None;pend=None
for l in gzip.open(sys.argv[1],'rt'):
    if '"world/state"' not in l[:40]: continue
    x=json.loads(l);b=x['b'];at=x['at'];n+=1
    if 0: print({k:(type(v).__name__) for k,v in b.items()}, 'here',b.get('here'),'body',(b.get('signals') or {}).get('body'))
    people=b.get('people') or [];body=(b.get('signals') or {}).get('body') is not None
    h=b.get('here');nobody=isinstance(h,dict) and h.get('someone') is False and not b.get('people_in_view')
    some=bool(people) or body
    who=[((p.get('face') or {}).get('n'),p.get('person')) for p in people]
    dt=min(at-prev,3000) if prev and at>prev else 0;prev=at
    S[(('nobody here' if nobody else 'somebody here'),'seen' if some else 'none seen')]+=dt
    if some and who: lastwho=who
    if nobody and not some:
        if gone is None: gone=(at,lastwho)
        gl=at
    elif some and gone:
        kind='face' if who else 'body alone'
        was=gone[1] or [];c[('the empty stretch','under 20 s' if at-gone[0]<20000 else 'longer')]+=1;again=bool(was) and all(any((a[1] and a[1]==q[1]) or (a[0] is not None and a[0]==q[0]) for q in who) for a in was)
        c[('first look back',kind,'known by memory' if any(q[1] for q in who) else 'not known','the last ones again' if again else 'not')]+=1
        pend=(at,was);gone=None
    if pend and at-pend[0]<20000:
        if pend[1] and who and all(any((a[1] and a[1]==q[1]) for q in who) for a in pend[1]): c[('the same by memory within 20 s after',)]+=1;pend=None
print('world lines',n);[print('  h %.2f'%(v/3.6e6),k) for k,v in S.items()];[print('  ',v,k) for k,v in c.most_common()]
