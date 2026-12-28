"""Every settled line by how much speech was in it: how often the model alone gave it to the lamp, how sure the ears were of a person, how many words a second the reader wrote. scraps.py FILES.txt HOUR.jsonl"""
import sys,re,collections,statistics
from concurrent.futures import ProcessPoolExecutor
from lines import messages
def of(path):
    L={}
    for at,t,b in messages(path,('hearing/line','call/verdict')):
        if t=='hearing/line':
            x=L.setdefault(b['line'],dict(ms=None,w='',p=None,v=None))
            if x['v'] is None:
                x['ms']=(b.get('sound') or {}).get('for_ms',x['ms']); x['w']=b.get('words') or x['w']; x['p']=b.get('person_sure',x['p'])
        elif b.get('settled') and b.get('line') in L and L[b['line']]['v'] is None: L[b['line']]['v']=(b['called'].get('open'),b['called'].get('why'),b.get('said_to'))
    return path.split('/')[-2]=='hour-people',[(x['ms'],len(re.findall(r"[\w']+",x['w'])),x['p'],x['v'],k) for k,x in L.items() if x['v']]
if __name__=='__main__':
    with ProcessPoolExecutor(5) as e: R=list(e.map(of,open(sys.argv[1]).read().split()+[sys.argv[2]]))
    right={x['line'] for x in __import__('json').load(open('gives.json')) if x['t']=='lamp'}
    for hour in(True,False):
        X=[x for h,v in R if h==hour for x in v]; print('people, this morning' if hour else 'the lists',len(X),'settled lines')
        for lo,hi in((0,150),(150,300),(300,500),(500,800),(800,1500),(1500,10**9)):
            Z=[x for x in X if x[0] is not None and lo<=x[0]<hi]; w=[x for x in Z if x[1]]; y=[x for x in w if x[3][:2]==(True,'for_me')]; p=[x[2] for x in w if x[2] is not None]
            print(f"  {lo:4} to {hi if hi<10**9 else 'more':>4} ms: {len(Z):4} lines, {len(w):4} with words | the model gave the lamp {len(y):3}"+('' if hour else f", rightly {sum(x[4] in right for x in y)}")+f" | words a second, middle {statistics.median(x[1]/max(.03,x[0]/1000) for x in w) if w else 0:.1f} | sure of a person, middle {statistics.median(p) if p else '-'}, of those given {[x[2] for x in y][:12]}")
