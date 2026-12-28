"""What the judge's first question gives to the lamp: of the lines called by the model alone (`for_me`), rightly and wrongly, how much sound and how many words were in them, and whether the better
reading said something else. gives.py FILES.txt HOUR.jsonl [-v]   Lists: whom our Mac played it for (kinds.py). Lines won by the second look are left out. Numbers; words with -v, for this Mac alone."""
import json,sys,os,re,collections,statistics
from concurrent.futures import ProcessPoolExecutor
from lines import messages,W
import kinds as K
def of(path):
    L={}; pl=[]; say={}; C=[]
    for at,t,b in messages(path,('hearing/line','call/verdict','speaker/played','voice/saying')):
        if t=='speaker/played':
            if b.get('level',0)>0: pl.append((b['start_us'],b['end_us']))
        elif t=='voice/saying': say.setdefault(b.get('of'),{})[b.get('at',0)]=b.get('words') or ''
        elif t=='hearing/line':
            x=L.setdefault(b['line'],dict(at=at,start=None,reads=[],ms=None,dB=None,yes=None)); x['start']=x['start'] or b.get('start_us'); s=b.get('sound') or {}
            if s.get('for_ms') is not None and x['yes'] is None or x['ms'] is None: x['ms']=s.get('for_ms',x['ms']); x['dB']=s.get('over_room_db',x['dB'])
            if b.get('words') and (not x['reads'] or x['reads'][-1][1]!=b['words']): x['reads'].append((at,b['words']))
        elif b.get('settled') and b.get('line') in L and L[b['line']]['yes'] is None:
            x=L[b['line']]; x['yes']=(b['called'].get('open'),b['called'].get('why')); x['when']=at; x['judged']=x['reads'][-1][1] if x['reads'] else ''
    said=[W(' '.join(v.values())) for v in say.values()]; out=[]
    c=os.path.dirname(path)+'/cases.jsonl'; c=c if os.path.exists(c) else c+'.gz'; S=[]
    if 'hour-people' not in path and os.path.exists(c):
        import gzip
        for l in (gzip.open(c,'rt') if c.endswith('.gz') else open(c)):
            z=json.loads(l); S+=[(s['from'],s['to'],s['words'],z.get('id'),z.get('kind'),z.get('want')) for s in z.get('said') or [] if isinstance(s,dict) and s.get('from') and s.get('to')]
    for k,x in L.items():
        if not x['yes'] or x['yes']!=(True,'for_me') or not x['start']: continue
        last=x['reads'][-1][1] if x['reads'] else ''; w=W(last)|W(x['judged']); e=x['start']+max(x['ms'] or 1000,100)*1000
        q,s=max(((len(W(last)&W(s[2]))/max(1,len(W(last)|W(s[2]))),s) for s in S if s[0]-600<=x['at']<=s[1]+3000),key=lambda n:n[0],default=(0,None))
        touch=any(s[0]-300<=x['at']<=s[1]+300 for s in S)
        own=sum(max(0,min(e,b)-max(x['start'],a)) for a,b in pl)/(e-x['start']); ow=max((len(W(last)&v)/max(1,len(W(last))) for v in said),default=0)
        out.append(dict(run=path.split('/')[-2],line=k,at=x['at'],ms=x['ms'],dB=x['dB'],judged=x['judged'],last=last,like=round(q,2),touch=touch,own=round(own,2),own_words=round(ow,2),later=len(x['reads']) and x['reads'][-1][0]>x['when'],played=s and dict(words=s[2],kind=s[4],want=s[5])))
    return out
if __name__=='__main__':
    F=open(sys.argv[1]).read().split()+[sys.argv[2]]
    with ProcessPoolExecutor(5) as e: X=[x for v in e.map(of,F) for x in v]
    again={k for k,b,to in K.A if to=='Lamp'}; X=[x for x in X if x['line'] not in again]
    for x in X:
        K.X[x['line']]=dict(x); t=K.truth(x['line'])
        if t=='not played': t='our own voice' if x['own']>=.5 or x['own_words']>=.7 else 'partly a played line' if x['touch'] else 'nobody of mine: a lamp by the window, mostly'
        x['t']=t
    json.dump(X,open('gives.json','w'),indent=1)
    n=lambda s:len(re.findall(r"[\w']+",s))
    print(len(X),'lines the first question gave to the lamp, by the model alone')
    print(f"{'':46} lines | sound under 0.3 s, 0.3-0.8, 0.8-1.5, over | words 1, 2, 3-4, 5 or more | the last reading has other words | sound middle")
    for t,v in sorted(collections.Counter(x['t'] for x in X).items(),key=lambda a:-a[1]):
        Z=[x for x in X if x['t']==t]; m=[x['ms'] for x in Z if x['ms'] is not None]; w=[n(x['judged']) for x in Z]; o=sum(W(x['last'])!=W(x['judged']) for x in Z)
        print(f"{t:46} {v:4} | {sum(a<300 for a in m)}, {sum(300<=a<800 for a in m)}, {sum(800<=a<1500 for a in m)}, {sum(a>=1500 for a in m)} | {sum(a==1 for a in w)}, {sum(a==2 for a in w)}, {sum(3<=a<=4 for a in w)}, {sum(a>=5 for a in w)} | {o} | {statistics.median(m) if m else '-'}")
    if '-v' in sys.argv:
        import datetime
        for x in X:
            if x['run']=='hour-people': print(datetime.datetime.fromtimestamp(x['at']/1000).strftime('%H:%M:%S'),x['line'][-9:],x['ms'],'ms',x['dB'],'dB |',x['judged'][:90],'| LAST',x['last'][:90] if x['last']!=x['judged'] else '=')
