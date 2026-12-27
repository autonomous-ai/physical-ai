# how many answers of the talk end with a question, by list (only counts and lengths leave this script)
import sys,json,re,os,collections
tot=collections.Counter(); w=[]
for r in sys.argv[1:]:
    c=collections.Counter(); seen={}
    for l in open(os.path.join(r,'bus.jsonl'),errors='replace'):
        if '"voice/line"' not in l[:70]: continue
        d=json.loads(l); b=d['b']
        if b.get('app')=='mind' or b.get('own') or not b.get('text'): continue
        k=(b.get('ask') or '').rsplit('-s',1)[0]; seen[k]=(b.get('text') or '').strip()
    for k,t in seen.items():
        c['answers']+=1; tot['answers']+=1
        if t.endswith('?'): c['ends with a question']+=1; tot['ends with a question']+=1
        n=len(t.split()); w.append(n)
        if n>40: tot['over 40 words']+=1
    print(os.path.basename(r.rstrip('/')),dict(c))
w.sort(); print(dict(tot),'words middle',w[len(w)//2],'nine in ten',w[int(len(w)*.9)])
