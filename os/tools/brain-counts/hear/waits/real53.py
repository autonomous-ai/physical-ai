"""The real pairs: two lines of one played voice within 8 s, both with a number. What would "alone or both?" (Radio, alone_or_both.py bb4bafb199) say of them, with everything the lamp had heard before?
real53.py FROM(day.hh:mm)   Sound: the lamp's own mic2 in ~/lamp-sessions. What a mixture looks like is learnt from the played voices but the pair's own. Beside it the pairs that are really two voices."""
import sys,os,glob,json,gzip,collections,datetime,types
W=os.path.dirname(os.path.abspath(__file__)); V='/Users/autonomous/harnesses/hear-m2/keep/s/voices/'
_from=sys.argv[1] if len(sys.argv)>1 else '27.00:00'
sys.path[:0]=[V+'g_first',V,W,W+'/../night',W+'/../people']
import numpy as np
from concurrent.futures import ProcessPoolExecutor
def radio():
    m=types.ModuleType('scipy.optimize'); src=open(V+'run_radio.py').read().split("o=types.ModuleType")[0]; ns={}; exec(src,ns); m.minimize=ns['minimize']; s=types.ModuleType('scipy'); s.optimize=m; sys.modules['scipy']=s; sys.modules['scipy.optimize']=m
    ns={'__name__':'radio'}; exec(compile(open(V+'alone_or_both.py').read(),'radio','exec'),ns); return ns
def pairs(d):
    import behind as B, builtins
    P8=B.P8; P8.open=lambda f,*a:(gzip.open(f+'.gz','rt') if not os.path.exists(f) and os.path.exists(f+'.gz') else builtins.open(f,*a))
    try: L=sorted({a['line']:a for a in P8.lines(d)}.values(),key=lambda l:l['start'])
    except Exception: return []
    return [dict(run=d.split('/')[-2],a=a['line'],b=b['line'],va=a['voice'],vb=b['voice'],same=a['lamp_number']==b['lamp_number'],gap=(b['start']-a['end'])/1e6) for a,b in zip(L,L[1:]) if a['end'] and a['lamp_number'] and b['lamp_number'] and (b['start']-a['end'])/1e6<8]
def ids(s):
    from nobody import rows
    f=glob.glob(s+'/mic2_audio.jsonl*'); return s,({b['line'] for h,b in rows(s+'/hearing_line.jsonl')} if f else set())
def prints(s):
    import hour; N=[]; F=hour.P8.feats; real=hour.ort.InferenceSession
    class M:
        def __init__(self,*a): o=hour.ort.SessionOptions(); o.intra_op_num_threads=2; self.m=real(a[0],o)
        def get_inputs(self): return self.m.get_inputs()
        def run(self,*a): r=self.m.run(*a); N.append(float(np.linalg.norm(r[0][0]))); return r
    hour.ort.InferenceSession=M
    try: X=hour.session(s)
    except Exception as e: return s,[],repr(e)[:90]
    finally: hour.ort.InferenceSession=real
    Z=[l for l in X if 'p' in l]; return s,[(l['line'],l['a'],np.asarray(l['p'],float),n) for l,n in zip(Z,N)],''
if __name__=='__main__':
    import prints8 as P8
    D,h=_from.split('.'); t0=datetime.datetime(2026,12,int(D),*map(int,h.split(':'))).timestamp(); R=[os.path.dirname(f)+'/' for f in glob.glob(P8.H+'lamp-camera/*/cases.jsonl*') if os.path.getmtime(f)>=t0]
    with ProcessPoolExecutor(5) as e:
        P=[p for q in e.map(pairs,sorted(set(R))) for p in q]; SS=sorted({os.path.dirname(f) for f in glob.glob(P8.H+'lamp-sessions/*/*/hearing_line.jsonl*')+glob.glob(P8.H+'lamp-sessions/*/hearing_line.jsonl*') if 'owner' not in f and os.path.getmtime(f)>=t0}); I=dict(e.map(ids,SS))
    at={}; 
    for s,x in I.items():
        for l in x: at.setdefault(l,s)
    need=sorted({at[p['a']] for p in P if p['a'] in at and at.get(p['b'])==at[p['a']]}); print(len(P),'pairs within 8 s, the same voice',sum(p['va']==p['vb'] for p in P),'| recordings',len(SS),'needed',len(need),'| pairs with sound',sum(p['a'] in at and p['b'] in at for p in P),flush=True)
    T={}
    with ProcessPoolExecutor(3) as e:
        for s,x,err in e.map(prints,need):
            T[s]=x
            if err: print('   not read:',os.path.basename(s),err)
    json.dump([dict(p,sess=at.get(p['a'])) for p in P],open(V+'real53_pairs.json','w')); np.save(V+'real53_prints.npy',np.array([T],dtype=object),allow_pickle=True)
    ns=radio(); so=ns['Sounds'](np.load(V+'another_p.npz'),np.load(V+'another_n.npz')); LR={}; K={'the same':collections.Counter(),'really two':collections.Counter()}; out=[]
    for p in P:
        s=at.get(p['a']); 
        if s is None or at.get(p['b'])!=s: continue
        X=sorted(T[s],key=lambda x:x[1]); ix={x[0]:i for i,x in enumerate(X)}
        if p['a'] not in ix or p['b'] not in ix: K['the same' if p['va']==p['vb'] else 'really two']['no print']+=1; continue
        i,j=ix[p['a']],ix[p['b']]; H=X[max(0,i-61):i]+[X[i],X[j]]; vs=tuple(x for x in so.voices if x not in(p['va'],p['vb'])); LR.setdefault(vs,ns['learn'](so,list(vs)))
        t=ns['told'](np.array([x[2] for x in H]),np.array([x[3] for x in H]),LR[vs]); c=K['the same' if p['va']==p['vb'] else 'really two']; c['n']+=1
        for w in('today','both'): c[w,t[w]]+=1
        c['the lamp then: another']+=not p['same']; 
        if p['va']==p['vb'] and (t['both']=='another' or t['today']=='another' or not p['same']): out.append((p['run'],round(p['gap'],1),p['va'],'lamp then','same' if p['same'] else 'another','| today',t['today'],'| new',t['both'],p['b'][-9:]))
    for k,c in K.items(): print(k,dict(c))
    for o in out: print('  ',*o)
