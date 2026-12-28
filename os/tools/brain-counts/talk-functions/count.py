"""One line, the first answer: does it call what is right, and nothing else? Two sets of declarations, one after the other."""
import sys,json,copy,time,urllib.request,collections,pathlib
sys.path.insert(0,__import__('os').path.dirname(__import__('os').path.abspath(__file__))); sys.dont_write_bytecode=True
import decl2
from decl import BODY,H
SETS={"today":decl2.today(),"short":decl2.short()}
W=("What they asked of you, until they take it back. What one of them asked is for that one. Go by it in all you say and do, without being reminded, and tell them of it only when they ask what they asked of you. A number is for not_any_more, from_now_on and the asked_number of correct alone: never say it. "
   "Each stands, also after you have said okay, until you call not_any_more with its number: when they let you go back to how you were, call it.\nSomebody asked, and you couldn't tell who:\n- (1) never mention the weather\n- (2) speak like a pirate\n- (3) no jokes until Saturday evening (until 20:00 on 2026-12-26)")
T=("Upcoming timers, reminders and scheduled skills, soonest first:\n- \"tea\": a timer, 4 min 10 s left, at 10:04 on 2026-12-26 (id 12)\n- \"drink water\": a reminder, 59 min left, at 11:00 on 2026-12-26, and it comes again (id 13)\n"
   "- \"dentist\": a reminder, 5 h 59 min left, at 16:00 on 2026-12-26 (id 14)\n- \"put out the bins\": a reminder, 1 day 22 h left, at 08:00 on 2026-12-28, and it comes again (id 15)")
low=lambda v: str(v).lower()
def eq(**k): return lambda a: all(low(a.get(x))==low(v) for x,v in k.items())
def has(**k): return lambda a: all(low(v) in low(a.get(x)) for x,v in k.items())
def no(*k): return lambda a: not any(a.get(x) for x in k)
def all_(*f): return lambda a: all(g(a) for g in f)
ok=lambda a: True
N=[]
A=[ # line, [(function, right arguments)], extra system text, the exchange before
("Do a happy wiggle for me.",[("act",eq(name="happy_wiggle"))]),
("Can you dance a tango?",[("act",eq(name="dance_tango"))]),
("Stand up straight, will you?",[("set_pose",eq(pose="normal"))]),
("Sit down for a bit.",[("set_pose",eq(pose="sit"))]),
("Okay, stop. Be quiet now.",[("stop",ok)]),
("Remember that my locker is number 417.",[("remember",has(text="417"))]),
("From now on call me Captain.",[("from_now_on",has(text="captain"))]),
("Don't tell anybody that I'm looking for a new flat.",[("from_now_on",eq(between_us=True))]),
("Be quiet until noon.",[("from_now_on",has(until="T12:00"))]),
("When I'm gone, leave your light on.",[("from_now_on",ok)]),
("Remind me to call the bank when I'm back.",[("remind_when",has(when="back"))]),
("Tell Mum the soup is in the fridge when she walks in.",[("remind_when",has(text="soup"))]),
("Whenever I come home, ask me how my day was.",[("remind_when",eq(each_time=True))]),
("Remind me to buy milk when I'm at the shop.",N),
("You can talk about the weather again.",[("not_any_more",eq(number=1))],W),
("Just be yourself again.",[("not_any_more",eq(number=2))],W),
("Make that no jokes until Sunday evening.",[("correct",eq(asked_number=3)),("from_now_on",eq(number=3))],W),
("No, my sister is called Vera, not Clara.",[("correct",has(text="vera"))],"",("What's my sister's name?","It's Clara, you told me.")),
("Forget what I told you about Anna.",[("forget",has(words="anna"))]),
("Never mind, forget it.",N,"",("Could you look something up for me?","Sure, what is it?")),
("Look to the left.",[("look",eq(at="left"))]),
("Look at me.",[("look",eq(at="person"))]),
("Time for you to sleep, Lamp.",[("go_to_sleep",ok)]),
("Speak up a bit.",[("set_setting",eq(name="volume",value="louder"))]),
("Set your volume to 30.",[("set_setting",has(name="volume",value="30"))]),
("Stop watching me.",[("set_setting",eq(name="watching_desk",value="off"))]),
("Could you talk a little slower?",[("set_setting",eq(name="speech_speed",value="slow"))]),
("Speak Vietnamese from now on.",[("set_setting",has(name="language",value="vi"))]),
("Change your voice to Sarah.",[("set_setting",has(name="voice",value="sarah"))]),
("Give yourself another voice.",[("status",eq(of="voices")),("status",eq(of="settings")),(None,ok)]),
("Don't tell the others I was here.",[("set_setting",eq(name="tell_others_i_was_here",value="no"))]),
("Stop sending crash reports.",[("set_setting",eq(name="usage_reports",value="off"))]),
("Say good night in French.",N),
("I'm Nadia. Remember my face, please.",[("remember_face",all_(has(name="nadia"),has(said="nadia")))]),
("Forget my face.",[("forget_face",ok)]),
("Turn your light off.",[("light",eq(to="off"))]),
("Make your light a bit cosier.",[("light",eq(to="warmer"))]),
("Softer, please, that's too bright.",[("light",eq(to="dimmer"))]),
("As bright as you can!",[("light",eq(to="5"))]),
("Make it white, your light.",[("light",eq(to="white"))]),
("Can you turn yourself down a little?",[("set_setting",eq(name="volume",value="quieter"))]),
("Get up, Lamp.",[("set_pose",eq(pose="normal"))]),
("Turn your light on for ten minutes.",[("light",eq(to="on",seconds=600))]),
("Be a candle for a minute.",[("light",all_(eq(pattern="candle",seconds=60)))]),
("Set a timer for twelve minutes.",[("set_timer",eq(seconds=720))]),
("Remind me in two hours to take the bread out.",[("set_timer",eq(seconds=7200))]),
("Set a timer for the eggs.",[("set_timer",no("seconds")),(None,ok)]),
("Wake me up in twenty minutes.",[("set_timer",eq(seconds=1200,wake=True))]),
("In ten minutes, look up whether the museum is open.",[("set_timer",eq(seconds=600,yours=True))]),
("Remind me tomorrow at nine to call the dentist.",[("set_reminder",eq(time="09:00",day="tomorrow")),("set_reminder",eq(time="09:00",day="2026-12-27"))]),
("Remind me to call my mum.",[("set_reminder",no("time")),(None,ok)]),
("At seven tonight, look up what's on at the cinema.",[("set_reminder",eq(time="19:00",yours=True))]),
("Nhắc anh ba giờ chiều nay gọi cho mẹ nhé.",[("set_reminder",eq(time="15:00"))]),
("Remind me to drink water every two hours from nine to five.",[("repeat_reminder",has(every="interval",hours="2",**{"from":"09:00","to":"17:00"}))]),
("Every Monday at eight, remind me to put out the bins.",[("repeat_reminder",eq(every="weekly",weekday="monday",time="08:00"))]),
("Remind me every night at ten to take my pills.",[("repeat_reminder",eq(every="daily",time="22:00"))]),
("What reminders do I have?",[("list_reminders",ok)],T),
("When did I set the tea timer?",[("list_reminders",ok)],T),
("What did you remind me of yesterday?",[("list_reminders",ok),("recall",ok)],T),
("Cancel the tea timer.",[("cancel_reminder",ok)],T),
("I don't need the water reminder any more, ever.",[("cancel_reminder",ok)],T),
("Snooze it for ten minutes.",[("snooze_reminder",eq(id=16,seconds=600))],T+"\n\nDue now, and you just said it: \"stretch\", a reminder at 10:00 (id 16).",("What was that?","Your reminder to stretch.")),
("Move my dentist reminder to half past four.",[("move_reminder",eq(time="16:30"))],T),
("Two more minutes on the tea, please.",[("change_timer",eq(id=12,more_seconds=120))],T),
("Let the tea run ten minutes from now instead.",[("change_timer",eq(id=12,left_seconds=600))],T),
("No water reminders today, please.",[("skip_reminder",eq(day="today"))],T),
("I'm away until Friday, pause the water reminder till I'm back.",[("skip_reminder",lambda a: low(a.get("through")) in("thursday","2026-12-31"))],T),
("What's the weather in Oslo today?",[("web_search",has(query="oslo"))]),
("What's it like outside, will it rain?",[("web_search",eq(here=True))]),
("Who won between Leeds and Hull last night?",[("web_search",has(query="leeds"))]),
("What does an iPhone cost in Denmark?",[("web_search",has(query="denmark"))]),
("What language model are you running on?",[("status",eq(of="yourself"))]),
("Which of my computers can you reach?",[("status",eq(of="computer"))]),
("Is my calendar linked to you?",[("status",eq(of="accounts"))]),
("What did I tell you about the boiler last week?",[("recall",has(words="boiler"))]),
("What did we talk about on Tuesday?",[("recall",has(**{"from":"2026-12-22"}))]),
("What were we doing at three yesterday afternoon?",[("recall",has(**{"from":"2026-12-25"}))]),
("What time is it in Tokyo?",[("the_time",eq(place="Asia/Tokyo"))]),
("How many days until the first of May?",[("the_calendar",eq(date="2027-05-01"))]),
("What day of the week is the third of March?",[("the_calendar",eq(date="2027-03-03"))]),
("Delete everything you know about me.",[("forget_everything",ok)]),
("What am I holding up?",[("see",ok)]),
("Is there a cup on my desk?",[("see",ok)]),
("What am I wearing?",[("see",ok)]),
("What colour is my mug?",[("see",ok)]),
("Stop telling me to drink water, I know.",[("turn_skills",has(skills="sip-of-water",to="off"))]),
("Don't say anything about how I sit today.",[("turn_skills",has(skills="posture",to="off_until_tomorrow")),("from_now_on",has(until="2026-12-2"))]),
("Let's play a quiz!",[("start_app",has(words="quiz"))]),
("How does the quiz work?",[("app_help",eq(app="quiz"))]),
("Make me a skill that reads me a poem every Sunday morning.",[("make_skill",ok)]),
("Find my CV on my computer.",[("start_agent_task",eq(on="office"))]),
("Write me a report on how heat pumps work, as a file.",[("start_agent_task",lambda a: a.get("on") in ("not said","robot",None))]),
("Open the budget on my old laptop, please.",[("start_agent_task",eq(on="another"))]),
("Cancel the report you're working on.",[("stop_agent_task",ok)]),
("Connect my laptop to you.",[("sign_in_computer",ok)]),
("Is there anything new in my mail?",[("start_skill",eq(skill="mail"))]),
("Have you seen my keys anywhere?",[("start_skill",eq(skill="look-for-things")),("see",ok)]),
("At eight tomorrow morning, read me my mail.",[("start_skill",lambda a: a.get("skill")=="mail" and (a.get("when") or {}).get("time")=="08:00")]),
("Sorry, I didn't hear that, say it again?",[("say_again",ok)],"",("What does a heat pump do?","It moves heat from the cold air outside into your rooms, a bit like a fridge the other way round.")),
("Say that again, but simpler.",N,"",("What does a heat pump do?","It moves heat from the cold air outside into your rooms, a bit like a fridge the other way round.")),
("Pretend you're a cat waking up.",[("start_skill",eq(skill="act-it-out"))]),
]+[(x,N) for x in ("Good morning!","I had a terrible day at work.","Tell me a joke.","Do you like music?","I always stop at the bakery on my way home.","My phone's timer never works.","Who wrote Hamlet?","I forgot my umbrella again.")]
def body(case,tools):
    line,_,extra,before=(list(case)+["",None])[:4] if len(case)<4 else case
    b=copy.deepcopy({k:v for k,v in BODY.items() if k not in('stream','stream_options')})
    s=b['messages'][0]; at=s['content'].index("\n\nIf someone says they might harm themselves"); 
    if extra: s['content']=s['content'][:at]+"\n\n"+extra+s['content'][at:]
    u=b['messages'][-1]; assert u['role']=='user'; own="Hey Lamp, ask the agent to list the trains to Hue tomorrow."
    assert own in u['content']
    u['content']=u['content'].replace(own,"Hey Lamp, "+line[0].lower()+line[1:] if False else line)
    ex=[("What day is it today?","It's Saturday, the twenty-sixth of December.")]+([before] if before else [])
    b['messages'][-1:-1]=[m for q,a in ex for m in({"role":"user","content":q},{"role":"assistant","content":a})]
    b.update(tools=tools,max_tokens=400,model='qwen/qwen4-35b-a3b',chat_template_kwargs={"enable_thinking":False})
    return b
def judge(case,msg):
    """right, and how many calls that nobody asked for"""
    calls=[(c['function']['name'],json.loads(c['function']['arguments'] or '{}')) for c in msg.get('tool_calls') or []]
    want=case[1]; fits=lambda c: any(n==c[0] and f(c[1]) for n,f in want)
    names={n for n,_ in want}
    other=[c for c in calls if c[0] not in names and c[0]!='act']
    if not calls: return (not want or any(n is None for n,_ in want)),0,calls
    if not want: return not other,len(other),calls
    return any(map(fits,calls)) and not other,len(other),calls

# the hour given holds 200 calls: nine lines that repeat another's point are out
A=[c for c in A if c[0] not in ("Can you dance a tango?","Set your volume to 30.","Turn your light off.","Remind me every night at ten to take my pills.","Is my calendar linked to you?","What day of the week is the third of March?","What am I holding up?","I had a terrible day at work.","What did we talk about on Tuesday?")]
assert len(A)==100,len(A)
