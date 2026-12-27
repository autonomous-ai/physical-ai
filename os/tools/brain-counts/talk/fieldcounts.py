"""Which of the field faults read in the code really happen on the lamp: counts and codes, no words. fieldcounts.py RUN…"""
import json,sys,collections,re,os
C=collections.Counter(); D=collections.defaultdict(list)
for run in sys.argv[1:]:
    turn_end={}; settled={}; rem={}; lines={}; last_played=None; prevrem=[]
    for l in open(os.path.join(run,'bus.jsonl'),errors='replace'):
        h=l[:130]
        if '"tasks/progress"' in h:
            e=json.loads(l); b=e['b']; C['task lists']+=1
            for t in b.get('tasks') or []:
                if t.get('status')=='started' and t.get('why'): C['row 1: a running job with a why ('+str(t.get('why'))+')']+=1
                if t.get('status')=='started' and t.get('waits_for')=='person' and not t.get('asks'): C['row 11: waits for a person, no number']+=1
                if t.get('line_us')==0 and t.get('status')=='started': C['row 19: age unknown']+=1
        elif '"hearing/turn"' in h:
            e=json.loads(l); b=e['b']
            if b.get('state')=='ended': turn_end[b.get('line')]=b.get('since_us')
        elif '"call/verdict"' in h:
            e=json.loads(l); b=e['b']
            if b.get('settled') and b.get('ended_us') and b.get('line') not in settled: settled[b['line']]=(b['ended_us'],e['at'])
        elif '"memory/remember"' in h or '"memory/remember/done"' in h:
            e=json.loads(l); C[e['t']]+=1; b=e['b']
            if b.get('replaces'): C['a correction asked (replaces)']+=1
            if b.get('status') not in (None,'ok','done','kept'): C['remember: '+str(b.get('status'))+' '+str(b.get('error'))]+=1
        elif '"apps/called"' in h: C['apps/called']+=1
        elif '"act/request"' in h:
            e=json.loads(l); b=e['b']
            if b.get('asked_by') and b.get('asked_by')==b.get('id'): C['row 17: asked by itself ('+str((b.get('action') or {}).get('kind'))+')']+=1
    diff=[]
    for k,(u,at) in settled.items():
        t=turn_end.get(k)
        if t: 
            d=(u-t)/1000; C['row 7: settled lines with a turn end']+=1; diff.append(abs(d))
            if abs(d)>150: C['row 7: end of the line off by over 0.15 s']+=1; D['row7'].append((run,k[-8:],round(d)))
for k,n in sorted(C.items()): print(f'{n:6d}  {k}')
r=sorted(abs(x[2]) for x in D['row7']); print('off by, middle and most (ms):',r[len(r)//2] if r else None,r[-1] if r else None); print(D['row7'][:6])
