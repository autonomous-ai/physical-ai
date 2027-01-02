"""Pairs of voices out of a played list, for nine's count.py: voice_pairs.py RUN OUT   (RUN: cases.jsonl.gz, run.json, bus.jsonl[.gz], lamp/mic2_*.jsonl.gz)
other: the caller's line with the name | the first line of another voice behind it, from its first sound. own: the same caller's line | another sentence of that voice from another scene, two each.
While the lamp sounds in the later piece it's cut from mic2/over_voice, else from mic2/audio, as pai-hear hears. Prints numbers alone. OUT holds sound: delete it behind the count."""
import sys,os,json,gzip,re,base64,wave,random,statistics as st,collections
import numpy as np
run,out=sys.argv[1:3]; os.umask(0o077); os.makedirs(out,exist_ok=True)
op=lambda p:gzip.open(p+'.gz','rt') if os.path.exists(p+'.gz') else open(p)
C=[json.loads(l) for l in op(run+'/cases.jsonl')]; off=json.load(open(run+'/run.json'))['offset_ms']
def sound(t):
    F={}
    for l in op(f'{run}/lamp/{t}.jsonl'):
        m=re.search(r'"at_unix_ms": ?(\d+)',l[:400])
        if m and 'payload_b64' in l: y=base64.b64decode(l[l.index('payload_b64')+14:l.rindex('"')]); F[int(m[1])]=np.frombuffer(y[y.index(b'\n')+1:],'<i2')
    return F
A=sound('mic2_audio'); O=sound('mic2_over_voice'); T=np.array(sorted(A)); TO=np.array(sorted(O))
played=[]
for l in op(run+'/bus.jsonl'):
    if '"speaker/played"' in l[:60]:
        r=json.loads(l); b=r['b']
        if (b.get('level') or 0)>.01: played.append((r['at'],(b['end_us']-b['start_us'])/1000))
def piece(F,T,a,b): k=T[(T>=a)&(T<b)]; return np.concatenate([F[int(i)] for i in k]) if len(k) else np.zeros(0,'<i2')
rms=lambda x:np.sqrt(np.mean(x.astype(float)**2)+1e-9)
def onset(s):
    a=s['from']+off-100; x=piece(A,T,a,s['to']+off)
    if len(x)<16000: return None
    R=np.array([rms(x[i:i+320]) for i in range(0,len(x)-320,320)]); th=.2*np.percentile(R,90)
    for i in range(len(R)-4):
        if (R[i:i+4]>th).sum()>=3 and R[i]>th: return a+i*20
lam=lambda a,b:any(a<t and t-d<b for t,d in played)
L=[(n,s) for n,c in enumerate(C) for s in c['said'] if s['voice']!='in writing']
D=collections.defaultdict(list)
for n,s in L:
    o=onset(s)
    if o and not lam(s['from']+off-500,s['from']+off+2000): D[s['voice']].append(o-s['from']-off)
mid={v:st.median(x) for v,x in D.items()}; print('first sound behind the start, ms, by voice:',{v:(round(m),len(D[v]),round(st.pstdev(D[v]))) for v,m in mid.items()})
def save(name,x): 
    with wave.open(f'{out}/{name}','wb') as w: w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000); w.writeframes(x.astype('<i2').tobytes())
def cut(s,name):
    a,b=s['from']+off+mid[s['voice']]-20,s['to']+off; lp=lam(a,a+1800); x=piece(O if lp else A,TO if lp else T,a,b); save(name,x); return int(lp),len(x)/16000
rows=[]; rd=random.Random(20270102); short=0
for n,c in enumerate(C):
    k=next((i for i,s in enumerate(c['said']) if re.search(r'\blamp\b',s['words'],re.I)),None)
    if k is None: print('no name in scene',n+1); continue
    s=c['said'][k]; _,d=cut(s,f'call{n}.wav'); nx=next((x for x in c['said'][k+1:] if x['voice']!=s['voice']),None)
    if nx: lp,d2=cut(nx,f'other{n}.wav'); rows.append(('other',lp,f'call{n}.wav',f'other{n}.wav',d,d2))
    same=[(m,x) for m,x in L if m!=n and x['voice']==s['voice'] and not re.search(r'\blamp\b',x['words'],re.I) and x['words']!=s['words']]
    for j,(m,x) in enumerate(rd.sample(same,min(2,len(same)))): lp,d2=cut(x,f'own{n}-{j}.wav'); rows.append(('own',lp,f'call{n}.wav',f'own{n}-{j}.wav',d,d2))
open(out+'/LIST.tsv','w').writelines('\t'.join(map(str,r[:4]))+'\n' for r in rows)
print(collections.Counter((r[0],'lamp' if r[1] else 'quiet') for r in rows),'| earlier under 1.2 s:',sum(r[4]<1.2 for r in rows),'| later under 1.8 s:',sum(r[5]<1.8 for r in rows),'middle',round(st.median(r[5] for r in rows),2))
