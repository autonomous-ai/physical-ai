"""How much sound does "is this another voice than the caller's?" need? The caller is known from one request (1.8 s) or from six; then a piece of 0.33 to 1.8 s comes. short.py  (another.npz: six played voices, the lamp's mic2)
Printed: of 100 pairs (one of the caller's, one of another's), in how many the caller's own is the more like them (50 = says nothing); and how many others are found where 2 in 100 of the caller's own would be called another's."""
import sys,os,random
V='/Users/autonomous/harnesses/hear-m2/keep/s/voices/'; sys.path[:0]=[V+'g_first',V]; os.chdir(V+'g_first')
import numpy as np
from concurrent.futures import ProcessPoolExecutor
def go(a):
    from another import prints
    x,secs=a; out=[]
    for y in x:
        n=int(secs*16000); e=np.convolve(y**2,np.ones(n),'valid')[::160]; k=int(np.argmax(e))*160; out.append(prints([y[k:k+n]])[0])   # the loudest stretch, as a word would be
    return out
if __name__=='__main__':
    Z=np.load(V+'another.npz'); v,x=Z['v'],Z['x']; P=np.load(V+'another_p.npz')['x']; g=random.Random(5); I={k:[i for i in range(len(v)) if v[i]==k] for k in set(v)}; I={k:i for k,i in I.items() if len(i)>=13}; VS=sorted(I)
    with ProcessPoolExecutor(8) as e:
        for s in(.33,.5,.8,1.2,1.8):
            Q=np.array([y for r in e.map(go,[(x[i:i+30],s) for i in range(0,len(x),30)]) for y in r]); line=f'{s:4} s'
            for know in(1,6):
                own=[];oth=[]
                for _ in range(6000):
                    a,b=g.sample(VS,2); k=g.sample(I[a],know+1); c=P[k[:know]].mean(0); c/=np.linalg.norm(c); own.append(c@Q[k[-1]]); oth.append(c@Q[g.choice(I[b])])
                own=np.array(own); oth=np.array(oth); au=(own[:,None]>oth[None,:3000]).mean() if False else np.mean([np.mean(own>o) for o in oth[:2000]]); bar=np.quantile(own,.02); line+=f' | known from {know}: right order {100*au:3.0f}, others found {100*(oth<bar).mean():3.0f}'
            print(line,flush=True)
