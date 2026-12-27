import json,sys
from steps import lines,answers
run,pat=sys.argv[1],sys.argv[2]
A=[a for a in answers(run) if pat in a['words'].lower()][0]
print({k:v for k,v in A.items() if k!='run'})
L=[json.loads(l) for l in lines(run) if l.strip().endswith('}')]
# unix of the judged moment
v=next(e for e in L if e['t']=='call/verdict' and e['b'].get('line')==A['line'] and e['b'].get('settled'))
off=v['at']*1000-v['b']['at_us']
t0=(A['last']+off)/1000; t1=(A['sound']+off)/1000+1500
skip={'world/state','camera/glimpse/done','ears/classes','gate/senses','eyes/light','schedule/due','memory/pages','consent/state','tasks/progress','room/presence','gate/hold','light/drawn','light/reached','air/state','light/state','speaker/volume','thought/step','act/now'}
last={}
for e in L:
    if t0-200<=e['at']<=t1 and e['t'] not in skip:
        b=json.dumps(e['b'],ensure_ascii=False)
        if e['t']=='speaker/played':
            k=(e['b'].get('of'),); 
            if last.get('p')==k and e['b'].get('level',0)<.02: continue
            last['p']=k
        print(f"{(e['at']-t0)/1000:6.2f} {e['t']:20} {b[:260]}")
