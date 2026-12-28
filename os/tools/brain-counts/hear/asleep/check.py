"""The same calls: did the awake lamp write the name, and did each piece stay within 1 s of the played line? check.py PLAN OUT.jsonl"""
import sys,os,json,re,collections,datetime
from cut import calls,rows
M=json.load(open(sys.argv[1])); R=json.load(open(sys.argv[2])); NAME=re.compile(r"\b(lamp|lamb|lam|lamps)\b",re.I)
P=calls(); T=lambda ms:datetime.datetime.fromtimestamp(ms/1000).strftime('%d %b %H:%M')
S={m['session'] for m in M}; off={}; W=collections.defaultdict(list)
for s in S:
    for h,b in rows(s+'/hearing_line.jsonl'):
        off.setdefault(s,h['at_unix_ms']-h['at_us']/1000)
        if b.get('words') and b.get('start_us'): W[s].append((b['start_us'],h['at_us'],b['words']))
got=collections.defaultdict(dict)
for r in R: got[(r['session'],r['hearing'])][(r['who'],r['piece'])]=bool(NAME.search(r.get('got','')))
seen=set(); awake=0; both=collections.Counter(); over=collections.defaultdict(list); when=collections.defaultdict(list); nol=0
for m in M:
    k=(m['session'],m['hearing']); o=off[m['session']]; ms=m['hearing']/1000+o
    p=next(p for p in P if p[0]-200<=ms<=p[0]+2500); extra={'sure':0,'half':500,'long':1500}[m['piece']]
    a=ms-1000; b=m['sure']/1000+o+extra; over[m['piece']].append((round((p[0]-a)/1000,2),round((b-p[1])/1000,2)))
    if k in seen: continue
    seen.add(k); when[m['session'].split('lamp-sessions/')[1]].append(p[0])
    L=[w for st,at,w in W[m['session']] if st-1.5e6<=m['hearing']<=at and at<=m['hearing']+8e6]; y=any(NAME.search(w) for w in L); nol+=not L; awake+=y
    both[('awake',y,'nova half',got[k][('nova','half')])]+=1
print('awake, the name in some reading',awake,'of',len(seen),'| no line',nol); print(dict(both))
for n,v in over.items(): print(n,'| began more than 1 s before the line',sum(a>1 for a,b in v),'| ended more than 1 s after it',sum(b>1 for a,b in v),'of',len(v),'| worst',max(a for a,b in v),max(b for a,b in v))
for s,v in sorted(when.items()): print(s,len(v),T(min(v)),T(max(v)))
