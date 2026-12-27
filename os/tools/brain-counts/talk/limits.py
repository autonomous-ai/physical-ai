"""Which limits between two programs were met in these lists. limits.py RUN…  (counts and lengths, no words)"""
import json,sys,collections
tot=collections.Counter(); ev=[]; longsay=[]; inv=[]
for run in sys.argv[1:]:
    prev={}; seen=set(); told=set()
    for l in open(run+'/bus.jsonl',errors='replace'):
        h=l[:130]
        if '"tasks/progress"' in h:
            e=json.loads(l); now={t['id']:t for t in e['b'].get('tasks') or []}
            gone=[k for k in prev if k not in now]; new=[k for k in now if k not in prev]
            for k in gone:
                t=prev[k]
                tot['jobs gone from the list']+=1
                if t.get('untold') and t.get('status') in('done','failed'): ev.append((run,k,t.get('skill'),t.get('status'),'new came in' if new else 'nothing new', len(prev)))
            prev=now
        elif '"act/request"' in h:
            e=json.loads(l); a=e['b'].get('action') or {}
            if a.get('kind')=='talk':
                w=json.dumps((a.get('args') or {}).get('words') or (a.get('args') or {}).get('text') or a.get('what') or '',ensure_ascii=False)
                n=len(w.encode())
                if n>880: longsay.append((run,str(e['b'].get('id'))[:26],n))
        elif '"mind/decision"' in h:
            e=json.loads(l); q=e['b'].get('quiet')
            if q=='voice': inv.append((run,str(e['b'].get('cause_id'))[:24]))
print(dict(tot)); print('finished, untold and gone:',len(ev)); [print(' ',x) for x in ev[:12]]
print('talk asks over 880 bytes:',len(longsay),collections.Counter(x[0] for x in longsay).most_common(6)); [print(' ',x) for x in longsay[:6]]
print("decisions quiet by 'voice':",len(inv),collections.Counter(x[1] for x in inv).most_common(8))
