import sys,statistics as st
import os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))); import steps2
def q(v,p): v=sorted(v); return v[min(len(v)-1,int(len(v)*p))]
L=['asks30','radio10','names48','noname30b','turns6','two12']
for v in ('y1','zq'):
    A=[a for l in L for a in steps2.answers(f'{v}-{l}') if a['given']]
    print(v,'answers',len(A))
    for n,f in (('last word -> line ends',lambda a:a['closed']-a['last']),('ends -> judged',lambda a:a['judged']-a['closed']),('judged -> model',lambda a:a['given']-a['judged']),('model -> sound',lambda a:a['sound']-a['given']),('all',lambda a:a['sound']-a['last'])):
        x=[f(a)/1e6 for a in A]; print(f"   {n:24} middle {st.median(x):5.2f}  nine in ten {q(x,.9):5.2f}  most {max(x):6.2f}  over 3 s {sum(i>3 for i in x)}")
