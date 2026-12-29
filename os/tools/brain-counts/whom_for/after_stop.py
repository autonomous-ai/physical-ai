#!/usr/bin/env python3
"""After a stop: does the lamp stay quiet, and is what is said next answered? From a played list on a real lamp. Case ids, times and counts, never a word.

    after_stop.py RUN_FOLDER...      topics: stop/heard hearing/line voice/line voice/state

Only cases whose last played words are the stop (kind `stop`) and that the lamp heard: a stop/heard with `over.words` from their begin to 4 s behind it.
Quiet: once it has stopped speaking, `voice/state` says "speaking" no more until the next words are played. A voice/line behind a stop is no speech: it is written as an answer is over.
Next: the next case's first words are answered, by a voice/line that answers a line begun as they were played, or before the case is over. A last case has no next."""
import gzip,json,os,sys
def rows(d,n):
    p=os.path.join(d,n);f=gzip.open(p+'.gz','rt') if os.path.exists(p+'.gz') else open(p)
    return (json.loads(l) for l in f if l.strip() and (n!='bus.jsonl' or any(t in l[:200] for t in TOPICS)))
TOPICS=('"stop/heard"','"hearing/line"','"voice/line"','"voice/state"')
def look(d):
    cases=sorted(rows(d,'cases.jsonl'),key=lambda c:c['a']);stops=[];said=[];lines=[];speaks=[]
    for r in rows(d,'bus.jsonl'):
        b=r.get('b') or {};t=r['t'];at=r['at']
        if t=='stop/heard' and (b.get('over') or {}).get('words'): stops.append(at)
        elif t=='voice/line' and b.get('by')=='lamp' and b.get('answers'): said.append(b['answers'])
        elif t=='hearing/line' and b.get('line'): lines.append((at,b['line']))
        elif t=='voice/state':
            on=b.get('state')=='speaking'
            if not speaks or speaks[-1][1]!=on: speaks.append((at,on))
    for i,c in enumerate(cases):
        if c.get('kind')!='stop': continue
        w=c['said'][-1];heard=[s for s in stops if w['from']<=s<=w['to']+4000]
        if not heard: yield c['id'],None,None,None;continue
        s=heard[0];nxt=cases[i+1] if i+1<len(cases) else None;until=nxt['said'][0]['from'] if nxt else c['z']
        ended=next((at for at,on in speaks if not on and at>=w['from']-200),None)
        again=[(at-s)/1000 for at,on in speaks if on and ended and ended<at<until]
        ok=None
        if nxt:
            a,b=nxt['said'][0]['from']-500,nxt['said'][0]['to']+1500;mine={l for at,l in lines if a<=at<=b};ok=any(x in mine for x in said)
        yield c['id'],not again and bool(ended),ok,((until-s)/1000,again)
if __name__=='__main__':
    for d in sys.argv[1:]:
        R=list(look(d));H=[r for r in R if r[3]]
        for i,q,ok,x in H: print(f"  {i:12} quiet {'yes' if q else 'NO, speaks again after '+' '.join(f'{t:.1f}' for t in x[1])+' s'} · next answered {ok} · watched {x[0]:.1f} s")
        n=[r for r in H if r[2] is not None];print(f"{os.path.basename(d.rstrip('/'))}: {len(R)} stops played, {len(H)} heard · quiet behind it {sum(bool(r[1]) for r in H)} of {len(H)} · what's said next answered {sum(r[2] for r in n)} of {len(n)}")
