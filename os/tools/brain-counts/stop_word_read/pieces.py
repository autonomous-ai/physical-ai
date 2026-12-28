"""The sound around each hit of pai-stop over the lamp's own voice, 2.03 s before it to 0.6 s behind it, from recordings that have mic2/over_voice.
real: a "stop" was played there. own: no line was played from 4 s before to 1 s behind it, at night (0:00 to 6:45). Writes N.pcm and plan.json; no word goes in."""
import json,gzip,base64,os,sys,glob,re,random,time,collections
from concurrent.futures import ProcessPoolExecutor
H=os.path.expanduser('~/lamp-sessions/'); OUT=sys.argv[1]
def op(p):
    p=p if os.path.exists(p) else p+'.gz'
    return gzip.open(p,'rt') if p.endswith('.gz') else open(p)
def stops_played():
    r=[]
    for f in glob.glob(H+'echo-20261226/hear-m2-times-*.jsonl')+glob.glob(H+'echo-hour-1226/trial3-*.jsonl')+[H+'stop-at25-20261226/play.jsonl']:
        for l in open(f):
            p=json.loads(l)
            if p.get('kind')=='stop' and 'start' in p: k=1000 if p['start']<1e11 else 1; r.append((p['start']*k,p['end']*k))
    return r
def lines_played():
    r=[]
    for f in glob.glob(os.path.expanduser('~/lamp-camera/*/cases.jsonl*')):
        try:
            for l in (gzip.open(f,'rt') if f.endswith('.gz') else open(f)):
                m=re.search(r'"said": (\[.*?\]), "a":',l)
                if m: r+=[(s['from'],s['to']) for s in json.loads(m[1]) if 'from' in s]
        except (ValueError,OSError): pass
    return r
def one(job):
    d,S,L=job; hits=[]
    try:
        for l in op(d+'/stop_heard.jsonl'):
            m=json.loads(l)
            if 'header' not in m: continue
            b=json.loads(base64.b64decode(m['payload_b64'])); h=m['header']
            hits.append((h['at_unix_ms'],b.get('word_us') or h['at_us']-6000,b.get('score'),(b.get('over') or {}).get('words')))
    except OSError: return []
    want=[]
    for at,w,sc,over in hits:
        hr=time.localtime(at/1000); early=hr.tm_hour*60+hr.tm_min<405
        if any(a-100<=at<=b+900 for a,b in S): want.append((at,w,sc,'real'))
        elif over and early and not any(a-1000<=at+0 and at<=b+4000 for a,b in L+S): want.append((at,w,sc,'own'))
    if not want: return []
    F=[{} for _ in want]; rx=re.compile(r'"at_us":\s*(\d+)')
    for l in op(d+'/mic2_over_voice.jsonl'):
        m=rx.search(l,0,900)
        if not m: continue
        t=int(m[1])
        for k,x in enumerate(want):
            if x[1]-2_030_000<t<=x[1]+600_000:
                r=base64.b64decode(json.loads(l)['payload_b64']); F[k][t]=r[r.index(b'}\n')+2:]
    out=[]
    for x,f in zip(want,F):
        y=b''.join(f[t] for t in sorted(f)); before=sum(len(f[t]) for t in f if t<=x[1]+20_000)
        if len(y)>=32000*2.6*.97: out.append((dict(at=x[0],kind=x[3],score=round(x[2],2),cut=before,run=os.path.basename(d)),y))
    return out
if __name__=='__main__':
    os.makedirs(OUT,mode=0o700,exist_ok=True); S=stops_played(); L=lines_played(); print(len(S),'stops played',len(L),'lines played')
    ds=sorted({os.path.dirname(f) for f in glob.glob(H+'*/*/mic2_over_voice.jsonl*')}); ds=[d for d in ds if not d.endswith('sofar')]
    seen=set(); R=[]
    with ProcessPoolExecutor(5) as p:
        for o in p.map(one,[(d,S,L) for d in ds]):
            for m,y in o:
                if m['at'] not in seen: seen.add(m['at']); R.append((m,y))
    real=[r for r in R if r[0]['kind']=='real']; own=[r for r in R if r[0]['kind']=='own']; random.Random(29).shuffle(own)
    print('real',len(real),collections.Counter(m['run'] for m,_ in real)); print('own',len(own)); plan=[]
    for n,(m,y) in enumerate(real+own[:80]): open(f'{OUT}/{n}.pcm','wb').write(y); plan.append(dict(m,file=f'{n}.pcm'))
    json.dump(plan,open(OUT+'/plan.json','w')); print('kept',len(plan))
