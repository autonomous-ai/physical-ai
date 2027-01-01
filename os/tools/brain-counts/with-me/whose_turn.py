#!/usr/bin/env python3
"""How many of the body's turns with somebody there are a move that a thought asked for, and how still would it stand without those? `how_still.py`'s count, parted by `act/request` and
`act/progress`: a turn is a thought's from that move's start until 3 s behind its end. No model, no word.

    python3 -B whose_turn.py BUS...       BUS as there, with act_request and act_progress beside it"""
import bisect, collections, math, pathlib, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import how_still as H  # noqa: E402

for f in map(pathlib.Path, sys.argv[1:]):
    h = f.parent.name
    here=[(a,(w.get("people_in_view") or 0)>0 or (w.get("here") or {}).get("someone") is True) for a,w in H.rows(f/'world_state.jsonl.gz',1)]
    J=[(a,[math.degrees(x) for x in j['position']]) for a,j in H.rows(f/'body_joint_states.jsonl.gz',.5)]
    R={}; mine=[]
    for a,r in H.rows(f/'act_request.jsonl.gz',0):
        if r.get('from')=='thought' and (r.get('action') or {}).get('kind') in('act','body','look'): R[r.get('id')]=a
    st=collections.defaultdict(list)
    for a,p in H.rows(f/'act_progress.jsonl.gz',0):
        if p.get('id') in R: st[p['id']].append((a,p.get('status')))
    for i,v in st.items():
        s=[a for a,x in v if x=='started']; 
        if s: mine.append((min(s),max(a for a,_ in v)+3))
    mine.sort(); print(h,'moves of a thought begun',len(mine),'seconds under them',round(sum(b-a for a,b in mine)))
    inm=lambda t:any(a<=t<=b for a,b in mine)
    T=[a for a,_ in here]
    for deg in(3,20):
        for what,keep in(('all',lambda t:True),('without what a thought moved',lambda t:not inm(t))):
            ref=None;n=0;since=None;best=0;prev=None
            for t,v in J:
                i=bisect.bisect(T,t)-1
                if i<0 or not here[i][1] or(prev and t-prev>20): since=None;ref=None;prev=t;continue
                if since is None: since,ref=t,v
                elif max(abs(x-y) for x,y in zip(v,ref))>=deg:
                    ref=v
                    if keep(t): n+=1;best=max(best,t-since);since=t
                best=max(best,t-since);prev=t
            print('  ',deg,what,n,'longest',round(best/60,1))
