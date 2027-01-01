#!/usr/bin/env python3
"""when_it_sounds.py RUN…: how long after a played sentence's `from` (this Mac's clock, as its file is started) does its voice reach the lamp's cleaned microphone? By the sound alone (mic2/audio), for sentences said in the quiet: the lamp silent from 1 s before to 2.5 s after. The first 60 ms that stay 12 dB over the room as it was in the second before. Beside it, when the line for it began. Numbers alone."""
import sys,json,gzip,os,base64,statistics as st,bisect,math
import numpy as np
op=lambda p: gzip.open(p+'.gz','rt') if os.path.exists(p+'.gz') else open(p)
allx=[]; alll=[]
for r in sys.argv[1:]:
    r=os.path.expanduser(r); off=[];own=[];S={}
    for l in op(r+'/bus.jsonl'):
        h=l[:90]
        if not any(t in h for t in('"call/verdict"','"speaker/played"','"hearing/line"')): continue
        x=json.loads(l);b=x['b']
        if x['t']=='call/verdict':
            if b.get('at_us'): off.append(x['at']-b['at_us']/1e3)
        elif x['t']=='hearing/line':
            if b.get('start_us') and b.get('words'): S[b['line']]=b['start_us']/1e3
        elif (b.get('level')or 0)>.001: own.append(b['start_us']/1e3)
    o=min(off); own.sort()   # the least delay on the way is nearest to the clocks' own difference
    T=[];P=[]
    for l in op(r+'/lamp/mic2_audio.jsonl'):
        m=json.loads(l)
        if 'payload_b64' not in m: continue
        raw=base64.b64decode(m['payload_b64']); i=raw.find(b'\n' if raw.find(b'}\n')>=0 else b'}')+1
        a=np.frombuffer(raw[i:i+(len(raw)-i)//2*2],dtype='<i2').astype(float)
        T.append(m['header']['at_us']/1e3-len(a)/16); P.append(10*math.log10((a**2).mean()+1e-3) if len(a) else -30)
    P=np.array(P); X=[];LS=[]
    for c in map(json.loads,op(r+'/cases.jsonl')):
        for s in c['said']:
            if not s.get('to'): continue
            f=s['from']-o; k=bisect.bisect(own,f-1000)
            if k<len(own) and own[k]<f+2500: continue
            i=bisect.bisect(T,f); room=np.median(P[max(0,i-50):i]); e=bisect.bisect(T,f+3000)
            on=next((j for j in range(i,e-3) if (P[j:j+3]>room+12).all()),None)
            if on is None: X.append((None,s['voice'],c['id'])); continue
            ln=[v-f for v in S.values() if -300<v-f<2500]
            X.append((round(T[on]-f),s['voice'],c['id'],round(min(ln)) if ln else None))
    g=[x for x in X if x[0] is not None]; allx+=g
    d=sorted(x[0] for x in g); print(os.path.basename(r),'| in the quiet',len(X),'| found',len(g),'| ms after from: least',d[0],'middle',d[len(d)//2],'nine in ten',d[int(len(d)*.9)],'most',d[-1],'| clocks, least and middle delay apart',round(st.median(off)-o))
    if '-v' in os.environ.get('V',''): print(X)
d=sorted(x[0] for x in allx); q=lambda p:d[min(len(d)-1,int(len(d)*p))]; print('together',len(d),'least',d[0],'one in ten',q(.1),'quarter',q(.25),'middle',q(.5),'three quarters',q(.75),'nine in ten',q(.9),'most',d[-1])
by={}
for x in allx: by.setdefault(x[1],[]).append(x[0])
print({k:(len(v),round(st.median(v)),max(v)-min(v)) for k,v in by.items()})
l=sorted(x[3]-x[0] for x in allx if x[3] is not None); print('line begun minus voice at the microphone: middle',l[len(l)//2],'from',l[0],'to',l[-1],'of',len(l))
