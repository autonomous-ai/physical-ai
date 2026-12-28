"""Exactly what `pai-name` would hand on for a sleeping lamp (contract 0.536): the 2.03 s its first score of 0.9 or more is made of, and the same with 0.5 s more behind it.
Only calls that our Mac played, nobody else's line within 1 s of the piece. cut2.py OUTDIR SESSION... ; the pieces stay on this Mac."""
import sys,os,json,gzip,base64,re,wave,collections,subprocess
from concurrent.futures import ProcessPoolExecutor
from cut import calls,rows
PEOPLE=os.environ.get('PEOPLE','')
def one(a):
    out,s,P=a
    if PEOPLE and os.path.exists(PEOPLE): return 'somebody',[]
    N={}
    for h,b in rows(s+'/name_heard.jsonl'):
        if b.get('score',0)>=.9 and b['hearing'] not in N: N[b['hearing']]=(h['at_us']-b.get('ago_ms',0)*1000,h['at_unix_ms']-h['at_us']/1000)
    W=[]
    for k,(end,off) in N.items():
        ms=k/1000+off; p=next((p for p in P if p[0]-200<=ms<=p[0]+2500),None)
        if p and end/1000+off+500<=p[1]+1000 and end/1000+off-2030>=p[0]-1000: W.append(dict(session=s,hearing=k,end=end,words=p[2],voice=p[3]))
    if not W: return 'ok',[]
    f=s+'/mic2_audio.jsonl'; F={}
    h=open(f) if os.path.exists(f) else subprocess.Popen(['gzip','-dc',f+'.gz'],stdout=subprocess.PIPE,text=True).stdout
    R=[(w['end']-2_030_000,w['end']+500_000) for w in W]; lo,hi=min(r[0] for r in R),max(r[1] for r in R); rx=re.compile(r'"at_us":\s*(\d+)')
    for l in h:
        m=rx.search(l,0,900)
        if not m: continue
        at=int(m[1])
        if at<lo or at>hi+1_000_000 or not any(a<=at<=b for a,b in R): continue
        if 'payload_b64' in l: y=base64.b64decode(json.loads(l)['payload_b64']); F[at]=y[y.index(b'\n')+1:]
    M=[]; T=sorted(F)
    for w in W:
        for n,more in(('2.03',0),('2.53',500_000)):
            a,b=w['end']-2_030_000,w['end']+more; y=b''.join(F[t] for t in T if a<t<=b)
            if len(y)/32000<(b-a)/1e6*.95: break
            f=f"{os.path.basename(os.path.dirname(s))}-{os.path.basename(s)}-{w['hearing']}-{n}.wav"; o=wave.open(out+'/'+f,'wb'); o.setnchannels(1); o.setsampwidth(2); o.setframerate(16000); o.writeframes(y); o.close(); M.append(dict(w,file=f,piece=n,s=round(len(y)/32000,2)))
    return 'ok',M
if __name__=='__main__':
    out,SS=sys.argv[1],sys.argv[2:]; os.makedirs(out,exist_ok=True); P=calls()
    with ProcessPoolExecutor(7) as e: X=list(e.map(one,[(out,s,P) for s in SS]))
    M=[m for _,v in X for m in v]; json.dump(M,open(out+'/plan.json','w')); print(len(SS),'recordings,',sum(k=='somebody' for k,_ in X),'left as somebody came |',len(M),'pieces of',len({(m['session'],m['hearing']) for m in M}),'calls',collections.Counter(m['voice'] for m in M if m['piece']=='2.03'))
