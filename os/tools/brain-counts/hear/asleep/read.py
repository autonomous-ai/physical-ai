"""Is the name in the words, where a reader gets only the piece with the name? read.py DIR OUT.jsonl   Nova and Parakeet, as the lamp asks them (with its hint); two at a time, at the speed it was spoken."""
import sys,json,re,time,os,threading,urllib.parse,wave,statistics,collections
from concurrent.futures import ThreadPoolExecutor
HERE=os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0,HERE+'/../hint/tools'); import stt_arm_deepgram as arm
KF=os.environ['RELAY_ENV']; P={'parakeet':'/api/v1/ai/v1/ws/parakeet/audio/transcriptions','nova':'/api/v1/ai/v1/ws/audio/transcriptions'}
Q=[(k,x) for k,x in arm.QUERY if k not in('language','keyterm')]+[('language','en'),('keyterm','Lamp'),('keyterm','Hey Lamp')]; D=sys.argv[1]+'/'; NAME=re.compile(r"\b(lamp|lamb|lam|lamps)\b",re.I); PEOPLE=os.environ.get('PEOPLE','')
def read(f,who,Q=Q):
    b=arm.read_key(KF,'LAMP_SENSOR_RELAY_BASE').rstrip('/').replace('https://','wss://',1); H={'Authorization':'Token '+arm.read_key(KF,'LAMP_SENSOR_RELAY_KEY')}
    w=wave.open(f); pcm=w.readframes(w.getnframes()); s=arm.Socket(b+P[who]+'?'+urllib.parse.urlencode(Q,quote_via=urllib.parse.quote),H); s.sock.setsockopt(6,1,1); fin=[]; done=threading.Event(); end=[0]
    def rd():
        while True:
            try: m=s.receive()
            except (ConnectionError,OSError): return
            if m is None: return
            r=json.loads(m)
            if r.get('type')!='Results': continue
            if r.get('is_final'): fin.append((r['channel']['alternatives'][0].get('transcript') or '').strip())
            if end[0] and r.get('from_finalize'): done.set()
    threading.Thread(target=rd,daemon=True).start(); t0=time.monotonic()
    for k in range(len(pcm)//320): time.sleep(max(0,t0+k*.01-time.monotonic())); s.send(pcm[k*320:k*320+320],2)
    z=time.monotonic(); end[0]=1; s.send(b'{"type":"Finalize"}',1); ok=done.wait(3); took=time.monotonic()-z; time.sleep(.05); s.close(); return ' '.join(x for x in fin if x),took,ok
def one(j):
    m,who=j
    while os.path.exists(PEOPLE): time.sleep(5)
    try: t,s,ok=read(D+m['file'],who)
    except Exception as e: return dict(m,who=who,bad=type(e).__name__)
    return dict(m,who=who,got=t,after=round(s,2),ended=ok)
if __name__=='__main__':
    M=json.load(open(D+'plan.json')); J=[(m,w) for m in M for w in(('nova','parakeet') if m['piece']!='long' else ('nova',))]
    with ThreadPoolExecutor(2) as e: R=list(e.map(one,J))
    json.dump(R,open(sys.argv[2],'w')); print(len(R),'read, not read',collections.Counter(r['bad'] for r in R if 'bad' in r))
    for who in('nova','parakeet'):
        for n in('sure','half','long'):
            Z=[r for r in R if r['who']==who and r['piece']==n and 'got' in r]
            if Z: a=sorted(r['after'] for r in Z); print(who,n,'the name in the words',sum(bool(NAME.search(r['got'])) for r in Z),'of',len(Z),'| nothing written',sum(not r['got'] for r in Z),'| s after the piece: middle',a[len(a)//2],'9 in 10',a[int(.9*len(a))],'| no end told',sum(not r['ended'] for r in Z))
    by=collections.defaultdict(dict); [by[(r['session'],r['hearing'])].__setitem__((r['who'],r['piece']),bool(NAME.search(r.get('got','')))) for r in R]
    print('either reader on the half-second piece',sum(b.get(('nova','half'),0) or b.get(('parakeet','half'),0) for b in by.values()),'of',len(by)); V=collections.Counter(); [V.update([(r['voice'],bool(NAME.search(r['got'])))]) for r in R if r['who']=='nova' and r['piece']=='half' and 'got' in r]; print(V)
    print(collections.Counter(r['got'] for r in R if 'got' in r and r['piece']=='half' and not NAME.search(r['got'])).most_common(25))
