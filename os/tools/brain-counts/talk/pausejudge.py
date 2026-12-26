"""How long the judge "have they finished?" takes: from asked to its answer, per run. And the time from the last word to the ask. usage: pausejudge.py RUN…"""
import json,sys,statistics as st
def q(v,p): v=sorted(v); return v[min(len(v)-1,int(len(v)*p))] if v else None
for run in sys.argv[1:]:
    asked={}; took=[]; ans={'yes':0,'no':0,'not_known':0}; pause={}; toask=[]; end=[]
    for l in open(f'{run}/bus.jsonl',errors='replace'):
        h=l[:70]
        if '"call/pause"' in h:
            d=json.loads(l); b=d['b']; ln=b.get('line'); f=b.get('finished')
            if f=='asked':
                asked[ln]=d['at']
                if ln in pause: toask.append(d['at']-pause[ln])
            elif ln in asked and f in ans: took.append(d['at']-asked.pop(ln)); ans[f]+=1
        elif '"hearing/turn"' in h:
            d=json.loads(l); b=d['b']; ln=b.get('line')
            if b.get('state')=='pausing': pause.setdefault(ln,d['at'])
            elif b.get('state') in('resumed','speaking','goes_on'): pause.pop(ln,None)
            elif b.get('state')=='ended' and ln in pause: end.append(d['at']-pause.pop(ln))
    print(f"{run:14s} asked {len(took):3d} · answer after {q(took,.5)} ms in the middle, {q(took,.9)} nine of ten · {ans} · from the pause to the ask {q(toask,.5)} ms · from the pause to the end {q(end,.5)} ms, nine of ten {q(end,.9)}")
