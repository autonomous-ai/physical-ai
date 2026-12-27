#!/usr/bin/env python3
"""What a look back did, beside the words that had just been said: is what the person heard still true?
    python3 -B lookedback.py RUN…      (from ~/lamp-camera; local only, prints the lamp's words)
"""
import sys,json,gzip,os
def rows(run):
    p=run+'/bus.jsonl'
    f=gzip.open(p+'.gz','rt') if not os.path.exists(p) else open(p)
    for l in f:
        h=l[:70]
        if '"mind/decision"' in h or '"voice/line"' in h or '"hearing/line"' in h: yield json.loads(l)
n=dec=0
for run in sys.argv[1:]:
    words={};heard={};done={}
    for d in rows(run):
        b=d['b']
        if d['t']=='hearing/line' and b.get('final'): heard[b.get('line')]=b.get('words')
        elif d['t']=='voice/line': words.setdefault(str(b.get('ask')).split('-p')[0].rsplit('-s',1)[0],[]).append((b.get('text')or'').strip())
        elif d['t']=='mind/decision':
            if b.get('id') not in done: dec+=1
            back=[a for a in b.get('acts',[]) if a.get('looked_back')]
            if back: done[b['id']]=(b.get('cause_id') or b.get('cause'),back)
            else: done.setdefault(b['id'],None)
    for i,v in done.items():
        if not v: continue
        n+=1; print(run,'|',(heard.get(v[0]) or str(v[0]))[:90],'|',' '.join(words.get(i,['(nothing said)']))[:170],'|',[(a.get('verb'),str(a.get('setting'))[:50]) for a in v[1]])
print('look backs that did something:',n,'of',dec,'decisions')
