"""Hearing's piece dc9aaba116: is "another voice" right before a voice has a number? Played voices as a lamp's mic2 had them; groups as pai-same-voice makes them.
another.py cut SESSION...   the first 1.8 s of speech of each line whose played voice is known -> another.npz
another.py count            the rows. Bars (Hearing, Radio): of the same person at most 1 in 50 "another", also with a second voice under the call; half of the real others that are "not known" today."""
import sys,os,json,glob,collections,random
V=os.environ['VOICES']+'/'; sys.path[:0]=[V+'g_first',V,V+'../people']
import numpy as np
from concurrent.futures import ProcessPoolExecutor
K=(.00119,.000758,78.4)
def cut(s):
    import hour,types
    P=[]; F=hour.P8.feats
    def keep(x): P.append(np.asarray(x*32768.,dtype=np.float32)); return F(x)
    hour.P8.feats=keep; X=[l for l in hour.session(s) if 'p' in l]; return [(l['line'],x) for l,x in zip(X,P) if len(x)==28800]
def model():
    import onnxruntime as ort
    o=ort.SessionOptions(); o.intra_op_num_threads=1; m=ort.InferenceSession(V+'camp.onnx',o); return m,m.get_inputs()[0].name
def prints(xs):
    import prints8 as P8
    m,I=model(); out=[]
    for x in xs: p=m.run(None,{I:P8.feats(x/32768.)[None]})[0][0]; out.append(p/np.linalg.norm(p))
    return out
def rel(o,a,b,new):
    n=collections.Counter(o.tolist()); A,B=n[o[a]]>1,n[o[b]]>1
    if A and B: return 'same' if o[a]==o[b] else 'another'
    if A!=B and new: return 'another'
    return 'not known'
def rows(a):
    os.chdir(V+'g_first'); from few import grpa
    name,seed,n=a; Z=np.load(V+'another_p.npz'); v=Z['v']; X=Z['x']; mix={0:(Z['m0'],Z['w0']),6:(Z['m6'],Z['w6'])}; g=random.Random(seed); I={k:[i for i in range(len(v)) if v[i]==k] for k in set(v)}; VS=sorted(k for k in I if k!='-'); r=collections.defaultdict(collections.Counter)
    for _ in range(n):
        A,R=g.sample(VS,2); a=g.sample(I[A],12); b=g.sample(I[R],10); pr=g.choice((1,2,3,4,5,6)); H=[]
        if name=='alone': H=[]; pr=0
        elif name.startswith('known'): H=[X[i] for i in a[6:12]]+[X[i] for i in b[:pr]]
        else: H=[X[i] for i in b[:pr]]
        if 'under' in name:
            M,W=mix[6 if '6' in name else 0]; k=[j for j in range(len(W)) if v[W[j][0]]==A and v[W[j][1]]==R and W[j][0] not in a[:4] and W[j][0] not in a[6:12] and W[j][1] not in b[:pr]]
            if not k: continue
            call=M[g.choice(k)]
        else: call=X[a[4]]
        c=len(H); H.append(call)
        for step in range(3):
            H.append(X[b[pr+step]] if 'other' in name else X[a[step]]); o=grpa(np.array(H),K,np.log(.25))
            for new in(0,1): r[step+1,new][rel(o,c,len(H)-1,new)]+=1
    return name,dict(r)
if __name__=='__main__':
    if sys.argv[1]=='cut':
        import prints8 as P8
        S=[os.path.abspath(os.path.expanduser(s)) for s in sys.argv[2:]]; os.chdir(V+'g_first'); W={}
        for d in glob.glob(P8.H+'lamp-camera/[ij]1-*/'):
            for l in P8.lines(d): W[l['line']]=l['voice']
        with ProcessPoolExecutor(3) as e: L={k:x for v in e.map(cut,S) for k,x in v if k in W}
        k=sorted(L); print(len(k),collections.Counter(W[i] for i in k)); np.savez(V+'another.npz',v=np.array([W[i] for i in k]),x=np.array([L[i] for i in k]))
    elif sys.argv[1]=='print':
        os.chdir(V+'g_first'); Z=np.load(V+'another.npz'); v,x=Z['v'],Z['x']; c=collections.Counter(v.tolist()); g=random.Random(28); vs=[k for k in c if c[k]>=13]; I={k:[i for i in range(len(v)) if v[i]==k] for k in vs}
        rms=np.sqrt((x**2).mean(1)); W=[(g.choice(I[a]),g.choice(I[b])) for a in vs for b in vs if a!=b for _ in range(24)]
        J=[[x[i] for i in range(len(v))]]+[[x[i]+x[j]*rms[i]/rms[j]*10**(-q/20) for i,j in W] for q in(0,6)]; B=[p[i:i+60] for p in J for i in range(0,len(p),60)]
        with ProcessPoolExecutor(5) as e: Q=[y for b in e.map(prints,B) for y in b]
        n=len(v); w=len(W); ok=np.array([k in vs for k in v]); assert ok.all() or True; np.savez(V+'another_p.npz',v=np.where(ok,v,'-'),x=np.array(Q[:n]),m0=np.array(Q[n:n+w]),w0=np.array(W),m6=np.array(Q[n+w:]),w6=np.array(W)); print(n,'lines',w,'mixtures',vs)
    else:
        N=['alone','beside a radio','an other: the radio','called with a voice under it, as loud','called with a voice under it, 6 dB softer','known six lines, beside a radio','known six lines, a voice under it, as loud','known six lines, a voice under it, 6 dB softer']
        with ProcessPoolExecutor(5) as e: R=list(e.map(rows,[(n,s,400) for n in N for s in range(5)]))
        for n in N:
            for step in(1,2,3):
                t=[sum((r[1].get((step,new),collections.Counter()) for r in R if r[0]==n),collections.Counter()) for new in(0,1)]; q=lambda c:' '.join(f'{k} {c[k]/max(1,sum(c.values())):.1%}' for k in('same','another','not known')); print(f'{n:48s} piece {step} after | today {q(t[0])} | with it {q(t[1])} | {sum(t[0].values())}')
