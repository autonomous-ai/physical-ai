"""hear.py [seconds]: each piece of pieces.json through the lamp's own reader for the room (Parakeet, by the relay, as pai-hear asks it), at the speed it was spoken -> lines.jsonl {"piece","at_s","words"}
As the lamp: query and hints, 10 ms blocks, `Finalize` after 200 ms of quiet, a line is over after 600 ms. Not as the lamp: whether somebody speaks is told by loudness here and not by its detector; no name, no judge, no voice of its own;
the sound is the meeting's own (Mix-Headset, the close microphones together), so there's no room and no loudspeaker in it. One connection a piece, two pieces at a time. Begun again it goes on with what is missing. The sound is published (AMI, CC BY 4.0)."""
import sys,os,json,time,threading,urllib.parse,urllib.request,concurrent.futures as cf,numpy as np
D=os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0,D+'/../hint/tools'); import stt_arm_deepgram as arm
LIM=float(sys.argv[1]) if len(sys.argv)>1 else None; OUT=D+('/try.jsonl' if LIM else '/lines.jsonl'); SND=os.environ['SND']; KF=os.environ['RELAY_ENV']
Q=[(a,x) for a,x in arm.QUERY if a!='language']+[('language','en'),('keyterm','Lamp'),('keyterm','Hey Lamp')]
B=arm.read_key(KF,'LAMP_SENSOR_RELAY_BASE').rstrip('/').replace('https://','wss://',1); H={'Authorization':'Token '+arm.read_key(KF,'LAMP_SENSOR_RELAY_KEY')}
URL=B+'/api/v1/ai/v1/ws/parakeet/audio/transcriptions?'+urllib.parse.urlencode(Q,quote_via=urllib.parse.quote); LOCK=threading.Lock()
def sound(p):
    f=f"{SND}/{p['piece']}.raw"
    if not os.path.exists(f):
        u=f"https://groups.inf.ed.ac.uk/ami/AMICorpusMirror//amicorpus/{p['meeting']}/audio/{p['meeting']}.Mix-Headset.wav"
        h=urllib.request.urlopen(urllib.request.Request(u,headers={'Range':'bytes=0-4095'}),timeout=60).read(); i=h.index(b'data')+8; k=h.index(b'fmt ')+8
        ch,rate,bits=int.from_bytes(h[k+2:k+4],'little'),int.from_bytes(h[k+4:k+8],'little'),int.from_bytes(h[k+14:k+16],'little'); assert (ch,rate,bits)==(1,16000,16),(ch,rate,bits)
        a,b=i+int(p['from_s']*16000)*2,i+int(p['to_s']*16000)*2
        x=urllib.request.urlopen(urllib.request.Request(u,headers={'Range':f'bytes={a}-{b-1}'}),timeout=300).read(); assert len(x)==b-a,(len(x),b-a); open(f,'wb').write(x)
    return np.frombuffer(open(f,'rb').read(),'<i2')
def play(p):
    x=sound(p); x=x[:int(LIM*16000)] if LIM else x; n=len(x)//160; r=np.sqrt((x[:n*160].reshape(n,160).astype(float)**2).mean(1)); bar=max(45,3*np.percentile(r,10)); loud=np.convolve(r>bar,np.ones(5),'same')>=3
    L=[];i=0                                        # lines: [first block, last block], 600 ms of quiet between two
    for k in np.flatnonzero(loud):
        if L and k-L[-1][1]<=60: L[-1][1]=int(k)
        else: L.append([int(k),int(k)])
    fin=[];broke=0;k=0
    while k<n:
        base=k; s=arm.Socket(URL,H); s.sock.setsockopt(6,1,1); gone=[0]
        def rd(s=s,base=base,gone=gone):
            while True:
                try: m=s.receive()
                except (ConnectionError,OSError): m=None
                if m is None: gone[0]=1; return
                j=json.loads(m)
                if j.get('type')=='Results' and j.get('is_final'):
                    a=j['channel']['alternatives'][0]; w=(a.get('transcript')or'').strip()
                    if w: fin.append((base*.01+j.get('start',0),base*.01+j.get('start',0)+j.get('duration',0),w))
        threading.Thread(target=rd,daemon=True).start(); t0=time.monotonic(); quiet=0
        while k<n and not gone[0]:
            time.sleep(max(0,t0+(k-base+1)*.01-time.monotonic()))
            try: s.send(x[k*160:(k+1)*160].tobytes(),2)
            except OSError: gone[0]=1; break
            quiet=0 if loud[k] else quiet+1
            if quiet==20: s.send(b'{"type":"Finalize"}',1)
            k+=1
        if k>=n:
            s.send(b'{"type":"Finalize"}',1); time.sleep(4); s.close()
        else:
            broke+=1
            if broke>3: return p['piece'],'broke off four times'
    R=[[] for _ in L]; at=[a*.01 for a,_ in L]
    for a,b,w in sorted(fin): R[max(0,int(np.searchsorted(at,b-.15,'right'))-1)].append(w)   # the reader gives no time for a word: a finished stretch goes to the line it ends in
    rows=[dict(piece=p['piece'],at_s=round(at[j],1),words=' '.join(q)) for j,q in enumerate(R) if q]
    with LOCK: open(OUT,'a').writelines(json.dumps(y,ensure_ascii=False)+'\n' for y in rows)
    nw=sum(len(y['words'].split()) for y in rows); return p['piece'],f"{n/6000:.1f} min, {len(L)} times speech, {len(rows)} lines, {nw} words, broke {broke}, {len(fin)} stretches"
P=json.load(open(D+'/pieces.json')); have={json.loads(l)['piece'] for l in open(OUT)} if os.path.exists(OUT) else set(); P=[p for p in P if p['piece'] not in have][:2 if LIM else None]
with cf.ThreadPoolExecutor(2) as e:
    for f in cf.as_completed([e.submit(play,p) for p in P]):
        try: print(*f.result(),flush=True)
        except Exception as x: print('failed',type(x).__name__,str(x)[:200],flush=True)
