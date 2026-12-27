import json,gzip,os,sys,glob
from steps import lines
run=sys.argv[1]; d=os.path.expanduser(f'~/lamp-camera/{run}/')
cs=[]
for f in glob.glob(d+'cases.jsonl*'):
    for l in (gzip.open(f,'rt') if f.endswith('gz') else open(f)): cs.append(json.loads(l))
ev=[]
for l in lines(run):
    if any(t in l[:70] for t in ('"voice/line"','"hearing/line"','"mind/decision"','"call/verdict"')):
        try: ev.append(json.loads(l))
        except Exception: pass
for i,c in enumerate(cs):
    s=c['said'][0]; e=c['said'][-1]; hi=cs[i+1]['said'][0]['from'] if i+1<len(cs) else e['to']+20000
    print('==',c['id'],'|',' // '.join(x['words'] for x in c['said']),'| want:',str({k:v for k,v in c.items() if k not in('said','id')})[:260])
    for x in ev:
        if s['from']<=x['at']<hi:
            b=x['b']
            if x['t']=='hearing/line' and b.get('final'): print('   heard:',(b.get('words') or '')[:120])
            if x['t']=='voice/line' and b.get('by')=='lamp': print(f"   lamp +{(x['at']-e['to'])/1e3:.1f}:",(b.get('text') or '')[:260],'CUT' if b.get('cut') else '',b.get('source'))
            if x['t']=='mind/decision' and b.get('acts'): print('   acts:',str([(a.get('verb'),a.get('actor')) for a in b['acts']])[:200])
