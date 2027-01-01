#!/usr/bin/env python3
"""morning_lists.py RUN…: of a list with one sentence or more meant for the lamp in each case: was it taken (open and settled), and how long from its last word to the lamp's first sound that belongs to it? By list, with the lamp's loudness. Counts alone."""
import sys,os,json,gzip,re,statistics as st,bisect
op=lambda p: gzip.open(p+'.gz','rt') if os.path.exists(p+'.gz') else open(p)
for r in sys.argv[1:]:
    r=os.path.expanduser(r); S={};E={};V={};A={};B={};off=[]
    for l in op(r+'/bus.jsonl'):
        if not any(t in l[:70] for t in('"hearing/line"','"call/verdict"','"voice/line"','"speaker/played"')): continue
        x=json.loads(l);b=x['b'];t=x['t']
        if t=='hearing/line':
            if b.get('start_us') is not None:S.setdefault(b['line'],b['start_us']/1e3)
            E[b['line']]=x['at']
        elif t=='call/verdict':
            if b.get('at_us'): off.append(x['at']-b['at_us']/1e3)
            if b.get('settled'):V[b['line']]=bool((b.get('called')or{}).get('open'))
        elif t=='voice/line' and b.get('answers') and b.get('source') in('reply','exact'): A.setdefault(b['answers'],[]).append(b.get('ask'))
        elif t=='speaker/played' and (b.get('level')or 0)>.001 and b.get('of'): B.setdefault(b['of'],b['start_us']/1e3)
    o=st.median(off); R={}
    for c in map(json.loads,op(r+'/cases.jsonl')):
        w=c.get('want','')
        q=[x for x in c['said'] if x.get('to') and ('lamp' in x['words'].lower() or len(c['said'])==1)]
        if 'nothing to the second' in w: k='to a person'; q=c['said'][-1:]
        elif 'second one' in w: k='second one to the lamp'; q=c['said'][-1:]
        elif re.search(r'\blamp\b',' '.join(x['words'] for x in q),re.I): k='by name'; q=q[:1]
        else: k='without the name'; q=[x for x in c['said'] if x.get('to')][-1:] if not c.get('ours') else q
        if not q or not q[0].get('to'): continue
        a,z=q[0]['from'],q[0]['to']; L=[n for n,s in S.items() if s+o<z and E[n]>a+300]
        L=[n for n in L if a-800<S[n]+o<z] or L
        t=[n for n in L if V.get(n)]; f=[B[x]+o-z for n in t for x in A.get(n,[]) if x in B]
        R.setdefault(k,[]).append((bool(t),min(f)/1e3 if f else None,c['id']))
    print(os.path.basename(r))
    for k,g in R.items():
        f=[x[1] for x in g if x[1] is not None]; print(f"   {k}: {len(g)}, taken {sum(x[0] for x in g)}, with a voice {len(f)}"+(f", first sound middle {st.median(f):.1f} s, over 4 s {sum(x>4 for x in f)}" if f else ''),'| not taken:',[x[2] for x in g if not x[0]][:20])
