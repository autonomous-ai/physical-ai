import json,sys,collections
R=[dict(r,f=f) for f in sys.argv[1:] for r in json.load(open(f))]
for sc in ("alone","busy"):
    for s in ("old","fact","rest","both"):
        q=[r for r in R if (r["scene"],r["side"])==(sc,s) and "failed" not in r]
        if not q: continue
        S=[x for r in q for x in r["steps"]]; own=[]; gaps=[]; row=[]
        for r in q:
            gap=best=0; prev=None; same=bestrow=0
            for x in r["steps"]:
                a=[f"{k} {w}" for k,w in x["acts"]]; own+=a
                gap=0 if a else gap+1; best=max(best,gap)
                same=same+1 if a and a==prev else (1 if a else 0); prev=a; bestrow=max(bestrow,same)
            gaps.append(best*3); row.append(bestrow)
        m=len(S)*3/60; talk=[w for w in own if w.startswith("talk")]
        print(f"{sc:5} {s:5} runs {len(q)} · {m:.1f} min · steps with an act {sum(bool(x['acts']) for x in S)} · acts a minute {len(own)/m:.1f} · different {len(set(own))} · same act in a row, most per run {row} · longest with none, s {gaps} · talk {len(talk)}, a minute {len(talk)/m:.2f} · thoughts different {sum(len({x['thought'] for x in r['steps']}) for r in q)}")
        print("        ",collections.Counter(own).most_common(10))
        for w in talk[:6]: print("         ",w[:110])
