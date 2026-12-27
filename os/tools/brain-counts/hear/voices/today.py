import json,collections,numpy as np
R=[r for r in json.load(open('prints.json')) if r['own']<=4 and r['voice'] in('Samantha','Daniel','Karen','Moira','Tessa','Rishi')]
P=np.array([r['print'] for r in R]); P/=np.linalg.norm(P,axis=1,keepdims=True)
class Today:
    def __init__(s,kept,lo=.30,hi=.45): s.k=collections.deque(maxlen=kept); s.n=0; s.lo,s.hi=lo,hi
    def number(s,p):
        V=collections.defaultdict(list)
        for v,q in s.k: V[v].append(float(q@p))
        if V:
            v,l=max(((v,sum(x)/len(x)) for v,x in V.items()),key=lambda t:t[1])
            if l<s.hi and l>=s.lo: return None
        if not V or l<s.lo: s.n+=1; v=s.n
        s.k.append((v,p)); return v
def talks(gap=600e6):
    T=[[0]]
    for i in range(1,len(R)):
        if R[i]['start']-R[i-1]['start']>gap: T.append([])
        T[-1].append(i)
    return [t for t in T if len(t)>=10]
def score(make,T,first=2):
    """whose a number is: the voice most of its lines are. Counted from a voice's third line in the talk on."""
    C=collections.defaultdict(collections.Counter); extra=0; people=0
    for t in T:
        m=make(); N=[m.number(P[i]) for i in t]; own=collections.defaultdict(collections.Counter); seen=collections.Counter()
        for i,n in zip(t,N):
            if n: own[n][R[i]['voice']]+=1
        who={n:c.most_common(1)[0][0] for n,c in own.items()}; per=collections.defaultdict(set)
        for i,n in zip(t,N):
            v=R[i]['voice']; seen[v]+=1
            if n and who[n]==v: per[v].add(n)
            if seen[v]>first: C[v]['own' if n and who[n]==v else 'none' if n is None else "another's"]+=1
        people+=len(per); extra+=sum(len(x)-1 for x in per.values())
    return C,extra,people
def tell(n,s):
    C,x,p=s; a=sum(sum(c.values()) for c in C.values()); g=lambda k:sum(c[k] for c in C.values()); print(f"{n:34s} own {g('own')/a:.1%} none {g('none')/a:.1%} another's {g(chr(97)+'nother'+chr(39)+'s')/a:.1%} of {a}; numbers too many {x} for {p} people |",' '.join(f"{v} {c['own']/sum(c.values()):.0%}/{c['none']/sum(c.values()):.0%}" for v,c in sorted(C.items())))
if __name__=='__main__':
    print(len(R),'lines with the lamp silent'); L=[i for i,r in enumerate(R) if r['lamp_number']]; print('the lamp gave a number to',len(L))
    # do two lines share a number where the lamp's do?
    v=np.array([r['voice'] for r in R]); t=np.array([r['start'] for r in R]); S=P@P.T; near=(abs(t[:,None]-t[None])<45*60e6)&np.triu(np.ones(S.shape,bool),1); same=(v[:,None]==v[None])
    q=lambda x:np.round(np.percentile(x,[5,10,50,90,95]),2)
    print('one voice',q(S[near&same]),'two',q(S[near&~same]))
    for a in sorted(set(v)): print(a,'itself',q(S[near&(v[:,None]==a)&(v[None]==a)])[[1,2]],{b:float(np.round(np.median(S[(near|near.T)&(v[:,None]==a)&(v[None]==b)]),2)) for b in sorted(set(v)) if b!=a})
    T=talks(); print(len(T),'talks of',sum(map(len,T)),'lines; voices in each',collections.Counter(len({R[i]['voice'] for i in x}) for x in T))
    for k in (64,): tell(f'today, {k} kept',score(lambda:Today(k),T))
    lamp=collections.Counter(); 
    for x in T:
        o=collections.defaultdict(collections.Counter)
        for i in x:
            if R[i]['lamp_number']: o[R[i]['lamp_number']][R[i]['voice']]+=1
        for i in x: n=R[i]['lamp_number']; lamp[(R[i]['voice'],'none' if not n else 'own' if o[n].most_common(1)[0][0]==R[i]['voice'] else "another's")]+=1
    print("the lamp's own numbers:",{a:{k:lamp[a,k] for k in('own','none',"another's")} for a in sorted(set(v))})
