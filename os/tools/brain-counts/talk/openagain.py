"""How often does the thinking ask for a remark of its own while one it asked for is still open (waits or is being said)?
From ~/lamp-camera: python3 -B openagain.py RUN... [-v]   (packed runs through z.py)
Open = from its act/request (from thought, kind talk) until act/progress kind speech done/stopped or act/turns passed for the same id."""
import json,sys,datetime,os
H=lambda ms: datetime.datetime.fromtimestamp(ms/1000).strftime('%H:%M:%S')
v='-v' in sys.argv; T=[0]*6
for run in [a for a in sys.argv[1:] if not a.startswith('-')]:
    op={}; n=again=0; said=[]; saidagain=0; res={}
    askd={}
    for l in open(os.path.join(run,'bus.jsonl'),errors='replace'):
        h=l[:80]
        if not any(k in h for k in('"act/request"','"act/turns"','"act/progress"','"voice/line"')): continue
        e=json.loads(l); b=e['b']; t=e['t']
        if t=='act/request' and b.get('from')=='thought' and (b.get('action') or {}).get('kind')=='talk':
            i=b.get('id')
            if i in askd: continue
            askd[i]=(e['at'],b['action'].get('what'),bool(op)); n+=1
            if op:
                again+=1
                if v: print(run,H(e['at']),'asked while open:',str(b['action'].get('what'))[:90],'| open:',[askd[k][1][:60] for k in op])
            op[i]=1
        elif t=='act/turns' and b.get('turn')=='passed': op.pop(b.get('id'),None)
        elif t=='act/progress' and b.get('kind')=='speech' and b.get('status') in('done','stopped') : op.pop(b.get('id') if b.get('id') in op else b.get('cause'),None)
        elif t=='voice/line' and b.get('app')=='mind' and not (isinstance(b.get('cut'),dict) and b['cut'].get('heard')==0):
            w=' '.join((b.get('text') or '').lower().split()); a=b.get('ask')
            if (a,) in res: continue
            res[(a,)]=1
            if any(w==x and e['at']-t0<600000 for t0,x in said): saidagain+=1; 
            if v and any(w==x for _,x in said): print(run,H(e['at']),'SAID AGAIN:',w[:110])
            said.append((e['at'],w))
    print(f'{run:18} asked {n:3}  while one was open {again:3}  said {len(said):3}  the same words again within 10 min {saidagain}')
    for k,x in enumerate((n,again,len(said),saidagain)): T[k]+=x
print('ALL asked',T[0],'while open',T[1],'said',T[2],'same words again',T[3])
