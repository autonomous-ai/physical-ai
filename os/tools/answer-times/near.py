import sys,json
from steps import lines,answers
run,pat,sec=sys.argv[1],sys.argv[2],float(sys.argv[3])
L=[]
for l in lines(run):
    if any(k in l for k in ('"voice/line"','"act/progress"','"act/request"','"act/ask','"mind/decision"','"tasks/','"schedule/','"hearing/line"','"call/verdict"','"skills/')):
        try:L.append(json.loads(l))
        except: pass
a=[a for a in answers(run) if pat in a['words'].lower()][0]
v=next(e for e in L if e['t']=='call/verdict'); t=a['last']/1000+v['at']-v['b']['at_us']/1000
p=None;f=set()
for e in L:
    if not t-1500<=e['at']<=t+sec*1000: continue
    b=e['b'];k=e['t'];s=json.dumps(b,ensure_ascii=False)
    if k=='hearing/line' and (not b.get('final') or b['line'] in f): continue
    if k=='hearing/line': f.add(b['line']); s=b.get('words')
    if k in('act/request','act/progress') and (b.get('kind') in('light','move','feel','sound') or (b.get('action') or {}).get('kind') in('light','move','feel','sound')): continue
    if k in('schedule/due','schedule/next','tasks/progress','call/verdict'):
        if s==p: continue
        if k!='schedule/next': continue
    print(f"{(e['at']-t)/1000:6.1f} {k:16} {str(s)[:330]}"); p=s
