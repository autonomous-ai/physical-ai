# make.py : WAVs with a known beginning of speech, or with none, in our room's noise, from public recordings (LibriSpeech, FSD50K, ESC-50).
# Writes them to w/ and name, kind, beginning in s to truth.tsv. DATA: where those recordings and the room's noise lie.
import numpy as np, soundfile as sf, json, glob, random, os, subprocess, sys
from scipy.signal import resample_poly, lfilter
from scipy.linalg import solve_toeplitz
D=os.path.join(os.environ['DATA'],''); random.seed(28); R=np.random.default_rng(28)
room=np.load(D+'sounds-ears/twenty/noise.npy'); rl=np.sqrt(np.mean(room**2))
def db(x): return 10**(x/20)
def noise(n):
    at=int(R.integers(0,len(room)-1)); return np.take(room,np.arange(at,at+n),mode='wrap')
def mono(f):
    x,r=sf.read(f); x=x.mean(1) if x.ndim>1 else x
    return resample_poly(x,16000,r) if r!=16000 else x
def level(x):  # RMS of the loud half: its 20 ms pieces above the middle
    p=np.array([np.mean(x[i:i+320]**2) for i in range(0,len(x)-319,320)]); return np.sqrt(p[p>=np.median(p)].mean()+1e-20)
def onset(x):  # first 10 ms within 20 dB of its level, with 3 of the next 5 too: at 30 dB a breath counted, in 31 of 100
    p=np.array([np.sqrt(np.mean(x[i:i+160]**2)) for i in range(0,len(x)-159,160)]); on=p>level(x)*db(-20)
    for i in range(len(on)-5):
        if on[i] and on[i+1:i+6].sum()>=3: return i*160
def whispered(x,o=18):  # the same mouth without the vocal cords: noise through each piece's own filter
    y=np.zeros(len(x)+400); w=np.hanning(400)
    for i in range(0,len(x)-400,200):
        s=x[i:i+400]*w; a=np.correlate(s,s,'full')[399:399+o+1]
        if a[0]<1e-9: continue
        a[0]*=1.0001; c=solve_toeplitz(a[:o],a[1:]); e=np.sqrt(max(a[0]-c@a[1:],0)/150)
        y[i:i+400]+=lfilter([1],np.r_[1,-c],R.normal(size=400)*w*e)
    y=np.append(y[0],y[1:]-0.7*y[:-1]); return y[:len(x)]
files=sorted(glob.glob(D+'stop-train/data/LibriSpeech/dev-clean/*/*/*.flac')); who={}
for f in random.sample(files,len(files)): who.setdefault(f.split('/')[-3],[]).append(f)
voices=[v for k in range(3) for v in (w[k] for w in who.values() if len(w)>k)][:100]
out=open('truth.tsv','w')
def put(name,kind,x,at):
    peak=np.abs(x).max(); x=x/ max(1,peak/0.99); sf.write(f'w/{name}.wav',x,16000,subtype='PCM_16'); out.write(f'{name}\t{kind}\t{at}\n')
train=json.load(open(D+'sounds-ears/train.json')); 
def clean(t): return not any(b in w for w in t['labels'].split(',') for b in ('Speech','Singing','voice','Voice','Human','Crowd','Chatter','Laughter','Shout','Yell','Scream','Conversation','Child','Whispering','Applause','Cheering','Radio','Vocal'))
def clips(kind,n):
    g=[]
    for t in train:
        if t['kind']!=kind or not clean(t): continue
        for p in (D+f"sounds-ears/train/{t['set']}/{t['id']}", D+f"sounds-ears/train/{t['set']}/{t['id']}.wav"):
            if os.path.isfile(p): g.append(p); break
    random.shuffle(g); return g[:n]
def bed(kind,n,k=[0]):
    g=clips(kind,60); x=np.zeros(0)
    while len(x)<n: x=np.r_[x,mono(random.choice(g))]
    return x[:n]
music=clips('music',60); typing=clips('typing',60)
def fill(g,n):
    x=np.zeros(0)
    while len(x)<n:
        c=mono(random.choice(g)); 
        if level(c)>1e-4: x=np.r_[x,c]
    return x[:n]
for i,f in enumerate(voices):
    x=mono(f)[:16000*5]; o=onset(x); lead=40000+int(R.integers(0,512))
    n=lead+len(x)+24000; base=x/level(x)*rl
    def lay(v,over,bed=None,under=0):
        y=noise(n).copy(); y[lead:lead+len(v)]+=v*db(over)
        if bed is not None: y+=bed/level(bed)*rl*db(over-under)
        return y
    at=(lead+o)/16000
    put(f'v20-{i}','voice, 20 dB over the room',lay(base,20),at); put(f'v10-{i}','voice, 10 dB over the room',lay(base,10),at)
    put(f'v0-{i}','voice, 3 dB over the room',lay(base,3),at)
    put(f'off-{i}','voice, keys and steps 10 dB under it',lay(base,20,fill(typing,n),10),at)
    put(f'mus-{i}','voice, music 10 dB under it',lay(base,20,fill(music,n),10),at)
    w=whispered(x); w=w/level(w)*rl; put(f'whi-{i}','whisper (made of the voice), 10 dB over the room',lay(w,10),at)
for i in range(40):
    f=f'w/say{i}.aiff'; t=random.choice(['Hey Lamp, what time is it?','Can you hear me?','Turn the light down a little.','She is asleep, be quiet.','Good night, see you tomorrow.','What is the weather like today?'])
    subprocess.run(['say','-v','Whisper','-r',str(140+i*2),'-o',f,t],check=True); x=mono(f); os.remove(f); o=onset(x)
    lead=40000+i*13; n=lead+len(x)+24000; y=noise(n).copy(); y[lead:lead+len(x)]+=x/level(x)*rl*db(10); put(f'mac-{i}',"whisper (the Mac's voice), 10 dB over the room",y,(lead+o)/16000)
for kind,name in (('music','music'),('knock','knock'),('keys','keys'),('cups','cups'),('typing','typing'),('door','door'),('steps','steps'),('clap','clap')):
    for i,f in enumerate(clips(kind,100 if kind=='music' else 40)):
        x=mono(f)[:16000*10]
        if len(x)<1600 or level(x)<1e-5: continue
        y=noise(len(x)+40000).copy(); y[24000:24000+len(x)]+=x/level(x)*rl*db(20); put(f'n-{name}-{i}','no voice: '+name,y,'')
for i in range(30): put(f'q-{i}','no voice: the room alone',noise(16000*10),'')
for i,f in enumerate(voices[:80]):  # what sounded long before somebody spoke is no beginning of theirs
    x=mono(f)[:16000*3]; lead=320000; at=(lead+onset(x))/16000; n=lead+len(x)+24000
    for k,g,under in (('music, 10 dB under it',music,10),('music, 20 dB under it',music,20),('keys and steps, 10 dB under it',typing,10)):
        z=fill(g,n); y=noise(n)+z/level(z)*rl*db(20-under); y[lead:lead+len(x)]+=x/level(x)*rl*db(20)
        put(f"l{k[0]}{under}-{i}",'voice, after 20 s of '+k,y,at)
def over(x):  # past its last 10 ms within 20 dB of its level
    p=np.array([np.sqrt(np.mean(x[i:i+160]**2)) for i in range(0,len(x)-159,160)]); return (np.nonzero(p>level(x)*db(-20))[0][-1]+1)*160
rest=[f for f in files if f not in voices]
def murmur(n):  # four others at once, who talk on
    y=np.zeros(n)
    for _ in range(4):
        x=np.zeros(0)
        while len(x)<n: x=np.r_[x,mono(random.choice(rest))]
        y+=x[:n]/level(x[:n])
    return y
for i,f in enumerate(voices[:60]):
    x=mono(f)[:16000*4]; x=x[:over(x)]; lead=48000; n=lead+len(x)+16000*6
    for a,k,g,under in (('q','in quiet',None,0),('a','music, 20 dB under it',music,20),('b','music, 10 dB under it',music,10),('k','keys and steps, 10 dB under it',typing,10)):
        y=noise(n).copy(); y[lead:lead+len(x)]+=x/level(x)*rl*db(20)
        if g: z=fill(g,n); y+=z/level(z)*rl*db(20-under)
        put(f'e{a}-{i}','over: '+k,y,(lead+len(x))/16000)
    x=mono(f)[:16000*3]; lead=160000; n=lead+len(x)+16000; m=murmur(n); m/=level(m)
    for a,under in (('a',10),('b',15),('c',20),('d',30)):
        y=noise(n)+m*rl*db(20-under); y[lead:lead+len(x)]+=x/level(x)*rl*db(20); put(f'm{a}-{i}',f'voice, after 10 s of others murmuring, {under} dB under it',y,(lead+onset(x))/16000)
