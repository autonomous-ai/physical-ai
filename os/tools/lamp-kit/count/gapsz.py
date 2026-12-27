# gapsz.py REC : messages missing by their own numbers, every topic, packed or not
import json,sys,os,gzip,re
d=sys.argv[1]; H=re.compile(rb'"boot":"([^"]*)","seq":(\d+)'); tot=mis=n=0; bad=[]
for f in sorted(os.listdir(d)):
    if not re.search(r"\.jsonl(\.gz)?$",f): continue
    last={}; have=m=0
    for l in (gzip.open if f.endswith("gz") else open)(d+"/"+f,"rb"):
        g=H.search(l[:600])
        if not g: continue
        b,s=g[1],int(g[2]); have+=1
        if b in last and s>last[b]+1: m+=s-last[b]-1
        last[b]=max(s,last.get(b,0))
    n+=have>0; tot+=have; mis+=m
    if m: bad.append((f,have,m))
print("topics",n,"messages",tot,"missing",mis,bad)
