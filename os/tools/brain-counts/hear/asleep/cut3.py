"""Two things. calls: the 150 calls of read2.py once more, up to the hearing's last word ("last": 2.03 s before the first 0.9 to `pai-name`'s last report of that hearing).
others: the night's hearings at 0.9 with nobody calling: our lamp was speaking, or what stood there is a lamp's own sentence (own.json, by hand: LAMPS); and our Mac's own lines that aren't calls. Where I can't tell whose voice it was, it stays out.
cut3.py calls|others OUTDIR SESSION..."""
import sys,os,json,re,base64,wave,random,collections,subprocess
from concurrent.futures import ProcessPoolExecutor
from cut import rows
LAMPS={'12-28 01:43:51','12-28 03:14:42','12-28 05:51:35'}; PEOPLE=os.environ.get('PEOPLE','')
def one(a):
    out,s,W=a
    if PEOPLE and os.path.exists(PEOPLE): return None
    R=[(w['end']-2_030_000,w['end']+max(m for _,m in w['cuts'])) for w in W]; lo,hi=min(r[0] for r in R),max(r[1] for r in R); f=s+'/mic2_audio.jsonl'; F={}; rx=re.compile(r'"at_us":\s*(\d+)')
    h=open(f) if os.path.exists(f) else subprocess.Popen(['gzip','-dc',f+'.gz'],stdout=subprocess.PIPE,text=True).stdout
    for l in h:
        m=rx.search(l,0,900)
        if not m: continue
        at=int(m[1])
        if not lo<=at<=hi or not any(a<=at<=b for a,b in R) or 'payload_b64' not in l: continue
        y=base64.b64decode(json.loads(l)['payload_b64']); F[at]=y[y.index(b'\n')+1:]
    M=[]; T=sorted(F)
    for w in W:
        for n,more in w['cuts']:
            a,b=w['end']-2_030_000,w['end']+more; y=b''.join(F[t] for t in T if a<t<=b)
            if len(y)/32000<(b-a)/1e6*.95: break
            f=f"{os.path.basename(os.path.dirname(s))}-{os.path.basename(s)}-{w['hearing']}-{n}.wav"; o=wave.open(out+'/'+f,'wb'); o.setnchannels(1); o.setsampwidth(2); o.setframerate(16000); o.writeframes(y); o.close(); M.append(dict({k:v for k,v in w.items() if k!='cuts'},file=f,piece=n,s=round(len(y)/32000,2)))
    return M
if __name__=='__main__':
    what,out,SS=sys.argv[1],sys.argv[2],sys.argv[3:]; os.makedirs(out,exist_ok=True); W=[]
    if what=='calls':
        M=[m for m in json.load(open('p2/plan.json')) if m['piece']=='2.03']; random.Random(1228).shuffle(M); n=collections.Counter()
        for m in M:
            if n[m['voice']]<25 and 'libri' not in m['voice']: n[m['voice']]+=1; W.append(m)
        last={s:{} for s in {w['session'] for w in W}}
        for s in last:
            for h,b in rows(s+'/name_heard.jsonl'):
                if not b.get('rising'): last[s][b['hearing']]=h['at_us']
        W=[dict(w,cuts=[('last',min(2_500_000,last[w['session']][w['hearing']]-w['end']))]) for w in W if w['hearing'] in last[w['session']]]
    else:
        for x in json.load(open('own.json')):
            st=(x['speaks'] or [{}])[0]; words=' '.join(x['words'])
            if re.search(r"\b(lamp|lamb|lam|ma'am)\b",words,re.I): continue
            if st.get('state')=='speaking' or st.get('holds') or x['saying'] or x['at'] in LAMPS: W.append(dict(session=x['session'],hearing=x['hearing'],end=x['end'],voice='a lamp',words='',cuts=[('2.03',0),('2.53',500_000)]))
        from others import said
        P=said()
        for s in SS:
            N={}
            for h,b in rows(s+'/name_heard.jsonl'):
                if b['score']>=.9 and b['hearing'] not in N: N[b['hearing']]=(h['at_us']-b.get('ago_ms',0)*1000,h['at_unix_ms']-h['at_us']/1000)
            for k,(end,off) in N.items():
                a,b=end/1000+off-2030,end/1000+off+500; near=[p for p in P if p[0]-1500<=b and a<=p[1]+1500]
                if len(near)==1 and not re.search(r'\blamp\b',near[0][2],re.I) and a>=near[0][0]-1000 and b<=near[0][1]+1000: W.append(dict(session=s,hearing=k,end=end,voice='our Mac',words='',cuts=[('2.03',0),('2.53',500_000)]))
    by=collections.defaultdict(list); [by[w['session']].append(w) for w in W]
    with ProcessPoolExecutor(7) as e: X=list(e.map(one,[(out,s,v) for s,v in by.items()]))
    M=[m for v in X if v for m in v]; json.dump(M,open(out+'/plan.json','w')); print(what,len(W),'wanted,',len(M),'pieces,',sum(v is None for v in X),'recordings left as somebody came',collections.Counter((m['voice'],m['piece']) for m in M))
