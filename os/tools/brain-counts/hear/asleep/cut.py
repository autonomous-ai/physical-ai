"""The sound a sleeping lamp would have to have read: from 1 s before the first sign of the name (so "Hey" is in it) to the moment `pai-name` was sure (0.9), and 0.5 and 1.5 s longer.
Only calls that our Mac played, from the head's microphone. cut.py OUTDIR EACH SESSION... ; the pieces stay on this Mac."""
import sys,os,json,gzip,base64,re,glob,random,wave
from concurrent.futures import ProcessPoolExecutor
HERE=os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0,HERE+'/../night')
from nobody import rows
def calls():
    P=[]
    for f in glob.glob(os.path.expanduser('~/lamp-camera/*/cases.jsonl*')):
        if any(x in f for x in('persons','owner','hour')) or os.path.getmtime(f)<1798300000: continue
        for l in (gzip.open if f.endswith('gz') else open)(f,'rt',errors='replace'):
            try: c=json.loads(l)
            except Exception: continue
            P+=[(s['from'],s['to'],s['words'],s.get('voice')) for s in c.get('said') or [] if isinstance(s,dict) and s.get('from') and s.get('to') and re.match(r'\W*hey,? lamp\b',s.get('words') or '',re.I)]
    return sorted(P)
def find(a):
    s,P=a; N={}
    for h,b in rows(s+'/name_heard.jsonl'):
        x=N.setdefault(b['hearing'],dict(sure=None,off=h['at_unix_ms']-h['at_us']/1000)); 
        if b['score']>=.9 and x['sure'] is None: x['sure']=h['at_us']
    out=[]
    for k,x in N.items():
        if x['sure'] is None: continue
        ms=k/1000+x['off']; p=next((p for p in P if p[0]-200<=ms<=p[0]+2500),None)
        if p: out.append(dict(session=s,hearing=k,sure=x['sure'],words=p[2],voice=p[3]))
    return out
def cut(a):
    out,s,C=a; F={}; W=[(c['hearing']-1_000_000,c['sure']+1_500_000) for c in C]
    f=s+'/mic2_audio.jsonl'; h=open(f) if os.path.exists(f) else gzip.open(f+'.gz','rt')
    for l in h:
        k=l.find('"at_us":'); m=re.match(r'\s*(\d+)',l[k+8:k+30])
        if not m or 'payload_b64' not in l: continue
        at=int(m[1])
        if any(a<=at<=b for a,b in W): y=base64.b64decode(json.loads(l)['payload_b64']); F[at]=y[y.index(b'\n')+1:]
    M=[]
    for c in C:
        for n,more in(('sure',0),('half',500_000),('long',1_500_000)):
            a,b=c['hearing']-1_000_000,c['sure']+more; y=b''.join(F[t] for t in sorted(F) if a<=t<=b)
            if len(y)/32000<(b-a)/1e6*.93: break
            f=f"{os.path.basename(s)}-{c['hearing']}-{n}.wav"; o=wave.open(out+'/'+f,'wb'); o.setnchannels(1); o.setsampwidth(2); o.setframerate(16000); o.writeframes(y); o.close(); M.append(dict(c,file=f,piece=n,s=round(len(y)/32000,2)))
    return M
if __name__=='__main__':
    out,each,SS=sys.argv[1],int(sys.argv[2]),sys.argv[3:]; P=calls()
    with ProcessPoolExecutor(4) as e:
        A=[c for v in e.map(find,[(s,P) for s in SS]) for c in v]; random.Random(28).shuffle(A); C=[]
        for v in sorted({c['voice'] for c in A}): C+=[c for c in A if c['voice']==v][:each]
        M=[m for v in e.map(cut,[(out,s,[c for c in C if c['session']==s]) for s in SS if any(c['session']==s for c in C)]) for m in v]
    json.dump(M,open(out+'/plan.json','w')); print(len(P),'calls played,',len(A),'heard at 0.9 in these recordings,',len(C),'chosen,',len(M)//3,'cut whole'); import statistics
    for n in('sure','half','long'): print(n,'seconds, middle',statistics.median(m['s'] for m in M if m['piece']==n))
