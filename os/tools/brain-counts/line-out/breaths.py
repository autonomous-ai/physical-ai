"""The same callers' sentences with a breath in the middle: behind a comma where there is one, else between two words near the middle. TEXTS.json: file -> words spoken."""
import json,gzip,os,re,subprocess
from concurrent.futures import ThreadPoolExecutor
T=[];seen=set()
for r in('t1231u-among-30','t1231r-asks-21','t1231u-friend24-near'):
    n=0
    for l in gzip.open(os.path.expanduser(f'~/lamp-camera/{r}/cases.jsonl.gz'),'rt'):
        c=json.loads(l); callers={s['voice'] for s in c['said'] if 'lamp' in s['words'].lower()} if 'among' in r else None
        for s in c['said']:
            if callers is not None and s['voice'] not in callers or (s['voice'],s['words']) in seen or len(s['words'].split())<2: continue
            seen.add((s['voice'],s['words'])); T.append((f"{r.split('-',1)[1]}-{n:03d}.wav",s['voice'],s['words'])); n+=1
texts={f:w for f,_,w in T}; long=[t for t in T if len(t[2].split())>=6]; B=[]; MS=(120,200,300,450)
for i,(f,v,w) in enumerate(long[:60]):
    p=w.split(); at=len(p)//2; k=[j+1 for j,x in enumerate(p[:-2]) if x.endswith(',') and j>=2]; at=k[0] if k else at
    g=f'breath{MS[i%4]}-{f}'; texts[g]=w; B.append((g,v,' '.join(p[:at])+f' [[slnc {MS[i%4]}]] '+' '.join(p[at:])))
def make(b):
    if not os.path.exists(b[0]): subprocess.run(['say','-v',b[1],'-o',b[0],'--data-format=LEI16@16000','--file-format=WAVE',b[2]],check=True)
with ThreadPoolExecutor(4) as p: list(p.map(make,B))
json.dump(texts,open('TEXTS.json','w')); print(len(T),'sentences',len(long),'long',len(B),'with a breath')
