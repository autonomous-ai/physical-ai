"""The first calls of each real person in an hour's recording, by whose voice the sound says it is, not by the number the lamp gave.
hour.py [--first 20] [--from HH:MM --to HH:MM] SESSION...   SESSION: a folder of `pai-bus record-all` with mic2_audio. Numbers alone: no word, no name.
Each line's print is made of its speech (1.2 s at least), all of the hour are put in groups at once as contract 0.512 does it. --known CASES groups are held against voices that were played (a test)."""
import json,os,sys,re,gzip,base64,collections,datetime
import numpy as np
V=os.environ['VOICES']+'/'; sys.path[:0]=[V+'g_first',V]; here=os.getcwd(); os.chdir(V+'g_first')
import prints8 as P8, onnxruntime as ort
KF=V+'k_all.json'
def grp():
    import piece
    if not os.path.exists(KF): json.dump([float(x) for x in piece.learnw(piece.VS,'speech')],open(KF,'w'))
    return piece.grpa,tuple(json.load(open(KF)))
op=lambda p: open(p) if os.path.exists(p) else gzip.open(p+'.gz','rt')
def rows(s,t):
    try:
        for l in op(f'{s}/{t}.jsonl'):
            if 'payload_b64' in l:
                try: m=json.loads(l)
                except ValueError: continue
                yield m['header']['at_us'],m['payload_b64']
    except (OSError,EOFError): pass
J=lambda x:json.loads(base64.b64decode(x))
def session(s):
    L={};H=collections.defaultdict(float);O={};B={}
    for at,x in rows(s,'hearing_line'):
        b=J(x)
        if b.get('until_us'): B[b['line']]=b['until_us']
        if b.get('final') and b.get('start_us'): w=L.get(b['line'],{}); L[b['line']]=dict(b,words=b.get('words') or w.get('words') or '',sound=b.get('sound') or w.get('sound') or {})
    for at,x in rows(s,'name_heard'): b=J(x); H[b['hearing']]=max(H[b['hearing']],b['score'])
    for at,x in rows(s,'call_verdict'):
        b=J(x)
        if b.get('settled'): O[b['line']]=(b.get('called') or {}).get('open')
    Q=sorted(L.values(),key=lambda b:b['start_us']); out=[]
    for b in Q:
        a=b['start_us']; e=a+1000*(b['sound'].get('for_ms') or 0) or B.get(b['line'],a)
        if e<=a: e=B.get(b['line'],a)
        sc=max([v for h,v in H.items() if a-1.5e6<=h<=e+5e5] or [0]); w=re.findall(r"[a-z']+",b['words'].lower())
        out.append(dict(s=os.path.basename(s),line=b['line'],a=a,e=e,score=sc,call=sc>=.5 or len(w)>1 and w[0] in('hey','hi','hello'),lamp=b['sound'].get('voice'),open=bool(O.get(b['line'])),opened=b.get('opened'),n=len(w)))
    w=np.array([l['a'] for l in out]); G=[{} for _ in out]
    if not out: return out
    for l in op(f'{s}/mic2_audio.jsonl'):
        if 'payload_b64' not in l: continue
        k=l.find('"at_us":'); at=int(re.match(r'\s*(\d+)',l[k+8:k+30])[1])
        i=np.searchsorted(w,at-2e7); b=None
        while i<len(w) and w[i]-1e4<=at:
            if at<out[i]['e']:
                if b is None: b=base64.b64decode(json.loads(l)['payload_b64']); c=b.index(b'\n'); b=(json.loads(b[:c]).get('own'),b[c+1:])
                G[i][at]=b
            i+=1
    o=ort.SessionOptions(); o.intra_op_num_threads=4; m=ort.InferenceSession(V+'camp.onnx',o); I=m.get_inputs()[0].name
    for l,g in zip(out,G):
        y=np.frombuffer(b''.join(g[t][1] for t in sorted(g)),dtype='<i2')[:128000]; n=len(y)//160; l['own']=sum(v[0] is True for v in g.values())/max(1,len(g))
        if n<100: continue
        f=y[:n*160].reshape(n,160); e=10*np.log10(np.mean(f.astype(float)**2,1)+1); z=f[e>=max(np.percentile(e,95)-30,40)].reshape(-1); l['secs']=len(z)/16000
        if l['secs']>=1.2: p=m.run(None,{I:P8.feats(z[:28800]/32768.)[None]})[0][0]; l['p']=p/np.linalg.norm(p)
    return out
def main(a):
    o={}; 
    while a and a[0].startswith('--'): o[a[0][2:]]=a[1]; a=a[2:]
    os.chdir(here); a=[os.path.abspath(os.path.expanduser(x)) for x in a]; os.chdir(V+'g_first'); X=[l for s in a for l in session(s)]; Z=[l for l in X if 'p' in l]; g,k=grp()
    N=g(np.array([l['p'] for l in Z]),k,np.log(.25)).tolist(); c=collections.Counter(N)
    for l,n in zip(Z,N): l['g']=n if c[n]>1 else None
    print(len(X),'lines with an end,',len(Z),'with a print,',sum(v>1 for v in c.values()),'voices heard at least twice,',sum(v==1 for v in c.values()),'lines like nobody\'s; the lamp itself spoke in',sum(l.get('own',0)>.05 for l in X))
    D=collections.defaultdict(list)
    for l in Z: D[l['g']].append(l)
    print('| voice | lines | calls | heard, from 0.5 | sure, from 0.9 | middle score | taken | numbers the lamp gave |\n|---|---:|---:|---:|---:|---:|---:|---:|'); first=int(o.get('first',20))
    for i,(n,v) in enumerate(sorted(((n,v) for n,v in D.items() if n is not None),key=lambda x:x[1][0]['a'])):
        q=[l for l in v if l['call']][:first]; r=sorted(l['score'] for l in q); print(f"| {chr(65+i) if i<26 else i} | {len(v)} | {len(q)} | {sum(x>=.5 for x in r)} | {sum(x>=.9 for x in r)} | {r[len(r)//2] if r else 0:.2f} | {sum(l['open'] for l in q)} | {len({l['lamp'] for l in v if l['lamp']})} |")
    q=[l for l in X if l['call'] and l.get('g') is None]; print('calls whose voice nobody can tell:',len(q),'heard',sum(l['score']>=.5 for l in q),'taken',sum(l['open'] for l in q))
    if 'known' in o:
        K={}
        for f in o['known'].split(','):
            d=os.path.expanduser(f'~/lamp-camera/{f}/')
            for l in P8.lines(d): K[l['line']]=l['voice']
        T=collections.Counter((K[l['line']],l['g']) for l in Z if l['line'] in K); print('played voices against groups:',{v:{chr(65+0) and str(g):n for (w,g),n in T.items() if w==v} for v in {x for x,_ in T}})
if __name__=='__main__': main(sys.argv[1:])
