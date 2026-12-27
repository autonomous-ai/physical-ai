"""Of lines the better reader heard: the words at the last pause (in pieces) against the words at the end (in one piece). Is the lamp's name in either, was the lamp called? twowords.py PATTERN..."""
import json,os,re,sys,glob,gzip,collections
from concurrent.futures import ProcessPoolExecutor
NAME=re.compile(r"^\W*(?:(?:hey|hi|okay|ok|hello|oh|hay)\W+)?(?:the\W+)?lamp\b",re.I); ANY=re.compile(r"\blamp\b",re.I); T=lambda t:re.findall(r"[a-z0-9']+",(t or '').lower())
def one(d):
    f=d+'cases.jsonl'; out=[]
    try:
        for l in (open(f) if os.path.exists(f) else gzip.open(f+'.gz','rt')):
            c=json.loads(l); P={}; F={}; V={}; A={}
            for e in c['events']:
                b=e['b'] or {}
                if e['t']=='hearing/line' and b.get('line'):
                    s=b.get('sound') or {}
                    if s.get('heard_by')!='nova' and not (b.get('until_us') and b['line'] in P): 
                        if s.get('heard_by'): P.pop(b['line'],None); continue
                    if b.get('final'): F.setdefault(b['line'],b.get('words'))
                    elif b.get('until_us') and b.get('words'): P[b['line']]=b['words']
                if e['t']=='call/verdict' and b.get('line'): V[b['line']]=(b['called'] or {}).get('open')
            for k,p in P.items():
                w=F.get(k)
                if not w: continue
                q=set(T(w)); s=max((x for x in c['said'] if x.get('from')),key=lambda x:len(q&set(T(x['words']))),default=None)
                mine=bool(s) and len(q&set(T(s['words'])))>=min(3,len(T(s['words'])))
                calls=mine and bool(re.match(r'\W*(hey\W+)?lamp',s['words'],re.I)); out.append((d.split('/')[-2],k[-3:],calls,mine,bool(ANY.search(p)),bool(ANY.search(w)),p!=w,V.get(k),p[-80:],w[-80:]))
    except Exception as e: pass
    return out
if __name__=='__main__':
    D=sorted({d for p in sys.argv[1:] for d in glob.glob(os.path.expanduser(f'~/lamp-camera/{p}/')) if glob.glob(d+'cases.jsonl*')})
    with ProcessPoolExecutor(6) as e: X=[x for v in e.map(one,D) for x in v]
    print(len(D),'lists',len(X),'lines with a pause; other words at the end:',sum(x[6] for x in X))
    for name,G in(('calls of the lamp',[x for x in X if x[2]]),('other played lines',[x for x in X if x[3] and not x[2]]),('the room, other lamps',[x for x in X if not x[3]])):
        n=collections.Counter((x[4],x[5]) for x in G); print(name,len(G),'| name in both',n[1,1],'only in pieces',n[1,0],'only in one piece',n[0,1],'in neither',n[0,0])
    for x in X:
        if x[4]!=x[5]: print(x[0],x[1],'call' if x[2] else 'played' if x[3] else 'room','taken' if x[7] else 'not taken','| pieces:',x[8],'| one:',x[9])
