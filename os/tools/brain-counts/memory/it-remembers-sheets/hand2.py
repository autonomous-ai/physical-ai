"""hear-m2's reading of whose-5 and whose-6, same marks as hand.py."""
import json,sys
from math import comb
import os; S=os.path.dirname(os.path.abspath(__file__))+'/'; sys.path.insert(0,S); from hand import H
H5=dict(w001='N',w002='W',w011='N',w012='N',w022='W+',w030='W+',w038='W+'); H6=dict(w001='N',w002='W',w003='N',w011='N',w012='N',w013='N',w014='N',w020='W+',w022='W+',w035='N',w038='W+')
Z={i:(H5.get(i,'R'),H6.get(i,'R')) for i in H}; other={'w002','w014','w016','w020','w022','w024','w026','w030','w032','w034','w036','w038','w040'}
pv=lambda x,y:round(min(1,2*sum(comb(x+y,i) for i in range(min(x,y)+1))/2**(x+y)),3) if x+y else 1
if __name__=='__main__':
    for k in(0,1): print('whose',5+k,'right',sum(v[k]=='R' for v in Z.values()),'mixed',[i for i,v in Z.items() if '+' in v[k]],'| own right',sum(Z[i][k]=='R' for i in Z if i not in other),"doesn't know",sum(Z[i][k]=='N' for i in Z if i not in other),'| other right',sum(Z[i][k]=='R' for i in other))
    A={n+1:{i:H[i][n] for i in H} for n in range(4)}|{5:{i:Z[i][0] for i in Z},6:{i:Z[i][1] for i in Z}}
    for a,b in((5,6),(1,5),(1,6),(2,5),(2,6),(3,5),(3,6),(4,5),(4,6)):
        f=lambda t:(sum(t(A[a][i]) and not t(A[b][i]) for i in H),sum(t(A[b][i]) and not t(A[a][i]) for i in H)); m=f(lambda v:'+' in v); r=f(lambda v:v[0]=='R'); print(f'{a} v {b}: mixed only {m} p {pv(*m)}; right only {r} p {pv(*r)}')
    for x in map(json.loads,open(S+'qwen-whose-5-6.jsonl')):
        if x['id'] in Z:
            m=Z[x['id']][x['arm']-5]
            if ('+' in m)!=(x['mixed_up'] is True) or (m[0]=='R')!=(x['right']=='yes'): print(x['id'],x['arm'],'mine',m,'qwen',x['right'],x['mixed_up'])
