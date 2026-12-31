#!/usr/bin/env python3
"""A call spoken into others' talk: how often was `pai-mind` asked whose words are whose, what did it say, how long after the call, and what became of the line? By call/pause, call/verdict and pai-hear's journal; numbers and marks, no words.
    whose_words.py RUN LINE…   the last signs of each line's id;  s: from the end of the sure hearing"""
import sys,os,json,gzip,base64,re
run=os.path.expanduser(sys.argv[1])
def topic(t):
    p=f'{run}/lamp/{t}.jsonl'; f=gzip.open(p+'.gz','rt') if os.path.exists(p+'.gz') else open(p)
    for l in f:
        m=json.loads(l)
        if 'payload_b64' in m: yield m['header']['at_us'],json.loads(base64.b64decode(m['payload_b64']))
P=list(topic('call_pause')); V=list(topic('call_verdict')); H=list(topic('name_heard')); L=list(topic('hearing_line')); J=[l for l in gzip.open(run+'/journal.txt.gz','rt',errors='replace') if 'pai-hear' in l]
for n in sys.argv[2:]:
    me=lambda b:str(b.get('line','')).endswith('-'+n); a=[b['start_us'] for t,b in L if me(b) and b.get('start_us')]; e=[t for t,b in V if me(b) and b.get('settled')]
    if not a or not e: print(n,'not found'); continue
    h=max((x for x in H if a[0]-5e5<x[0]<e[-1]),key=lambda x:x[1].get('score') or 0,default=(a[0],{})); z=h[0]; s=lambda t:round((t-z)/1e6,1)
    print(f"line {n}: begins {s(a[0])}, sure {h[1].get('score',0):.2f} at 0, settled {s(e[-1])} s")
    for t,b in P:
        if me(b): print('   asked',s(t),'of what was said till',s(b['until_us']),b.get('finished'),*(f"{k}={b[k]}" for k in b if k not in('line','until_us','finished','at_us')))
    for l in J:
        if re.search('line-'+n+r'(?!\d)',l) and re.search('among others|whose words|cut out|theirs',l): print('   JOURNAL',l[7:15],re.sub(r'"[^"]*"','"…"',l.split(': ',1)[1])[:330].strip())
