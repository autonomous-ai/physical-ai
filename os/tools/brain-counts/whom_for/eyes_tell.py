"""Whom a line was taken for, and whether the eyes knew who said it, over a day's record.

    python3 eyes_tell.py BUS.jsonl.gz UNTIL      UNTIL as 2026-12-28T18:15, before any list is played

`turned` is the list's own `faced`: somebody was turned to the lamp as it was said, not surely the one
who spoke. Whom a line was for is the lamp's own verdict, not the truth. Prints counts, no words.
"""
import collections
import datetime
import json
import re
import shlex
import subprocess
import sys

H={};J={};END=datetime.datetime.fromisoformat(sys.argv[2]).timestamp()*1000
p=subprocess.Popen("gzip -dc "+shlex.quote(sys.argv[1])+" | LC_ALL=C grep -E '\"kind\": ?\"(heard|judged)\"'",shell=True,stdout=subprocess.PIPE,text=True)
for l in p.stdout:
    r=json.loads(l)
    if r['at']>END: continue
    h=(r.get('b') or {}).get('happened')
    if not isinstance(h,dict): continue
    for e in h.get('entries',[]):
        if e['kind']=='heard': H[e['ref']]=e
        elif e['kind']=='judged': J[e['ref']]=e
seen=lambda h:'face' if h.get('face') else {'nobody_in_view':'nobody in view said it','not_looked':'eyes didn\'t look'}.get(h.get('seen_by'),'can\'t tell')
T=collections.defaultdict(collections.Counter);F=collections.Counter()
for r,e in H.items():
    h=e['heard']; j=J.get(r) or {}; v=j.get('judged') or {}
    if not h.get('words'): continue
    if v.get('open'):
        g=v['why']
        if g=='name': g='name, written too' if re.search(r'(?i)\b(lamp|lam)\b',h['words']) else 'name, by the sound alone'
    else: g=str(j.get('said_to'))
    T[g][seen(h)]+=1
    if h.get('face'): F[(g,'turned' if h['faced'] else 'not')]+=1
for g,c in sorted(T.items(),key=lambda x:-sum(x[1].values())): print(g,sum(c.values()),dict(c))
print(dict(F))
