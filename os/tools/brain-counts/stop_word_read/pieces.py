"""The sound around each hit of pai-stop over the lamp's own voice, 2.03 s before it to 0.6 s behind it, from recordings that have mic2/over_voice.
real: a "stop" was played there, from a file. own: no line was played from 4 s before to 1 s behind it, at night (0:00 to 6:45), and the ears wrote no line from 15 s before
to 5 s behind it but those that were played. Both only where nobody was in the room: no face in the lamp's own record for five minutes either way, or, in the one recording without that record,
before the camera beside it saw a change. Writes N.pcm and plan.json; no word goes in."""
import json,gzip,base64,os,sys,glob,re,random,time,collections
from concurrent.futures import ProcessPoolExecutor
H=os.path.expanduser('~/lamp-sessions/'); OUT=sys.argv[1]
def op(p):
    p=p if os.path.exists(p) else p+'.gz'
    return gzip.open(p,'rt') if p.endswith('.gz') else open(p)
def said(p):
    """What a topic's record holds: the time of each, and what it says."""
    try:
        for l in op(p):
            m=json.loads(l)
            if 'header' in m: yield m['header']['at_unix_ms'],json.loads(base64.b64decode(m['payload_b64']))
    except (OSError,ValueError): return
def nobody(d):
    """Whether nobody was in the room at a time, as far as this recording can say."""
    faces=[(at,len(b.get('faces') or [])) for at,b in said(d+'/humans_faces_tracked.jsonl')]
    if faces: return lambda t: (near:=[n for at,n in faces if abs(at-t)<=300e3])!=[] and not any(near)
    changed=time.mktime(time.strptime('2026-12-26 06:55','%Y-%m-%d %H:%M'))*1000
    return lambda t: os.path.basename(d)=='echo-0615' and t<changed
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
    except OSError: return [],0
    want=[]; alone=nobody(d); lines=[at for at,b in said(d+'/hearing_line.jsonl') if (b.get('words') or b.get('text')) and not any(a-3e3<=at<=z+8e3 for a,z in L+S)]; out_=0
    for at,w,sc,over in hits:
        hr=time.localtime(at/1000); early=hr.tm_hour*60+hr.tm_min<405
        if any(a-100<=at<=b+900 for a,b in S):
            if alone(at): want.append((at,w,sc,'real'))
            else: out_+=1
        elif over and early and not any(a-1000<=at+0 and at<=b+4000 for a,b in L+S):
            if alone(at) and not any(-15e3<=t-at<=5e3 for t in lines): want.append((at,w,sc,'own'))
            else: out_+=1
    if not want: return [],out_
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
    return out,out_
if __name__=='__main__':
    os.makedirs(OUT,mode=0o700,exist_ok=True); S=stops_played(); L=lines_played(); print(len(S),'stops played',len(L),'lines played')
    ds=sorted({os.path.dirname(f) for f in glob.glob(H+'*/*/mic2_over_voice.jsonl*')}); ds=[d for d in ds if not d.endswith('sofar')]
    seen=set(); R=[]; left=0
    with ProcessPoolExecutor(5) as p:
        for o,n in p.map(one,[(d,S,L) for d in ds]):
            left+=n
            for m,y in o:
                if m['at'] not in seen: seen.add(m['at']); R.append((m,y))
    real=[r for r in R if r[0]['kind']=='real']; own=[r for r in R if r[0]['kind']=='own']; random.Random(29).shuffle(own)
    print('real',len(real),collections.Counter(m['run'] for m,_ in real)); print('own',len(own),'left out, as somebody may have been there or spoken:',left); plan=[]
    for n,(m,y) in enumerate(real+own[:80]): open(f'{OUT}/{n}.pcm','wb').write(y); plan.append(dict(m,file=f'{n}.pcm'))
    json.dump(plan,open(OUT+'/plan.json','w')); print('kept',len(plan))
