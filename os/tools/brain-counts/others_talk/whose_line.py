#!/usr/bin/env python3
"""`caller_by_voice.lines_of` names a line for each caller. Had that line begun when the caller ended? And if it hadn't: what became of the line that was open then? Numbers and marks.
    whose_line.py RUN…      beside at_their_last_word.py, an_ordinary_pause.py and caller_by_voice.py of c87100645b"""
import sys,os,json,collections
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))); import an_ordinary_pause as a, at_their_last_word as w, caller_by_voice as c
C=collections.Counter(); late=collections.Counter(); K=collections.Counter(); D=[]
for r in sys.argv[1:]:
    try: told=a.told_of(r); L=list(c.lines_of(r))
    except (OSError,ValueError,KeyError): continue
    S={}; off=[]; said=collections.defaultdict(list); end={}
    with c.opened(r,'bus.jsonl') as f:
        for l in f:
            if not any(t in l[:60] for t in('"hearing/','"call/')): continue
            x=json.loads(l); b=x['b']; at=x['at']*1000
            if x['t']=='hearing/line' and b.get('start_us'): S.setdefault(b['line'],b['start_us'])
            if x['t']=='hearing/turn' and b.get('state')=='ended': end.setdefault(b['line'],at)
            if x['t']=='call/pause' and b.get('until_us'): said[b['line']].append((b['until_us'],b.get('finished')))
            if x['t']=='call/verdict' and b.get('settled'): K[b['line'],r]=bool((b.get('called') or {}).get('open'))
            if x['t'].startswith('call/') and b.get('at_us'): off.append(at-b['at_us'])
    if not off: continue
    o=sorted(off)[(len(off)-1)//2]
    for l in L:
        e=l['last_us']; stay=l['others'] is not None and l['over'] is not None and l['over']>=w.OPEN_MS; never=stay and w.row_of(l)==w.ROWS[3]
        g='no pause' if never and l['others']>=w.PAUSE_MS and a.row_of(l,told)=='no pause' else 'other never asked' if never else 'the rest'
        after=S.get(l['line'],0)>e; C[g,after]+=1
        if after:
            own=[n for n,s in S.items() if s<e and end.get(n,1e18)-o>e-1e6 and n!=l['line']]; y=[n for n in own if any(abs(u-e)<7e5 and q=='yes' for u,q in said[n])]
            late[g,'its line: taken' if any(K.get((n,r)) for n in own) else 'its line: not taken' if own else 'no line open then','asked, "yes"' if y else 'asked' if any(abs(u-e)<7e5 for n in own for u,_ in said[n]) else 'not asked']+=1
for g in('no pause','other never asked','the rest'): print(g,'| lines',C[g,0]+C[g,1],'| begun only after the caller had ended',C[g,1])
for k,n in late.most_common(): print('  ',n,k)
