# short.py LINES_OF SILERO.onnx FOLDER : of short words that people really said, how many begin a line, by each bar for Silero. FOLDER has
# near.raw, far30.raw and far.raw with near.csv, far30.csv and far.csv: 232 words of the AMI meetings and of Speech Commands (both CC BY 4.0),
# one each 4.5 s over a lamp's microphone in a quiet room. The last row lays the near ones out of near silence, as the canceller leaves it.
import sys,numpy as np,csv,os,subprocess,statistics as s,collections,wave
from concurrent.futures import ThreadPoolExecutor
T,M,D=sys.argv[1:4]; D=os.path.join(D,'')
files={'near':(D+'near.raw',D+'near.csv'),'far30':(D+'far30.raw',D+'far30.csv'),'far':(D+'far.raw',D+'far.csv')}
# The same near words out of near silence: what isn't within 60 ms of the word is 40 dB down, as a canceller's gate leaves it.
rows={k:list(csv.DictReader(open(c))) for k,(r,c) in files.items()}
x=np.fromfile(files['near'][0],'<i2').astype(float); g=np.full(len(x),10**(-40/20))
for r in rows['near']: a=int(r['at_ms'])*16; g[max(0,a-960):a+int(r['long_ms'])*16+960]=1
np.round(x*g).astype('<i2').tofile('silent.raw'); files['near, out of silence']=('silent.raw',None); rows['near, out of silence']=rows['near']
def lines(f,*a): return [tuple(map(int,l.split())) for l in subprocess.run([T,f,'no.tsv',*a],capture_output=True,text=True,check=True).stdout.splitlines()]
n=max(os.path.getsize(f) for f,_ in files.values())//640+5; open('no.tsv','w').write('no\n'*n)
W={'older':(),**{b:(M,b) for b in ('0.5','0.35','0.2','0.1','0.05')}}
def one(q): k,w=q; return q,lines(files[k][0],*W[w])
R=dict(ThreadPoolExecutor(4).map(one,[(k,w) for k in files for w in W]))
for k in files:
    print(k,len(rows[k])); base=None
    for w in W:
        L=R[k,w]; hit=[any(a<int(r['at_ms'])+int(r['long_ms']) and b>int(r['at_ms']) for a,b,c in L) for r in rows[k]]
        if w=='older': base=hit
        lost=collections.Counter(r['word'] for r,h,b in zip(rows[k],hit,base) if b and not h)
        print(f'   {w:7} finds {sum(hit)}; lost against the older {sum(b and not h for b,h in zip(base,hit))}, lines {len(L)}', dict(lost.most_common(8)))
