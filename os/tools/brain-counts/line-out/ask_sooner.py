#!/usr/bin/env python3
"""Asked to settle after 0.1 s of quiet instead of 0.2: how much sooner are the settled words there, and are more of them wrong? (Hearing, 8261291849 on #13392.)
    RELAY_ENV=FILE ask_sooner.py ask OUT.jsonl TEXTS.json SILERO.onnx FILE.wav…    each file to Nova on two lines at the same moment, one for each way
    ask_sooner.py read OUT.jsonl TEXTS.json | --test
Quiet is told as `pai-hear` tells it for an open line: Silero at 0.35, 32 ms at a time (the canceller's own detector, which it asks beside it, isn't here). At each pause `Finalize`, once; the sound goes on.
Bar, set by Hearing before the run: 0.1 s sooner in the middle, and over all sentences no more wrong words at the end than today."""
import sys,os,re,json,time,wave,threading,statistics as st,urllib.parse
RATE,BLOCK=16000,160
W=lambda t:re.findall(r"[a-z0-9]+",(t or '').lower().replace("'","").replace('’',''))
def wrong(a,b):
    d=list(range(len(b)+1))
    for i,x in enumerate(a,1):
        p,d[0]=d[0],i
        for j,y in enumerate(b,1): p,d[j]=d[j],min(d[j]+1,d[j-1]+1,p+(x!=y))
    return d[-1]
def pauses(speech,quiet):
    """speech: one truth value a 10 ms block. The blocks at whose end a pause of `quiet` blocks is told, and the end of the last speech before it."""
    out=[]; n=0; spoke=None
    for i,s in enumerate(speech):
        if s: n=0; spoke=i+1
        elif spoke is not None:
            n+=1
            if n==quiet: out.append((i+1,spoke))
    return out
def speech(pcm,sess):
    import numpy as np
    x=np.frombuffer(pcm,np.int16).astype(np.float32)/32768; h=np.zeros((2,1,128),np.float32); c=np.zeros(64,np.float32); blocks=[]; score=0.; done=0
    for b in range(len(x)//BLOCK):
        while (done+1)*512<=(b+1)*BLOCK:
            w=x[done*512:(done+1)*512]; o=sess.run(None,{'input':np.concatenate([c,w])[None],'state':h,'sr':np.array(RATE,np.int64)}); score=float(o[0].reshape(-1)[0]); h=o[1]; c=w[-64:]; done+=1
        blocks.append(score>=.35)
    return blocks
def run(sock,pcm,at,spoke):
    begins=time.monotonic(); final=[]; ends=[]; done=threading.Event(); asked=[]
    def reads():
        while True:
            try: m=sock.receive()
            except (ConnectionError,OSError): return done.set()
            if m is None: return done.set()
            r=json.loads(m)
            if r.get('type')!='Results' or not r.get('channel',{}).get('alternatives'): continue
            t=(r['channel']['alternatives'][0].get('transcript') or '').strip()
            if r.get('is_final') and t: final.append(t)
            if r.get('from_finalize'):
                ends.append(time.monotonic()-begins)
                if len(ends)>=len(at): return done.set()
    threading.Thread(target=reads,daemon=True).start(); n=0
    while not done.is_set() and n<at[-1]+500:
        b=pcm[n*2*BLOCK:(n+1)*2*BLOCK]; sock.send(b+bytes(2*BLOCK-len(b)),2); n+=1
        if n in at: sock.send(b'{"type":"Finalize"}',1); asked.append(time.monotonic()-begins)
        time.sleep(max(0,begins+n*BLOCK/RATE-time.monotonic()))
    sock.close(); return dict(words=' '.join(final),answered=len(ends),asks=len(at),wait=round(ends[-1]-spoke*.01,3) if len(ends)>=len(at) else None)
def report(R,texts,out=print):
    ok=[r for r in R if all(r.get(k,{}).get('wait') is not None and r[k]['words'] for k in('10','20'))]; out(f'{len(R)} files, {len(ok)} read both ways')
    if len(ok)<30 or len(ok)*10<len(R)*9: return out('NOT COUNTED')
    for name,g in(('all',ok),('plain',[r for r in ok if not r['file'].startswith('breath')]),*((f'breath of {m} ms',[r for r in ok if r['file'].startswith(f'breath{m}-')]) for m in(120,200,300,450))):
        if not g: continue
        w={k:[wrong(W(texts[r['file']]),W(r[k]['words'])) for r in g] for k in('10','20')}; gain=[r['20']['wait']-r['10']['wait'] for r in g]
        out(f"{name}: {len(g)} | last speech to settled words, middle: today {st.median(r['20']['wait'] for r in g):.2f} s, sooner asked {st.median(r['10']['wait'] for r in g):.2f}, gained {st.median(gain):.2f} | wrong words today {sum(w['20'])}, sooner {sum(w['10'])} of {sum(len(W(texts[r['file']])) for r in g)}; files worse {sum(a>b for a,b in zip(w['10'],w['20']))}, better {sum(a<b for a,b in zip(w['10'],w['20']))} | asks a sentence {sum(r['20']['asks'] for r in g)/len(g):.1f} -> {sum(r['10']['asks'] for r in g)/len(g):.1f}")
        if name=='all': held=st.median(gain)>=.1 and sum(w['10'])<=sum(w['20'])
    out('**HELD**' if held else '**MISSED**')
def test():
    s=[0]*5+[1]*10+[0]*12+[1]*5+[0]*30; assert pauses(s,10)==[(25,15),(42,32)] and pauses(s,20)==[(52,32)]
    assert wrong(W("Hey Lamp, it's on."),W('hey lamp its')) ==1 and wrong(['a'],['a'])==0
    T={}; R=[]
    for i in range(40): T[f'{i}']='a b c'; R.append({'file':f'{i}','10':dict(wait=.4,words='a b c',asks=1),'20':dict(wait=.52,words='a b c',asks=1)})
    o=[]; report(R,T,o.append); assert o[-1]=='**HELD**',o
    R[0]['10']['words']='a b'; o=[]; report(R,T,o.append); assert o[-1]=='**MISSED**',o; print('all as it should be')
if __name__=='__main__':
    if sys.argv[1]=='--test': test()
    elif sys.argv[1]=='read': report([json.loads(l) for l in open(sys.argv[2])],json.load(open(sys.argv[3])))
    else:
        import onnxruntime as ort, stt_arm_deepgram as arm
        key=os.environ['RELAY_ENV']; q=[p for p in arm.QUERY if p[0] not in('language','keyterm')]+[('language','en'),('keyterm','Lamp'),('keyterm','Hey Lamp')]; base=arm.read_key(key,'LAMP_SENSOR_RELAY_BASE').rstrip('/').replace('https://','wss://',1)+'/api/v1/ai/v1/ws/audio/transcriptions?'+urllib.parse.urlencode(q,quote_via=urllib.parse.quote); H={'Authorization':'Token '+arm.read_key(key,'LAMP_SENSOR_RELAY_KEY')}
        o=ort.SessionOptions(); o.intra_op_num_threads=1; sess=ort.InferenceSession(sys.argv[4],o)
        with open(sys.argv[2],'a') as out:
            for f in sys.argv[5:]:
                with wave.open(f) as w: pcm=w.readframes(w.getnframes())+bytes(2*8000)
                sp=speech(pcm,sess); row={'file':os.path.basename(f)}; P={k:pauses(sp,int(k)) for k in('10','20')}
                if not all(P.values()): row['why']='no pause'; out.write(json.dumps(row)+'\n'); continue
                try: S={k:arm.Socket(base,H) for k in P}
                except (ConnectionError,OSError) as e: row['why']=type(e).__name__; out.write(json.dumps(row)+'\n'); continue
                def one(k):
                    try: row[k]=run(S[k],pcm,[a for a,_ in P[k]],P[k][-1][1])
                    except (ConnectionError,OSError) as e: row[k]=dict(wait=None,words='',asks=0,why=type(e).__name__)
                t=[threading.Thread(target=one,args=(k,)) for k in P]; [x.start() for x in t]; [x.join() for x in t]; out.write(json.dumps(row)+'\n'); out.flush()
