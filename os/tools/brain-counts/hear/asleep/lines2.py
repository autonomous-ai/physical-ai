"""Hear 2's count (8141315755): what the lamp's own whole request wrote for a played line (its `again: better` words, from the record), against the same sound streamed and asked at the pause.
Lines our Mac played, nothing else of ours within 1 s; the first reader's wrong ones before all others, 150. lines2.py cut OUTDIR SESSION... | read OUTDIR OUT.jsonl UNTIL
Bars, written before (Hear 2): the name in the words at most 2 in 100 behind the whole one; all words right at most 3 in 100 behind; from the pause to the words under 0.4 s in the middle."""
import sys,os,json,re,random,collections,datetime
from concurrent.futures import ProcessPoolExecutor,ThreadPoolExecutor
from cut import rows
from others import said
NUM={'zero':'0','one':'1','two':'2','three':'3','four':'4','five':'5','six':'6','seven':'7','eight':'8','nine':'9','ten':'10','eleven':'11','twelve':'12','fifteen':'15','twenty':'20','thirty':'30'}
def norm(t):
    t=re.sub(r"[’']",'',t.lower()); t=re.sub(r'\bhey,? ','hey ',t); return ' '.join(NUM.get(w,w) for w in re.findall(r'[a-z0-9]+',t.replace('okay','ok').replace('-',' ')))
lamp=lambda t:bool(re.search(r'\blamp\b',t,re.I))
def find(a):
    s,P=a; L={}
    for h,b in rows(s+'/hearing_line.jsonl'):
        x=L.setdefault(b['line'],dict(off=h['at_unix_ms']-h['at_us']/1000)); x['start']=b.get('start_us') or x.get('start'); x['until']=b.get('until_us') or x.get('until'); x['ms']=(b.get('sound') or {}).get('for_ms') or x.get('ms')
        if b.get('final') and b.get('again')!='better' and 'first' not in x: x['first']=b.get('words') or ''; x['ag']=b.get('again')
        if b.get('again')=='better': x['whole']=b.get('words') or ''
    out=[]
    for k,x in L.items():
        if 'whole' not in x or not x.get('first') or x.get('ag')!='coming' or not x['start']: continue
        end=x['until'] or x['start']+(x['ms'] or 0)*1000; a,b=x['start']/1000+x['off']-300,end/1000+x['off']+600; near=[p for p in P if p[0]-300<=b and a<=p[1]+300]
        if len(near)!=1 or a<near[0][0]-1000 or b>near[0][1]+1000 or (x['ms'] or 0)<.6*(near[0][1]-near[0][0]-500): continue
        out.append(dict(session=s,hearing=k[-12:].replace('/','_'),end=x['start']+1_730_000,cuts=[('line',int(end+600_000-x['start']-1_730_000))],truth=near[0][2],first=x['first'],whole=x['whole'],voice='-'))
    return out
if __name__=='__main__':
    if sys.argv[1]=='cut':
        from cut3 import one
        out,SS=sys.argv[2],sys.argv[3:]; os.makedirs(out,exist_ok=True); P=said()
        with ProcessPoolExecutor(7) as e:
            A=[w for v in e.map(find,[(s,P) for s in SS]) for w in v]; A=[w for w in A if w['cuts'][0][1]>-1_000_000]; random.Random(28).shuffle(A); A.sort(key=lambda w:norm(w['first'])==norm(w['truth'])); W=A[:150]
            print(len(A),'lines read twice by the lamp;',sum(norm(w['first'])!=norm(w['truth']) for w in A),'of them wrong at first;',len(W),'taken'); by=collections.defaultdict(list); [by[w['session']].append(w) for w in W]
            M=[m for v in e.map(one,[(out,s,v) for s,v in by.items()]) if v for m in v]
        json.dump(M,open(out+'/plan.json','w')); print(len(M),'pieces')
    else:
        import read as r,time
        D,OUT,UNTIL=sys.argv[2]+'/',sys.argv[3],sys.argv[4]; M=json.load(open(D+'plan.json')); done={json.loads(l)['file'] for l in open(OUT)} if os.path.exists(OUT) else set()
        def go(m):
            if m['file'] in done or datetime.datetime.now().strftime('%H:%M')>=UNTIL or os.path.exists(r.PEOPLE): return
            try: t,s,ok=r.read(D+m['file'],'nova')
            except Exception as e: return
            open(OUT,'a').write(json.dumps(dict(m,got=t,after=round(s,2),ended=ok))+'\n')
        with ThreadPoolExecutor(2) as e: list(e.map(go,M))
        R=[json.loads(l) for l in open(OUT)]; N=[x for x in R if lamp(x['truth'])]; T=sorted(x['after'] for x in R)
        print(len(R),'of',len(M),'read; with the name in what was played',len(N))
        for n,k in(('first reader','first'),('whole, the lamp\'s own','whole'),('streamed, asked at the pause','got')): print(f"{n:32} the name {sum(lamp(x[k]) for x in N)} of {len(N)} | all words right {sum(norm(x[k])==norm(x['truth']) for x in R)} of {len(R)}")
        print('from the pause to the words, middle',T[len(T)//2],'9 in 10',T[int(.9*len(T))]); w=[norm(x['whole'])==norm(x['truth']) for x in R]; g=[norm(x['got'])==norm(x['truth']) for x in R]; print('only the whole one right',sum(a and not b for a,b in zip(w,g)),'| only the stream',sum(b and not a for a,b in zip(w,g)))
        print('name: only the whole one',sum(lamp(x['whole']) and not lamp(x['got']) for x in N),'| only the stream',sum(lamp(x['got']) and not lamp(x['whole']) for x in N))
