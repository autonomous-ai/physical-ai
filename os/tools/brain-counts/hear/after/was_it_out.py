#!/usr/bin/env python3
"""was_it_out.py DAY [-v]: of a day's clear lines that the better reader was asked for and no reader gave words to: was the net out, or one connection bad? For each: from its being given up to the next reading of any line that came back, and from the last one before. Numbers alone, no words."""
import json,base64,gzip,os,sys,statistics as st,datetime as D
R=sys.argv[1]; L={}
def rows(t):
    p=f'{R}/{t}.jsonl'; f=open(p) if os.path.exists(p) else gzip.open(p+'.gz','rt')
    for l in f:
        m=json.loads(l)
        if 'payload_b64' in m: yield m['header'],json.loads(base64.b64decode(m['payload_b64']))
for h,b in rows('hearing_line'):
    y=L.setdefault(b['line'],{'s':{},'read':None,'a':h['at_unix_ms']}); y['s'].update(b.get('sound') or {})
    if (b.get('words') or '').strip() and y['read'] is None: y['read']=h['at_unix_ms']
    if b.get('words_unknown') and 'gone' not in y: y['gone']=h['at_unix_ms']
    y['start']=h['at_unix_ms']-(h['at_us']-b['start_us'])/1e3 if b.get('start_us') else h['at_unix_ms']
good=sorted(y['read'] for y in L.values() if y['read'])
U=sorted(((y['gone'],y) for y in L.values() if y.get('gone') and not y['read'] and y['s'].get('heard_by')=='nova' and (y['s'].get('for_ms') or 0)>=1000 and (y['s'].get('sure') or 0)>=90),key=lambda x:x[0])
import bisect
n5=n15=dur=0; A=[]; B=[]; sp=None; spells={}
for z,y in U:
    i=bisect.bisect(good,z); nx=(good[i]-z)/1e3 if i<len(good) else None; pr=(z-good[i-1])/1e3 if i else None
    e=y['start']+(y['s'].get('for_ms') or 0); w=sum(e<g<=z for g in good)
    near=(nx is not None and nx<=5) or (pr is not None and pr<=5)
    n5+=near; dur+=w>0; A.append(nx); B.append(pr)
    if sp is None or z-sp>120000: k=z
    sp=z; spells.setdefault(k,[]).append((near,w>0))
    if '-v' in sys.argv: print(D.datetime.fromtimestamp(z/1e3).strftime('%H:%M:%S'),f"waited {(z-e)/1e3:5.1f} s · next reading {nx and round(nx,1)} s · last before {pr and round(pr,1)} s · readings of other lines while it waited {w}")
print(f'{len(U)} clear lines without words, {len(spells)} spells; a good reading within 5 s before or after {n5}; one came back while it waited {dur}; next reading: middle {st.median(A):.1f} s, longest {max(A):.0f} s; spells with one within 5 s {sum(any(a for a,_ in v) for v in spells.values())}')
