"""Which act the talk asked for against the one wanted ("want": act NAME). usage: actright.py RUN…"""
import json,sys
for run in sys.argv[1:]:
    C=[json.loads(l) for l in open(f'{run}/cases.jsonl') if l.strip()]; ask=[]
    for l in open(f'{run}/bus.jsonl',errors='replace'):
        if '"act/request"' in l[:80]:
            d=json.loads(l); a=d['b'].get('action') or {}
            if d['b'].get('from') in('talk','thought') and a.get('kind') in('act','skill'): ask.append((d['at'],d['b']['from'],a.get('what')))
    ok=none=0; other=[]
    for c in C:
        s=c['said'][0]; w=c['want'].split()[-1]; r=[x for t,f,x in ask if s['from']<=t<=s['to']+16000 and f=='talk']
        if w in r: ok+=1
        elif not r: none+=1; other.append((w,'nothing'))
        else: other.append((w,r[0]))
    print(f'{run}: {len(C)} asked, right act {ok}, another {len(other)-none}, none {none} |',' · '.join(f'{a}→{b}' for a,b in other))
