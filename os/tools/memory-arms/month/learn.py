"""pai-learn's list for the made-up month, by its own prompt and form (`learner.rs`, `list.rs`), stoppable: STATE keeps how far it is.
learn.py URL PROMPT.md STATE.json UNTIL_HHMM(UTC).  One difference: several short conversations go in one ask, up to 40 exchanges (a lamp asks for each alone)."""
import json,os,sys,time,urllib.request
from datetime import datetime
from zoneinfo import ZoneInfo
url,prompt,state,until=sys.argv[1:5]; Z=ZoneInfo('Asia/Ho_Chi_Minh'); PROMPT=open(prompt).read()
L=[json.loads(l) for l in open((os.environ.get('MONTH') or os.path.dirname(os.path.abspath(__file__)))+'/lines.jsonl')]; T=[]
for l in L:
    if l['who']!='lamp': T.append([l['at_ms'],l['text'],'',l['who']])
    elif T and not T[-1][2]: T[-1][2]=l['text']
T=[t[:3] for t in T if t[3]==os.environ['WHO']]
conv=[]
for t in T:
    if not conv or t[0]-conv[-1][-1][0]>300000 or len(conv[-1])==40: conv.append([])
    conv[-1].append(t)
B=[[]]
for c in conv:
    if len(B[-1])+len(c)>40 or (B[-1] and datetime.fromtimestamp(B[-1][-1][0]/1000,Z).date()!=datetime.fromtimestamp(c[0][0]/1000,Z).date()): B.append([])
    B[-1]+=c
at=lambda ms,f='%a %d %b %H:%M': datetime.fromtimestamp(ms/1000,Z).strftime(f)
st=json.load(open(state)) if os.path.exists(state) else dict(done=0,list=[],failed=0,s=[],kept=[])
print('conversations',len(conv),'asks',len(B),'done before',st['done'],flush=True)
for n in range(st['done'],len(B)):
    if datetime.utcnow().strftime('%H%M')>=until: break
    b=B[n]; given=dict(now=at(b[-1][0]+90000,'%a %d %b %Y %H:%M'),**({'who':(None if os.environ['TELL']=='null' else os.environ['WHO'].capitalize())} if os.environ.get('TELL') else {}),list=st['list'],**({'places':{'taken':len(st['list']),'of':40}} if os.environ.get('PLACES') else {}),talk=[{k:v for k,v in dict(heard=h.strip()[:1000],said=s.strip()[:1000],at=at(ms)).items() if v} for ms,h,s in b],notes=[])
    body=dict(model='x',temperature=0.2,messages=[dict(role='system',content=PROMPT),dict(role='user',content=json.dumps(given,ensure_ascii=False))])
    t0=time.time()
    try:
        a=json.load(urllib.request.urlopen(urllib.request.Request(url+'/chat/completions',json.dumps(body).encode(),{'content-type':'application/json'}),timeout=120))['choices'][0]['message']['content']
        new=json.loads(a[a.index('{'):a.rindex('}')+1])['list']; assert all(isinstance(x,str) for x in new); out=[]
        for x in new:
            x=x.strip()[:200]
            if x and x not in out: out.append(x)
        if out: st['list']=out[:40]
    except Exception as e: st['failed']+=1; print('failed',n,type(e).__name__,flush=True)
    st.setdefault('all',[]).append(st['list']); st['done']=n+1; st['s'].append(round(time.time()-t0,1)); st['kept'].append(len(st['list'])); json.dump(st,open(state,'w'),ensure_ascii=False)
print('done',st['done'],'of',len(B),'entries',len(st['list']),'failed',st['failed'],'median s',sorted(st['s'])[len(st['s'])//2] if st['s'] else None)
