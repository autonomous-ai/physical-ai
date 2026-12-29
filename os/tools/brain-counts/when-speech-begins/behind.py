# behind.py GAP LINES_OF SILERO.onnx : a sentence, GAP seconds of the room, then a sound that is no voice (a knock, keys, cups, typing, a door, steps, a clap): does the
# ear take it for more speech? By the older detector alone and with Silero beside it. Reads make.py's w/ and truth.tsv; writes to behind/ and clears its own files.
# With 0.2 s the line is still open, as it is on a lamp for as long as the judge says "not yet"; with 0.6 s it's over here, and the sound would have to begin one.
# "Held": over later by 0.15 s and more than the same sentence with nothing behind it, and no line more. Some 30 s.
import wave,numpy as np,os,subprocess,collections,random,re,sys
from concurrent.futures import ThreadPoolExecutor
class sf:
    read=staticmethod(lambda f:(np.frombuffer((w:=wave.open(f)).readframes(w.getnframes()),"<i2")/32768,16000))
GAP,TOOL,M=float(sys.argv[1]),sys.argv[2],sys.argv[3]; random.seed(29)
truth={l.split('\t')[0]:l.rstrip('\n').split('\t') for l in open('truth.tsv')}
names=[n for n in truth if re.match(r'n-(knock|keys|cups|typing|door|steps|clap)-',n) and os.path.exists(f'w/{n}.wav')]
voices=[n for n in truth if n.startswith('v20-') and os.path.exists(f'w/{n}.wav')]
def L(p,*a): return [tuple(map(int,l.split()[:2])) for l in subprocess.run([TOOL,p+'.raw',p+'.own',*a],capture_output=True,text=True,check=True).stdout.splitlines()]
def one(j):
    n,gain,gap=j; r=random.Random(n+str(gain)+str(gap)); v,_=sf.read(f'w/{r.choice(voices)}.wav'); v=v[:-24000]
    p=np.array([np.sqrt(np.mean(v[i:i+160]**2)) for i in range(0,len(v)-159,160)]); end=(np.nonzero(p>p.max()*.1)[0][-1]+1)*160; v=v[:end]
    x,_=sf.read(f'w/{n}.wav'); room=x[:int(gap*16000)] if gap*16000<=22000 else np.resize(x[:22000],int(gap*16000)); s=x[24000:24000+48000]*10**(gain/20)
    tail=np.resize(x[:22000],48000); base=f'behind/{n}_{gain}_{gap}'; out={}
    for k,y in(('sound',np.r_[v,room,s,tail]),('none',np.r_[v,room,np.resize(x[:22000],len(s)),tail])):
        q=base+k; (np.clip(y,-1,1)*32767).astype('<i2').tofile(q+'.raw'); open(q+'.own','w').write('no\n'*(len(y)//320+5))
        at=(len(v)+len(room))/16
        for ear,a in(('old',()),('new',(M,'0.05'))): out[k,ear]=[(b,e) for b,e in L(q,*a)]
        os.remove(q+'.raw'); os.remove(q+'.own')
    return j,at,out
jobs=[(n,g,gap) for n in names for g in(0,-10) for gap in(GAP,)]
R=list(ThreadPoolExecutor(6).map(one,jobs))
for g in(0,-10):
    T=collections.defaultdict(lambda:[0]*5)
    for (n,gg,gap),at,o in R:
        if gg!=g: continue
        for k in(n.split('-')[1],'all'):
            t=T[k]; t[0]+=1
            for i,e in enumerate(('old','new')):
                # over later than the same sentence with no sound behind it, or another line begun at the sound
                last=max([x[1] for x in o['none',e]] or [0]); t[1+i]+=max([x[1] for x in o['sound',e]] or [0])>last+150
                t[3+i]+=len(o['sound',e])>len(o['none',e])
    print(20+g,'dB over the room'); [print('  %-7s of %3d: the open line held %3d -> %3d ; a line of its own %3d -> %3d'%(k,v[0],v[1]-v[3],v[2]-v[4],v[3],v[4])) for k,v in T.items()]
