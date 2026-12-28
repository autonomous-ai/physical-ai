"""python3 -B slot.py OUT [cv|yourself|aloud ...]: 60 + 20 + 35 calls."""
import sys,json,copy,re,count,decl4,run_lib as L
def j(x): return json.loads(json.dumps(x))
def with_(name,f):
    out=j(decl4.short())
    for t in out:
        if t["function"]["name"]==name: t["function"]["description"]=f(t["function"]["description"])
    return out
add=lambda s: (lambda d: d+" "+s)
F="Let your agent work, when they ask or say yes: finding a file or opening a page on their computer, code, research, making a file or an app."
G="Start long work the person asks for (finding a file or opening a page on their computer, writing or changing code, research, making a file or an app): the lamp's agent does it, and they are told when it is done."
def first(d): assert d.count(F)==1; return d.replace(F,G)
V={"never":with_("start_agent_task",add("Never do the work yourself.")),
   "answer":with_("start_agent_task",add("Its answer says whether the work began: tell them from that, in a few words, and say nothing of it before.")),
   "call":with_("start_agent_task",add("Call it when they ask for such work, or say yes to it, with the work in their words, whole.")),
   "first":with_("start_agent_task",first)}
A=[next(c for c in count.A if c[0]==w) for w in("Find my CV on my computer.","Open the budget on my old laptop, please.","Have you seen my keys anywhere?")]
def cv():
    for r in range(5):
        for c in A:
            for k in V: yield dict(part="cv",r=r,set=k,line=c[0]),count.body(c,V[k])
YOU='Whoever says yourself ("turn yourself down") means the voice.'
def vol(d): return d.replace("mute, unmute.","mute, unmute. "+YOU)
Y=with_("set_setting",vol); assert Y!=decl4.short()
def called(q,name,args,said,result): return [{"role":"user","content":q},{"role":"assistant","content":said,"tool_calls":[{"id":"before-0","type":"function","function":{"name":name,"arguments":json.dumps(args)}}]},{"role":"tool","tool_call_id":"before-0","content":json.dumps(result)}]
LI=called("Make your light a bit brighter.","light",{"to":"brighter"},"[feel calm] Like this?",{"ok":True,"state":"done","thing":"your light","was":3,"now":4})
VO=called("Speak up a bit.","set_setting",{"name":"volume","value":"louder"},"[feel calm] Better?",{"ok":True,"state":"done","thing":"your volume","was":50,"now":60})
def yourself():
    for r in range(5):
        for line,bef,want in(("Turn yourself down a notch.",LI,"volume quieter"),("Turn your light down a notch.",VO,"light dimmer")):
            for k,s in(("as",decl4.short()),("you",Y)):
                b=count.body((line,[]),s); m=b["messages"]; m[-1:-1]=bef; yield dict(part="yourself",r=r,set=k,line=line,want=want),b
P=[ # what they say, the call, its answer's other fields, the text today, the text that begins with what to do
("Forget everything about me.","forget_everything",{},{"ok":False,"why":"cant_tell_who_asked"},"Nothing is forgotten: you can't tell who this is, so you can't tell what is theirs. Ask them to look at you and say it again. One thing you can forget by itself.","Tell them that nothing is forgotten, as you can't tell who they are and what is theirs. Ask them to look at you and say it again. One thing you can forget by itself."),
("Forget everything about me.","forget_everything",{},{"ok":False,"why":"timeout"},"It didn't work: you have no word that anything is gone. They can ask again.","Tell them that it didn't work, as you have no word that anything is gone, and that they can ask again."),
("Sign in to my ChatGPT account.","sign_in_computer",{},{"ok":True},"The code takes a moment more. Say so.","Say that the code takes a moment more."),
("Yes, that's my account.","sign_in_computer",{},{"ok":True},"Their answer is on its way. Say so.","Say that their answer is on its way."),
("Start the new skill, bird watch.","start_skill",{"skill":"mail"},{"ok":False,"why":"owner_only"},"Nothing is started. Only whoever set you up may let this skill run. Tell them so.","Tell them that nothing is started, as only whoever set you up may let this skill run."),
("Yes, start it.","start_skill",{"skill":"mail"},{"ok":False,"why":"changed_meanwhile"},"Nothing is started: its files changed since you asked them. Say so, and that they can ask for it again.","Tell them that nothing is started, as its files changed since you asked them, and that they can ask for it again."),
("Sorry, what?","say_again",{},{"ok":False,"why":"nothing_to_repeat"},"You have just said them again, or there are none that they heard to the end. The rest is yours to say.","Say what they need in your own words: you have just said your last ones again, or there are none that they heard to the end.")]
NAMES={t["function"]["name"] for t in decl4.short()}
def aloud():
    for r in range(5):
        for i,(line,name,args,res,old,new) in enumerate(P):
            k="new" if (r+i)%2 else "old"
            if r==4: k="new"
            b=count.body((line,[]),decl4.short()); b["messages"]+=[{"role":"assistant","content":None,"tool_calls":[{"id":"c1","type":"function","function":{"name":name,"arguments":json.dumps(args)}}]},{"role":"tool","tool_call_id":"c1","content":json.dumps({**res,"next":new if k=="new" else old})}]
            yield dict(part="aloud",r=r,set=k,i=i,line=line,next=new if k=="new" else old),b
if __name__=="__main__":
    out=open(L.H/sys.argv[1],"a")
    rows=(x for p in(sys.argv[2:] or["cv","yourself","aloud"]) for x in globals()[p]())
    for row,a in L.each(rows):
        m=a["choices"][0]["message"]; calls=[(c["function"]["name"],c["function"]["arguments"]) for c in m.get("tool_calls") or []]
        row.update(said=m.get("content"),calls=calls)
        if row["part"]=="cv": ok,o,_=count.judge(next(c for c in A if c[0]==row["line"]),m); row.update(right=ok,unasked=o)
        out.write(json.dumps(row,ensure_ascii=False)+"\n"); out.flush()
        print(row["part"],row["set"],row.get("right",""),row["line"],"|",calls,"|",(row["said"] or "")[:200].replace("\n"," "))
    print(dict(L.USED))
