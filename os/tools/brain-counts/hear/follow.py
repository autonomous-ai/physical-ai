"""One case message by message: the name's sound, its lines, the verdicts. follow.py RUN CASE"""
import json,os,gzip,sys
run,cid=sys.argv[1:3]; p=os.path.expanduser(f'~/lamp-camera/{run}/cases.jsonl')
for l in (open(p) if os.path.exists(p) else gzip.open(p+'.gz','rt')):
    c=json.loads(l)
    if c['id']!=cid: continue
    st=set(); s=[x for x in c['said'] if x.get('from')]; print([(x['words'],x['from']-s[0]['from'],x['to']-s[0]['from']) for x in s])
    for e in c['events']:
        b=e['b'] or {}; t=e['at']-s[0]['from']
        if e['t']=='name/heard': print('  ',t,'sound',b['hearing']//1000,round(b['score'],3))
        if e['t']=='hearing/line':
            if b['line'] not in st: st.add(b['line']); print('  ',t,'line',b['line'][-3:],'starts',b['start_us']//1000,b.get('opened'))
            if b.get('words') and ('amp' in b['words'] or b.get('final') or b.get('until_us')): print('  ',t,b['line'][-3:],'FINAL' if b.get('final') else 'pause' if b.get('until_us') else '',b.get('again') or '',b['words'][-90:],(b.get('sound') or {}).get('for_ms'),(b.get('sound') or {}).get('heard_by'),'before the name' if b.get('words_before_name') else '',b.get('name_in_line') or '')
        if e['t']=='call/verdict': print('  ',t,'verdict',b['line'][-3:],b['called'],b.get('kind') or '',b.get('settled') or '',b.get('said_to') or '',b.get('score'))
