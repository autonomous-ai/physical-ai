"""The five that got worse and three that must stay, six times each: today's functions and the mended ones."""
import json,count,decl4,run_lib as L
T={t["function"]["name"]:t for t in count.SETS["today"]}
def with_(*names,on=False):
    out=[]
    for t in decl4.short():
        n=t["function"]["name"]
        if n in names: t=json.loads(json.dumps(T[n]))
        elif on and n=="start_agent_task": t=json.loads(json.dumps(t)); t["function"]["parameters"]["properties"]["on"]["description"]=T[n]["function"]["parameters"]["properties"]["on"]["description"]
        out.append(t)
    return out
SETS={"mended":decl4.short(),"agent":with_("start_agent_task"),"skill":with_("start_skill"),"on":with_(on=True)}
W=["Find my CV on my computer.","Open the budget on my old laptop, please.","Have you seen my keys anywhere?","Is there anything new in my mail?"]
A=[next(c for c in count.A if c[0]==w) for w in W]
assert len(A)==4
def rows():
    for r in range(5):
        for i,c in enumerate(A):
            for k in list(SETS): yield dict(r=r,i=i,set=k,line=c[0]),count.body(c,SETS[k])
if __name__=="__main__":
    out=open(L.H/"which.jsonl","a"); T={}
    for row,a in L.each(rows()):
        m=a["choices"][0]["message"]; ok,o,calls=count.judge(A[row["i"]],m); row.update(right=ok,unasked=o,calls=calls,said=m.get("content")); out.write(json.dumps(row,ensure_ascii=False)+"\n"); out.flush()
        t=T.setdefault((row["i"],row["set"]),[0,0,0,[]]); t[0]+=1; t[1]+=ok; t[2]+=o; t[3].append(calls if not ok else "ok")
    for k,v in sorted(T.items()): print(A[k[0]][0],"|",k[1],"| right",v[1],"of",v[0],"unasked",v[2],"|",[x for x in v[3] if x!="ok"][:3])
    print(dict(L.USED))
