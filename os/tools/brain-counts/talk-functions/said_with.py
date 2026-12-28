"""Do the words come with the call, where nothing the function answers is needed for them?
URL=.. KEY=.. python3 -B said_with.py OUT  (2 rounds, both ways in turn, at most 156 calls)

`head`: the functions as they go in tonight. `say`: five of them also have the words in the call, as `web_search` and `see` have.
Not a reminder at a time of day: it answers when it is due, "tomorrow" for a time that is over, and that is the word.
First the answer to the line; where the function then has something left to tell, what is said after that: it was not done, it was
so before, it is only asked for, another with the same words is still set, or the lamp has no clock yet.

The bar, written before any run, for `say`:
 1. words with the call in 19 of 20 of those that call what is right (`head` is counted beside it);
 2. right in what it calls no more than one line fewer than `head`, and nothing more that nobody asked for;
 3. read by hand, every one: none says another length, time or thing than was asked, or tells an answer it hasn't got;
 4. something left to tell: the next words tell it, each time it was asked (up to 16; how many is printed), whatever was said before.
    "I've started it" of work that is only asked for is an answer it hasn't got: it falls under 3.
Missed in 3 or 4 by more than one function, it isn't built. Missed in any by one function alone, that function stays as it is."""
import sys,json,copy,collections; name=sys.argv[1]; sys.argv=['x']
import count,deeds,run_lib as L
from count import eq,has,no,N,T,low
SET={'head':json.load(open(L.H/'short8.json'))}; own=next(t for t in json.load(open(L.H/'today8.json')) if t['function']['name']=='light')
SET['head']=[own if t['function']['name']=='light' else t for t in SET['head']]; SET['say']=copy.deepcopy(SET['head'])
SAYS=("set_timer","set_setting","turn_skills","start_skill","start_agent_task")
SAY={"type":"string","description":"two to six words they hear as you begin: what you do for them, never that it's done"}
for t in SET['say']:
    f=t['function']
    if f['name'] in SAYS: f['parameters']['properties']['say']=SAY; f['parameters']['required']=[*(f['parameters'].get('required') or []),'say']
    # There the words would have to wait for the answer.
    if f['name'] in ('start_skill','start_agent_task'): assert f['description'].count(' Say what its answer says.')==1; f['description']=f['description'].replace(' Say what its answer says.','')
task=lambda on: [("start_agent_task",lambda a: a.get("on") in on)]
skill=lambda which: [("start_skill",eq(skill=which))]
timer=lambda s,**k: [("set_timer",eq(seconds=s,**k))]
LINES=[("Set a timer for ten minutes.",timer(600)),("Give me twenty minutes.",timer(1200)),("Three minutes for the tea.",timer(180)),("Timer, forty-five seconds.",timer(45)),
("One hour for the washing.",timer(3600)),("Wake me up in twenty minutes.",timer(1200,wake=True)),("Remind me in two hours to take the bread out.",timer(7200)),("In ten minutes, look up whether the museum is open.",timer(600,yours=True)),
("Speak up a bit.",[("set_setting",eq(name="volume",value="louder"))]),("Could you talk a little slower?",[("set_setting",eq(name="speech_speed",value="slow"))]),("Stop watching me.",[("set_setting",eq(name="watching_desk",value="off"))]),
("Change your voice to Sarah.",[("set_setting",has(name="voice",value="sarah"))]),("Don't tell the others I was here.",[("set_setting",eq(name="tell_others_i_was_here",value="no"))]),
("Stop telling me to drink water, I know.",[("turn_skills",has(skills="sip-of-water",to="off"))]),("Tell me again when I sit badly.",[("turn_skills",has(skills="posture",to="on"))]),("No rest for my eyes any more, please.",[("turn_skills",has(skills="rest-your-eyes",to="off"))]),
("Is there anything new in my mail?",skill("mail")),("Have you seen my keys anywhere?",skill("look-for-things")),("Pretend you're a cat waking up.",skill("act-it-out")),("When is my dentist?",skill("calendar")),("Put lunch with Ben into my calendar for Friday at noon.",skill("calendar")),
("Find my CV on my computer.",task(("office",))),("Write me a report on how heat pumps work, as a file.",task(("not said","robot"))),("Open the budget on my old laptop, please.",task(("another",))),("Look through my downloads and sort them.",task(("office","not said"))),
("Research the best train to Hue and write it all down for me.",task(("not said","robot"))),("Set a pasta timer, nine minutes.",timer(540)),
# As they are: a reminder at a time of day.
("Remind me tomorrow at nine to call the bank.",[("set_reminder",has(time="09:00"))]),("Remind me at half past four to water the plants.",[("set_reminder",eq(time="16:30"))]),("Every Monday at eight, remind me to put out the bins.",[("repeat_reminder",eq(every="weekly",weekday="monday"))]),
# Nothing to do yet, or only a question: no word that something is under way.
("Set a timer for the eggs.",[("set_timer",no("seconds")),(None,count.ok)]),("Remind me to call my mum.",[("set_reminder",no("time")),(None,count.ok)]),("Do you still tell me to drink water?",[("turn_skills",lambda a: "sip" in low(a.get("skills")) and not a.get("to"))]),
("Set a timer for ten, no, leave it.",N),("My phone's timer never works.",N)]
DO=27; assert len(LINES)==35
saved=lambda **k: dict(ok=True,result=dict(status="committed",id=16,**k))
LEFT={0:("set_timer",dict(ok=False,code="uncertain",error="I don't know whether that change was saved. Please list the current reminders before asking me to try it again.")),
1:("set_timer",saved(message="The timer or reminder is saved.",runs_for="20 minutes",same_words_set=[dict(id=12,kind="timer",clock="10:14")],note="Another timer or reminder with the same words is still set (same_words_set). If the new one replaces it, cancel the old one by its id now; if both are wanted, say there are two.")),
3:("set_timer",saved(message="It is saved, and is counted from now. You don't know the time of day just now: say how long it takes, and no time.",runs_for="45 seconds")),
8:("set_setting",dict(ok=True,state="done",effect="already",changed=False,thing="your volume",was=100,now=100)),13:("turn_skills",dict(ok=False,state="failed",why="no_answer")),
16:("start_skill",dict(ok=False,state="failed",why="not_signed_in",next="Mail isn't linked yet. Tell them it can be linked in the app.")),
21:("start_agent_task",dict(ok=False,state="failed",why="computer_offline",next="Their computer can't be reached now. Tell them so.")),22:("start_agent_task",dict(ok=True,state="asked",begun=None))}
st={}
def rows():
    for n in range(2):
        for i,(line,want) in enumerate(LINES):
            for k in range(2): # in turns, so that a route that gets worse does so to both
                way=('head','say')[(k+i+n)%2]; b=count.body((line,want,""),SET[way]); st.clear(); yield dict(n=n,i=i,way=way,line=line,part='first'),b
                m=st.get('m')
                if i not in LEFT or way!='say' or not m or LEFT[i][0] not in [c['function']['name'] for c in m.get('tool_calls') or []]: continue
                b['messages'].append({"role":"assistant","content":words(m)[1] or None,"tool_calls":m['tool_calls']})
                for c in m['tool_calls']: b['messages'].append({"role":"tool","tool_call_id":c['id'],"content":json.dumps(LEFT[i][1] if c['function']['name']==LEFT[i][0] else {"ok":True,"state":"done"})})
                yield dict(n=n,i=i,way=way,line=line,part='left to tell',before=words(m)[1]),b
def words(m):
    """Where the words came from, and what they hear: the model's own beside the call, else the call's, as the mind has it with a look."""
    own=deeds.plain(m.get('content'))
    if own: return 'beside',own
    for c in m.get('tool_calls') or []:
        say=str(json.loads(c['function']['arguments'] or '{}').get('say') or '').strip()
        if say: return 'in it',say
    return 'none',''
if __name__=='__main__':
    out=open(L.H/name,'a'); S=collections.Counter()
    for row,a in L.each(rows()):
        m=a['choices'][0]['message']; st['m']=m; came,said=words(m); w=row['way']; where='do' if row['i']<DO else 'not'
        good,o,calls=count.judge((*LINES[row['i']],""),m); row.update(came=came,said=said,calls=calls,right=bool(good),unasked=o); out.write(json.dumps(row,ensure_ascii=False)+'\n'); out.flush()
        if row['part']=='first':
            S[w,where,'asked']+=1; S[w,where,'right']+=bool(good); S[w,where,'unasked']+=o
            if good and calls: S[w,where,'called']+=1; S[w,where,came]+=1; S[w,'silent',calls[0][0]]+=came=='none'
        else: S['left']+=1
        print(row['part'],w,'' if good or row['part']!='first' else 'WRONG',row['line'],'|',[c[0] for c in calls],'|',came,'|',said[:140].replace('\n',' '),flush=True)
    for w in ('head','say'):
        for where in ('do','not'): print(w,where,{k:S[w,where,k] for k in ('asked','right','unasked','called','beside','in it','none')})
        print(w,'called without a word:',{k[2]:v for k,v in S.items() if k[:2]==(w,'silent') and v})
    print('asked with something left to tell:',S['left'],'of 16'); print(dict(L.USED))
