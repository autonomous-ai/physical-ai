"""For each missing question whose fact is in no entry: in which row of the log its key's words stand, and under which heading."""
import json,re,gzip,collections,datetime as D
P=__import__('os').environ['TABLES']+'/'; L=lambda p:[json.loads(l) for l in open(p)]
M=[re.match(r'(\S+) \|',b)[1] for b in open('missing4/sheet.txt').read().split('\n### ')[1:]]; Q={str(r['id']):r for r in L('exam-0102.jsonl')}; PW=json.load(open(P+'proof_when.json'))
ROW=set('134 124 125 139 184 193 6 159 176 199 116 121 187 196 r12 r13 r14 r18 156'.split())
STOP=set('the and was what with one they then them that it its their had some about before after minutes seconds first yes once just three two small back who somebody person for'.split()); w=lambda s:{x.rstrip('s') for x in re.findall(r'[a-z]+',s.lower()) if len(x)>2 and x not in STOP}
want=collections.defaultdict(set)
for q in M:
    for p in Q[q]['proof']: want[str(p)].add(q)
got=collections.defaultdict(list)
for l in gzip.open('week/log.jsonl.gz','rt'):
    h=l[:400]; m=re.search(r'"id": "([^"]+)"',h)
    if m and m[1] in want:
        r=json.loads(l)
        def texts(o,path=''):
            if isinstance(o,str): yield path,o
            elif isinstance(o,dict):
                for k,v in o.items(): yield from texts(v,path+'.'+k)
            elif isinstance(o,list):
                for v in o: yield from texts(v,path)
        for q in want[m[1]]:
            K=w(Q[q]['a'])
            for path,t in texts(r['words']):
                for line in re.split(r'\n',t):
                    c=len(K&w(line))
                    if c: got[q].append((c/len(K),r['by'],r['what'],path,(re.match(r'\s*[-#]*\s*([a-z ]{3,25}):',line) or [0,''])[1],line[:220]))
C=collections.Counter()
for q in M:
    if q in ROW: continue
    g=sorted(got[q],key=lambda x:-x[0])[:3]; day=D.datetime.fromtimestamp(min(PW.get(str(p),9e12) for p in Q[q]['proof'] if str(p) in PW)/1000).strftime('%d')
    b=g[0] if g else (0,'none','','','',''); C[b[1],b[2],b[3],b[4]]+=1
    print(q,day,Q[q]['a'][:60],'|',[(round(x[0],1),)+x[1:5] for x in g][:2],'|',b[5])
print(C.most_common())
