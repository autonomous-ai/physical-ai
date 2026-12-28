"""Of the lines asked about again: did our lamp's own speaker sound in them, and which were played. whose.py (reads lists.json, files.txt; writes again.json)"""
import json,collections
from concurrent.futures import ProcessPoolExecutor
from lines import messages,W,asked
def one(a):
    path,X=a; pl=[]; say={}; start={}
    for at,t,b in messages(path,('speaker/played','voice/saying','hearing/line')):
        if t=='speaker/played' and b.get('level',0)>0: pl.append((b['start_us'],b['end_us']))
        if t=='voice/saying': say.setdefault(b.get('of'),{})[b.get('at',0)]=b.get('words') or ''
        if t=='hearing/line' and b.get('start_us'): start.setdefault(b['line'],b['start_us'])
    said=[W(' '.join(v.values())) for v in say.values()]
    for x in X:
        s=start.get(x['line']); e=s and s+max(x['ms'] or 1000,100)*1000; x['path']=path
        x['over_own']=round(sum(max(0,min(e,b)-max(s,a)) for a,b in pl)/(e-s),2) if s else None
        w=W(x['words']); x['own_words']=round(max((len(w&v)/max(1,len(w)) for v in said),default=0),2)
    return X
if __name__=='__main__':
    A=[x for x in json.load(open('lists.json')) if asked(x)]; F={f.split('/')[-2]:f for f in open('files.txt').read().split()}; G=collections.defaultdict(list)
    for x in A: G[x['run']].append(x)
    with ProcessPoolExecutor(5) as e: A=[x for v in e.map(one,[(F[r],v) for r,v in G.items()]) for x in v]
    json.dump(A,open('again.json','w'),indent=1)
    for yes in(True,False):
        Z=[x for x in A if x['yes']==yes]; p=[x for x in Z if x['like']>=.35]; n=[x for x in Z if x['like']<.35]
        print("then the lamp's" if yes else 'stayed',len(Z),'| like a played line',len(p),'| others',len(n),'| of those our own speaker sounded in half or more',sum((x['over_own'] or 0)>=.5 for x in n),'| 7 in 10 words are our own',sum(x['own_words']>=.7 for x in n))
    print("--- like a played line, by what became of it")
    for i,x in enumerate(sorted((x for x in A if x['like']>=.35),key=lambda x:not x['yes'])): print(i,'LAMP' if x['yes'] else x['said_to'],x['run'],x['dB'],'|',x['words'][:55],'|| P',x['like'],x['played']['words'][:55],'|',(x['played']['kind'] or '')[:18],'|',(x['played']['want'] or '')[:36])
