# jobs that waited for a person's answer: what they asked, whether it was said, whether an answer came
import json,sys,re,collections
for run in sys.argv[1:]:
    seen={}
    for l in open(run+'/bus.jsonl',errors='replace'):
        if '"tasks/progress"' not in l[:110]: continue
        e=json.loads(l)
        for t in (e['b'].get('tasks') or []):
            k=t.get('id') or t.get('ask'); s=seen.setdefault(k,{'st':[], 'w':set(),'asks':set()})
            if not s['st'] or s['st'][-1]!=t.get('status'): s['st'].append(t.get('status'))
            if t.get('waits_for'): s['w'].add(json.dumps(t['waits_for'])[:60])
            if t.get('asks'): s['asks'].add(json.dumps(t['asks'])[:40])
    for k,s in seen.items():
        if s['w'] or s['asks'] or any('wait' in str(x) for x in s['st']): print(run,k,s['st'],s['w'],len(s['asks']))
