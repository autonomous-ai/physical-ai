#!/usr/bin/env python3
# earlytimer.py RUN...: remarks of the thinking about a timer: said while the timer still ran (too early), or after it had been told (twice)?
import json,os,re,sys,time
T=lambda ms:time.strftime('%H:%M:%S',time.localtime(ms/1000))
tot={'remarks about a timer':0,'before it rang':0,'after it was told':0}
w=lambda s:set(re.findall(r'[a-z]{3,}',(s or '').lower()))-{'timer','timers','the','your','done','set','for','reminder','minute','minutes','second','seconds','and','his','her','their','that','now'}
for r in sys.argv[1:]:
    items={};rang={};steps={}
    for l in open(os.path.expanduser('~/lamp-camera/'+r+'/bus.jsonl'),errors='replace'):
        h=l[:150]
        if '"world/state"' in h:
            x=json.loads(l)
            for i in (((x['b'].get('self') or {}).get('timers') or {}).get('items') or []): items[i['id']]=(i.get('text') or '',i.get('due_unix_ms'),x['at'])
        elif '"act/request"' in h:
            x=json.loads(l); b=x['b']
            if b.get('from')=='talk' and str(b.get('id')).startswith('due-'):
                rang.setdefault(int(b['id'].split('-')[2]),x['at'])
            if b.get('from')=='thought' and (b.get('action') or {}).get('kind')=='talk':
                steps[b['id']]=x['at']
        elif '"thought/step"' in h:
            x=json.loads(l)
            for a in x['b'].get('actions') or []:
                g=str(a.get('what') or '')
                if a.get('kind')=='talk' and re.search(r'timer|alarm|remind',g,re.I):
                    tot['remarks about a timer']+=1
                    m=[(k,v) for k,v in items.items() if w(v[0])&w(g)]
                    s='?'
                    for k,v in m:
                        if k in rang and rang[k]<=x['at']: s=f'after it was told ({(x["at"]-rang[k])/1000:.0f} s)'; tot['after it was told']+=1; break
                        if v[1] and x['at']<v[1] and re.search(r'done|off|up|ready|finish|over',g,re.I): s=f'BEFORE it rang ({(v[1]-x["at"])/1000:.0f} s early)'; tot['before it rang']+=1; break
                    print(r,T(x['at']),s,'|',g[:90])
print(tot)
