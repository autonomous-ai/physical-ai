import json,sys,re,os,collections
seen={}
for r in sys.argv[1:]:
    for l in open(r+'/bus.jsonl',errors='replace'):
        if '"tasks/progress"' not in l[:110]: continue
        for t in (json.loads(l)['b'].get('tasks') or []):
            seen[t.get('id') or t.get('ask')]=(r,t)
tot=len(seen); ref=[]
for k,(r,t) in seen.items():
    n=json.dumps(t.get('note') or t.get('result') or '')
    why='calendar/mail refused' if re.search(r"calendar|mail|inbox",n,re.I) and re.search(r"refus|isn.t linked|not linked|couldn.t",n,re.I) else ('timer/setting refused' if re.search(r"timer|remind|volume|setting|light",n,re.I) and re.search(r"refus|can.t|couldn.t|not (yours|mine)|isn.t mine",n,re.I) else ('other refusal' if re.search(r"refus|can.t|couldn.t|not allowed",n,re.I) else 'fine'))
    ref.append((why,r,t.get('status'),t.get('skill')))
print('jobs',tot,collections.Counter(x[0] for x in ref)); 
for x in ref:
    if x[0]!='fine': print(x)
