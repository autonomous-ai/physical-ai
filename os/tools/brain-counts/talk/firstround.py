#!/usr/bin/env python3
"""On the lamp: what was said in the round that also did the deed, on each model. Local only: prints the lamp's words.
    python3 -B firstround.py LISTPREFIX…"""
import re,glob,json,gzip,os,sys
C=os.environ.get('RUNS','.').rstrip('/')+'/'; J=os.environ.get('JOURNALS','journals')   # the folder of the lists, and of pai-mind's saved journals LIST-mind.txt
think=re.compile(r"\b(the user|I should|I need to|user wants|set_timer|the function|tool)\b",re.I)
for name in sys.argv[1:]:
    n=beside=thought=0; show=[]
    for f in sorted(glob.glob('%s/%s-*-mind.txt'%(J,name))):
        run=os.path.basename(f)[:-9]; p=C+run+'/bus.jsonl'
        fh=open(p) if os.path.exists(p) else gzip.open(p+'.gz','rt') if os.path.exists(p+'.gz') else None
        if not fh: continue
        cause={};said={};acts={}
        for l in fh:
            h=l[:60]
            if '"mind/decision"' in h:
                b=json.loads(l)['b']; cause[str(b.get('cause_id') or b.get('cause'))]=b.get('id'); acts[b.get('id')]=[a.get('verb') for a in b.get('acts',[]) if a.get('actor') in('schedule','light','voice') and not a.get('looked_back')]
            elif '"voice/line"' in h:
                b=json.loads(l)['b']; said.setdefault(str(b.get('ask')).rsplit('-s',1)[0],[]).append((b.get('text')or'').strip())
        for l in open(f,errors='replace'):
            m=re.search(r'line (\S+?): whole; first words (\d+) ms.*?; ([1-9]\d*) acts; model 1: asked at \d+ ms, begun at (\d+) ms, done at (\d+) ms',l)
            if not m: continue
            d=next((v for k,v in cause.items() if k and k.endswith(m.group(1))),None)
            if not d or not acts.get(d): continue
            n+=1
            if int(m.group(2))<=int(m.group(5))+20:
                beside+=1; s=' '.join(said.get(d,[])); thought+=bool(think.search(s)); show.append((run,acts[d],s[:130]))
    print('##',name,'answers that changed something',n,'| with words in the same round',beside,'| of these thoughts',thought)
    for x in show[:12]: print('  ',x)
