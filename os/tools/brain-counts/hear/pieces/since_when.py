#!/usr/bin/env python3
"""Since when is the reader slow? (ten, 8258210133 on #13392.) Numbers alone.
    since_when.py lines FOLDER…     each line with words: from the speaker's last sound (`hearing/turn`) to the line's first words for good (`hearing/line`), by hour
    since_when.py journal FILE…     `pai-hear`'s journal: failed pieces and servers changed, by hour, with the first and last of each kind"""
import sys,os,re,json,gzip,base64,collections,statistics as st,datetime as D
def op(p):
    with open(p,'rb') as f: g=f.read(2)==b'\x1f\x8b'
    return (gzip.open if g else open)(p,'rt',errors='replace')
def topic(d,t):
    p=next((q for q in (f'{d}/{t}.jsonl',f'{d}/{t}.jsonl.gz',f'{d}/lamp/{t}.jsonl',f'{d}/lamp/{t}.jsonl.gz') if os.path.exists(q)),None)
    if p:
        for l in op(p):
            try: m=json.loads(l)
            except ValueError: continue
            if 'payload_b64' in m: yield m['header'],json.loads(base64.b64decode(m['payload_b64']))
q=lambda v,f:sorted(v)[min(len(v)-1,int(f*len(v)))]
if sys.argv[1]=='lines':
    G=collections.defaultdict(list); states=collections.Counter()
    for d in map(os.path.expanduser,sys.argv[2:]):
        end={}
        for h,b in topic(d,'hearing_turn'):
            states[b.get('state')]+=1
            if b.get('line') and b.get('state')=='pausing': end.setdefault(b['line'],[]).append(b['since_us'])
        seen=set()
        for h,b in topic(d,'hearing_line'):
            if not b.get('final') or not b.get('words') or b['line'] in seen or b['line'] not in end: continue
            seen.add(b['line']); e=[x for x in end[b['line']] if x<=h['at_us']]
            if e: G[D.datetime.fromtimestamp(h['at_unix_ms']/1000).strftime('%H')].append((h['at_us']-max(e))/1e6)
    print(dict(states))
    for k in sorted(G): v=G[k]; print(k,'h: lines',len(v),'middle %.2f · nine in ten %.2f · over 2 s: %d'%(st.median(v),q(v,.9),sum(x>2 for x in v)))
else:
    K={'piece failed':lambda l:"name's piece" in l and 'the reading failed' in l,'piece sent':lambda l:"name's piece" in l and ('the reading failed' in l or re.search(r'piece(, silent: \S+)?:? ?read, | read, (with|no word|the lamp)',l)),'nearer server failed':lambda l:'nearer server failed' in l,'other server':lambda l:re.search(r'its own address is asked|nearer server|asked again|new connection',l) and 'nearer server failed' not in l,'broke off':lambda l:'broke off' in l}
    C=collections.defaultdict(collections.Counter); F=collections.defaultdict(list); seen=set()
    for p in map(os.path.expanduser,sys.argv[2:]):
        for l in op(p):
            m=re.match(r'(\d{10})\.(\d+)',l); n=re.match(r'\w+ +(\d+) (\d\d:\d\d:\d\d)',l)
            if not (m or n) or 'pai-hear' not in l: continue
            t=D.datetime.fromtimestamp(int(m[1])).strftime('%d %H:%M:%S') if m else f'{int(n[1]):02d} {n[2]}'
            body=l.split('pai-hear[',1)[-1]
            if (t,body) in seen: continue
            seen.add((t,body))
            for k,f in K.items():
                if f(l): C[t[:5]][k]+=1; F[k].append((t,re.sub(r'"[^"]*"','"…"',body)[:150]))
    for h in sorted(C): print(h,dict(C[h]))
    for k,v in F.items(): v.sort(); print(k,len(v),'first',v[0],'last',v[-1][0])
