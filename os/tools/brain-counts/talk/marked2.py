"""Do the moves and lights written into an answer go as its words sound? Whole answers and cut ones apart.
marked2.py RUN… [-v]   (from ~/lamp-camera; packed runs through z.py). A mark after the place of a cut has no words to go with."""
import json,sys,os,re
from collections import Counter,defaultdict
runs=[a for a in sys.argv[1:] if a!='-v']; v='-v' in sys.argv
T=Counter(); K=defaultdict(Counter); late=[]
for run in runs:
    req={}; phr={}; turns=defaultdict(list); lines={}; ends=defaultdict(list)
    for l in open(os.path.join(run,'bus.jsonl'),errors='replace'):
        h=l[:130]
        if not any(x in h for x in('"act/request"','"voice/phrase"','"act/turns"','"act/progress"','"voice/line"')): continue
        try: e=json.loads(l)
        except Exception: continue
        t=e.get('t'); b=e.get('b') or {}; at=e.get('at')
        if t=='voice/phrase' and b.get('mark') and not b.get('ended'): phr.setdefault((b.get('of'),b['mark']),at)
        elif t=='act/request' and b.get('when'): req[b['id']]=(at,b['action'].get('kind'),b['action'].get('what'),b['when'].get('of'),b['when'].get('mark'))
        elif t=='act/turns':
            for x in ([b] if 'turn' in b else b.get('turns',[])):
                if x.get('id'): turns[x['id']].append((x.get('turn'),x.get('why'),at))
        elif t=='act/progress' and b.get('id'): ends[b['id']].append((b.get('status'),b.get('why'),at))
        elif t=='voice/line' and b.get('ask'): 
            d=re.sub(r'(-p\d+)?-s\d+$','',b['ask']); lines[d]=lines.get(d) or bool(b.get('cut'))
    c=Counter()
    for i,(at,k,w,of,m) in req.items():
        d=re.sub(r'-m\d+$','',i); state='cut' if lines.get(d) else ('whole' if d in lines else 'never said')
        said=(of,m) in phr; given=any(x[0]=='given' for x in turns[i]) or any(x[0]=='started' for x in ends[i])
        g=[x[2] for x in turns[i] if x[0]=='given']
        if said and g: late.append((g[0]-phr[(of,m)])/1000)
        r='made' if given else ('its words sounded, not made: '+str((turns[i] or [('-',None)])[-1][:2]) if said else ('no words any more' if state!='whole' else 'its words sounded unannounced, not made: '+str((turns[i] or [('-',None)])[-1][:2])))
        c[(state,k,r)]+=1; T[(state,r if r in('made','no words any more') else 'NOT made')]+=1
        if v: print('   ',run,i[-14:],k,w,state,'|',r)
    print(run,'marks',len(req),{' / '.join(k):n for k,n in c.most_common(9)})
print('ALL'); [print(f'{n:5d}',' / '.join(k)) for k,n in T.most_common()]
due=sum(n for (s,r),n in T.items() if r!='no words any more'); made=sum(n for (s,r),n in T.items() if r=='made')
print('of',due,'whose words sounded,',made,'were made'); 
if late: late.sort(); print('after the phrase began, middle',round(late[len(late)//2]*1000),'ms, longest',round(late[-1]*1000),'ms')
