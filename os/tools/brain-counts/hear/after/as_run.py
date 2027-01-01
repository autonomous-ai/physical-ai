#!/usr/bin/env python3
"""as_run.py BUS_FOLDER[,MORE] OUT: a packed record of topics as one bus.jsonl in the form of a list's run (t, at, b), for the scripts that read those. at is the lamp's own clock."""
import sys,os,json,gzip,base64,glob
T=('hearing/line','call/verdict','name/heard','voice/line','mind/decision','world/state','speaker/played','call/open','call/pause','hearing/turn'); X=[]
for t in T:
    for p in sorted(g for d in sys.argv[1].split(',') for g in glob.glob(f"{d}/{t.replace('/','_')}.jsonl*")):
        for i,l in enumerate(gzip.open(p,'rt') if p.endswith('.gz') else open(p)):
            m=json.loads(l)
            if 'payload_b64' in m: X.append((m['header']['at_unix_ms'],t,base64.b64decode(m['payload_b64']).decode()))
X.sort(key=lambda x:x[0]); os.makedirs(sys.argv[2],mode=0o700,exist_ok=True)
with open(sys.argv[2]+'/bus.jsonl','w') as f:
    for a,t,b in X: f.write(f'{{"t": "{t}", "at": {a}, "b": {b.strip()}}}\n')
print(len(X))
