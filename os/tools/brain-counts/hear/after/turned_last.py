#!/usr/bin/env python3
"""turned_last.py RUN…: lines where the last "who is it said to?" answered otherwise than the one before, beside what was played. RUN = a list's folder (cases, bus, run.json) with RUN.journal beside it. -v prints the words (our own played lines)."""
import re,sys,os,json,gzip,statistics as st,collections,datetime as D
o=lambda p: gzip.open(p+'.gz','rt') if os.path.exists(p+'.gz') else open(p)
v='-v' in sys.argv; T=collections.Counter()
for R in [a for a in sys.argv[1:] if a!='-v']:
    try:
        J=[l for l in o(R+'.journal')] if os.path.isfile(R+'.journal') or os.path.exists(R+'.journal.gz') else []
        C=[json.loads(l) for l in o(R+'/cases.jsonl')]; A=collections.defaultdict(list); W={};S={};Vd={};off=[]
        for l in J:
            q=re.search(r'-line-(\d+) was said to: (\w+) \(',l)
            if q: A[q[1]].append(q[2])
        for l in o(R+'/bus.jsonl'):
            if '"hearing/line"' not in l[:120] and '"call/' not in l[:120]: continue
            x=json.loads(l); b=x['b'] if isinstance(x.get('b'),dict) else {}
            if x['t'].startswith('call/') and b.get('at_us'): off.append(x['at']-b['at_us']/1e3)
            n=str(b.get('line','')).split('-line-')[-1]
            if x['t']=='hearing/line': S.setdefault(n,x['at']); W[n]=b.get('words') or W.get(n,'')
            if x['t']=='call/verdict' and b.get('settled'): Vd[n]=((b.get('called')or{}).get('open'),(b.get('called')or{}).get('why'))
        of=json.load(open(R+'/run.json')).get('offset_ms',0)
    except Exception as e: print('SKIP',os.path.basename(R),type(e).__name__,e); continue
    T['lists']+=1
    for n,a in A.items():
        T['lines asked about']+=1; T['questions']+=len(a)
        if len(a)<2: continue
        T['asked twice and more']+=1
        if a[-1]==a[-2]: 
            T['last two alike: '+a[-1]]+=1; continue
        T['turned at the last, to '+a[-1]]+=1
        c=[c for c in C for q in (c.get('said')or[]) if n in S and q.get('from') and q['from']-500<=S[n]-of<=(q.get('to')or q['from'])+2500]
        if v: print(os.path.basename(R),n,''.join(x[0] for x in a),Vd.get(n),'|',W.get(n,'')[:170],'| CASE',[(x.get('id'),x.get('want')) for x in c[:1]],[q['words'][:120] for q in (c[0].get('said')or[]) if q.get('words')][:2] if c else '')
for k,n in T.items(): print('%6d %s'%(n,k))
