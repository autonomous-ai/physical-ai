import json,sys,statistics as st
from steps import lines,answers
AL=[]
for run in sys.argv[1:]:
    T=[]
    for l in lines(run):
        if '"hearing/turn"' in l:
            try:r=json.loads(l)
            except: continue
            T.append((r['b']['since_us'],r['b']['line'],r['b']['state']))
    for a in answers(run):
        if not a['given']: continue
        # speech of another line running between the turn given and the first sound
        o=[x for x in T if x[1]!=a['line'] and x[2] in('speaking','resumed') and a['judged']-3e5<=x[0]<=a['sound']]
        AL.append((run,(a['sound']-a['given'])/1e6,(a['sound']-a['last'])/1e6,bool(o),a['words'][:40]))
for n,k in (('another speaks in between',True),('nobody',False)):
    v=[x for x in AL if x[3]==k]; w=sorted(x[2] for x in v)
    print(n,len(v),'given->sound middle',round(st.median(x[1] for x in v),2),'over 1.5 s:',sum(x[1]>1.5 for x in v),'| all: middle',round(st.median(w),2),'nine in ten',round(w[int(len(w)*.9)],2),'<=3',sum(x<=3 for x in w),'<=4',sum(x<=4 for x in w))
for x in AL:
    if x[1]>1.5 and not x[3]: print(x)
import collections
print('=== nobody beside, over 4 s')
from steps import answers as an
for run in sys.argv[1:]:
    key={(round((a['sound']-a['last'])/1e6,2),a['words'][:40]):a for a in an(run) if a['given']}
    ex=collections.Counter()
    for x in AL:
        if x[0]==run and not x[3] and x[2]>4:
            a=key[(round(x[2],2),x[4])]; f=lambda p,q:round((a[q]-a[p])/1e6,2)
            print(run,a['line'][-8:],'close',f('last','closed'),'judge',f('closed','judged'),'model',f('judged','given'),'sound',f('given','sound'),'=',round(x[2],2),'name' if a['name'] else 'talk','|',a['words'][:60])
