"""Two lines right behind each other: does the lamp's own number say "the same" or "another", held against whom our Mac really played? behind.py FROM_DAY.HH:MM   (all lists since). Numbers only."""
import sys,os,glob,json,gzip,builtins,collections,datetime,io
V='/Users/autonomous/harnesses/hear-m2/keep/s/voices/'; os.chdir(V); sys.path.insert(0,V)
import prints8 as P8
from concurrent.futures import ProcessPoolExecutor
def go(d):
    P8.open=lambda f,*a:(gzip.open(f+'.gz','rt') if not os.path.exists(f) and os.path.exists(f+'.gz') else builtins.open(f,*a)); 
    try: L=sorted(P8.lines(d),key=lambda l:l['start'])
    except Exception as e: return []
    T={}
    for a in L: T[a['line']]=a
    L=sorted(T.values(),key=lambda l:l['start']); out=[]
    for a,b in zip(L,L[1:]):
        if a['end'] and a['lamp_number'] and b['lamp_number']: out.append((d.split('/')[-2],(b['start']-a['end'])/1e6,a['voice']==b['voice'],a['lamp_number']==b['lamp_number'],a['voice'],b['voice']))
    return out
if __name__=='__main__':
    D,h=sys.argv[1].split('.'); t0=datetime.datetime(2026,12,int(D),*map(int,h.split(':'))).timestamp()
    F=sorted({os.path.dirname(f)+'/' for f in glob.glob(P8.H+'lamp-camera/*/cases.jsonl*') if os.path.getmtime(f)>=t0})
    with ProcessPoolExecutor(6) as e: R=[x for r in e.map(go,F) for x in r]
    print(len(F),'lists,',len(R),'pairs with both numbers')
    B=('radio','tv','noisy','pair','overname','volume')
    for n,f in(('all',lambda x:1),('a list with something playing beside',lambda x:any(b in x[0] for b in B)),('without',lambda x:not any(b in x[0] for b in B))):
        for lo,hi in((-5,3),(3,8),(8,20),(20,120)):
            s=[x for x in R if f(x) and x[2] and lo<=x[1]<hi]; o=[x for x in R if f(x) and not x[2] and lo<=x[1]<hi]
            print(f'{n:40} gap {lo:3} to {hi:3} s | the same person: {len(s):4}, called another {sum(not x[3] for x in s):3} | really another: {len(o):4}, called another {sum(not x[3] for x in o):3}')
    print(collections.Counter((x[0].split('-')[1] if '-' in x[0] else x[0],x[4]) for x in R if x[2] and not x[3]).most_common(14))
