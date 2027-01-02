"""Of the lines an answer stood still for, in its middle: was `goes_on` said of them, and when after they began? And how long had they been going when the first word came?   goes_on_said.py RUN"""
import sys,os,json,gzip,statistics as st,collections
B=[]
p=sys.argv[1]+'/bus.jsonl.gz'
for l in gzip.open(p,'rt'):
    try: r=json.loads(l)
    except ValueError: continue
    if isinstance(r.get('b'),dict): B.append(r)
P=collections.defaultdict(list);first={};beg={};go={};end={};V={}
for r in B:
    b,t,l=r['b'],r['at'],r['b'].get('line')
    if r['t']=='speaker/played' and (b.get('level') or 0)>.001 and b.get('of'): P[b['of']].append(t)
    if r['t']=='hearing/turn' and l:
        beg.setdefault(l,t)
        if b.get('state')=='goes_on': go.setdefault(l,t)
        if b.get('state')=='ended': end.setdefault(l,t)
    if r['t'] in('hearing/turn','hearing/line') and l and b.get('words') and (not isinstance(b['words'],str) or b['words'].strip()): first.setdefault(l,t)
    if r['t']=='call/verdict' and l and b.get('settled'): V[l]=bool((b.get('called') or {}).get('open'))
n=0;said=[];fw=[];rest=[]
for t in P.values():
    t.sort()
    for x,y in zip(t,t[1:]):
        if 700<=y-x<=20000:
            c=[l for l,f in first.items() if -300<=x-f<=500]
            if not c: continue
            l=c[-1]; n+=1; fw.append((first[l]-beg[l])/1000); rest.append((y-first[l])/1000); said.append(round((go[l]-beg[l])/1000,1) if l in go else None)
print(os.path.basename(sys.argv[1]),'holes with a word',n,'| goes_on said of that line:',sum(s is not None for s in said),[s for s in said if s is not None],'| first word after it began, middle',round(st.median(fw),1) if fw else '','| sound again after that word',round(st.median(rest),1) if rest else '')
