# half_a_second.py SOMEBODY_IN YAMNET.onnx SHORT : is the ears' own number for "that was a person" (`ears/somebody`) any good for a sound of half a second? No lamp.
# Sounds that are no voice: make.py's knocks, keys, cups, typing, doors, steps and claps, 20 and 10 dB over the room. People: the real
# short words of SHORT (near, far30, far: .csv with word, at_ms, long_ms; .raw), and of each of both kinds its loudest half second. SOMEBODY_IN is pai-ears' example of that name. Writes to half/ and clears its own files.
# Prints for each bar how many of the one and of the other are over it. "Noise likelier" is what `pai-mind` calls under 50.
import wave,numpy as np,os,subprocess,csv,sys,re,collections
from concurrent.futures import ThreadPoolExecutor
TOOL,MODEL,SHORT=sys.argv[1:4]
def wav(f):
    w=wave.open(f); return np.frombuffer(w.readframes(w.getnframes()),'<i2')/32768
def loudest(x):
    e=np.convolve(np.asarray(x)**2,np.ones(8000),'valid')[::80]; a=int(np.argmax(e))*80; return x[a:a+8000]
os.makedirs('half',exist_ok=True); sets=collections.OrderedDict(); files=[]
def put(kind,name,x):
    f=f'half/{name}.raw'; (np.clip(x,-1,1)*32767).astype('<i2').tofile(f); sets.setdefault(kind,[]).append(f); files.append(f)
for l in open('truth.tsv'):
    n=l.split('\t')[0]
    if not re.match(r'n-(knock|keys|cups|typing|door|steps|clap)-',n): continue
    x=wav(f'w/{n}.wav'); room,s=x[:22000],x[24000:]                      # make.py: 1.5 s of the room, then the sound in it
    for db,g in((20,1),(10,10**(-.5))): put(f'no voice, {db} dB over the room',f'{n}-{db}',loudest(np.r_[s,np.zeros(max(0,8000-len(s)))])*g)
for k in('near','far30','far'):
    raw=np.fromfile(f'{SHORT}/{k}.raw','<i2')/32768
    for i,r in enumerate(csv.DictReader(open(f'{SHORT}/{k}.csv'))):
        a=int(r['at_ms']); put(f'a short word, {k}',f'{k}-{i}',loudest(raw[max(0,a-100)*16:(a+int(r['long_ms'])+100)*16]))
def score(part): return [l.split('\t') for l in subprocess.run([TOOL,MODEL,*part],capture_output=True,text=True,check=True).stdout.splitlines()]
got={}
for rows in ThreadPoolExecutor(6).map(score,[files[i::6] for i in range(6)]): got.update({f:float(s) for f,s in rows})
print('| | of | the middle | over 0.05 | over 0.2 | over 0.5 | over 0.8 |\n|---|---:|---:|---:|---:|---:|---:|')
for k,fs in sets.items():
    v=[got[f] for f in fs]; print(f"| {k} | {len(v)} | {np.median(v):.2f} | "+' | '.join(str(sum(x>b for x in v)) for b in(.05,.2,.5,.8))+' |')
no=[got[f] for k,fs in sets.items() if k.startswith('no voice') for f in fs]
for k,fs in sets.items():
    if k.startswith('no voice'): continue
    v=sorted(got[f] for f in fs); bar=v[len(v)//20]
    print(f"{k}: 19 of 20 are over {bar:.3f}, and so are {sum(x>=bar for x in no)} of {len(no)} that are no voice")
for f in files: os.remove(f)
