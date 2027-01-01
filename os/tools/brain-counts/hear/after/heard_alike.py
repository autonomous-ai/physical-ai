import json,re,statistics as st,collections
S=__import__('sys').argv[1]+'/'
SAID=[l.rstrip('\n').split('\t') for l in open('among-people-said.tsv') if l[0] in '0123456789']
SH=[l.rstrip('\n').split('\t') for l in open('among-people-sheet.tsv')][1:]
w=lambda s:re.findall(r"[a-z0-9']+",(s or '').lower()); res={}
for n,t0 in(('film-f14',1798787685e3),('film-g23',1798785454e3)):
    L={};rows=fin=0;o=[];fw=set()
    for l in open(S+n+'/bus.jsonl'):
        if l[7:19]=='call/verdict': x=json.loads(l);o.append(x['at']-x['b']['at_us']/1e3)
        if l[7:19]!='hearing/line': continue
        x=json.loads(l);b=x['b'];s=(x['at']-t0)/1e3
        if not 0<=s<=1815: continue
        rows+=1;fin+=bool(b.get('final')); y=L.setdefault(b['line'],{'a':b['start_us'],'f':[]}); y['w']=b.get('words') or y.get('w')
        if b.get('final'): y['f'].append(s); y['again']=b.get('again')
    o=st.median(o); ln=sorted(len(w(y['w'])) for y in L.values()); late=[]
    T=[((y['a']/1e3+o-t0)/1e3,y['f'][0] if y['f'] else None,y['w']) for y in L.values()]
    dur=sorted(b-a for a,b,_ in T if b)
    print(n,'rows',rows,'final rows',fin,'lines',len(L),'final rows a line',collections.Counter(len(y['f']) for y in L.values()),'words',sum(ln),'a line: half',ln[len(ln)//2],'most',ln[-1],'| begin to settled: half',round(dur[len(dur)//2],1),'s, 9 in 10',round(dur[int(.9*len(dur))],1))
    res[n]=T
for n,T in res.items():
    hit=tot=0;per=[]
    for m in SH:
        if m[5]=='seen': continue
        a,b=int(m[1]),int(m[2]); q=collections.Counter(z for x in SAID if float(x[1])>a and float(x[0])<b for z in w(x[3])); g=collections.Counter(z for s,e,t in T if s<b+2 and (e or s)>a for z in w(t)); h=sum(min(c,g[z]) for z,c in q.items()); hit+=h;tot+=sum(q.values()); per.append(h/max(1,sum(q.values())))
    print(n,'in the 36 moments with something to hear: words there',hit,'of',tot,'| moments with at least half of them',sum(p>=.5 for p in per),'of',len(per))
