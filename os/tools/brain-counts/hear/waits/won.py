"""What an answer would win if the voice knew of a new line, 1.5 s of speech after its start and AFTER s more for the comparison, that it isn't the caller's. won.py AFTER SESSION… An answer is taken to be ready 1.5 s after the call's end (the middle where nothing came between)."""
import sys,os
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))); from waits import one
from concurrent.futures import ProcessPoolExecutor
if __name__=='__main__':
    after=float(sys.argv[1])
    with ProcessPoolExecutor(6) as p: Q=[o for _,r in p.map(one,sys.argv[2:]) for o in r]
    md=lambda x:sorted(x)[len(x)//2]; A=[]; first=0
    for o in Q:
        if not o[3]: continue
        m=o[3][0]
        if not(o[4] and m[3] and m[3]!=o[4]): continue
        t=o[2] or 20; first+=1; A.append((t,min(t,max(1.5,m[1]+1.5+after)),m[4],len(o[3])))
    print(first,'calls with another voice behind them; today middle',f'{md([a[0] for a in A]):.1f}',"with the fact",f'{md([a[1] for a in A]):.1f}','within 4 s',sum(a[0]<=4 for a in A),'->',sum(a[1]<=4 for a in A),'| later than 8 s',sum(a[0]>8 for a in A),'->',sum(a[1]>8 for a in A),'| only the first line counted; more than one behind',sum(a[3]>1 for a in A))
    W=[o for o in Q if o[3]]; s=[o for o in W if o[3][0][2]<1.5]; print('first line behind under 1.5 s:',len(s),'answer middle',f'{md([o[2] or 20 for o in s]):.1f}','within 4 s',sum((o[2] or 20)<=4 for o in s),'| without words',sum(not o[3][0][6] for o in s),'middle of these',f'{md([o[2] or 20 for o in s if not o[3][0][6]]):.1f}')
    n=[o for o in W if o[3][0][2]>=1.5 and not(o[4] and o[3][0][3])]; print('1.5 s and more, one of the two voices without a number:',len(n),'the caller has none',sum(not o[4] for o in n),'answer middle',f'{md([o[2] or 20 for o in n]):.1f}')
