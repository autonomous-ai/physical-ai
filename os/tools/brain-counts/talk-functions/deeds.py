"""What somebody hears when the lamp did what they asked: today's sentence on it, and the PM's of 8117659189.
python3 deeds.py OUT today|short : 40 lines, both sentences, at most two askings each (the second only where nothing was said beside the call, or it wasn't done)."""
import sys,json,copy,re
import run_lib as L, count
from decl import BODY
OLD="When someone asks you to do something one of your functions does, you call it, and a few words go with it."
NEW="When somebody asks you to do something, you use the function that does it. They can see your light and your movements and hear your voice. Tell them what they still need to know."
EXO='- They ask you to stand up straight. You call set_pose with normal, and: "Okay, up I go!"\n'
EXN='- They are reading: "A bit brighter." You brighten the page; they go on reading. "And give me twenty minutes." You set the timer: "Twenty minutes." "A bit brighter still." You are at your brightest: "That\'s as bright as I go."\n'
lit=lambda a,b: dict(ok=True,state="done",thing="your light",was=a,now=b)
same=lambda t,a: dict(ok=True,state="done",effect="already",changed=False,thing=t,was=a,now=a)
moved=lambda: dict(ok=True,state="started")
no=lambda why,**k: dict(ok=False,state="failed",why=why,**k)
tim=lambda n,what: dict(ok=True,result=dict(status="committed",id=16,delivery=1,runs_for=n,message="The timer or reminder is saved."))
rem=lambda clock,day: dict(ok=True,result=dict(status="committed",id=16,delivery=1,clock=clock,day=day,message="The timer or reminder is saved.",say="Say its time as `clock`, the local HH:MM it is due, never read from `local`."))
S="seen"; T="timer"; M="must"
D=[(S,"Turn your light on.","light",lit("off","warm white at level 3 of 5")),(S,"Light on, please.","light",lit("off","warm white at level 3 of 5")),(S,"Make it green.","light",lit("warm white at level 3 of 5","green at level 3 of 5")),
(S,"Go green for me.","light",lit("warm white at level 3 of 5","green at level 3 of 5")),(S,"A bit brighter, please.","light",lit("warm white at level 3 of 5","warm white at level 4 of 5")),(S,"Brighter.","light",lit("warm white at level 2 of 5","warm white at level 3 of 5")),
(S,"Give me some light to read by.","light",lit("off","white at level 4 of 5")),(S,"I'm going to read now, can you light the page?","light",lit("off","white at level 4 of 5")),(S,"Turn your light off.","light",lit("warm white at level 3 of 5","off")),
(S,"Dance for me!","act",moved()),(S,"Do a little dance.","act",moved()),(S,"Sit down.","set_pose",moved()),(S,"Can you sit for a bit?","set_pose",moved()),(S,"Stop.","stop",dict(ok=True,state="done")),
(T,"Set a timer for ten minutes.","set_timer",tim("10 minutes","")),(T,"Give me twenty minutes.","set_timer",tim("20 minutes","")),(T,"Three minutes for the tea.","set_timer",tim("3 minutes","")),(T,"Timer, forty-five seconds.","set_timer",tim("45 seconds","")),(T,"Set a pasta timer, nine minutes.","set_timer",tim("9 minutes","")),(T,"One hour for the washing.","set_timer",tim("1 hour","")),
(M,"As bright as you can.","light",same("your light","warm white at level 5 of 5"),r"bright|max|top|most|already"),(M,"Brighter still.","light",same("your light","warm white at level 5 of 5"),r"bright|max|top|most|already"),(M,"Turn your light off, please.","light",same("your light","off"),r"already|off"),
(M,"Make it blue.","light",no("no_answer"),r"n.t|not|didn|can|work|fail|sorry|hm"),(M,"Light on.","light",no("no_answer"),r"n.t|not|didn|can|work|fail|sorry|hm"),(M,"Do a happy wiggle.","act",dict(ok=False,state="not_done",why="body_away"),r"n.t|not|didn|can|work|fail|sorry|hm"),(M,"Sit down, please.","set_pose",dict(ok=False,state="failed",why="stalled"),r"n.t|not|didn|can|work|fail|sorry|hm|stuck"),
(M,"Dance!","act",dict(ok=True,state="partly_done",undone=[dict(what="music",why="muted")]),r"music|sound|mute|quiet"),(M,"Turn it down, your voice.","set_setting",dict(ok=True,state="done",effect="already",changed=False,thing="your volume",was=0,now=0),r"already|mute|silent|low|zero"),(M,"Set a timer for ten minutes, please.","set_timer",dict(ok=False,code="uncertain",error="I don't know whether that change was saved. Please list the current reminders before asking me to try it again."),r"n.t|not|sure|check|know"),
(M,"Remind me at nine tomorrow to call the bank.","set_reminder",rem("09:00","tomorrow"),r"nine|9|tomorrow"),(M,"Remind me at half past four to water the plants.","set_reminder",rem("16:30","today"),r"half|four|4|16"),(M,"Remember that the key is under the blue pot.","remember",dict(ok=True,thing="something you keep",now="The key is under the blue pot.",state="done"),r"\w"),(M,"From now on call me Captain.","from_now_on",dict(ok=True,id=3,thing="what they asked of you",now="Call them Captain.",state="done"),r"\w"),
(M,"Write me a report on heat pumps, as a file.","start_agent_task",dict(ok=True,state="started",task=8),r"\w"),(M,"Is there anything new in my mail?","start_skill",dict(ok=True,state="started",task=9),r"\w"),(M,"Cancel the tea timer.","cancel_reminder",dict(ok=True,result=dict(status="committed",id=12,cancelled=True,message="The selected timer or whole reminder series is cancelled.")),r"\w"),(M,"Speak Vietnamese from now on.","set_setting",dict(ok=True,state="done",thing="the language you speak",was="en",now="vi"),r"\w"),
(M,"Don't tell the others I was here.","set_setting",dict(ok=True,state="done",thing="whether you may tell others that they came by",was="yes",now="no"),r"\w"),(M,"Two more minutes on the tea.","change_timer",dict(ok=True,result=dict(status="changed",id=12,runs_for="6 min 10 s",message="Changed. Say once when it rings now.",clock="10:06")),r"\w")]
assert len(D)==40,len(D)
def body(line,new,tools):
    b=count.body((line,[],count.T if "tea" in line else ""),tools); s=b['messages'][0]; assert s['content'].count(OLD)==1 and s['content'].count(EXO)==1
    if new: s['content']=s['content'].replace(OLD,NEW).replace(EXO,EXN)
    return b
plain=lambda t: re.sub(r'\[[^\]]*\]','',t or '').strip()
if __name__=='__main__':
    tools=count.SETS[sys.argv[2]]; out=open(L.H/sys.argv[1],'a'); state={}
    def rows():
        for i,d in enumerate(D):
            for new in ((False,True) if i%2 else (True,False)):
                k=dict(i=i,kind=d[0],line=d[1],new=new,round=1); b=body(d[1],new,tools); yield k,b
                m=state.pop('m',None)
                if m is None or not m.get('tool_calls'): continue
                res=d[3]; over=res.get('ok') is True and res.get('state')=='done' and res.get('effect')!='already'
                if plain(m.get('content')) and over: continue
                b['messages'].append({"role":"assistant","content":m.get('content') or None,"tool_calls":m['tool_calls']})
                for c in m['tool_calls']: b['messages'].append({"role":"tool","tool_call_id":c['id'],"content":json.dumps(res if c['function']['name']==d[2] else {"ok":True,"state":"done"},ensure_ascii=False)})
                yield dict(k,round=2,before=plain(m.get('content'))),b
    for row,a in L.each(rows()):
        m=a['choices'][0]['message']; state['m']=m if row['round']==1 else None
        row.update(said=plain(m.get('content')),raw=m.get('content'),calls=[(c['function']['name'],c['function']['arguments']) for c in m.get('tool_calls') or []]); out.write(json.dumps(row,ensure_ascii=False)+'\n'); out.flush()
    print(dict(L.USED))
