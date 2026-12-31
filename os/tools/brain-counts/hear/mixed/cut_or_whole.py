"""Does it cost the readers anything that my calls began at the first loud sound? Ten voices, three greetings, through the real room, cut and whole, alone and 10 dB over the film. OUT.jsonl"""
import sys,os,json,numpy as np,concurrent.futures as cf
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))); import calls_mixed as c, read_calls as r
S=os.environ['CLIPS']; CALLS=["Hey Lamp","Hi Lamp","Hello Lamp"]; h=np.load('room.npy'); film=c.pcm('set/film.wav')
def job(j):
    v,k,whole,at=j; y=c.pcm(f"{S}/{c.VOICES.index(v)}_{CALLS.index(k)}.wav"); b=int(np.flatnonzero(np.abs(y)>200)[0]); y=y if whole else y[b:]; e=c.name_ends(y)/16000
    y=np.convolve(y,h)[80:][:len(y)+4000]; y=y*10**((c.LEVEL-c.level(y))/20); w=64000; n=w+len(y)+24000
    i=200+13*(c.VOICES.index(v)*3+CALLS.index(k)); x=film[i*16000:i*16000+n]*10**(-.5) if at=='10' else np.random.default_rng(1).standard_normal(n).astype('f4')*8
    x=x.copy(); x[w:w+len(y)]+=y
    try: told,text,ok=r.ask(r.live,np.clip(x,-32768,32767).astype('<i2').tobytes())
    except Exception as ex: return dict(bad=type(ex).__name__)
    return dict(voice=v,call=k,whole=whole,at=at,text=text,told=told,b_ms=b/16)
J=[(v,k,w,a) for a in('alone','10') for v in c.VOICES for k in CALLS for w in(0,1)]
with cf.ThreadPoolExecutor(2) as e, open(sys.argv[1],'w') as f:
    os.chmod(sys.argv[1],0o600); R=[]
    for i in range(0,len(J),2):
        for x in e.map(job,J[i:i+2]): R.append(x); f.write(json.dumps(x)+'\n')
        if len(R)>3 and all('bad' in x for x in R[-2:]): sys.exit('two failures: ended')
print('not read',sum('bad' in x for x in R))
for a in('alone','10'):
    for w in(0,1): Z=[x for x in R if x.get('at')==a and x['whole']==w]; print(a,'whole' if w else 'cut',[sum(r.name(x['text']) for x in Z if x['call']==k) for k in CALLS],'ever written',[sum(any(r.name(t[1]) for t in x['told']) for x in Z if x['call']==k) for k in CALLS])
