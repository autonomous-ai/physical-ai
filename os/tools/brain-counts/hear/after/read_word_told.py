#!/usr/bin/env python3
"""read_word_told.py ASKS OUT: word_told.py's verdict over what has been answered, no model asked; and which lines turned, by number alone."""
import json,sys,os,collections
os.environ.setdefault('FOR_ME','/dev/null')
import word_told as w
X=[x for x in json.load(open(sys.argv[1])) if 'tail' in x]; R={(r['n'],r['way'],r['turn']):r['text'] for r in map(json.loads,open(sys.argv[2]))}
need=[(i,v,t) for t in w.TURNS for i,x in enumerate(X) for v in w.WAYS if x['sounds'][v]]
print('answered',len(R),'of',len(need),'| missing',sum(k not in R for k in need)); print('\n'.join(w.verdict(X,R)))
L=lambda i,v:[w.st.word(R[i,v,t])=='lamp' for t in w.TURNS]
for v in('three','right'):
    I=[i for i,x in enumerate(X) if all((i,a,t) in R for a in('ms',v) for t in w.TURNS)]
    print(v,'| requests won',sum(all(L(i,v)) and not all(L(i,'ms')) for i in I if X[i]['half']=='requests'),'lost',sum(all(L(i,'ms')) and not all(L(i,v)) for i in I if X[i]['half']=='requests'),'| others newly taken',[i for i in I if X[i]['half']=='others' and any(L(i,v)) and not any(L(i,'ms'))],'| made taken',[X[i]['line'] for i in I if X[i]['half']=='made' and any(L(i,v))],'by ms',[X[i]['line'] for i in I if X[i]['half']=='made' and any(L(i,'ms'))])
print('two answers that differ',{v:sum(len(set(L(i,v)))==2 for i in range(len(X)) if all((i,v,t) in R for t in w.TURNS)) for v in w.WAYS})
