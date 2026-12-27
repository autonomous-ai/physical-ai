# first sound of the answers of one or more runs, in the middle and for nine in ten (runs from ~/lamp-camera)
import sys,statistics as st
import os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))); import steps2
def q(v,p): v=sorted(v); return v[min(len(v)-1,int(len(v)*p))]
for r in sys.argv[1:]:
    A=[a for a in steps2.answers(r) if a['given']]
    if not A: print(r,'none'); continue
    def m(f): x=[f(a)/1e6 for a in A]; return f"{st.median(x):5.2f} / {q(x,.9):5.2f}"
    print(f"{r:16} n={len(A):3}  all {m(lambda a:a['sound']-a['last'])}  line ends {m(lambda a:a['closed']-a['last'])}  judged {m(lambda a:a['judged']-a['closed'])}  model {m(lambda a:a['given']-a['judged'])}  sound {m(lambda a:a['sound']-a['given'])}")
