"""Lines settled as called by the name, by what the readers wrote and whether our Mac was playing a call just then. by_sound.py FILES.txt HOUR.jsonl [-v]"""
import json,os,sys,re,gzip,collections,statistics
from concurrent.futures import ProcessPoolExecutor
from lines import messages
NAME=re.compile(r"\b(lamp|lamb|lam|lamps)\b",re.I); ONE=re.compile(r"\blamp\b",re.I); GREET=re.compile(r"^\W*(hey|hi|hello)\b",re.I)
def of(path):
    d=os.path.dirname(path); c=d+'/cases.jsonl'; c=c if os.path.exists(c) else c+'.gz'; S=[]; office='hour-people' in path
    if os.path.exists(c) and not office:
        for l in (gzip.open(c,'rt') if c.endswith('.gz') else open(c)): S+=[(s['from'],s['to'],s['words']) for s in json.loads(l).get('said') or [] if isinstance(s,dict) and s.get('from') and s.get('to')]
    L={}; off=[]
    for at,t,b in messages(path,('hearing/line','call/verdict')):
        if t=='hearing/line':
            x=L.setdefault(b['line'],dict(start=None,end=0,w=[],v=None)); x['start']=x['start'] or b.get('start_us'); x['end']=max(x['end'],b.get('until_us') or 0,(b.get('start_us') or 0)+(b.get('sound') or {}).get('for_ms',0)*1000)
            if b.get('words'): x['w'].append(b['words'])
        else:
            off.append(at-b['at_us']/1000)
            if b.get('settled') and b.get('line') in L: L[b['line']]['v']=b['called']
    if not off: return []
    o=statistics.median(off); out=[]
    for k,x in L.items():
        if not x['v'] or x['v'].get('why')!='name' or not x['start']: continue
        a,b=x['start']/1000+o,x['end']/1000+o; p=[s for s in S if s[0]-500<=b and a<=s[1]+500]
        g='the office' if office else 'a call was playing' if any(re.search(r'\bhey,? lamp',s[2],re.I) for s in p) else 'our Mac said something else' if p else 'our Mac was silent'
        w=x['w']; r='the name' if any(NAME.search(t) for t in w) else 'no word at all' if not w else 'a greeting, no name' if any(GREET.search(t) for t in w) else 'words, no name'
        out.append((g,r,w[-1:] ,os.path.basename(d),any(ONE.search(t) for t in w)))
    return out
if __name__=='__main__':
    F=[x for x in sys.argv[1:] if x!='-v']
    with ProcessPoolExecutor(5) as e: R=[x for v in e.map(of,open(F[0]).read().split()+[F[1]]) for x in v]
    G=list(dict.fromkeys(x[0] for x in R)); T=collections.Counter(x[:2] for x in R); print(' '*22,*[f'{g:>28}' for g in G])
    for r in('the name','a greeting, no name','no word at all','words, no name'): print(f'{r:22}',*[f'{T[g,r]:28}' for g in G])
    print('of those with the name, "lamp" alone:',{g:sum(x[4] for x in R if x[0]==g) for g in G})
    if '-v' in sys.argv: [print(x[0],'|',x[3],'|',(x[2] or ['-'])[0][:150]) for x in R if x[1]=='words, no name']
