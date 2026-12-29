"""gate_day.py BUS… : pai-gate over a day's bus record: every stop it asked for (what, by whom) and how soon the voice and the arm were still; every hold and why; every change of what the senses may do and why. No words."""
import gzip,json,sys,time,collections
f=lambda t:time.strftime('%H:%M:%S',time.localtime(t/1000))
seen=set();st=[];holds=[];sen=[];played=[];jo=[];prog=[];verd=[];heard=[]
T={}
want=('act/request','gate/hold','gate/senses','speaker/played','body/joint_states','act/progress','call/verdict','stop/heard','controls/touch','consent/state','robot/outcome','body/hand','stop/settled')
for p in sys.argv[1:]:
    for l in gzip.open(p,'rt'):
        i=l.find('"t": "');t=l[i+6:l.find('"',i+6)]
        T[t]=T.get(t,0)+1
        if t not in want: continue
        try:x=json.loads(l)
        except ValueError: continue
        k=(t,x.get('by'),x.get('boot'),x.get('seq'),x['at'])
        if k in seen: continue
        seen.add(k);b=x['b'];a=x['at']
        if t=='speaker/played': played.append((a,b['level']))
        elif t=='body/joint_states': jo.append((a,b.get('position')))
        elif t=='act/request' and x['by']=='gate': st.append((a,b))
        elif t=='gate/hold': holds.append((a,b))
        elif t=='gate/senses': sen.append((a,b))
        elif t=='act/progress': prog.append((a,x['by'],b))
        elif t=='call/verdict' and b.get('kind') in('stop','pause'): verd.append((a,b))
        elif t=='stop/heard': heard.append((a,b))
allat=[a for a,_ in sen] or [0]
print('from',f(min(allat)),'to',f(max(allat)),'| topics',len(T),{k:T.get(k,0) for k in want})
print('stop sounds',len(heard),'| verdicts stop or wait',len(verd),'| gate asked a stop',len(st))
import bisect
played.sort();P=[a for a,_ in played]
for a,b in st:
    z=[q for q in played[bisect.bisect(P,a-1500):bisect.bisect(P,a+4000)] if q[1]>.02]
    was=any(q[0]<=a for q in z);last=max((q[0]-a for q in z),default=None)
    ends=[(y,g.get('kind'),g.get('what'),g.get('why'),t-a) for t,y,g in prog if a<=t<=a+2500 and g.get('status')=='stopped'][:4]
    print(' ',f(a),b.get('action'),'| spoke',was,'last sound ms after',last,'|',ends)
last=None;c=collections.Counter()
for a,b in sorted(holds,key=lambda q:q[0]):
    k=(tuple(b.get('scopes') or ()),b.get('why'))
    if k!=last and k[0]: c[k]+=1
    last=k
print('holds begun',dict(c))
last=None
for a,b in sorted(sen,key=lambda q:q[0]):
    k=json.dumps({x:y for x,y in b.items() if x not in('at_us','since_us')},sort_keys=True)
    if k!=last: print('  senses',f(a),k[:260])
    last=k
# each hold: how long, and whether the arm was moving as it began
jo.sort(key=lambda q:q[0]);J=[a for a,_ in jo]
def moved(a,z):
    q=[p for _,p in jo[bisect.bisect(J,a):bisect.bisect(J,z)] if p]
    return round(max((max(x[i] for x in q)-min(x[i] for x in q) for i in range(len(q[0]))),default=0),3) if q else None
cur=None;hh=[]
for a,b in sorted(holds,key=lambda q:q[0]):
    k=(tuple(b.get('scopes') or ()),b.get('why'))
    if k[0] and (cur is None or cur[1]!=k): 
        if cur: hh.append((cur[0],a,cur[1]))
        cur=(a,k)
    elif not k[0] and cur: hh.append((cur[0],a,cur[1]));cur=None
for a,z,k in hh:
    s=[(h['score'] and round(h['score'],2),h.get('over')) for t,h in heard if a-400<=t<=a+50][:1]
    v=[(t-a,b.get('kind')) for t,b in verd if a<=t<=z+3000][:2]
    print('  hold',f(a),k,'for s',round((z-a)/1000,1),'| sound',s,'| arm moved in the second before',moved(a-1000,a),'in the 0.3 to 1.3 s after',moved(a+300,a+1300),'| verdict',v)
for a,b in st: print('  asked',f(a),'arm moved in the second before',moved(a-1000,a),'from 0.2 to 1.2 s after',moved(a+200,a+1200),'| progress',[(t-a,y,g.get('kind'),g.get('what'),g.get('status'),g.get('why')) for t,y,g in prog if a-1500<=t<=a+1500][:8])
