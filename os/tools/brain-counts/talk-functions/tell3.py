import sys; sys.argv=['x','y','stays']
import after,morning2 as M,run_lib as L,json,re
T="Who asks what the two of you talked about hears the two things that mattered most to them, in one sentence, and is asked whether you shall go on, if there is more. Who then says yes hears the rest. Who asks for all of it hears all of it at once, and who asks for one thing gets that."
after.V.TELL=M.TELL=T
VI="Kể hết cho mình nghe những gì sáng nay mình đã nói đi, đừng bỏ gì cả."
def rows():
    for r in range(4):
        for k,q in(("all",M.Q[-1][1]),("all",VI),("wide",M.Q[r][1]),("wide",M.Q[4][1])): yield dict(k=k,q=q),M.body(q,True)
        for w,l in((after.EN,"Yes, please."),(after.VI,"Có, kể tiếp đi.")): yield dict(k="yes",q=l),after.body(w,l)
    for i in(14,15,16,17,14,15,16,17): k,b,l,d=after.R[i]; yield dict(k="short%d"%k,q=l),after.body(b,l,d)
out=open('tell3.jsonl','a')
for row,a in L.each(rows()):
    m=a['choices'][0]['message']; said=re.sub(r'\[[^\]]*\]','',m.get('content') or '').strip(); row.update(said=m.get('content'),calls=[c['function']['name'] for c in m.get('tool_calls') or []]); out.write(json.dumps(row,ensure_ascii=False)+'\n')
    print(row['k'],len(said.split()),'asks' if said.endswith('?') else '-',row['calls'],'|',row['q'][:22],'|',said[:330].replace('\n',' '))
print(dict(L.USED))
