# apart.py LINES_OF SILERO.onnx ROOM.npy : make.py's noises again, each after 15 s of the quiet room: laid end to end or each alone they
# flatter one ear or the other. How many begin a line, by each bar for Silero.
import sys,os,subprocess,collections,numpy as np
from concurrent.futures import ThreadPoolExecutor
T,M,ROOM=sys.argv[1:4]
def lines(f,*a): return [tuple(map(int,l.split())) for l in subprocess.run([T,f,'no.tsv',*a],capture_output=True,text=True,check=True).stdout.splitlines()]
bars=['0.5','0.35','0.2','0.1','0.05']; W={'older':(),**{b:(M,b) for b in bars}}
R=np.random.default_rng(1); room=np.load(ROOM)*32768
K=collections.defaultdict(list)
for l in open('truth.tsv'):
    n_,k,at=l.rstrip('\n').split('\t')
    if at=='' and 'alone' not in k: K['music' if 'music' in k else 'other noises'].append(n_)
open('no.tsv','w').write('no\n'*400000)
for k,v in K.items():
    parts=[];spans=[];t=0
    for n_ in v[:100] if k=='music' else R.permutation(v)[:140]:
        y=np.frombuffer(open(f'w/{n_}.wav','rb').read()[44:],'<i2'); a=int(R.integers(0,len(room))); q=np.take(room,np.arange(a,a+240000),mode='wrap')
        parts+=[q.astype('<i2'),y]; spans.append((t/16+15000,(t+240000+len(y))/16)); t+=240000+len(y)
    f='apart_'+k.split()[0]+'.raw'; np.concatenate(parts).tofile(f); out=[];many=[];scr=[]
    for L in ThreadPoolExecutor(3).map(lambda w:lines(f,*W[w]),W):
        out.append(sum(any(a<e and b>s_ for a,b,c in L) for s_,e in spans)); many.append(len(L)); scr.append(round(sum(c-a for a,b,c in L)/6e4,1))
    print(k,len(spans),list(W),'opened by',out,'lines in all',many,'minutes open',scr,'of',round(t/16000/60))
