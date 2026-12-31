"""world_and_ear.py HOUR…   Is what the ear wrote down in the one state too, with its last words and how soon? And which of its facts are not there at all? From the record alone; no words printed."""
import sys,os,collections,re,statistics as st
from who_was_it_for import rows
norm=lambda s:re.findall(r"[a-z0-9']+",(s or '').lower())
def leaves(v,p=''):
    if isinstance(v,dict):
        for k,x in v.items(): yield from leaves(x,p+'.'+k if p else k)
    elif v is not None and v!=[] : yield p
def q(v,f): v=sorted(v); return v[min(len(v)-1,int(f*len(v)))] if v else None
for d in sys.argv[1:]:
    B=os.path.expanduser(d)+'/bus/'; ear=collections.defaultdict(list); f=collections.Counter(); m=0
    for h,b in rows(B+'hearing_line.jsonl.gz'):
        m+=1; f.update(set(leaves(b)))
        if b.get('final'): ear[b['line']].append((h['at_us'],b.get('words') or ''))
    V={}
    for h,b in rows(B+'call_verdict.jsonl.gz'):
        if b.get('settled'): V[b['line']]=(h['at_us'],bool(b['called'].get('open')),b.get('said_to'))
    W=collections.defaultdict(list); J={}; hf=collections.Counter(); seen=set()
    for h,b in rows(B+'world_state.jsonl.gz'):
        for e in b['happened']['entries']:
            if e['kind']=='heard':
                r,w=e.get('ref'),e['heard'].get('words')
                if not W[r] or W[r][-1][1]!=w: W[r].append((h['at_us'],w,e['n']))
                if e['n'] not in seen: seen.add(e['n']); hf.update(set(leaves(e['heard'])))
            elif e['kind']=='judged': J[e.get('ref')]=(h['at_us'],e['judged'].get('open'),e.get('said_to'))
    withw={l:x for l,x in ear.items() if norm(x[-1][1])}
    late=[(W[l][0][0]-next(a for a,w in x if norm(w)))/1e3 for l,x in withw.items() if W.get(l)]
    last=[l for l,x in withw.items() if W.get(l) and norm(W[l][-1][1])!=norm(x[-1][1])]
    changed=[l for l,x in withw.items() if len({tuple(norm(w)) for _,w in x if norm(w)})>1]
    over=[l for l in withw if len({tuple(norm(w)) for _,w,_ in W.get(l,[]) if norm(w)})>1]; same=[l for l in over if len({n for _,_,n in W[l]})==1]
    lag=[(W[l][-1][0]-withw[l][-1][0])/1e3 for l in over if l not in last]
    print(f"\n## {os.path.basename(d.rstrip('/'))}: messages {m}, lines with a last word {len(ear)}, with words {len(withw)}")
    print('not in the state',sum(not W.get(l) for l in withw),'| other last words in the state',len(last),'| words changed after they were first final',len(changed),'| changed in the state',len(over),'of these with no new number',len(same))
    print('ms from the ear to the state: middle',round(q(late,.5)),'nine in ten',round(q(late,.9)),'most',round(max(late)),'| for the better words',[round(q(lag,x)) for x in(.5,.9)] if lag else None)
    print('verdicts settled',len(V),'not in the state',sum(l not in J for l in V),'open otherwise',sum(l in J and bool(J[l][1])!=V[l][1] for l in V),'said_to otherwise',sum(l in J and J[l][2]!=V[l][2] for l in V))
    print('fields of hearing/line',dict(f)); print('fields of heard',dict(hf),'of',len(seen))
