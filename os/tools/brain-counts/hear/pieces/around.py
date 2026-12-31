#!/usr/bin/env python3
"""around.py RUN CASE…  what the ear, the judge and the voice wrote around each case's lines, seconds from its last word."""
import json,gzip,base64,os,sys
run=os.path.expanduser(sys.argv[1]); op=lambda p: gzip.open(p+'.gz','rt') if os.path.exists(p+'.gz') else open(p)
off=json.load(open(run+'/run.json')).get('offset_ms') or 0
def topic(t):
    p=f'{run}/lamp/{t}.jsonl'
    if os.path.exists(p) or os.path.exists(p+'.gz'):
        for l in op(p):
            m=json.loads(l)
            if 'payload_b64' in m: yield m['header'],json.loads(base64.b64decode(m['payload_b64']))
for c in map(json.loads,op(run+'/cases.jsonl')):
    if c['id'] not in sys.argv[2:]: continue
    a=c['said'][0]['from']+off; z=c['said'][-1]['to']+off; print('##',c['id'],c['want'])
    for s in c['said']: print(f"   said {(s['from']+off-z)/1000:.1f} to {(s['to']+off-z)/1000:.1f} {s['voice']}: {s['words'][:90]}")
    for h,t,b in sorted(((h['at_unix_ms'],t,b) for t in('name_heard','hearing_line','call_verdict','voice_line') for h,b in topic(t)),key=lambda x:x[0]):
        if a-1000<h<z+20000 and not(t=='hearing_line' and not b.get('final')) and not(t=='call_verdict' and not b.get('settled')): print(f"  {(h-z)/1000:6.2f} {t:12}",json.dumps({k:v for k,v in b.items() if k in('line','words','called','score','text','cut','said_to','over','answers')},ensure_ascii=False)[:250])
