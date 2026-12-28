"""Others murmur, and eight seconds later somebody near speaks, 15 dB over the room: where does the detector put the near voice's beginning? make.py has nobody before
the voice. The eyes average a face's mouth since that beginning (`speaking.rs`, `running_mean`), so one put seconds too early counts the time in which it was still.

    DATA=... murmur.py make      # w/*.wav and truth.tsv, 440 files: one other or four, from none to 10 dB over the room; numpy, soundfile
    # for each of them, by the program before and after: own_speech_wav MODEL w/NAME.wav > o/NAME.old.json, > o/NAME.new.json
    murmur.py read"""
import sys


def make():
    import numpy as np, soundfile as sf, glob, random, os
    D=os.path.join(os.environ['DATA'],''); random.seed(29); R=np.random.default_rng(29)
    room=np.load(D+'sounds-ears/twenty/noise.npy').astype(float); rl=np.sqrt(np.mean(room**2))
    db=lambda x:10**(x/20)
    def level(x):
        p=np.array([np.mean(x[i:i+320]**2) for i in range(0,len(x)-319,320)]); return np.sqrt(p[p>=np.median(p)].mean()+1e-20)
    def onset(x):
        p=np.array([np.sqrt(np.mean(x[i:i+160]**2)) for i in range(0,len(x)-159,160)]); on=p>level(x)*db(-20)
        for i in range(len(on)-5):
            if on[i] and on[i+1:i+6].sum()>=3: return i*160
    who={}
    fs=sorted(glob.glob(D+'stop-train/data/LibriSpeech/dev-clean/*/*/*.flac')); random.shuffle(fs)
    for f in fs: who.setdefault(f.split('/')[-3],[]).append(f)
    ids=sorted(who)
    def voice(i,k,n=None):
        x=np.zeros(0)
        while len(x)<(n or 1): x=np.concatenate([x,sf.read(who[ids[i%len(ids)]][k%len(who[ids[i%len(ids)]])])[0]]); k+=1
        return x[:n] if n else x
    out=open('truth.tsv','w'); T=8*16000
    for others in (1,4):
      for lvl in (None,-3,0,3,6,10):
        if lvl is None and others==4: continue
        for c in range(40):
            near=voice(c,0)[:5*16000]; at=onset(near); near=near/level(near)*rl*db(15)
            n=T+len(near); at0=int(R.integers(0,len(room)-1)); x=np.take(room,np.arange(at0,at0+n),mode='wrap')
            if lvl is not None:
                m=sum((lambda v:v/level(v))(voice(c+7+3*j,1+j,n)) for j in range(others)); m=m/level(m)*rl*db(lvl); x=x+m
            x[T:]+=near; name=f'{others}_{lvl}_{c}'
            sf.write(f'w/{name}.wav',x/max(1,np.abs(x).max()/0.99),16000,subtype='PCM_16'); out.write(f'{name}\t{others}\t{lvl}\t{(T+at)/16000}\n')


def read():
    import json,collections,statistics as S
    K=collections.OrderedDict()
    for l in open('truth.tsv'):
        n,o,lv,at=l.split('\t'); at=float(at); r={}
        for v in('old','new'):
            d=json.load(open(f'o/{n}.{v}.json')); sp=[(a,1e9 if b is None else b) for a,b in d['spans']]
            c=[a for a,b in sp if b>at+.3]; r[v]=at-c[0] if c else None
        K.setdefault((o,lv),[]).append(r)
    print('others | dB over room | heard old,new | early >0.5 s old,new | early >2 s old,new | within 0.1 s old,new | middle early old,new')
    for k,rs in K.items():
        f=lambda v,t:sum(r[v] is not None and r[v]>t for r in rs)
        print(*k,'|',*(sum(r[v] is not None for r in rs) for v in('old','new')),'|',f('old',.5),f('new',.5),'|',f('old',2),f('new',2),'|',*(sum(r[v] is not None and abs(r[v])<=.1 for r in rs) for v in('old','new')),'|',*('%.2f'%S.median([r[v] for r in rs if r[v] is not None]) for v in('old','new')))


{"make": make, "read": read}[sys.argv[1]]()
