#!/usr/bin/env python3
"""A list's second sentences: how late does their line begin, how many of their first words are missing, how often is "are they done?" answered no, and when is the line over? By kind. Numbers; the words are the list's own.
    late_and_cut.py RUN…"""
import sys,os,json,gzip,re,difflib,collections,statistics as st
op=lambda p: gzip.open(p+'.gz','rt') if os.path.exists(p+'.gz') else open(p); w=lambda t: re.findall(r"[a-z']+",t.lower())
K=collections.defaultdict(list)
for r in sys.argv[1:]:
    r=os.path.expanduser(r); S={};F={};N=collections.defaultdict(list);V={};off=[];P=[]; EN={}; T=[]
    for l in op(r+'/bus.jsonl'):
        h=l[:70]
        if not any(t in h for t in('"hearing/line"','"hearing/turn"','"call/','"speaker/played"','"voice/line"')): continue
        x=json.loads(l);b=x['b'];t=x['t']
        if t=='hearing/line':
            if b.get('start_us') is not None: S.setdefault(b['line'],b['start_us']/1e3)
            if (b.get('words')or'').strip(): F[b['line']]=b['words']
        elif t=='hearing/turn' and b.get('state')=='ended': EN.setdefault(b['line'],x['at'])
        elif t=='call/pause': N[b['line']].append((x['at'],b.get('finished')))
        elif t=='call/verdict' and b.get('settled'): V[b['line']]=bool((b.get('called')or{}).get('open'))
        elif t=='voice/line' and b.get('by')=='lamp': T.append((x['at'],w(b.get('text') or '')))
        elif t=='speaker/played' and (b.get('level')or 0)>.001: P.append((b['start_us']/1e3,b['end_us']/1e3))
        if t.startswith('call/') and b.get('at_us'): off.append(x['at']-b['at_us']/1e3)
    o=st.median(off)
    for c in map(json.loads,op(r+'/cases.jsonl')):
        s=[q for q in c['said'] if q.get('to')]
        if not s: continue
        q=s[-1]; a,z=q['from'],q['to']; over=sum(max(0,min(e+o,z)-max(b+o,a)) for b,e in P)/1e3
        sh={n:min(z,EN.get(n,1e18))-max(a,g+o) for n,g in S.items()}; n=max(sh,key=sh.get) if sh else None
        if n is None or sh[n]<=0: K[('over its voice' if over>.3 else 'quiet')].append(None); print(c['id'],'no line'); continue
        want,got=w(q['words']),w(F.get(n,'')); m=[x for x in difflib.SequenceMatcher(None,want,got,False).get_matching_blocks() if x.size]; miss=m[0].a if m else len(want)
        fr=got[:m[0].b] if m else got; said={y for at,ws in T if a-40000<at<z+4000 for y in ws}; own=sum(y in said for y in fr); no=sum(1 for _,f in N[n] if f=='no'); K[('over its voice' if over>.3 else 'quiet')].append((round((S[n]+o-a)/1e3,2),miss,no,round((EN.get(n,0)-z)/1e3,1),len(fr),own))
        print(f"{c['id']:18} {'OVER ' if over>.3 else 'quiet'} {over:.1f} s of it | line begins {(S[n]+o-a)/1e3:+.2f} | first words missing {miss} of {len(want)} | in front {len(fr)}, the lamp's own {own} | no x{no} | over {(EN.get(n,0)-z)/1e3:.1f} | {V.get(n)} | {' '.join(want)} => {' '.join(got)}"[:240])
for k,g in K.items():
    h=[x for x in g if x]; m=lambda i:st.median(x[i] for x in h); print(f"{k}: {len(g)}, without a line {len(g)-len(h)} | begins {m(0):.2f} s late | first word missing in {sum(x[1]>0 for x in h)} | over after {m(3):.1f} s | words in front of theirs in {sum(x[4]>0 for x in h)}, all of them words the lamp had just said in {sum(x[4]>0 and x[5]==x[4] for x in h)}")
    for t,f in(('first word there',lambda x:x[1]==0),('missing',lambda x:x[1]>0)):
        y=[x for x in h if f(x)]; 
        if y: print(f"    {t}: {len(y)}, 'no' at least once {sum(x[2]>0 for x in y)}, over after {st.median(x[3] for x in y):.1f} s, longest {max(x[3] for x in y)}")
for k,g in K.items():   # from 2 January, 6:50 on (Hearing 8293888768, PM 8293853817): a first word misread, with another in its place, isn't a beginning lost
    h=[x for x in g if x]; mis=sum(x[1]==1 and x[4]>0 for x in h); lost=sum(x[1]>0 for x in h)-mis
    print(f"{k}: a beginning lost {lost}, or no line {len(g)-len(h)}: {lost+len(g)-len(h)} of {len(g)} | only the first word misread {mis}")
