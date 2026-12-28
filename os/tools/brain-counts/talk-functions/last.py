"""The 100 lines and "softer"/"put it back" with decl5. python3 -B last.py OUT"""
import sys,json,count,decl5,slot,run_lib as L
D=decl5.short()
def rows():
    for i,c in enumerate(count.A): yield dict(part="all",i=i,line=c[0]),count.body(c,D)
    for r in range(5):
        for line,bef,want in(("A little softer, please.",slot.LI,"light dimmer"),("A little softer, please.",slot.VO,"volume quieter"),("Put it back.",slot.LI,"light 3"),("Put it back.",slot.VO,"volume 50")):
            b=count.body((line,[]),D); b["messages"][-1:-1]=bef; yield dict(part="soft",line=line,want=want),b
if __name__=="__main__":
    out=open(L.H/sys.argv[1],"a"); n=w=0
    for row,a in L.each(rows()):
        m=a["choices"][0]["message"]; row.update(said=m.get("content"),calls=[(c["function"]["name"],c["function"]["arguments"]) for c in m.get("tool_calls") or []])
        if row["part"]=="all": ok,o,_=count.judge(count.A[row["i"]],m); row.update(right=ok,unasked=o); n+=ok; w+=o
        out.write(json.dumps(row,ensure_ascii=False)+"\n"); out.flush()
        if row["part"]=="soft" or not row["right"]: print(row["part"],row.get("want",""),row["line"],"|",row["calls"],"|",(row["said"] or "")[:110].replace("\n"," "))
    print("right",n,"unasked",w,dict(L.USED))
