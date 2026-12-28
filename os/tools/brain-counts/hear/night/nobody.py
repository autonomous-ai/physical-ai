"""How often was pai-name sure (0.9) of the lamp's name when nobody had called? nobody.py LISTFILE [-v]: LISTFILE has one recording's folder a line.
Times and counts; -v adds the words, for this Mac alone.
Set aside: what our lists played as "Hey Lamp" (CASES: folders with cases.jsonl), lines whose words have "lamp" in them (somebody else's lamp was called, or ours was named)."""
import sys,os,json,gzip,base64,glob,re,bisect,datetime,collections
from concurrent.futures import ProcessPoolExecutor
HOME=os.path.expanduser('~')
def rows(f):
    p=f if os.path.exists(f) else f+'.gz'
    if not os.path.exists(p): return
    for l in (gzip.open if p.endswith('gz') else open)(p,'rt'):
        try: r=json.loads(l); yield r['header'],json.loads(base64.b64decode(r['payload_b64']))
        except Exception: pass
def played():
    P=[]
    for f in glob.glob(os.environ.get('CASES',HOME+'/lamp-camera/*')+'/cases.jsonl*'):
        for l in (gzip.open if f.endswith('gz') else open)(f,'rt',errors='replace'):
            try: c=json.loads(l)
            except Exception: continue
            for s in c.get('said') or []:
                if s.get('from') and (re.search(r'lamp',s.get('words') or '',re.I) or not (s.get('words') or '').strip()): P.append((s['from'],s.get('to') or s['from']+4000))
    for f in glob.glob(HOME+'/lamp-camera/hour-0645/play.log'):
        for l in open(f):
            m=re.match(r'(\d\d:\d\d:\d\d) .*Hey Lamp',l)
            if m: t=datetime.datetime.combine(datetime.date(2026,12,28),datetime.time.fromisoformat(m[1])).timestamp()*1000; P.append((t,t+7000))
    return sorted(P)
def one(a):
    s,P=a; H={}; first=last=None
    for h,b in rows(s+'/name_heard.jsonl'):
        t=b['hearing']/1000+h['at_unix_ms']-h['at_us']/1000 if b.get('hearing') else h['at_unix_ms']-b.get('ago_ms',0); k=b.get('hearing') or t; H[k]=(t,max(b['score'],H.get(k,(0,0))[1]))
    L=[]
    for h,b in rows(s+'/hearing_line.jsonl'):
        first=first or h['at_unix_ms']; last=h['at_unix_ms']
        if b.get('start_us') and b.get('words'): u=b['start_us']/1000+h['at_unix_ms']-h['at_us']/1000; L.append((u,u+((b.get('sound') or {}).get('for_ms') or 3000),b['words']))
    S=[(h['at_unix_ms'],b.get('state')) for h,b in rows(s+'/voice_state.jsonl')]
    A=[x[0] for x in P]; out=[]; sure=0; W=0
    for t,y in sorted(H.values()):
        if y<.9: continue
        sure+=1; i=bisect.bisect_right(A,t+800)
        if any(p[0]-800<=t<=p[1]+1500 for p in P[max(0,i-3):i]): W+=1; continue
        near=[w for u,z,w in L if u-1500<=t<=z+800]; st=[v for q,v in S if q<=t][-1:]
        kind='lamp in the words' if any(re.search(r'lamp',w,re.I) for w in near) else 'its own voice' if st==['speaking'] else 'a line without it' if near else 'no line'
        out.append((datetime.datetime.fromtimestamp(t/1000).strftime('%d. %H:%M:%S'),round(y,2),kind,near[-1][:90] if near else ''))
    return os.path.relpath(s,HOME+'/lamp-sessions'),(last-first)/3.6e6 if first else 0,sure,W,out
if __name__=='__main__':
    P=played(); S=[l.strip() for l in open(sys.argv[1]) if l.strip()]
    with ProcessPoolExecutor(6) as e: R=[r for r in e.map(one,[(s,P) for s in S]) if r[1]]
    c=collections.Counter(o[2] for r in R for o in r[4])
    print(len(P),'played calls known;',len(R),'recordings,',round(sum(r[1] for r in R),1),'hours,',sum(r[2] for r in R),'sure names,',sum(r[3] for r in R),'in a call of ours;',dict(c))
    if '-v' in sys.argv:
        for r in R:
            for o in r[4]:
                if o[2]!='lamp in the words': print(r[0],*o)
