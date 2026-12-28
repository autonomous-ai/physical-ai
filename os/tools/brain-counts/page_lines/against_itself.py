#!/usr/bin/env python3
"""How often a page of the thinking says that nothing has been said, and on the same page that somebody speaks, or that the lamp does. By the pages alone.

    against_itself.py BEFORE AFTER

Each a glob (`**` allowed) of `thought.asked.jsonl` of played scenes, or of memory's `day.*.jsonl`. Counts alone are printed, and up to five pairs of the two sentences. No model."""
import sys,re,json,collections,glob,gzip
def texts(f):
    for l in open(f,errors='replace'):
        try: m=json.loads(l)
        except ValueError: continue
        if not isinstance(m,dict): continue
        g=lambda k:(m.get(k) if isinstance(m.get(k),dict) else {})
        msgs=m.get('messages') or g("body").get('messages') or g("words").get('messages') or g("request").get('messages')
        if not msgs: continue
        c=msgs[-1].get('content')
        if isinstance(c,list): c=' '.join(x.get('text','') for x in c if isinstance(x,dict))
        if isinstance(c,str) and c.startswith('A new moment'): yield c
for name,pat in (('before',sys.argv[1]),('after',sys.argv[2])):
    n=q=t=both=v=0; seen=set(); ex=[]
    for f in glob.glob(pat,recursive=True):
        seen=set()
        for c in texts(f):
            if c in seen: continue
            seen.add(c); n+=1
            quiet=re.search(r'^Nothing has been said for .*',c,re.M); talk=re.search(r'^Someone (is speaking|has paused|is speaking again|else goes on).*',c,re.M); voice=re.search(r'^What you are doing now: .*speaking \(',c,re.M)
            q+=bool(quiet); t+=bool(talk)
            if quiet and talk: both+=1; ex.append((f.split('/')[-3],talk[0][:60],quiet[0][:60]))
            v+=bool(quiet and voice)
    print(name,'pages',n,'told nothing said',q,'told somebody speaks',t,'both',both,'beside its own voice',v); print(ex[:5])
