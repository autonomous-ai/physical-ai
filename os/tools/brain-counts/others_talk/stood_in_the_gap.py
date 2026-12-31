#!/usr/bin/env python3
"""Was a pause standing in the gap behind a sentence, whenever it began? `in_the_gap.py` asks whether one BEGAN from 0.2 s before to 0.4 s after the list's end of the sentence; the list's end is the file's, with its own silence behind the last word.
    stood_in_the_gap.py RUN…    in the same gaps: the last word of `hearing/turn` for that line by 0.45 s behind the end is `pausing` (or the line is over), and it was told so many s after the end
    stood_in_the_gap.py --test"""
import sys,os,json,statistics as st,collections
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
def stands(turns,end,within=450_000):
    """turns: [at_us, state] of one line in order. Whether it pauses as `within` is over, and when that was told."""
    last=None
    for at,state in turns:
        if at>end+within: break
        if state in('pausing','resumed','speaking','ended'): last=(at,state) if last is None or last[1]!=state else last
    return last[0]-end if last and last[1] in('pausing','ended') else None
if __name__=='__main__':
    if sys.argv[1:]==['--test']:
        assert stands([(0,'speaking'),(100,'pausing')],50)==50 and stands([(0,'speaking'),(100,'pausing'),(200,'resumed')],50) is None and stands([(0,'speaking')],50) is None and stands([(0,'speaking'),(900_000,'pausing')],50) is None; print('all as it should be'); sys.exit()
    import in_the_gap as g
    A=B=N=0; L=[]
    for r in map(os.path.expanduser,sys.argv[1:]):
        T=collections.defaultdict(list); offs=[]; starts={}
        with g.sound_of.opened(r,'bus.jsonl') as f:
            for l in f:
                if not any(t in l[:60] for t in('"hearing/turn"','"hearing/line"','"call/')): continue
                x=json.loads(l); b=x['b']
                if x['t']=='hearing/turn': T[b['line']].append((x['at']*1000,b['state']))
                elif x['t']=='hearing/line' and b.get('start_us'): starts[b['line']]=b['start_us']
                if x['t'].startswith('call/') and b.get('at_us'): offs.append(x['at']*1000-b['at_us'])
        off=st.median_low(offs); G=list(g.gaps_of(r)); a=sum(x['told'] for x in G); s=[]
        for x in G:
            line=next((n for n,v in starts.items() if v-2_000_000==x['since']),None); w=stands([(t-off,q) for t,q in T[line]],x['said']); s.append(w is not None)
            if w is not None: L.append(w/1e6)
        A+=a; B+=sum(s); N+=len(G); print(f"{os.path.basename(r)}: gaps {len(G)} | began near the end {a} | a pause stood {sum(s)} | neither {sum(not(v or x['told']) for v,x in zip(s,G))}")
    print(f'all: {N} | began near the end {A} | a pause stood {B} ({100*B//N} of 100) | told, from the list\'s end: middle {st.median(L):.2f} s')
