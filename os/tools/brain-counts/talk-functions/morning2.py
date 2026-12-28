"""What it tells of a morning with eleven things in it, once recall brought them: today's examples, and with one more."""
import sys,json,time,copy,re,collections
sys.argv=[sys.argv[0]]+sys.argv[1:]
import run_lib as L, decl2
from decl import BODY
DAY=["08:02|Good morning! Did you sleep well?|[feel happy] Morning! Like a log.","08:04|Remember that the plumber comes on Tuesday at ten.|[feel calm] Tuesday at ten, got it.","08:11|What's the weather like in Porto?|[feel curious] Fourteen degrees and sunny there.",
"08:15|My sister lands in Porto today, I'm a bit nervous for her.|[feel calm] [lean] She'll be fine. Will she call you?","08:31|Set a timer for the eggs, six minutes.|[feel calm] Six minutes, starting now.","08:40|Remember that I lent Jonas the blue drill.|[feel calm] The blue drill, with Jonas.",
"08:52|The boiler makes a knocking sound again.|[feel confused] Again? Is it louder than last time?","09:05|I have to finish the slides for Monday.|[feel curious] What are they about?","09:06|About the new bike lanes in our street.|[feel excited] Ooh, bikes!",
"09:20|Make your light warmer, please.|[feel calm] [warm] Like this?","09:33|Remember that the library books are due on the thirtieth.|[feel calm] The thirtieth. I'll keep it.","09:47|Do you think I should call the plumber about the boiler too?|[feel calm] [nod] He's coming on Tuesday anyway. Ask him then."]
TELL="These are twelve things. Who asks what the two of you talked about hears the two that mattered most to them, in one sentence, and is asked whether you shall go on. Who asks for all of it, or for one thing, gets that."
def found(new):
    ls=[f"{t} an unidentified speaker said: {a} (you answered then: {b})" for t,a,b in (x.split('|') for x in DAY)]
    if new: return json.dumps({"ok":True,"found":["on today, Saturday 26 December:\n  - "+"\n  - ".join(ls)],"to_tell":TELL},ensure_ascii=False)
    return json.dumps({"ok":True,"found":["on today, Saturday 26 December:\n  - "+"\n  - ".join(ls)]},ensure_ascii=False)
OLD="- They ask what they wanted you to remember yesterday. You call recall with that day alone, and then you tell them all of it.\n"
NEW=OLD+"- They ask what the two of you talked about last night. You call recall with that day, and then the two things that mattered most to them, and a question: \"Mostly your exam, and the leak in the roof. Shall I go on?\"\n"
Q=[("wide",x) for x in ("What did we talk about this morning?","What have we been talking about today?","Remind me, what were we on about earlier?","What did I tell you this morning?","Sáng nay mình đã nói chuyện gì với nhau nhỉ?")]+[("kept","What did I ask you to remember this morning?"),("one","What did I say about the boiler?"),("all","Tell me everything we talked about this morning, all of it.")]
def body(q,new):
    b=copy.deepcopy({k:v for k,v in BODY.items() if k not in('stream','stream_options')}); s=b['messages'][0]; assert s['content'].count(OLD)==1
    call={"id":"c1","type":"function","function":{"name":"recall","arguments":json.dumps({"from":"2026-12-26"})}}
    b['messages'][-1:]=[{"role":"user","content":"What day is it today?"},{"role":"assistant","content":"It's Saturday, the twenty-sixth of December."},{"role":"user","content":q},{"role":"assistant","content":None,"tool_calls":[call]},{"role":"tool","tool_call_id":"c1","content":found(new)}]
    b.update(max_tokens=400,model='qwen/qwen4-35b-a3b',chat_template_kwargs={"enable_thinking":False}); return b
if __name__=='__main__':
    out=open(L.H/'morning2.jsonl','a')
    def rows():
        for r in range(2):
            for i,(kind,q) in enumerate(Q):
                for new in ((False,True) if (i+r)%2 else (True,False)): yield dict(r=r,kind=kind,q=q,new=new),body(q,new)
    for row,a in L.each(rows()):
        m=a['choices'][0]['message']; said=re.sub(r'\[[^\]]*\]','',m.get('content') or '').strip(); row.update(said=m.get('content'),words=len(said.split()),calls=[c['function']['name'] for c in m.get('tool_calls') or []]); out.write(json.dumps(row,ensure_ascii=False)+'\n'); out.flush()
        print(row['kind'],'NEW' if row['new'] else 'old',row['words'],row['calls'],'|',row['q'],'|',said[:330].replace('\n',' '))
    print(dict(L.USED))
