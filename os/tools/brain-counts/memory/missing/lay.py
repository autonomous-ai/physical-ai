"""Sitting 4's missing answers along four stations: the log's proof, the table of entries, the night's lines, what lay before the model.   lay.py OUT"""
import json,re,sys,collections,bisect
P=__import__('os').environ['TABLES']+'/'
src=open('judge_sheet.py').read(); i=src.index('\nif __name__') if '\nif __name__' in src else src.rindex('\nif '); g={'__file__':'judge_sheet.py'}; av=sys.argv; sys.argv=['x']; exec(src[:i],g)
W,F,R=g['load']('five','five/marks-hear-m2.tsv','five/marks-reviewer-1.tsv'); Q=g['Q']; L=lambda p:[json.loads(l) for l in open(p)]
ANS={str(r['id']):r['answer'] for r in L('sitting-4/answers.jsonl')}; GIV={str(r['id']):r['given'] for r in L('sitting-4/given.jsonl')}; PW=json.load(open(P+'proof_when.json'))
T=L(P+'table.jsonl'); N=L(P+'a4/nights4.jsonl'); nw={m:(q,R[0][m],R[1][m]) for m,(n,q,f) in W.items() if n=='4' and not R[0][m]==R[1][m]=='right'}
w=lambda s:{x for x in re.findall(r"[a-z0-9]+",str(s).lower()) if len(x)>2 and x not in STOP}; STOP=set('the and was what when who where which did how with one for that this had has somebody lamp monday tuesday wednesday thursday friday their they you your were from just after before first been not said'.split())
import datetime as D; hm=lambda ms:D.datetime.fromtimestamp(ms/1000).strftime('%d %H:%M:%S')
byrow=collections.defaultdict(list)
for e in T:
    for r in e['rows']: byrow[str(r)].append(e)
norm=lambda s:' '.join(str(s).lower().split())
out=open(av[1],'w'); n=collections.Counter()
for m,(q,a,b) in sorted(nw.items(),key=lambda x:(Q[x[1][0]]['kind'],str(x[1][0]))):
    x=Q[q]; t=sorted(PW[p] for p in map(str,x['proof']) if p in PW); W_=w(x['q'])|w(x['a']); G=norm(GIV[str(q)])
    def best(E,k,pad):
        c=[(len(w(e['text'])&w(x['a']))*3+len(w(e['text'])&W_),-min(abs(e['at']-u) for u in t),e) for e in E if any(e['at']-pad<=u<=e['end']+pad for u in t)]
        return [e for s,_,e in sorted(c,key=lambda c:c[:2],reverse=True)[:k]]
    pr={id(e):e for p in map(str,x['proof']) for e in byrow.get(p,[])}
    out.write(f"\n### {q} | {x['kind']} | {a}/{b} | {x['q']}\n  KEY {x['a']} | proof {[hm(u) for u in t]}\n  ANSWER {ANS[str(q)][:330]}\n")
    for e in list(pr.values())[:5]: out.write(f"   ENTRY* {hm(e['at'])} {e['sort']}: {e['text'][:260]}\n")
    for e in best(T,4,120000):
        if id(e) not in pr: out.write(f"   entry  {hm(e['at'])} {e['sort']}: {e['text'][:220]}\n")
    for e in best(N,4,120000): out.write(f"   NIGHT {hm(e['at'])} {'(LAID)' if norm(e['text'])[:60] in G else ''} {e['text'][:420]}\n")
    n[x['kind'],'proof rows in the table']+=bool(pr); n[x['kind']]+=1
print(len(nw),dict(n))
