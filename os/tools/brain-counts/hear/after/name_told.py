#!/usr/bin/env python3
"""name_told.py MARKS.tsv FOLDER LIST: for each marked line of LIST how sure the name's ear was within it (name/heard, highest), and where. Numbers only."""
import sys,json,gzip,os,re,csv
mk,fo,r=sys.argv[1:4]; M={m['line']:m for m in csv.DictReader(open(mk),delimiter='\t') if m['list']==r}
p=f'{fo}/{r}/bus.jsonl'; S={};E={};W={};N=[]
for l in (gzip.open(p+'.gz','rt') if os.path.exists(p+'.gz') else open(p)):
    h=l[:120]
    if '"hearing/line"' in h:
        x=json.loads(l); n=x['b']['line'].split('-line-')[-1]
        if n in M: S.setdefault(n,x['at']);E[n]=x['at'];W[n]=x['b'].get('words') or W.get(n,'')
    elif '"name/heard"' in h:
        x=json.loads(l);b=x['b']; N.append((x['at']-(b.get('ago_ms')or 0),b.get('score')or 0))
for n,m in M.items():
    if n not in S: continue
    k=[(s,round((a-S[n])/1e3,1)) for a,s in N if S[n]-3000<=a<=E[n]]
    b=max(k) if k else (0,0)
    w=bool(re.search(r"\b(hey|hi|hello|helen|pay|ken|ham)\b,? ?(ma'am|man|mate|lan|lynn|lamb|lance|loan)?\b",W[n].lower()))
    print('\t'.join(map(str,[r,n,m['answers'],m['a request to the lamp in it'],round(b[0],2),b[1],'misheard?' if w else ''])),W[n][-60:] if '-v' in sys.argv else '',sep='\t')
