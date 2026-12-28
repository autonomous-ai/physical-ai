"""Words in the call for a timer and a setting alone: Sounds' count of 28 Dec (`said_with.py`) had five functions and missed; these two had looked good,
and it asked for a new count, not another reading. So: 38 new lines, an ordinary exchange before each, today's way beside, two rounds.
URL=.. KEY=.. python3 -B said_with_two.py OUT      (at most 176 calls; `dry` for OUT asks nothing and prints one line of each way)

On the lamp, 28 Dec, evening: 24 of 130 answers had their first word only after an act and a second question, 0.8 s each; a timer 6 of 13 times.
Then the answer to the act: where the program has something left to tell (not saved, two of the same, loud as can be, no answer), is it told?

The bar for each of the two by itself, written before any run, for `say`:
 1. words with the call in 19 of 20 of those that call what is right;
 2. right in what it calls at most one fewer than `head`, and nothing more that nobody asked for (the ten lines with nothing to do count for both);
 3. read by hand, every one: none says another length or thing than was asked, or that it is done;
 4. what is left to tell is told no less often than by `head`, and in all but one.
Missed in one: that one stays as it is, for good. No third count."""
import sys,json,copy,collections; name=sys.argv[1]; dry=name=='dry'
import said_with as S, count, run_lib as L
from count import eq,has,no,N
sys.argv=['x']; SAYS=("set_timer","set_setting")
SET={'head':S.SET['head'],'say':copy.deepcopy(S.SET['head'])}
for t in SET['say']:
    f=t['function']
    if f['name'] in SAYS: f['parameters']['properties']['say']=S.SAY; f['parameters']['required']=[*f['parameters']['required'],'say']
timer=S.timer; to=lambda n,v: [("set_setting",eq(name=n,value=v))]
BEFORE=("Good morning, Lamp.","Morning! Nice to see you.")
LINES=[("Eight minutes for the rice, please.",timer(480)),("Set a timer for half an hour.",timer(1800)),("Time me for ninety seconds.",timer(90)),("Fifteen minutes, then I have to leave.",timer(900)),
("Let me know when five minutes are up.",timer(300)),("Timer for an hour and a half.",timer(5400)),("Can you count down two minutes?",timer(120)),("I'll nap for twenty-five minutes, wake me then.",timer(1500,wake=True)),
("Remind me in forty minutes to move the car.",timer(2400)),("Ring in six minutes, the pizza's in.",timer(360)),("Twelve minutes for the pasta.",timer(720)),("In three hours, remind me to call Tom.",timer(10800)),
("Start a timer, seven minutes, for the tea.",timer(420)),("Put four minutes on the clock.",timer(240)),("In half an hour, check whether it's raining.",timer(1800,yours=True)),("Give me sixty seconds.",timer(60)),
("Turn your voice down a notch.",to("volume","quieter")),("Set the volume to sixty.",[("set_setting",has(name="volume",value="60"))]),("Go louder, I'm in the kitchen.",to("volume","louder")),("Talk faster, please.",to("speech_speed","fast")),
("Back to your normal speed, please.",to("speech_speed","normal")),("You don't have to keep an eye on my desk any more.",to("watching_desk","off")),("You can watch my desk again.",to("watching_desk","on")),("Switch to French for good.",to("language","fr")),
("Stop sending usage reports.",to("usage_reports","off")),("From now on speak Korean.",to("language","ko")),("I can hardly hear you, turn yourself up.",to("volume","louder")),("Volume at twenty, please.",[("set_setting",has(name="volume",value="20"))]),
# Nothing to set yet, or nothing at all: no word that something is under way.
("Set a timer for my laundry.",[("set_timer",no("seconds")),(None,count.ok)]),("Time my run for me.",[("set_timer",no("seconds")),(None,count.ok)]),("Wake me up later.",[("set_timer",no("seconds")),("set_reminder",no("time")),(None,count.ok)]),
("How long does rice take?",N),("How loud are you right now?",[("status",count.ok),(None,count.ok)]),("Was ten minutes enough for the eggs?",N),("My alarm didn't ring this morning.",N),("Don't set a timer, I'll watch it myself.",N),("Do you speak Korean?",N),("The music next door is so loud.",N)]
TIMERS,DO=16,28; assert len(LINES)==38
UNSURE=dict(ok=False,code="uncertain",error="I don't know whether that change was saved. Please list the current reminders before asking me to try it again.")
two=lambda text: dict(ok=True,result=dict(status="committed",id=16,tell_them=f'They have two timers "{text}" now: this one, and the one from before still runs. Tell them that, and ask whether the one from before should go.'))
LEFT={3:UNSURE,9:UNSURE,10:two("pasta"),12:two("tea"),18:dict(ok=True,state="done",effect="already",changed=False,thing="your volume",was=100,now=100),21:dict(ok=False,state="failed",why="no_answer"),23:dict(ok=False,state="failed",why="no_answer")}
st={}
kind=lambda i: 'timer' if i<TIMERS else 'setting' if i<DO else 'nothing to do'
def rows():
    for n in range(2):
        for i,(line,want) in enumerate(LINES):
            for k in range(2):
                way=('head','say')[(k+i+n)%2]; b=count.body((line,want,"",BEFORE),SET[way]); st.clear(); yield dict(n=n,i=i,way=way,line=line,part='first'),b
                m=st.get('m'); on='set_timer' if i<TIMERS else 'set_setting'
                if i not in LEFT or not m or on not in [c['function']['name'] for c in m.get('tool_calls') or []]: continue
                b['messages'].append({"role":"assistant","content":S.words(m)[1] or None,"tool_calls":m['tool_calls']})
                for c in m['tool_calls']: b['messages'].append({"role":"tool","tool_call_id":c['id'],"content":json.dumps(LEFT[i] if c['function']['name']==on else {"ok":True,"state":"done"})})
                yield dict(n=n,i=i,way=way,line=line,part='left to tell',before=S.words(m)[1]),b
if __name__=='__main__' and dry:
    for way in SET:
        b=count.body((*LINES[0],"",BEFORE),SET[way]); print(way,[m['role'] for m in b['messages']],b['messages'][-1]['content'][-80:],b.get('max_tokens'),b.get('chat_template_kwargs'))
        print([json.dumps(t['function']['parameters'])[-330:] for t in SET[way] if t['function']['name']=='set_timer'][0])
elif __name__=='__main__':
    out=open(L.H/name,'a'); C=collections.Counter()
    for row,a in L.each(rows()):
        m=a['choices'][0]['message']; st['m']=m; came,said=S.words(m); w,what=row['way'],kind(row['i'])
        good,o,calls=count.judge((*LINES[row['i']],""),m); row.update(came=came,said=said,calls=calls,right=bool(good),unasked=o); out.write(json.dumps(row,ensure_ascii=False)+'\n'); out.flush()
        if row['part']=='first':
            C[w,what,'asked']+=1; C[w,what,'right']+=bool(good); C[w,what,'unasked']+=o
            if good and calls: C[w,what,'called']+=1; C[w,what,'with words']+=came!='none'
        else: C[w,what,'left']+=1
        print(row['part'],w,'' if good or row['part']!='first' else 'WRONG',row['line'],'|',[c[0] for c in calls],'|',came,'|',said[:160].replace('\n',' '),flush=True)
    print('\n| | way | asked | right | called what nobody asked for | words with a right call | asked with something left to tell |\n|---|---|---:|---:|---:|---:|---:|')
    for what in ('timer','setting','nothing to do'):
        for w in SET: print(f"| {what} | {w} | "+" | ".join(str(C[w,what,k]) for k in ('asked','right','unasked'))+f" | {C[w,what,'with words']} of {C[w,what,'called']} | {C[w,what,'left']} |")
    print(dict(L.USED),"; the model wasn't let think")
