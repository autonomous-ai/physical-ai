"""A lamp put to sleep and called (contract 0.536), read from a recording of the bus and the list's cases. tonight.py SESSION CASES.jsonl [--others]
For each case: was the sound of the name sure (0.9), did the lamp's own reading have the name (`hearing/named`), did it wake, after how long from the end of the name, was the question answered. By voice and by the pause behind the name.
Bars (Hearing, 28 Dec): of the real calls at least 90 in 100 have the name in the words, and no voice under 75. --others: no case played; every waking and every yes is one for nobody (bar: at most 1 in 100 of the sure sounds)."""
import sys,os,json,gzip,re,collections
HERE=os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0,HERE)
from cut import rows
def load(s):
    N={}; Y={}; G=[]; A=[]; off=None
    for h,b in rows(s+'/name_heard.jsonl'):
        o=h['at_unix_ms']-h['at_us']/1000
        if b['score']>=.9 and b['hearing'] not in N: N[b['hearing']]=(b['hearing']/1000+o,h['at_unix_ms'])
    for h,b in rows(s+'/hearing_named.jsonl'): Y[b['hearing']]=(h['at_unix_ms'],b.get('named'))
    was=None
    for h,b in rows(s+'/gate_senses.jsonl'):
        st='asleep' if not b.get('open') and b.get('name') else 'ears' if b.get('open') and b.get('why')=='like_its_name' else 'open' if b.get('open') else 'shut'
        if st!=was: G.append((h['at_unix_ms'],st)); was=st
    for h,b in rows(s+'/voice_saying.jsonl'): A.append(h['at_unix_ms'])
    return N,Y,G,A
def cases(f): 
    for l in (gzip.open if f.endswith('gz') else open)(f,'rt'): yield json.loads(l)
def state(G,t): 
    s=[x for a,x in G if a<=t]; return s[-1] if s else None
def read(N,Y,G,A,C):
    R=[]
    for c in C:
        S=[s for s in c.get('said') or [] if s.get('from') and s.get('to')]
        if not S: continue
        a,b=S[0]['from'],S[-1]['to']; r=dict(id=c['id'],voice=S[0].get('voice') or c.get('voice'),kind=c.get('kind','').replace('asleep, ',''),slept=state(G,a-100) in ('asleep','ears'))
        H=[(ms,at,k) for k,(ms,at) in N.items() if a-500<=ms<=b+1500]; r['sound']=bool(H); y=[Y[k][1] for _,_,k in H if k in Y]; r['word']=True if True in y else False if False in y else None
        w=[t for t,s in G if s=='open' and a<=t<=b+6000]; r['woke']=bool(w); r['ears']=any(s=='ears' and a<=t<=b+6000 for t,s in G)
        if H: r['ms']=(w[0]-H[0][1]) if w else None
        r['answer']=any(b<=t<=b+15000 for t in A); R.append(r)
    return R
def table(R):
    print(len(R),'cases,',sum(not r['slept'] for r in R),'left out: it did not sleep as it was called'); R=[r for r in R if r['slept']]
    def row(n,Z):
        if not Z: return
        s=[r for r in Z if r['sound']]; m=sorted(r['ms'] for r in Z if r.get('ms') is not None); f=lambda p:m[min(len(m)-1,int(p*len(m)))] if m else '-'
        print(f"{n:22} {len(Z):4} | sound sure {len(s)} | the name in the words {sum(r['word'] is True for r in s)}, not {sum(r['word'] is False for r in s)}, not known {sum(r['word'] is None for r in s)} | ears opened {sum(r.get('ears',False) for r in Z)} | woke {sum(r['woke'] for r in Z)} ({100*sum(r['woke'] for r in Z)/len(Z):.0f} in 100) | from the sure sound to open: middle {f(.5)} ms, 9 in 10 {f(.9)} | answered {sum(r['answer'] for r in Z)}")
    row('all',R); [row(v,[r for r in R if r['voice']==v]) for v in dict.fromkeys(r['voice'] for r in R)]; [row(k,[r for r in R if r['kind']==k]) for k in dict.fromkeys(r['kind'] for r in R)]
def others(N,Y,G):
    sl=[k for k,(ms,at) in N.items() if state(G,at)=='asleep']; t=0
    for (a,s),(b,_) in zip(G,G[1:]+[(G[-1][0],None)] if G else []): t+=(b-a) if s=='asleep' else 0
    print(f'asleep {t/3.6e6:.1f} h | the sound sure {len(sl)} | the name in the words {sum(Y.get(k,(0,None))[1] is True for k in sl)}, not {sum(Y.get(k,(0,None))[1] is False for k in sl)}, not known {sum(Y.get(k,(0,None))[1] is None for k in sl)} | woke by its name',sum(1 for (a,s),(b,z) in zip(G,G[1:]) if s=='asleep' and z=='open' and any(b-4000<=Y.get(k,(0,0))[0]<=b+500 and Y[k][1] for k in sl)))
def try_it():
    N,Y,G,A,C={}, {}, [], [], []; t=1_000_000
    for i,(slept,snd,word,wakes,ans) in enumerate([(1,1,True,1,1),(1,1,False,0,0),(1,0,None,0,0),(0,1,None,0,1),(1,1,True,1,0),(1,1,None,0,0)]):
        G.append((t,'asleep' if slept else 'open')); a=t+5000; C.append(dict(id=str(i),kind='asleep, half a second',said=[dict(**{'from':a,'to':a+700},voice='Moira',words='Hey Lamp.'),dict(**{'from':a+1200,'to':a+2500},voice='Moira',words='?')])); k=i+1
        if snd: N[k]=(a+300,a+600)
        if snd and slept: Y[k]=(a+1400,word)
        if wakes: G.append((a+1450,'open'))
        if ans: A.append(a+4000)
        t+=30000
    R=read(N,Y,G,A,C); assert [r['slept'] for r in R]==[True,True,True,False,True,True] and [r['woke'] for r in R]==[True,False,False,False,True,False] and [r['word'] for r in R]==[True,False,None,None,True,None] and R[0]['ms']==850 and [r['answer'] for r in R]==[True,False,False,True,False,False],R; table(R); others(N,Y,G); print('tried: good')
if __name__=='__main__':
    if len(sys.argv)<2: try_it(); sys.exit()
    N,Y,G,A=load(sys.argv[1]); others(N,Y,G) if '--others' in sys.argv else table(read(N,Y,G,A,cases(sys.argv[2])))
