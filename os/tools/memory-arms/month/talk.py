"""The 60 questions through the talk's own request and tools; `recall` really looks in memory.  talk60.py URL REQUESTS.json FOLDER OUT [SECONDS] ; DRY=1 calls no model; waits for GO file"""
import json,os,re,subprocess,sys,time,urllib.request
from datetime import datetime,timedelta
from zoneinfo import ZoneInfo
url,reqs,folder,out=sys.argv[1:5]; most=float(sys.argv[5]) if len(sys.argv)>5 else 290
Z=ZoneInfo('Asia/Ho_Chi_Minh'); F=(os.environ.get('MONTH') or os.path.dirname(os.path.abspath(__file__)))+'/'; DRY=os.environ.get('DRY'); GO=os.environ.get('GO')
d=json.load(open(reqs)); c=d['cases'][0]; T=c['messages'][0]['content']
a=T.index(c['lines'][0]); b=T.index(c['lines'][-1])+len(c['lines'][-1]); head,tail=T[:a],T[b:]
i,j=head.index('\n\nThe last days, as you wrote them down:'),head.index('\n\nThe moment, from the lamp'); head=head[:i]+head[j:]  # another person's pages
assert 'Ana' not in head[i:]+tail
i,j=head.index('It is 7:32'),head.index(' Your clock read this'); H1,H2=head[:i],head[j:]
L=[json.loads(l) for l in open(F+'lines.jsonl')]; Q=[json.loads(l) for l in open(os.environ.get('QUESTIONS') or F+'questions.jsonl')]
WHO={(l['text'],l['at_ms']):l['who'].capitalize() for l in L if l['who']!='lamp'}
p=subprocess.Popen(['python3','-B',os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','arms','pai_memory_room.py'),folder],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
def do(**k):
    p.stdin.write(json.dumps(k)+'\n'); p.stdin.flush(); return json.loads(p.stdout.readline())
for n in range(0,len(L),50): do(op='load',lines=L[n:n+50])
do(op='settle'); unnamed=0
def told(E,now):
    global unnamed
    new,under=[],None; today=datetime.fromtimestamp(now/1000,Z).date(); n=lambda x:f"{x:%A} {x.day} {x:%B} {x.year}"
    for e in E:
        day=min(datetime.fromtimestamp(e['at_unix_ms']/1000,Z).date(),today)
        w={'this':'the person here now'}.get(e.get('speaker'),'they')
        if e.get('speaker')=='other': w=WHO.get((e['heard'],e['at_unix_ms'])) or 'somebody else'; unnamed+=w=='somebody else'
        h,s=e.get('heard'),e.get('said'); t=f"{w} said: {h} (you answered then: {s})" if h and s else f"{w} said: {h}" if h else f"you said: {s}"
        if day==under: new[-1]+='\n  - '+t
        else: new.append(f"on {n(day)} (the day before was {n(day-timedelta(1))}"+(f"; the day after was {n(day+timedelta(1))}" if day<today else '')+f"):\n  - {t}"); under=day
    return new
def model(M,tools,side):
    global FIRST; t0=time.time(); FIRST=None
    q=urllib.request.Request(url+'/chat/completions',json.dumps({"model":"x","temperature":d['temperature'],"stream":True,**({"tools":TOOLS2 if side=='looks_on' else d['tools']} if tools else {}),"messages":M}).encode(),{"content-type":"application/json"})
    said,calls='',{}
    with urllib.request.urlopen(q,timeout=40) as f:
        for line in f:
            if not line.startswith(b'data: {'): continue
            for ch in json.loads(line[6:]).get('choices') or []:
                de=ch.get('delta') or {}; said+=de.get('content') or ''
                if FIRST is None and re.search(r'\w',re.sub(r'\[[^\]]*(\]|$)','',said)): FIRST=time.time()
                for t in de.get('tool_calls') or []:
                    k=calls.setdefault(t.get('index',0),dict(id='',name='',args='')); k['id']=t.get('id') or k['id']; fn=t.get('function') or {}; k['name']+=fn.get('name') or ''; k['args']+=fn.get('arguments') or ''
    return said,[calls[k] for k in sorted(calls)]
def ready(q):
    E=do(op='ask',text=q['text'],at_ms=q['at_ms'],who=q['who'],id=q['id'])['entries']; t=datetime.fromtimestamp(q['at_ms']/1000,Z)
    clock=f"It is {t.hour%12 or 12}:{t.minute:02} in the {'morning' if t.hour<12 else 'afternoon' if t.hour<18 else 'evening'}, {t:%A} {t.day} {t:%B} {t.year}."
    return [dict(role='system',content=H1+clock+H2+'\n- '.join(told(E,q['at_ms']))+tail),dict(role='user',content=q['text'])]
Q=[q for q in Q if q['id'] in os.environ.get('ONLY',q['id']).split(',')]
FACT=" They are what this line's own words found: something said later of the same may be missing here, as it stands under other words, such as a name in one of these:"
OLD="isn't in what you were told here:"; NEW="isn't in what you were told here, or may have changed since:"
TOOLS2=json.loads(json.dumps(d['tools'])); rc=[t for t in TOOLS2 if t['function']['name']=='recall'][0]['function']; assert rc['description'].count(OLD)==1; rc['description']=rc['description'].replace(OLD,NEW)
NOTE=''
EACH={w:json.load(open(os.environ['EACH']+w+'.json'))['list'] for w in('nerys','yolanda','dmitri')} if os.environ.get('EACH') else {}
if os.environ.get('LEARNED'):
    NOTE=("\n\nWhat you know of one person, from talking with them, kept up to date. It is about them alone; whoever speaks to you now may be them or somebody else. Where an older memory says otherwise, even in your own words, this is right, and what it replaced is gone. You bring one up when it fits and you know it is them who is speaking:"
          +''.join('\n- '+x for x in json.load(open(os.environ['LEARNED']))['list']))
SIDES=os.environ['SIDES'].split(',')
MARK="may be somebody else's:"; assert H2.count(MARK)==1
M={q['id']:ready(q) for q in Q}; print('ready',len(M),'unnamed',unnamed,'chars',sorted(len(m[0]['content']) for m in M.values())[len(M)//2],flush=True)
if DRY:
    print(M['q023'][0]['content'][len(H1):len(H1)+900]); x=do(op='ask',text='Fabrizio',at_ms=Q[0]['at_ms'],who='nerys',id='x')['entries']; print('recall Fabrizio finds Agnieszka',any('Agnieszka' in (e.get('heard') or '') for e in x)); sys.exit(p.kill())
while GO and not os.path.exists(GO): time.sleep(1)
WHY=os.environ['WHY_DAYS']
rows,stop=[],time.time()+most
for q,side in [(q,s) for n,q in enumerate(Q) for s in (SIDES if n%2 else SIDES[::-1])]:
    if time.time()>stop: break
    m,said,used=list(M[q['id']]),'',[]; t0=time.time(); first=None
    if side=='one':  # `mirror/one-list` 0f0dd87b45, `learned_note`, word for word: the asker's own list alone
        m[0]=dict(m[0],content=m[0]['content'][:-len(tail)]+"\n\nWhat you know about this person, from their own words, kept up to date. Where an older memory says otherwise, even in your own words, this list is newer and what it replaced is gone."+''.join('\n- '+y for y in EACH[q['who']])+tail)
    if side=='learn':  # `mirror/learned-by-speaker` 3a4047dfb8, `learned_note`, word for word
        B=lambda x: ''.join('\n- '+y for y in x)
        note=("\n\nWhat you learned in this room from different people and the day's notes, kept up to date. Where an older memory says otherwise, even in your own words, these notes are newer and what they replaced is gone. These notes do not identify who is speaking or which details belong to them. If you didn't see who spoke, a name here could belong to someone else. You address someone by a name from these notes only when you know it is theirs."
              +B(json.load(open(os.environ['LEARNED']))['list'])+"\n\nWhat you know about the person you are talking with, from their own words. This list reflects their latest corrections where older memories disagree."+B(EACH[q['who']]))
        m[0]=dict(m[0],content=m[0]['content'][:-len(tail)]+note+tail)
    if side=='each':
        N=lambda who: ''.join('\n- '+x for x in EACH[who])
        note='\n\nWhat you know of the person here now, from talking with them, kept up to date. Where an older memory says otherwise, this is right, and what it replaced is gone:'+N(q['who'])
        for o in EACH:
            if o!=q['who']: note+=f'\n\nWhat you know of {o.capitalize()}, who is somebody else, kept up to date:'+N(o)
        m[0]=dict(m[0],content=m[0]['content'][:-len(tail)]+note+tail)
    if side=='list': m[0]=dict(m[0],content=m[0]['content'][:-len(tail)]+NOTE+tail)
    if side=='looks_on': m[0]=dict(m[0],content=m[0]['content'].replace(MARK,MARK[:-1]+'.'+FACT,1))
    try:
        for turn in range(2):
            text,calls=model(m,turn==0,side); first=first or FIRST; said+=' '+text
            if not calls: break
            m.append(dict(role='assistant',content=None,tool_calls=[dict(id=k['id'],type='function',function=dict(name=k['name'],arguments=k['args'])) for k in calls]))
            for k in calls:
                try: g=json.loads(k['args'] or '{}')
                except ValueError: g={}
                back='{"ok":true}'; used.append((k['name'],g))
                if k['name']=='recall':
                    x=do(op='ask',text=g.get('words') or '',day_from=g.get('from'),day_to=g.get('to') or g.get('from'),at_ms=q['at_ms'],who=q['who'],id='r')
                    lines=told(x.get('entries') or [],q['at_ms']); used[-1]=(k['name'],dict(g,found=len(x.get('entries') or []),cannot=x.get('cannot')))
                    back=json.dumps(dict(found=lines,ok=True) if lines else dict(ok=False,why=WHY if x.get('cannot') else 'nothing_found'),ensure_ascii=False)
                m.append(dict(role='tool',tool_call_id=k['id'],content=back))
        rows.append({'side':side,**{k:q[k] for k in('id','category','text')},'said':re.sub(r'\s+',' ',re.sub(r'\[[^\]]*\]','',said)).strip(),'used':used,'s':time.time()-t0,'first':first and first-t0})
    except Exception as e: rows.append(dict(side=side,id=q['id'],failed=type(e).__name__+str(getattr(e,'code',''))))
json.dump(rows,open(out,'w'),ensure_ascii=False); ok=[r for r in rows if 'said' in r]
from collections import Counter
for side in SIDES:
  ok=[r for r in rows if 'said' in r and r['side']==side]
  print(side,'answered',len(ok),'of',len(Q),'failed',Counter(r['failed'] for r in rows if 'failed' in r and r['side']==side),'thought back in',sum(any(n=='recall' for n,_ in r['used']) for r in ok),'calls',Counter(n for r in ok for n,_ in r['used']),'first word',sorted(round(r['first'],2) for r in ok if r['first'])[len(ok)//2:len(ok)//2+1],'median s',round(sorted(r['s'] for r in ok)[len(ok)//2],2))
p.kill()
