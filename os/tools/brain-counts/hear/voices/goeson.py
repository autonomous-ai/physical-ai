"""The caller goes on right behind the call: would the lamp's numbers say "another"? By today's grouping (contract 0.512), both lines with a number, pieces of mic2 with voices our Mac played.
goeson.py    Rows: which of the two lines has another voice in it (as loud, or 6 dB softer), what the lamp has heard before. Beside it the same if nothing is said of a piece whose print is shorter than 98 in 100 clean ones (Radio's `long`).
Needs another.npz, another_p.npz, camp.onnx."""
import sys,os,collections,random
V='/Users/autonomous/harnesses/hear-m2/keep/s/voices/'; sys.path[:0]=[V+'g_first',V,V+'../people']
import numpy as np
from concurrent.futures import ProcessPoolExecutor
K=(.00119,.000758,78.4)
def norms(xs):
    import prints8 as P8; from another import model
    m,I=model(); return [float(np.linalg.norm(m.run(None,{I:P8.feats(x/32768.)[None]})[0][0])) for x in xs]
def rows(a):
    os.chdir(V+'g_first'); from few import grpa
    name,call,then,hist,other,seed,n,bar=a; Z=np.load(V+'another_p.npz'); N=np.load(V+'another_n.npz'); v,X=Z['v'],Z['x']; g=random.Random(seed*7919+hash((call,then,hist))%1000); I={k:[i for i in range(len(v)) if v[i]==k] for k in set(v)}; VS=sorted(k for k in I if k!='-')
    M={0:(Z['m0'],Z['w0'],N['m0']),6:(Z['m6'],Z['w6'],N['m6'])}; r=collections.Counter()
    for _ in range(n):
        A,R=g.sample(VS,2); a=g.sample(I[A],12); b=g.sample(I[R],8)
        def piece(who,oth,used,m):
            if m is None: i=used; return X[i],N['x'][i]
            Q,W,L=M[m]; k=[j for j in range(len(W)) if v[W[j][0]]==who and v[W[j][1]]==oth and W[j][0] not in a[2:] and W[j][1] not in b]
            if not k: return None
            j=g.choice(k); return Q[j],L[j]
        H=[X[i] for i in a[2:2+hist]]+[X[i] for i in b[:g.choice((1,2,3,4))]]; g.shuffle(H)
        p=piece(A,R,a[0],call); q=piece(R,A,b[7],None) if other else piece(A,R,a[1],then)
        if p is None or q is None: continue
        o=grpa(np.array(H+[p[0],q[0]]),K,np.log(.25)); c=collections.Counter(o.tolist()); i,j=len(o)-2,len(o)-1
        w='same' if o[i]==o[j] else 'another' if c[o[i]]>1 and c[o[j]]>1 else 'not known'; r[w]+=1; r['n']+=1
        if w=='another' and min(p[1],q[1])>=bar: r['sure']+=1
    return name,r
if __name__=='__main__':
    os.chdir(V+'g_first')
    if not os.path.exists(V+'another_n.npz'):
        Z=np.load(V+'another_p.npz'); x=np.load(V+'another.npz')['x']; rms=np.sqrt((x**2).mean(1)); J=[x]+[np.array([x[i]+x[j]*rms[i]/rms[j]*10**(-q/20) for i,j in Z['w%d'%q]]) for q in(0,6)]; B=[p[i:i+60] for p in J for i in range(0,len(p),60)]
        with ProcessPoolExecutor(6) as e: Q=[y for b in e.map(norms,B) for y in b]
        n=len(x); w=len(Z['w0']); np.savez(V+'another_n.npz',x=np.array(Q[:n]),m0=np.array(Q[n:n+w]),m6=np.array(Q[n+w:]))
    N=np.load(V+'another_n.npz'); bar=float(np.quantile(N['x'],.02)); print('print length, clean, 2 of 100 below',round(bar,2))
    C=[]
    for h in(0,6):
        for name,c,t,o in(('both alone',None,None,0),('a softer voice in the second',None,6,0),('one as loud in the second',None,0,0),('one as loud in the call',0,None,0),('one as loud in both',0,0,0),('REALLY another',None,None,1),('REALLY another, call with one as loud in it',0,None,1)): C.append((f'caller heard {h} times before | {name}',c,t,h,o))
    with ProcessPoolExecutor(8) as e: R=list(e.map(rows,[(*c,s,250,bar) for c in C for s in range(4)]))
    for c in C:
        t=sum((r for n,r in R if n==c[0]),collections.Counter()); n=t['n']; print(f"{c[0]:75} {n:5} | another {t['another']/n:5.1%} | same {t['same']/n:5.1%} | not known {t['not known']/n:5.1%} || with the length asked: another {t['sure']/n:5.1%}")
