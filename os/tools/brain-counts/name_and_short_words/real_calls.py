"""Among people: every line taken as the lamp's, and every line whose words have the name, in numbers and, with -v, in words for this Mac alone. real_calls.py HOUR.jsonl [-v] [--from HH:MM:SS]"""
import sys,re,datetime,collections
from lines import messages
T=lambda a:datetime.datetime.fromtimestamp(a/1000).strftime('%H:%M:%S'); L={}; N={}; o=None
for at,t,b in messages(sys.argv[1],('hearing/line','call/verdict','name/heard')):
    if t=='hearing/line':
        x=L.setdefault(b['line'],dict(at=at,s=b.get('start_us') or 0,w=[],v=None,snd={})); x['snd'].update(b.get('sound') or {}); x['e']=b.get('until_us') or x.get('e') or x['s']
        if b.get('words') and (b.get('final') or not x['w']): x['w'].append(b['words'])
    elif t=='name/heard': N[b.get('hearing')]=max(N.get(b.get('hearing'),0),b.get('score') or 0)
    elif b.get('settled') and b.get('line') in L: L[b['line']]['v']=(b['called'].get('open'),b['called'].get('why'),b.get('score'))
A0=sys.argv[sys.argv.index('--from')+1] if '--from' in sys.argv else '00:00:00'; L={k:x for k,x in L.items() if T(x['at'])>=A0}; n=0
for k,x in sorted(L.items(),key=lambda a:a[1]['at']):
    name=any(re.search(r'\b(lamp|lamb|lam)\b',w,re.I) for w in x['w']); took=(x['v'] or (0,))[0]
    if not(name or took): continue
    n+=1; best=max([s for h,s in N.items() if x['s']-1.5e6<=(h or 0)<=x['e']+3e5],default=0)
    print(T(x['at']),'taken' if took else 'let go',(x['v'] or ('','-'))[1],'| name in words' if name else '| no name     ','| sound',round(best,2),'| voice','told' if x['snd'].get('voice') else '-','|',x['snd'].get('over_room_db'),'dB','| '+' // '.join(w[-90:] for w in x['w'][-2:]) if '-v' in sys.argv else '')
print(len(L),'lines',n,'shown; until',T(at))
