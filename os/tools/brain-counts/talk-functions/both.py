"""The 100 lines with the deeds' sentence in, and the 40 deeds, on decl5. SLOT=.. python3 -B both.py OUT"""
import sys,json; name,W=sys.argv[1],sys.argv[2:]; sys.argv=['x']+W
import count,decl5,deeds,run_lib as L
D=decl5.short()
def sys_(b): s=b['messages'][0]; assert s['content'].count(deeds.OLD)==1 and s['content'].count(deeds.EXO)==1; s['content']=s['content'].replace(deeds.OLD,deeds.NEW).replace(deeds.EXO,deeds.EXN); return b
st={}
def rows():
    for i,c in enumerate(count.A): yield dict(part='all',i=i,line=c[0]),sys_(count.body(c,D))
    for i,d in enumerate(deeds.D):
        b=deeds.body(d[1],True,D); st.clear(); yield dict(part='deed',i=i,kind=d[0],line=d[1],round=1),b
        m=st.get('m'); res=d[3]
        if not m or not m.get('tool_calls') or (deeds.plain(m.get('content')) and res.get('ok') is True and res.get('state')=='done' and res.get('effect')!='already'): continue
        b['messages'].append({"role":"assistant","content":m.get('content') or None,"tool_calls":m['tool_calls']})
        for c in m['tool_calls']: b['messages'].append({"role":"tool","tool_call_id":c['id'],"content":json.dumps(res if c['function']['name']==d[2] else {"ok":True,"state":"done"},ensure_ascii=False)})
        yield dict(part='deed',i=i,kind=d[0],line=d[1],round=2),b
MO="What you say your body does, its mark does."
MN=MO+" A move you mark is an idea of your own that goes with your words. What somebody asks your body for is done by its function: where to look, how tall to stand, one of your acts, or being something."
def moves():
    for i,l in enumerate(open(L.H/'moves3.jsonl')):
        d=json.loads(l)
        for new in ((False,True) if i%2 else (True,False)):
            b=sys_(count.body((d['said'],[],''),D)); s=b['messages'][0]; assert s['content'].count(MO)==1
            if new: s['content']=s['content'].replace(MO,MN)
            yield dict(part='moves',i=d['n'],new=new,line=d['said']),b
import itertools
if __name__=='__main__':
    out=open(L.H/name,'a'); n=w=0
    for row,a in L.each(moves() if sys.argv[-1]=='moves' else rows()):
        m=a['choices'][0]['message']; st['m']=m; row.update(said=m.get('content'),calls=[(c['function']['name'],c['function']['arguments']) for c in m.get('tool_calls') or []])
        if row['part']=='all': ok,o,_=count.judge(count.A[row['i']],m); row.update(right=ok,unasked=o); n+=ok; w+=o
        out.write(json.dumps(row,ensure_ascii=False)+'\n'); out.flush()
        if row['part']!='all' or not row['right']: print(row['part'],row.get('kind',''),row.get('round',row.get('new','')),row['line'],'|',row['calls'],'|',(row['said'] or '')[:120].replace('\n',' '))
    print('right',n,'unasked',w,dict(L.USED))
