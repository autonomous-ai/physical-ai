# everything that matters in one case: lines, verdicts, decisions, voice, seconds from the case's beginning; python3 case.py RUN ID [topic,topic]
import json,sys,re
run,cid=sys.argv[1:3]; only=set(sys.argv[3].split(',')) if len(sys.argv)>3 else None
a=e=None
for l in open(run+'/cases.jsonl',errors='replace'):
    m=re.search(r'"id": "([^"]+)"',l)
    if m and m.group(1)==cid:
        a=int(re.search(r'"a": (\d+)',l).group(1)); e=int(re.search(r'"z": (\d+)',l).group(1)); break
T=only or {'hearing/line','call/verdict','mind/decision','voice/line','act/request','act/progress','voice/phrase','name/heard','stop/heard','robot/outcome','thought/step'}
last=None
for l in open(run+'/bus.jsonl',errors='replace'):
    m=re.match(r'\{"t": "([^"]+)", ?"at": (\d+)',l)
    if not m or m.group(1) not in T: continue
    at=int(m.group(2))
    if at<a-500 or at>e+500: continue
    b=json.loads(l)['b']; t=m.group(1); s=(at-a)/1000
    if t=='hearing/line': x='%s %s words=%r again=%s over_room=%s from %.1f to %.1f'%(b.get('line','')[-7:],'final' if b.get('final') else 'open',b.get('words'),b.get('again'),(b.get('sound') or {}).get('over_room_db'),((b.get('start_us') or 0)%10**10)/1e6,((b.get('until_us') or 0)%10**10)/1e6)
    elif t=='call/verdict': x='%s called=%s seems=%s settled=%s kind=%s said_to=%s'%(b.get('line','')[-7:],b.get('called'),b.get('seems_for_it'),b.get('settled'),b.get('kind'),b.get('said_to'))
    elif t=='mind/decision': x='%s for %s also=%s said=%s quiet=%s over=%s acts=%s'%(str(b.get('id'))[-12:],str(b.get('cause_id'))[-12:],[y[-7:] for y in b.get('also') or []],b.get('said'),b.get('quiet'),b.get('over'),[(y.get('actor'),y.get('verb')) for y in b.get('acts') or []])
    elif t=='voice/line': x='ask=%s answers=%s cut=%s heard=%s app=%s %r'%(str(b.get('ask'))[-14:],str(b.get('answers'))[-7:],b.get('cut'),b.get('heard'),b.get('app'),(b.get('text') or '')[:90])
    elif t=='act/request': x='%s from %s %s'%(str(b.get('id'))[-14:],b.get('from'),json.dumps(b.get('action'))[:110])
    elif t=='act/progress':
        if b.get('why') in('not_there',) : continue
        x='%s %s %s %s heard=%s'%(str(b.get('id'))[-14:],b.get('kind'),b.get('status'),b.get('why'),b.get('heard'))
    else: x=json.dumps(b)[:150]
    if x==last: continue
    last=x; print('%6.1f %-14s %s'%(s,t,x[:230]))
