import sys; sys.argv=['x','y','stays']
import after,run_lib as L,json,re
_d=json.dumps
def rows():
    for i in [14,15,16,17]*2:
        k,b,l,d=after.R[i]; q=after.body(b,l,d); m=q['messages'][-1]; r=json.loads(m['content']); r.pop('to_tell'); m['content']=_d(r,ensure_ascii=False); yield dict(k=k,q=l),q
for row,a in L.each(rows()):
    s=(a['choices'][0]['message'].get('content') or ''); print(row['k'],'asks' if s.strip().endswith('?') else '-',s[:220])
print(dict(L.USED))
