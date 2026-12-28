"""Is "Lamp" written because the request names it? The same pieces, read once as the lamp asks and once without the word. ask.py DIR OUT.jsonl
Nova both ways; Parakeet only as the lamp asks (its hint sits in the server). One piece at a time, at the speed it was spoken.
Written before the first call: "a setting" if without the word at least half of the names written "Lamp" come right and at most 1 call of 24 is lost more than with it;
"we know why it is there" if 3 calls or more are lost more. Anything between is no answer."""
import sys,os,json,time,threading,urllib.parse,wave,random,glob
S='/private/tmp/claude-501/s/980178345394/scratchpad/'; sys.path[:0]=[S+'sttans/tools']; import stt_arm_deepgram as arm
KF='/Users/autonomous/.config/lampos-sensor-team/relay.env'; P={'parakeet':'/api/v1/ai/v1/ws/parakeet/audio/transcriptions','nova':'/api/v1/ai/v1/ws/audio/transcriptions'}
Q=[(k,x) for k,x in arm.QUERY if k not in('language','keyterm')]+[('language','en')]; TERMS=[('keyterm','Lamp'),('keyterm','Hey Lamp')]
D=sys.argv[1]+'/'; persons=[p for p in json.load(open(D+'p24/plan.json')) if p['id'].endswith('a')]
calls=[dict(p,file=r+'/'+p['file']) for r in sorted(os.listdir(D)) if r.startswith('i1-') for p in json.load(open(D+r+'/plan.json')) if p['words'].lower().startswith('hey lamp')]
random.Random(28).shuffle(calls); calls=calls[:24]
J=[(k,p['file'] if '/' in p['file'] else 'p24/'+p['file'],p['words'],who,h) for k,X in(('a person',persons),('a call',calls)) for p in X for who,h in(('nova',1),('nova',0),('parakeet',1))]
def read(f,who,hint):
    b=arm.read_key(KF,'LAMP_SENSOR_RELAY_BASE').rstrip('/').replace('https://','wss://',1); H={'Authorization':'Token '+arm.read_key(KF,'LAMP_SENSOR_RELAY_KEY')}
    w=wave.open(f); pcm=w.readframes(w.getnframes()); s=arm.Socket(b+P[who]+'?'+urllib.parse.urlencode(Q+(TERMS if hint else []),quote_via=urllib.parse.quote),H); s.sock.setsockopt(6,1,1); fin=[]; done=threading.Event(); end=[0]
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
    end[0]=1; s.send(b'{"type":"Finalize"}',1); done.wait(2); time.sleep(.1); s.close(); return ' '.join(x for x in fin if x)
print(len(persons),'names,',len(calls),'calls,',len(J),'pieces to read')
if len(sys.argv)>2:
    bad=0
    with open(sys.argv[2],'w') as o:
        for k,f,w,who,h in J:
            try: t=read(D+f,who,h); bad=0
            except Exception as e:
                bad+=1; print('not read',type(e).__name__,who); 
                if bad==2: break
                time.sleep(60); continue
            o.write(json.dumps(dict(kind=k,file=f,words=w,who=who,hint=h,got=t))+'\n'); o.flush()
