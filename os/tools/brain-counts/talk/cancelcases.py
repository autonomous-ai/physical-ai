"""For each spoken line of a run that asks to cancel or change a timer: what the lamp had standing at that moment (text, left, set how long ago, id), what was said just before, and what it called. usage: cancelcases.py RUN… [-j OUT.jsonl]"""
import json,sys,re
out=None; a=sys.argv[1:]
if '-j' in a: i=a.index('-j'); out=open(a[i+1],'w'); del a[i:i+2]
for run in a:
    cases=[json.loads(l) for l in open(f'{run}/cases.jsonl') if l.strip()]
    lines=[]                                     # (t0,t1,words,case)
    for c in cases:
        for s in (c.get('said') or []): lines.append((s['from'],s['to'],s['words'],c['id']))
    lines.sort()
    ev=[]
    for l in open(f'{run}/bus.jsonl',errors='replace'):
        t=l[:90]
        if any(k in t for k in ('"world/state"','"mind/decision"','"voice/line"','"hearing/line"')):
            d=json.loads(l); ev.append((d['at'],d['t'],d['b']))
    ev.sort(key=lambda x:x[0])
    for n,(f,t,w,cid) in enumerate(lines):
        if not re.search(r'cancel|get rid|stop the|never mind|forget the|not that one|leave the|take .* off|extra|more minute|another minute|make that|actually',w,re.I): continue
        stand=None
        for at,k,b in ev:
            if at>t: break
            if k=='world/state':
                it=(((b.get('self') or {}).get('timers') or {}).get('items')) or []
                stand=(at,it)
        near=[(at,k,b) for at,k,b in ev if t-40000<=at<=t+12000]
        before=[]
        for f2,t2,w2,c2 in lines[max(0,n-3):n]: before.append((round((f-t2)/1000),'they',w2))
        for at,k,b in near:
            if k=='voice/line' and at<f and b.get('text'): before.append((round((f-at)/1000),'lamp',b['text']))
        before.sort(key=lambda x:-x[0])
        did=[]
        for at,k,b in near:
            if k=='mind/decision' and at>=f:
                for x in (b.get('acts') or []):
                    if x.get('actor')=='schedule': did.append((x.get('verb'),x.get('setting')))
        heard=[b.get('words') for at,k,b in near if k=='hearing/line' and at>=f and b.get('final')]
        said=[b.get('text') for at,k,b in near if k=='voice/line' and at>=t]
        now=stand[0] if stand else t
        T=[{'id':x.get('id'),'kind':x.get('kind'),'text':x.get('text'),'left_s':round((x['due_unix_ms']-now)/1000) if x.get('due_unix_ms') else None,'set_ago_s':round((now-x['set_unix_ms'])/1000) if x.get('set_unix_ms') else None} for x in (stand[1] if stand else [])]
        r={'case':cid,'words':w,'heard':heard[:2],'standing':T,'before':before[-6:],'called':did,'said':said[:2]}
        if out: out.write(json.dumps(r,ensure_ascii=False)+'\n')
        else: print(json.dumps(r,ensure_ascii=False)[:1500]); print()
