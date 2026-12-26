"""Today's page as memory tells it (memory/today): how many rows, from when, how many say the same again, and does each note of the thinking stand on it, once, soon after.
usage (from the folder of the runs): python3 -B -I todaypage.py RUN…   (numbers only; -v prints rows: local only)"""
import json,re,sys,collections,difflib
runs=[a for a in sys.argv[1:] if not a.startswith('-')]; V='-v' in sys.argv
norm=lambda s:re.sub(r'\b\d{1,2}:\d\d ?(am|pm)?\b','',re.sub(r'[^a-z0-9: ]','',s.lower())).strip()
for run in runs:
    P=[];N=[]
    for l in open(run+'/bus.jsonl'):
        h=l[:140]
        if '"memory/today"' in h: r=json.loads(l); P.append((r['at'],r['b']['text']))
        elif '"thought/step"' in h:
            r=json.loads(l)
            for a in r['b'].get('actions',[]):
                if a.get('kind')=='note' and a.get('what'): N.append((r['at'],a['what']))
    if not P: print(run,'no page told'); continue
    def rows(t): return [l.strip()[2:] for l in t.split('\n') if l.strip().startswith('- ')]
    first,last=rows(P[0][1]),rows(P[-1][1])
    def same(R):
        seen=[];n=0
        for x in R:
            k=norm(x[6:]) if re.match(r'\d\d:\d\d ',x) else norm(x)
            if any(difflib.SequenceMatcher(None,k,s).ratio()>.8 for s in seen): n+=1
            else: seen.append(k)
        return n
    t=[x[:5] for x in last if re.match(r'\d\d:\d\d ',x)]
    ok=0;late=[];miss=0;twice=0
    for at,w in N:
        hit=[p for p in P if p[0]>=at-200 and any(norm(w)[:60] in norm(x) for x in rows(p[1]))]
        if not hit: miss+=1; continue
        ok+=1; late.append(hit[0][0]-at)
    late.sort()
    print(f"{run:16} pages told {len(P):3} · rows {len(last)} · {len(P[-1][1].encode())} bytes · first row {t[0] if t else '-'} last {t[-1] if t else '-'} · say the same again {same(last)} ({round(100*same(last)/max(1,len(last)))} in 100) · notes of the thinking {len(N)}: on the page {ok}, missing {miss}, after {round(late[len(late)//2]/1000,1) if late else '-'} s in the middle")
    if V:
        for x in last: print('      ',x[:150])
