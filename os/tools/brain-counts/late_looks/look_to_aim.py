#!/usr/bin/env python3
"""On a real lamp: how long after each look of the eyes did the head's aim come, and did any look get none before the next?

    python3 -B -I look_to_aim.py FOLDER...      each with lamp/humans_faces_tracked.jsonl.gz and lamp/body_gaze_command.jsonl.gz

Times and numbers only, no model, no word. Not judged: a look beside a hole in the record, at its edge, or more than a second from the next."""
import gzip,json,sys,bisect,os
def H(p):
    o=[]
    for l in gzip.open(p,'rt'):
        try:h=json.loads(l)['header']
        except Exception: continue
        o.append((h['at_us'],h['seq'],h['boot'],h['source']))
    return sorted(set(o))
N=M=S2=0;D=[];rows=[]
for d in sys.argv[1:]:
    try: K=H(d+'/lamp/humans_faces_tracked.jsonl.gz');A=[a for a in H(d+'/lamp/body_gaze_command.jsonl.gz') if a[3]=='attention']
    except Exception as e: continue
    if len(K)<50 or len(A)<50: continue
    at=[a[0] for a in A]; steps=sorted(b[0]-a[0] for a,b in zip(K,K[1:]) if b[1]==a[1]+1)
    med=steps[len(steps)//2]/1000; n=no=late=0;mx=0;dd=[]
    for a,b in zip(K,K[1:]):
        if b[2]!=a[2] or b[1]!=a[1]+1 or b[0]-a[0]>1_000_000 or a[0]<at[0] or a[0]>at[-1]-1_000_000: continue
        n+=1;i=bisect.bisect_left(at,a[0]); w=(at[i]-a[0])/1000
        # a record's own hole in the aims there is no fault
        if i and A[i][1]-A[i-1][1]!=1: n-=1; continue
        dd.append(w)
        if at[i]>=b[0]: no+=1
        if w>200: late+=1
    dd.sort(); rows.append((os.path.basename(d.rstrip('/')),n,round(med),no,late,round(dd[len(dd)//2]),round(dd[int(.99*len(dd))]),round(dd[-1])))
for r in rows: print(*r)
print('looks',sum(r[1] for r in rows),'none before the next look',sum(r[3] for r in rows),'over 200 ms',sum(r[4] for r in rows),'lists',len(rows))
