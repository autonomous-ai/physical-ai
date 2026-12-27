"""The settings list, read from the bus: per case what was said, what changed (volume, light, pace, consents, wishes) and what the lamp said.
python3 -B setbus.py RUN...   (from ~/lamp-camera; packed runs through z.py). Local only: it prints my own lines and the lamp's words."""
import json,sys,os,re,datetime,collections
H=lambda ms: datetime.datetime.fromtimestamp(ms/1000).strftime('%M:%S')
for run in [a for a in sys.argv[1:] if not a.startswith('-')]:
    cases=[]
    for l in open(os.path.join(run,'cases.jsonl'),errors='replace'):
        i=re.search(r'"id": "([^"]+)"',l); s=re.search(r'"said": (\[.*?\]), "',l)
        if i and s:
            sd=json.loads(s.group(1)); cases.append((i.group(1),sd[0]['from'],' / '.join(x['words'] for x in sd)))
    ev=[]; prev={}
    for l in open(os.path.join(run,'bus.jsonl'),errors='replace'):
        h=l[:110]
        for t in ('speaker/volume','light/state','consent/state','act/progress','voice/line','mind/decision','voice/pace','robot/settings','settings/state'):
            if f'"{t}"' in h:
                e=json.loads(l); b=e['b']; at=e['at']
                if t=='speaker/volume': x=('volume',b.get('volume'))
                elif t=='light/state': x=('light',f"{b.get('colour')} {b.get('level')} {'on' if b.get('on') else 'off'}")
                elif t=='consent/state': x=('consent',' '.join(f"{k}={v.get('allowed')}" for k,v in b.items() if isinstance(v,dict)))
                elif t=='act/progress':
                    if b.get('status') in ('done','stopped') and b.get('kind') not in ('speech','move','feel'):
                        ev.append((at,'end',f"{b.get('kind')} {json.dumps(b.get('what'))[:60]} {b.get('status')} why={b.get('why')} effect={json.dumps(b.get('effect'))[:140] if b.get('effect') else None}"))
                    continue
                elif t=='voice/line': ev.append((at,'said',(b.get('text') or '')[:150]+(' [own]' if b.get('app') or b.get('own') else ''))); continue
                elif t=='mind/decision':
                    for a in b.get('acts') or []: ev.append((at,'call',f"{a.get('actor')} {a.get('verb')} {json.dumps(a.get('setting'))[:120]}"))
                    continue
                else: x=(t,json.dumps(b)[:160])
                if prev.get(x[0])!=x[1]:
                    if x[0] in prev: ev.append((at,x[0],f"{prev[x[0]]} -> {x[1]}"))
                    prev[x[0]]=x[1]
    ev.sort(key=lambda x:x[0])
    for n,(i,a,w) in enumerate(cases):
        end=cases[n+1][1] if n+1<len(cases) else a+10**7
        print(f'{i} {H(a)} | {w}'); seen=set()
        for at,k,x in ev:
            if a-500<=at<end and (k,x) not in seen:
                seen.add((k,x)); print(f'      {H(at)} {k:7} {x}')
