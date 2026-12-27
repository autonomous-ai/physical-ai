from few import *
from prints import W as WW, H, glob
import re
def words(run):
    out={}
    try: C=[json.loads(l) for l in open(H+'lamp-camera/'+run+'/cases.jsonl')]
    except OSError: return out
    for c in C:
        for e in c['events']:
            b=e['b']
            if e['t']=='hearing/line' and b and b.get('line') and b.get('words'): out[b['line']]=(b['words'],[s['words'] for s in c['said'] if isinstance(s,dict)])
    return out
if __name__=='__main__':
    with ProcessPoolExecutor(8) as e: T={k:x for m in e.map(words,sorted({r['run'] for r in R})) for k,x in m.items()}
    json.dump(T,open('words.json','w')); toks=lambda t:re.findall(r"[a-z0-9']+",t.lower())
    def starts(r): # the line begins with what our voice began with: one of its first two words is among the first four said
        w,s=T.get(r['line'],('',[])); return any(set(toks(w)[:2])&set(toks(x)[:4]) for x in s)
    ok=np.array([starts(r) for r in R]); print('lines that begin as our voice began',ok.sum(),'of',len(R)); np.save('ok.npy',ok)
    bad=collections.Counter(); tot=collections.Counter(); ex=[]
    for a in VS:
        k=learn3([x for x in VS if x!=a])
        for t in ch1(a):
            o=grpa(P[t[-64:]],k,np.log(.25)); c=collections.Counter(o.tolist()); big=c.most_common(1)[0][0]
            for i,g in zip(t[-64:],o): tot[bool(ok[i])]+=1; bad[bool(ok[i])]+=g!=big; 
            ex+=[(a,R[i]['run'],T.get(R[i]['line'],('',))[0][:70],T.get(R[i]['line'],('',['']))[1][0][:50]) for i,g in zip(t[-64:],o) if g!=big]
    print('split off, of lines that begin so:',bad[True],'of',tot[True],'| of the others:',bad[False],'of',tot[False]); 
    for x in ex[::max(1,len(ex)//25)]: print(x)
