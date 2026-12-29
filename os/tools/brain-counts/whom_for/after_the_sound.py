#!/usr/bin/env python3
"""A sound much like its name, and what came of the line: called or not, by what, was the name written, was it answered aloud? Counts and clocks, never a word.

    after_the_sound.py BUS.jsonl[.gz] YYYY-MM-DD HH:MM HH:MM [--clocks]      no model; some ten seconds a day; twice where the day has a hole

Topics: hearing/line, name/heard, call/verdict, voice/line. `sure` is 0.9 and more, `near` 0.6 to 0.89, in the line or up to 1.5 s before it.
Bar for a day among people (the PM on #13080, 29 Dec): answered, and the name written in no reading: 1 an hour. Such a line may still have been meant for it: --clocks says where to look.
Of the calls by the judge with no such sound nothing is said here."""
import collections,datetime,gzip,json,re,sys
args=[a for a in sys.argv[1:] if a!='--clocks'];f,day,a,b=args
ms=lambda c:datetime.datetime.fromisoformat(f'{day}T{c}:00+07:00').timestamp()*1000
A,B=ms(a),ms(b);T=re.compile(r'"(hearing/line|name/heard|call/verdict|voice/line)"');L={};V={};N=[];S=set();first=last=None
with (gzip.open if f.endswith('.gz') else open)(f,'rt') as rows:
    try:
        for l in rows:
            if not T.search(l[:160]): continue
            try: r=json.loads(l)
            except ValueError: continue
            if not A<=r['at']<=B+60000: continue
            t,x=r['t'],r['b']
            if t=='voice/line': S.add(x.get('answers'))
            elif t=='name/heard': N.append((r['at']-(x.get('ago_ms') or 0),x.get('score') or 0))
            elif t=='call/verdict':
                if x.get('settled') and x.get('line'): V[x['line']]=(r['at'],x)
            else:
                y=L.setdefault(x['line'],{'words':[],'last':None});y['words'].append(x.get('words') or '')
                if x.get('final'): y['last']=x
    except EOFError: pass        # one still being written
name=re.compile(r'\blamp\b',re.I);C=collections.Counter();clocks=[]
for k,y in L.items():
    if k not in V or not y['last']: continue
    at,v=V[k]
    if at>B: continue
    start=y['last']['start_us']/1000+at-v['at_us']/1000;end=start+((y['last'].get('sound') or {}).get('for_ms') or max(0,at-start))
    score=max((s for t,s in N if start-1500<=t<=end),default=0)
    if score<.6: continue
    c=v['called'];how=c.get('why') if c.get('open') else 'not called'
    row=('sure' if score>=.9 else 'near',how,'name written' if any(name.search(w) for w in y['words']) else 'other words' if any(y['words']) else 'no word','answered' if k in S else 'silent');C[row]+=1
    if row[2]!='name written' and row[3]=='answered': clocks.append((start,*row[:3],round(score,2)))
h=(B-A)/3.6e6;print(f'{day} {a}-{b}, {h:.2f} h');[print(f'  {n:4} ',' · '.join(k)) for k,n in sorted(C.items())]
for s in ('sure','near'): n=sum(c[1]==s for c in clocks);print(f'answered without the name, {s}: {n}, {n/h:.1f} an hour')
if '--clocks' in sys.argv: [print(datetime.datetime.fromtimestamp(t/1000).strftime('%H:%M:%S'),*r) for t,*r in sorted(clocks)]
