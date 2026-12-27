"""From the words handed to the voice to its first sound, over runs. usage: tts.py RUN…"""
import json,gzip,os,sys,collections
all_=[];rows=[]
for run in sys.argv[1:]:
    p=os.path.join(run,'bus.jsonl'); f=open(p,errors='replace') if os.path.exists(p) else gzip.open(p+'.gz','rt',errors='replace')
    sent={};line_end=0;open_line=False
    for l in f:
        k=l[:60]
        if '"act/progress"' in k:
            d=json.loads(l); b=d['b']
            if b.get('kind')=='speech' and b.get('status')=='started' and str(b.get('id','')).startswith('d-') and b.get('what')=='say':
                rows.append((b.get('took_ms') or 0,run,d['at'],b.get('id')))
q=lambda v,p: sorted(v)[min(len(v)-1,int(p*len(v)))]
v=[r[0] for r in rows]
print('talks begun',len(v),'middle',q(v,.5),'nine in ten',q(v,.9))
h=collections.Counter(min(30,x//100) for x in v)
print(' '.join(f'{k*100}:{h[k]}' for k in sorted(h)))
print('between 1,100 and 1,600 ms:',sum(1100<=x<1600 for x in v),'; near 1,400 (1,380 to 1,430):',sum(1380<=x<=1430 for x in v))
