"""Would the call have woken a sleeping lamp? For each "Hey Lamp" our Mac played while the lamp was silent: the best score of the name's sound (0.9 wakes), when it got there after the line's beginning, and whether calling once more would have. wakes.py LISTFILE FROM (day.hh:mm). Numbers only."""
import sys,os,json,gzip,glob,re,bisect,datetime,collections
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))); from nobody import rows,HOME
from concurrent.futures import ProcessPoolExecutor
def calls(f):
    P=[]
    for l in (gzip.open if f.endswith('gz') else open)(f,'rt',errors='replace'):
        try: c=json.loads(l)
        except Exception: continue
        for s in c.get('said') or []:
            if s.get('from') and re.match(r'\W*(\[\[.*?\]\]\W*)?hey,? lamp',s.get('words') or '',re.I): P.append((s['from'],s.get('voice') or '?',f.split('/')[-2].split('-',1)[-1],'[[volm' in s['words']))
    return P
def one(a):
    s,P=a; N=[];V=[]
    for h,b in rows(s+'/name_heard.jsonl'): N.append((h['at_unix_ms'],b['score'],b['hearing']/1000+h['at_unix_ms']-h['at_us']/1000 if b.get('hearing') else h['at_unix_ms']))
    t0=t1=None
    for h,b in rows(s+'/voice_state.jsonl'): V.append((h['at_unix_ms'],b.get('state'))); t0=t0 or h['at_unix_ms']; t1=h['at_unix_ms']
    if not V: return []
    vt=[v[0] for v in V]; out=[]
    for t,v,l,soft in P:
        if not t0+5000<t<t1-5000: continue
        i=bisect.bisect_right(vt,t+900); 
        if any(x[1]=='speaking' for x in V[max(0,bisect.bisect_right(vt,t-1500)-1):i]): continue
        q=[(a,y) for a,y,u in N if t-300<=u<=t+5000]; sure=[a for a,y in q if y>=.9]; out.append((v,l,soft,max([y for a,y in q] or [0]),(sure[0]-t)/1000 if sure else None))
    return out
if __name__=='__main__':
    d,h=sys.argv[2].split('.'); lo=datetime.datetime(2026,12,int(d),*map(int,h.split(':'))).timestamp()*1000
    fs=[f for f in glob.glob(HOME+'/lamp-camera/*/cases.jsonl*') if os.path.getmtime(f)*1000>=lo]
    with ProcessPoolExecutor(6) as e: P=sorted(p for q in e.map(calls,fs) for p in q if p[0]>=lo); R=[o for r in e.map(one,[(l.strip(),P) for l in open(sys.argv[1]) if l.strip()]) for o in r]
    def say(n,q):
        if q: t=sorted(x[4] for x in q if x[4] is not None); print(f'{n:34}{len(q):5} calls | sure (0.9, wakes) {len(t)/len(q):4.0%} | 0.5 to 0.9 {sum(.5<=x[3]<.9 for x in q)/len(q):4.0%} | none {sum(x[3]<.5 for x in q)/len(q):4.0%} | sure after the line began, middle {t[len(t)//2] if t else 0:.1f} s, nine in ten {t[int(len(t)*.9)] if t else 0:.1f} s')
    say('all',R); noisy=('radio','tv','noisy','pair'); say('with something playing beside',[x for x in R if any(k in x[1] for k in noisy)]); say('soft voice',[x for x in R if x[2]])
    for v,n in collections.Counter(x[0] for x in R).most_common(6): say(v,[x for x in R if x[0]==v])
