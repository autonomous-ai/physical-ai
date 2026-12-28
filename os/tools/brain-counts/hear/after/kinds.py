"""By what a line was first judged: how often it was asked about again, as nobody had answered it, and what came of that; with whom it was for, where a list played it.
From the judge's own log (minds.txt: packed journals) and lists.json / hour.json of lines.py. Numbers; the words with -v, for this Mac alone."""
import gzip,json,re,sys,os,collections
R=re.compile(r'pai-call: line (\S+) was said to: (\w+) \((asked|nobody had answered it: asked again), (\d+) ms\)')
ev=collections.OrderedDict()
for f in open('minds.txt').read().split():
    f=os.path.join(os.path.expanduser('~/lamp-sessions'),f)
    for l in gzip.open(f,'rt',errors='replace'):
        if 'was said to: ' not in l: continue
        m=R.search(l); t=re.search(r'"__MONOTONIC_TIMESTAMP":"(\d+)"',l)
        if m: ev[(m[1],int(t[1]) if t else 0,m[3][0],m[2])]=1
L=collections.defaultdict(list)
for k,t,h,to in sorted(ev,key=lambda e:(e[0],e[1])): L[k].append((h,to))
A=[]
for k,v in L.items():
    n=[i for i,(h,_) in enumerate(v) if h=='n']
    if n: i=n[0]; before=[to for h,to in v[:i]]; A.append((k,before,v[i][1]))
X={x['line']:x for f in('lists.json','hour.json') for x in json.load(open(f))}
SIL=re.compile(r'silence|nothing (is )?(for|said)|said to ',re.I)
def truth(k):
    x=X.get(k)
    if k in HOUR: return HOUR[k]
    if not x: return 'no list'
    if x['run']=='hour-people': return 'people, not known'
    if x['like']<.35: return 'not played'
    p=x['played']; w=(p['want'] or '')+' '+(p['kind'] or '')
    if x['run']=='j1-midstory8': return 'left out'
    if re.search(r'\bhey,? lamp',p['words'],re.I): return 'lamp'
    if 'may answer or not' in w: return 'either'
    if x['run'].endswith('noisy12'): return 'lamp' if re.search(r'your name|teaspoons|\?$',p['words']) and not re.search(r'bowl|glasses',p['words']) else 'others'
    return 'others' if SIL.search(w) or x['run'].split('-')[1] in('others40','people4','tv10') else 'lamp'
HOUR={}
if __name__=='__main__':
    C=collections.Counter(); yes=collections.Counter(); W=[]
    for k,b,to in A:
        f=b[-1] if b else 'none'; t=truth(k); C[f,t]+=1; yes[f,t]+=to=='Lamp'
        if to=='Lamp': W.append((f,t,k,b))
    T=['lamp','others','either','not played','people, not known','no list','left out']
    print(len(L),'lines judged,',len(A),'asked again'); print('first judged | '+' | '.join(T)+' | all: turned into the lamp\'s, of those asked again')
    for f in sorted({x[0] for x in C},key=lambda f:-sum(C[f,t] for t in T)): print(f"{f:11}| "+' | '.join(f"{yes[f,t]} of {C[f,t]}" for t in T)+f" | {sum(yes[f,t] for t in T)} of {sum(C[f,t] for t in T)}")
    print('did any earlier judgement at a pause say the lamp?',sum('Lamp' in b for *_,b in W),'of',len(W))
    for f,t,k,b in sorted(W):
        if f!='Person' or t in('lamp','others','either','people, not known') or '-v' in sys.argv:
            x=X.get(k) or {}; print(f,'|',t,'|',x.get('run'),k[-9:],b,x.get('dB'),'|',(x.get('words') or '')[:60],'||',((x.get('played') or {}).get('words') or '')[:45])
