import json,sys,statistics
# gaps between two pieces the lamp says for one look-up: from voice/state (speaking -> not speaking -> speaking)
tot=[];cov=[]
for run in sys.argv[1:]:
    rows=[]
    for l in open(f'{run}/bus.jsonl'):
        h=l[:140]
        if any(t in h for t in ('"voice/state"','"act/request"','"search/ask/done"','"search/ask"','"hearing/line"')): rows.append(json.loads(l))
    dones=[r['at'] for r in rows if r['t']=='search/ask/done']
    starts=[r['at'] for r in rows if r['t']=='search/ask']
    st=[(r['at'],r['b'].get('state')) for r in rows if r['t']=='voice/state']
    asks=[r['at'] for r in rows if r['t']=='act/request' and (r['b'].get('action') or {}).get('kind')=='light' and 'circle' in json.dumps(r['b'])]
    # spans of speaking
    sp=[];on=None
    for a,s in st:
        if s=='speaking':
            if on is None: on=a
            last=a
        else:
            if on is not None: sp.append((on,a)); on=None
    if on is not None: sp.append((on,last))
    print(run,'look-ups',len(dones),'(asked',len(starts),')')
    for d in dones:
        prev=[x for x in sp if x[0]<=d]; nxt=[x for x in sp if x[0]>d]
        if not nxt: print('   nothing after'); continue
        p=prev[-1] if prev and d-prev[-1][1]<25000 else None
        n=nxt[0]
        lines=[r['at'] for r in rows if r['t']=='hearing/line' and r['b'].get('final') and r['at']<n[0]]
        t0=max(p[1] if p else 0, lines[-1] if lines else 0)
        gap=(n[0]-t0)/1000
        u=0;end=t0
        for a in asks:
            if a<t0-1000 or a>n[0]: continue
            s=max(a,end); e=min(a+1000,n[0])
            if e>s: u+=e-s; end=e
        states=[];
        for a,s in st:
            if t0<=a<=n[0] and (not states or states[-1]!=s): states.append(s)
        print(f'   silent {gap:5.1f} s ({"after its own words" if p and t0==p[1] else "after the person"}), point goes round {u/1000:4.1f} s; search over {(d-t0)/1000:5.1f} s into it; {states}')
        tot.append(gap);cov.append(u/1000)
if tot: print('middle gap',round(statistics.median(tot),1),'share with the point',round(sum(cov)/sum(tot),2))
