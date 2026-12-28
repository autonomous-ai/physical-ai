import sys,re,collections
R=[eval(l) for l in sys.stdin if l.startswith('(')]; R=[r for r in R if r[0]<'07:28']
for v in('you','friend'):
    for nm,lo,hi in(('under 1 degree',-1,1),('1 to 5',1,5),('over 5',5,999)):
        q=[r for r in R if r[4].rstrip('?')==v and lo<r[1]<=hi]
        if q: print(v,nm,len(q),'heard',sum(r[2]>=.5 for r in q),'sure',sum(r[2]>=.9 for r in q))
q=[r for r in R if r[2]==0]; print('not heard at all',len(q),[(r[0],r[1],r[4]) for r in q])
