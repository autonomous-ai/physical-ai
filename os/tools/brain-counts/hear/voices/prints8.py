"""A print of the first 1.8 s of every line whose played voice is known, from the lamp's own mic2, as pai-same-voice makes it. Numbers only leave here."""
import json,os,sys,re,glob,base64,collections
import numpy as np, onnxruntime as ort
from concurrent.futures import ProcessPoolExecutor
sys.path.insert(0,'/private/tmp/claude-501/s/980178345394/scratchpad/four'); import gzopen
H=os.path.expanduser('~/'); M='/Users/autonomous/harnesses/hear-m2/keep/s/voices/camp.onnx'
W=lambda t:set(re.findall(r"[a-z0-9']+",(t or '').lower()))
def bank():
    mel=lambda h:1127*np.log(1+h/700); lo,hi=mel(20),mel(8000); st=(hi-lo)/81; m=mel(np.arange(256)*16000/512); B=np.zeros((80,257))
    for b in range(80):
        l=lo+b*st; c=l+st; r=c+st; B[b,:256]=np.where((m>l)&(m<=c),(m-l)/(c-l),np.where((m>c)&(m<r),(r-m)/(r-c),0))
    return B
BK=bank(); WIN=(0.5-0.5*np.cos(2*np.pi*np.arange(400)/399))**0.85
def feats(x):
    n=1+(len(x)-400)//160; f=np.stack([x[i*160:i*160+400] for i in range(n)]).astype(np.float64); f-=f.mean(1,keepdims=True); g=f.copy(); g[:,1:]-=.97*f[:,:-1]; g[:,0]-=.97*f[:,0]
    p=np.abs(np.fft.rfft(g*WIN,512))**2; e=np.log(np.maximum(p@BK.T,1.1920929e-07)); return (e-e.mean(0)).astype(np.float32)
def lines(d):
    out=[]
    try: C=[json.loads(l) for l in open(d+'cases.jsonl')]
    except (OSError,ValueError): return out
    for c in C:
        F={};A={};E={}
        for e in c['events']:
            b=e['b']
            if e['t']=='call/verdict' and b and b.get('ended_us') and b.get('line'): E[b['line']]=b['ended_us']
            if e['t']=='hearing/line' and b and b.get('until_us') and b.get('line') not in E: E[b['line']]=b['until_us']
            if e['t']=='hearing/line' and b and b.get('line') and b.get('start_us'):
                A.setdefault(b['line'],(e['at'],b['start_us'])); F[b['line']]=b
        for k,b in F.items():
            w=W(b.get('words')); 
            if len(w)<2: continue
            P=sorted(((len(w&W(s['words']))/len(w),s) for s in c['said'] if isinstance(s,dict) and s.get('from') and s.get('voice')),key=lambda q:-q[0])
            if not P or P[0][0]<.6: continue
            if any(q[0]>=.6 and q[1]['voice']!=P[0][1]['voice'] for q in P[1:]): continue
            out.append(dict(end=E.get(k) or (A[k][1]+1000*b['sound']['for_ms'] if (b.get('sound') or {}).get('for_ms') else None),run=d.split('/')[-2],line=k,start=A[k][1],voice=P[0][1]['voice'],lamp_number=(b.get('sound') or {}).get('voice')))
    return out
def sound(a):
    d,L=a; out=[]; first=None
    try:
        for l in open(d+'mic2_audio.jsonl'):
            if 'payload_b64' in l: first=json.loads(l)['header']['at_us']; break
    except (OSError,ValueError,EOFError): pass
    if first is None: return out
    Q=sorted((l for l in L if l['start']>=first-1e5),key=lambda l:l['start']); 
    if not Q: return out
    w=np.array([l['start'] for l in Q]); G=[{} for _ in Q]
    try:
        for l in open(d+'mic2_audio.jsonl'):
            if 'payload_b64' not in l: continue
            k=l.find('"at_us":'); at=int(l[k+8:k+30].split(',')[0].split('}')[0]); q=np.searchsorted(w,at-8e6)
            if q>=len(w) or w[q]-3e4>at: continue
            b=base64.b64decode(json.loads(l)['payload_b64']); n=b.index(b'\n'); v=(json.loads(b[:n]).get('own'),b[n+1:])
            while q<len(w) and w[q]-3e4<=at: G[q][at]=v; q+=1
    except (ValueError,EOFError,OSError): pass
    s=ort.SessionOptions(); s.intra_op_num_threads=1; m=ort.InferenceSession(M,s); I=m.get_inputs()[0].name
    for l,g in zip(Q,G):
        if not l['end']: continue
        k=[t for t in sorted(g) if l['start']-1e4<=t<l['end']]
        y=np.frombuffer(b''.join(g[t][1] for t in k),dtype='<i2')[:128000]; n=len(y)//160
        if n<100: continue
        e=10*np.log10(np.mean(y[:n*160].reshape(n,160).astype(float)**2,1)+1); sp=e>=max(np.percentile(e,95)-30,40); z=y[:n*160].reshape(n,160)[sp].reshape(-1)
        l=dict(l,own=sum(g[t][0] is True for t in k),secs=round(len(z)/16000,2),loud=99,dir='/'.join(d.split('/')[-3:-1]))
        for a,x in (('first',y[:28800]),('speech',z[:28800]),('all',z)):
            l[a]=m.run(None,{I:feats(x/32768.)[None]})[0][0].tolist() if len(x)>=(24000 if a=='first' else 4800) else None
        out.append(l)
    return out
if __name__=='__main__':
    with ProcessPoolExecutor(8) as e:
        L=[l for v in e.map(lines,glob.glob(H+'lamp-camera/*/')) for l in v]; print(len(L),'lines with a known voice')
        D=[d for d in glob.glob(H+'lamp-sessions/*/*/') if glob.glob(d+'mic2_audio.jsonl*') and not re.search('owner|ears-own|stop-sound|both-',d)]; print(len(D),'recordings')
        R={(r['line'],r['start']):r for v in e.map(sound,[(d,L) for d in D]) for r in v}
    R=sorted(R.values(),key=lambda r:r['start']); json.dump(R,open('prints8.json','w')); print(len(R),collections.Counter(r['voice'] for r in R),'with the lamp in it',sum(r['own']>4 for r in R),'dirs',len({r['dir'] for r in R}))
