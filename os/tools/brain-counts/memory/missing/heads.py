import json,re,collections,datetime as D
P=__import__('os').environ['TABLES']+'/'; L=lambda p:[json.loads(l) for l in open(p)]
M=[re.match(r'(\S+) \|',b)[1] for b in open('missing4/sheet.txt').read().split('\n### ')[1:]]; Q={str(r['id']):r for r in L('exam-0102.jsonl')}; PW=json.load(open(P+'proof_when.json')); K=L(P+'looks.jsonl')
hm=lambda ms:D.datetime.fromtimestamp(ms/1000).strftime('%d %H:%M:%S')
ROW=set('134 124 125 139 184 193 6 159 176 199 116 121 187 196 r12 r13 r14 r18 156'.split())
STOP=set('the and was what with one they then them that it its their had some about before after minutes seconds first yes once just three two small back who somebody person for'.split()); w=lambda s:{x.rstrip('s') for x in re.findall(r'[a-z]+',s.lower()) if len(x)>2 and x not in STOP}
print('headings of a look:',collections.Counter(m for r in K for m in re.findall(r'(?m)^\s*-?\s*([a-z ]{3,16}):',(r['w'].get('text') or ''))).most_common(14)); print('first look',hm(min(r['at'] for r in K)))
d=collections.Counter()
for q in M:
    if q in ROW: continue
    ts=[PW[str(p)] for p in Q[q]['proof'] if str(p) in PW]; day=hm(min(ts))[:2]; d[Q[q]['kind'],day]+=1
    if day not in('31','01','02'): continue
    k=w(Q[q]['a']); R=[]
    for r in K:
        if not any(-60000<=r['at']-t<=20000 for t in ts): continue
        for l in (r['w'].get('text') or '').split('\n'):
            c=len(k&w(l))
            if c: R.append((round(c/len(k),1),l.strip()[:190]))
    R.sort(key=lambda x:-x[0]); print(q,Q[q]['kind'],hm(min(ts)),'KEY',Q[q]['a'][:60],'|',sum(any(-60000<=r['at']-t<=20000 for t in ts) for r in K),'looks |',R[:4])
print(sorted(d.items()))
