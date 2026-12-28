"""How often does a reader write the lamp's name at the head of a line where none of our lists had just said it? written.py LISTFILE FROM TO [-v] (day.hh:mm in December). Every list's cases.jsonl[.gz] has to be there."""
import sys,os,json,gzip,glob,re,bisect,datetime,collections
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))); from nobody import rows,HOME
from concurrent.futures import ProcessPoolExecutor
def pl(f):
    P=[]
    for l in (gzip.open if f.endswith('gz') else open)(f,'rt',errors='replace'):
        try: c=json.loads(l)
        except Exception: continue
        for s in c.get('said') or []:
            if s.get('from'): P.append((s['from'],s.get('to') or s['from']+4000,s.get('words') or ''))
    return P
def one(a):
    s,P,lo,hi=a; A=[p[0] for p in P]; F={}; N=[]
    for h,b in rows(s+'/name_heard.jsonl'): N.append((b['hearing']/1000+h['at_unix_ms']-h['at_us']/1000 if b.get('hearing') else h['at_unix_ms'],b['score']))
    for h,b in rows(s+'/hearing_line.jsonl'):
        if b.get('final') and b.get('words') and b.get('start_us') and lo<=h['at_unix_ms']<=hi: F[b['line']]=(b['start_us']/1000+h['at_unix_ms']-h['at_us']/1000,(b.get('sound') or {}).get('for_ms') or 3000,(b.get('sound') or {}).get('heard_by'),b['words'])
    out=[]
    for k,(u,d,by,w) in F.items():
        m=re.match(r"\W*(hey|hi|okay|ok)?\W*lamp\b",w,re.I); i=bisect.bisect_right(A,u+d+500); near=[p for p in P[max(0,i-6):i] if p[1]>=u-2500]
        ours=any(re.search('lamp',p[2],re.I) or not p[2].strip() for p in near); n=max([y for t,y in N if u-1000<=t<=u+3000] or [0])
        out.append((by,bool(m),ours,bool(near),n,w,u))
    return out
if __name__=='__main__':
    T=lambda x: datetime.datetime(2026,12,int(x.split('.')[0]),*map(int,x.split('.')[1].split(':'))).timestamp()*1000
    lo,hi=T(sys.argv[2]),T(sys.argv[3]); fs=[f for f in glob.glob(HOME+'/lamp-camera/*/cases.jsonl*') if os.path.getmtime(f)*1000>=lo]
    with ProcessPoolExecutor(6) as e:
        P=sorted(p for q in e.map(pl,fs) for p in q if lo-6e5<=p[0]<=hi+6e5); R=[o for r in e.map(one,[(l.strip(),P,lo,hi) for l in open(sys.argv[1]) if l.strip()]) for o in r]
    print(len(fs),'lists,',len(P),'played lines;',len(R),'read lines')
    for by in('nova','parakeet'):
        q=[r for r in R if r[0]==by]; o=[r for r in q if not r[2]]; w=[r for r in o if r[1]]
        print(by,'lines',len(q),'with a call of ours',len(q)-len(o),'(name written in front',sum(r[1] for r in q if r[2]),') without',len(o),'written all the same',len(w),'of these the sound: none',sum(r[4]<.5 for r in w),'0.5-0.9',sum(.5<=r[4]<.9 for r in w),'sure',sum(r[4]>=.9 for r in w))
        if '-v' in sys.argv:
            for r in w: print('   ',datetime.datetime.fromtimestamp(r[6]/1000).strftime('%d. %H:%M:%S'),round(r[4],2),'played beside' if r[3] else '',r[5][:110])
