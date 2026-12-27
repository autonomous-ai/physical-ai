"""Two answers held against each other, with no bar: this line is the voice it fits best, or somebody's not heard yet.
What a print is made of: where voices lie (m, b2) and how one voice's lines spread round it (w2), measured on voices that aren't in the talk."""
from today import *
import itertools,sys
v=np.array([r['voice'] for r in R]); VS=sorted(set(v)); q=np.array([r['loud'] for r in R])
def learn(names):
    X={a:P[(v==a)&(q>55)] for a in names}; M=np.array([x.mean(0) for x in X.values()]); m=M.mean(0); D=P.shape[1]
    w=np.mean([((x-x.mean(0))**2).sum(1).mean()*len(x)/(len(x)-1) for x in X.values()])/D
    b=((M-m)**2).sum()/(len(M)-1)/D; return m,b,w
class Fits:
    def __init__(s,k,kept=64,much=1.): s.m,s.b,s.w=k; s.k=collections.deque(maxlen=kept); s.n=0
    def number(s,p):
        D=len(p); G=collections.defaultdict(list)
        for a,x in s.k: G[a].append(x)
        def L(mean,var): return -.5*D*np.log(var)-.5*((p-mean)**2).sum()/var
        best=(L(s.m,s.b+s.w),None)
        for a,x in G.items():
            n=len(x); pv=1/(1/s.b+n/s.w); pm=pv*(s.m/s.b+np.sum(x,0)/s.w); best=max(best,(L(pm,pv+s.w),a),key=lambda t:t[0])
        a=best[1]
        if a is None: s.n+=1; a=s.n
        s.k.append((a,p)); return a
def chunks(only=None,most=45*60e6):
    T=[];last=None
    for i,r in enumerate(R):
        if only and r['voice'] not in only: continue
        if not T or r['start']-R[T[-1][0]]['start']>most or r['start']-R[T[-1][-1]]['start']>600e6: T.append([])
        T[-1].append(i)
    return [t for t in T if len(t)>=6 and len({R[i]['voice'] for i in t})>1]
if __name__=='__main__':
    print('spread',{'+'.join(x[:2] for x in c):(round(learn(c)[1]*1e4,1),round(learn(c)[2]*1e4,1)) for c in (VS,VS[:3],VS[3:])},'dims',P.shape[1])
    T=chunks(); print(len(T),'talks of 45 min at most, all voices',sum(map(len,T)))
    tell('today',score(lambda:Today(64),T))
    for lo,hi in((.45,.45),(.5,.5),(.55,.55),(.6,.6)): tell(f'one bar {lo}',score(lambda:Today(64,lo,hi),T))
    tell('fits (learnt on the same voices!)',score(lambda:Fits(learn(VS)),T))
    A=[collections.defaultdict(collections.Counter) for _ in range(5)]; E=[[0,0] for _ in A]
    for test in itertools.combinations(VS,3):
        k=learn([x for x in VS if x not in test]); T=chunks(test)
        for j,mk in enumerate((lambda:Today(64),lambda:Today(64,.5,.5),lambda:Today(64,.55,.55),lambda:Today(64,.6,.6),lambda:Fits(k))):
            c,x,p=score(mk,T); E[j][0]+=x; E[j][1]+=p
            for a in c: A[j][a]+=c[a]
    print('three voices in the talk, learnt on the other three; all 20 choices')
    for n,a,e in zip(('today','one bar .5','one bar .55','one bar .6','fits'),A,E): tell(n,(a,*e))
