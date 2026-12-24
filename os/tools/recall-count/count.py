#!/usr/bin/env python3
"""Counts what it costs to let the talker ask memory itself (`recall`), beside today's search on every line. Three ways: `today`, `recall` (it looks itself), `list` (the same, with pai-learn's short list).

  RC_URL=.../chat/completions RC_KEY=... RC_MODEL=... [RC_EXTRA='{"temperature":0.3}'] count.py first [runs]
  count.py asked            the words the model looked up, for mem.py (needs the pai-memory program)
  RC_... count.py second    the answers after each look-up
  count.py table

Invented lines only. It never prints the key."""
import collections,concurrent.futures as cf,json,os,re,sys,time,urllib.request
HERE=os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0,HERE)
from cases import ASKS,ON_LIST
ARMS=('today','recall','list')
P=lambda n: os.path.join(HERE,n)
load=lambda n: json.load(open(P(n)))
def save(n,v): json.dump(v,open(P(n),'w'),indent=1)

def send(body):
    """One streamed ask: its words, its calls, ms to the first word, to the first call and to the end."""
    body={**json.loads(os.environ.get('RC_EXTRA','{}')),**body,'model':os.environ['RC_MODEL'],'stream':True}
    if not body.get('tools'): body.pop('tools',None)
    r=urllib.request.Request(os.environ['RC_URL'],json.dumps(body).encode(),{'Content-Type':'application/json','Authorization':'Bearer '+os.environ.get('RC_KEY','')})
    t=time.time(); ms=lambda: round((time.time()-t)*1000); words='';calls={};first=call=None
    try:
        with urllib.request.urlopen(r,timeout=30) as f:
            for line in f:
                line=line.decode().strip()
                if not line.startswith('data:') or line=='data: [DONE]': continue
                for c in json.loads(line[5:]).get('choices') or []:
                    d=c.get('delta') or {}
                    if d.get('content'): first=first or ms(); words+=d['content']
                    for k in d.get('tool_calls') or []:
                        call=call or ms(); have=calls.setdefault(k.get('index',0),{'id':'','name':'','args':''}); g=k.get('function') or {}
                        have['id']=k.get('id') or have['id']; have['name']+=g.get('name') or ''; have['args']+=g.get('arguments') or ''
    except Exception as e: return {'failed':type(e).__name__}
    return {'words':words,'calls':list(calls.values()),'first':first,'call':call,'end':ms()}

def many(jobs):
    with cf.ThreadPoolExecutor(int(os.environ.get('RC_AT_ONCE','4'))) as pool: return list(pool.map(lambda j:{**j[0],**send(j[1])},jobs))

def looked(row): return next((c for c in row.get('calls',[]) if c['name']=='recall'),None)

def first(runs):
    r=load('requests.json'); jobs=[({'key':f"{q['id']}-{arm}-{n}",'id':q['id'],'arm':arm},{'messages':q[arm],'tools':r['tools'][arm]}) for n in range(runs) for q in r['lines'] for arm in ARMS]
    save('first.json',many(jobs))

def asked():
    out=[]
    for row in load('first.json'):
        c=looked(row)
        if c:
            try: about=str(json.loads(c['args'])['about'])
            except Exception: about=''
            out.append({'key':row['key'],'id':row['id'],'query':about,'mode':'recall'})
    save('q2.json',out); print(len(out),'look-ups')

def second():
    r=load('requests.json'); lines={q['id']:q for q in r['lines']}; got={o['key']:o['result'] for o in load('second.json')}; jobs=[]
    for row in load('first.json'):
        c=looked(row)
        if not c: continue
        msgs=lines[row['id']][row['arm']]+[{'role':'assistant','content':None,'tool_calls':[{'id':c['id'] or 'c1','type':'function','function':{'name':'recall','arguments':c['args']}}]},{'role':'tool','tool_call_id':c['id'] or 'c1','content':json.dumps(got[row['key']])}]
        jobs.append(({'key':row['key'],'id':row['id']},{'messages':msgs}))
    save('after.json',many(jobs))

def table():
    after={r['key']:r for r in (load('after.json') if os.path.exists(P('after.json')) else [])}; rows=collections.defaultdict(list)
    for r in load('first.json'): k,w,_=ASKS[r['id']]; rows[k if k=='none' else k+(', on the list' if w in ON_LIST else ', not on it'),r['arm']].append(r)
    mid=lambda v: sorted(v)[len(v)//2] if v else '-'
    print('| Lines | Memory | Looked | Used what was told | Said nothing | Wrote "[recall]" | First word, ms (middle) | Whole answer, ms (middle) | Failed |\n|---|---|---|---|---|---|---|---|---|')
    for kind in ('asked, on the list','asked, not on it','bears, on the list','bears, not on it','none'):
        for arm in ARMS:
            look=used=bad=empty=wrote=0; times=[]; ends=[]; rs=rows[kind,arm]
            for r in rs:
                if 'failed' in r: bad+=1; continue
                l=looked(r); a=after.get(r['key']) if l else r; look+=bool(l)
                if a is None or 'failed' in a: bad+=1; continue
                # Its words before the look-up count too: the person hears both.
                said=r['words']+' '+a['words'] if l else r['words']
                empty+=not said.strip() and (bool(l) or not r['calls']); wrote+='[recall' in said.lower()
                ends.append(r['end']+a['end'] if l else r['end'])
                want=ASKS[r['id']][2]; used+=bool(want and re.search(want,said,re.I))
                # Heard first: words said before the look-up, else the call's end and then the second ask's first word.
                t=r['first'] if r['first'] else (r['end']+a['first'] if l and a['first'] else None)
                if t: times.append(t)
            print(f"| {kind} | {arm} | {look} of {len(rs)} | {used if kind!='none' else '-'} | {empty} | {wrote} | {mid(times)} | {mid(ends)} | {bad} |")
if __name__=='__main__':
    a=sys.argv[1:] or ['']
    {'first':lambda:first(int(a[1]) if len(a)>1 else 4),'asked':asked,'second':second,'table':table}.get(a[0],lambda:sys.exit(__doc__))()
