import sys,json,gzip,glob,os
from fair import rows
from steps import lines
def cases(run):
    for f in glob.glob(os.path.expanduser(f'~/lamp-camera/{run}/cases.jsonl*')):
        for l in (gzip.open(f,'rt') if f.endswith('gz') else open(f)): yield json.loads(l)
for run in sys.argv[1:]:
    E=[]
    for l in lines(run):
        if any(k in l for k in ('"voice/line"','"act/progress"','"mind/decision"','"tasks/request"','"robot/outcome"','"call/verdict"')):
            try:E.append(json.loads(l))
            except: pass
    # unix = at ; answers use boot clock -> offset
    v=next(e for e in E if e['t']=='call/verdict'); off=v['at']-v['b']['at_us']/1000
    C=list(cases(run)); ro=json.load(open(os.path.expanduser(f'~/lamp-camera/{run}/run.json')))['offset_ms']
    print('##',run)
    for ours,o,s,a in rows(run):
        if not ours or o: continue
        t=a['last']/1000+off
        c=min(C,key=lambda c:min(abs(x['to']+ro-t) for x in c['said'])); end=t+22000
        d=[]
        for e in E:
            b=e['b']
            if not t<=e['at']<=end: continue
            if e['t']=='act/progress' and b.get('status') in('done','failed','refused','stopped') and b.get('kind') not in('light','talk','feel','sound') : d.append(f"{b.get('what')}:{b['status']}{':'+str(b.get('why')) if b.get('why') else ''}")
            if e['t']=='mind/decision' and b.get('acts') and b.get('cause_id')==a['line']: d.append('acts '+','.join(x.get('verb','') for x in b['acts']))
            if e['t']=='voice/line' and b.get('source')!='heard' and b.get('answers')!=a['line'] and (b.get('source') not in('person',)): d.append(f"[later {b.get('source')}] "+(b.get('words') or b.get('text') or '')[:150])
        print(f"{a['words'][:60]} | WANT {c['want'][:110]} | {' ; '.join(d)[:420]}")
