"""The pieces for the count with and without "Lamp" in the request: 1 s before to 1 s after each played line, as the head's microphone gave it. cut.py OUTDIR RUN SESSION..."""
import json,os,sys,base64,gzip,re,wave
out,run,ses=sys.argv[1],sys.argv[2],sys.argv[3:]; H=os.path.expanduser('~/'); d=H+'lamp-camera/'+run+'/'; os.makedirs(out,exist_ok=True)
f=d+'cases.jsonl'; C=[json.loads(l) for l in (open(f) if os.path.exists(f) else gzip.open(f+'.gz','rt'))]
A=sorted(e['at']-e['b']['start_us']/1000-(e['b'].get('sound') or {}).get('for_ms',0) for c in C for e in c['events'] if e['t']=='hearing/line' and e['b'].get('final') and e['b'].get('start_us'))
off=min(e['at']-e['b'].get('until_us',e['b']['start_us'])/1000 for c in C for e in c['events'] if e['t']=='hearing/line' and e['b'].get('start_us'))
W=[(c['id'],i,s['words'],((s['from']-1000-off)*1e3),((s['to']+1000-off)*1e3)) for c in C for i,s in enumerate(c['said']) if s.get('from') and s.get('to')]
got={w[:2]:{} for w in W}; lo,hi=min(w[3] for w in W),max(w[4] for w in W)
for s in ses:
    g=glob=H+'lamp-sessions/'+s+'/mic2_audio.jsonl'; h=open(g) if os.path.exists(g) else gzip.open(g+'.gz','rt')
    for l in h:
        if 'payload_b64' not in l: continue
        k=l.find('"at_us":'); at=int(re.match(r'\s*(\d+)',l[k+8:k+30])[1])
        if at<lo or at>hi: continue
        for w in W:
            if w[3]<=at<=w[4]: b=base64.b64decode(json.loads(l)['payload_b64']); got[w[:2]][at]=b[b.index(b'\n')+1:]
M=[]
for w in W:
    x=got[w[:2]]; y=b''.join(x[k] for k in sorted(x)); need=(w[4]-w[3])/1e6; have=len(y)/32000
    if have<need*.97: print('short',w[0],w[1],round(have,1),'of',round(need,1)); continue
    n=f'{w[0]}_{w[1]}.wav'; o=wave.open(out+'/'+n,'wb'); o.setnchannels(1); o.setsampwidth(2); o.setframerate(16000); o.writeframes(y); o.close(); M.append(dict(file=n,id=w[0],i=w[1],words=w[2]))
json.dump(M,open(out+'/plan.json','w')); print(len(M),'pieces of',len(W))
