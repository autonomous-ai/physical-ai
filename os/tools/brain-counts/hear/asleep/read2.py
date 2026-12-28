"""Has the piece the name, with and without the hint? read2.py DIR OUT.jsonl PIECE UNTIL(HH:MM)   25 calls a voice. Nova both ways, Parakeet as the lamp asks it (its hint sits in the server). Goes on where it stopped.
Hearing's bars, written before the first call (8139569545): of the real ones at least 90 in 100 have the name, of the others at most 1 in 100."""
import sys,json,os,time,random,collections,threading,datetime
from concurrent.futures import ThreadPoolExecutor
import read as r
D,OUT,PIECE,UNTIL=sys.argv[1]+'/',sys.argv[2],sys.argv[3],sys.argv[4]; Q=r.Q; QN=[x for x in Q if x[0]!='keyterm']; lock=threading.Lock(); r.D=D
M=[m for m in json.load(open(D+'plan.json')) if m['piece']==PIECE]; random.Random(1228).shuffle(M); n=collections.Counter(); C=[]
for m in M:
    if n[m['voice']]<25 and 'libri' not in m['voice']: n[m['voice']]+=1; C.append(m)
J=[(m,w,h) for m in C for w,h in(('nova',1),('nova',0),('parakeet',1)) if h or PIECE=='2.03']
done={(x['file'],x['who'],x['hint']) for x in map(json.loads,open(OUT))} if os.path.exists(OUT) else set()
import urllib.parse
def one(j):
    m,w,h=j
    if (m['file'],w,h) in done or datetime.datetime.now().strftime('%H:%M')>=UNTIL: return
    while os.path.exists(r.PEOPLE): 
        time.sleep(5)
        if datetime.datetime.now().strftime('%H:%M')>=UNTIL: return
    try: t,s,ok=r.read(D+m['file'],w,Q if h else QN)
    except Exception as e: t,s,ok=None,0,type(e).__name__
    if t is None: time.sleep(20); return
    with lock: open(OUT,'a').write(json.dumps(dict(m,who=w,hint=h,got=t,after=round(s,2),ended=ok))+'\n')
if __name__=='__main__':
    with ThreadPoolExecutor(2) as e: list(e.map(one,J))
    R=[x for x in map(json.loads,open(OUT)) if x['piece']==PIECE]; print(PIECE,'s:',len(R),'of',len(J),'read')
    for w,h in(('nova',1),('nova',0),('parakeet',1)):
        Z=[x for x in R if x['who']==w and x['hint']==h]; k=sum(bool(r.re.search(r'\blamp\b',x['got'],r.re.I)) for x in Z); l=sum(bool(r.NAME.search(x['got'])) for x in Z); a=sorted(x['after'] for x in Z)
        if Z: print(f"{w:9} {'with' if h else 'without':8} \"lamp\" {k} of {len(Z)} ({100*k/len(Z):.0f} in 100), with lamb, lam, lamps {l} | after the piece, middle {a[len(a)//2]}, 9 in 10 {a[int(.9*len(a))]}",dict(collections.Counter(x['voice'] for x in Z if not r.re.search(r'\blamp\b',x['got'],r.re.I))))
    B=collections.defaultdict(set); [B[x['file']].add(x['who']) for x in R if x['hint'] and r.re.search(r'\blamp\b',x['got'],r.re.I)]; F={x['file'] for x in R if x['who']=='parakeet'}; print('either reader, with the hint',len(set(B)&F),'of',len(F),'| both',sum(len(B[f])==2 for f in F))
