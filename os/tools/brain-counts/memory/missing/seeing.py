"""The lamp's own `seeing:` (world.signals.mind.saw) as lines of the day, in the form of the table of entries.   seeing.py LOG.jsonl.gz OUT.jsonl
One line for each time it was noticed: at = when, end = the last moment it was still told; noticed again and again in the same words, with nothing else between, is one line with its times. Rows: the log's rows that told it, the first one. Nothing is left out and nothing is put in other words."""
import sys,json,re,gzip,collections,datetime as D,os; os.umask(0o077)
rows=[]; rx=re.compile(r'"saw": (\{[^{}]*\})'); ks=collections.Counter()
for l in gzip.open(sys.argv[1],'rt'):
    if '"saw": {' not in l: continue
    m=rx.search(l)
    if not m: continue
    try: s=json.loads(m[1])
    except ValueError: ks['unreadable']+=1; continue
    if not s.get('what'): ks['empty']+=1; continue
    ks.update('field '+k for k in s); at=int(re.search(r'"at_ms": (\d+)',l)[1]); up=int((re.search(r'"at_us": (\d+)',l) or [0,0])[1]); since=s.get('since_us') or s.get('at_us')
    t=at-max(0,(up-since)//1000) if since and up and 0<=up-since<6*3600e6 else at
    rows.append((at,t,s['what'],re.search(r'"id": "([^"]+)"',l)[1]))
rows.sort(); got={}
for at,t,w,i in rows:
    k=(round(t/50),w); k=next((x for x in(k,(k[0]-1,w),(k[0]+1,w)) if x in got),k)
    if k in got: got[k]['end']=max(got[k]['end'],at)
    else: got[k]={'at':t,'end':at,'times':1,'sort':'seeing','text':'you saw: '+w,'rows':[i]}
out=[]
for o in sorted(got.values(),key=lambda o:o['at']):
    if out and out[-1]['text']==o['text']: out[-1]['end']=max(out[-1]['end'],o['end']); out[-1]['times']+=1
    else: out.append(o)
open(sys.argv[2],'w').writelines(json.dumps(o,ensure_ascii=False)+'\n' for o in out)
print(len(rows),'tellings,',len(out),'lines,',sum(len(o['text']) for o in out),'letters',dict(ks)); d=collections.Counter(D.datetime.fromtimestamp(o['at']/1000).strftime('%d %b') for o in out); print(dict(d)); late=sorted(o['end']-o['at'] for o in out); print('at before its last telling, s: middle',late[len(late)//2]/1000,'most',late[-1]/1000)
