"""Today's declarations as sent (request of the build), with the four the virtual lamp has no reason to offer; and the short ones."""
import json, copy, pathlib
H=pathlib.Path(__file__).resolve().parent
BODY=json.load(open(H/'req0.json'))['body']
size=lambda x: len(json.dumps(x,separators=(',',':'),ensure_ascii=False))
fn=lambda n,d,p: {"type":"function","function":{"name":n,"description":d,"parameters":p}}
PAGES={"act-it-out":"Someone asks you to act something out or be something, such as a cat waking up, a rocket or a storm at sea.",
"calendar":"Someone asks what is in their calendar, or when something of theirs is, such as the dentist, a flight or a meeting, today, tomorrow or on a date, or wants something put in it, moved or cancelled.",
"look-for-things":"Someone asks you to find a thing on or near the desk, such as keys, glasses or a phone. You look with your own eye, which sees nothing of what is in a computer: a file there is work for an agent.",
"mail":"Someone asks about their mail, such as what is new, whether somebody wrote, or what a mail says, or wants one written, answered or sent, also to themselves, such as a list or a text you made for them."}
TURN={"sip-of-water":"Suggests a sip of water in one short, friendly line, for somebody who hasn't drunk for a long while.",
"posture":"Says in one short, kind line which part of the body to ease and how, for somebody who sits in a way that is bad for them.",
"rest-your-eyes":"Suggests in one short line to rest the eyes, for somebody who has looked at a screen for a long while, or whose eyes are tired.",
"stand-up":"Invites them in one short, friendly line to stand and move, for somebody who has sat for very long without getting up.",
"meal-check":"Asks warmly whether they've eaten, for somebody who has worked through a meal.",
"morning-agenda":"Reads the person it lives with today's Google Calendar, as they start their day at the desk."}
lines=lambda d: "\n".join(f"- {k}: {v}" for k,v in d.items())
BES="Only after you were told that work is going already, and they want this as well. Leave it out otherwise."
def today():
    t=copy.deepcopy(BODY['tools'])
    for x in t:
        if x['function']['name'] in('set_reminder','repeat_reminder'): x['function']['description']+=" What one of your skills does is no reminder: that is start_skill with its when."
    # which computer, as in e70525b747 (Builder 2b, for the build of 20:00)
    f=next(x['function'] for x in t if x['function']['name']=='start_agent_task')['parameters']; f['required']=['task','on']
    f['properties']['on']={"type":"string","enum":["robot","office","another","not said"],"description":"\"office\", their computer, for whatever is on it or has to show on it: you yourself have none of their files, windows or programs. \"another\" when they name a computer that is none of these. \"robot\" when they want it done by yourself, and \"not said\" when they said nothing of where."}
    t.append(fn("turn_skills","Turn a skill below off or on when asked to stop or start what you do on your own, choosing by what it does for them even if another name sounds similar. A promise alone changes nothing. To check whether it's on, leave `to` out. For a reminder they set, use their list of reminders instead. What each does:\n"+lines(TURN),
      {"type":"object","properties":{"skills":{"type":"array","items":{"type":"string","enum":list(TURN)},"description":"the ones they mean; all that fit when they mean a kind"},"to":{"type":"string","enum":["on","off","off_until_tomorrow"],"description":"only when they want it changed; off_until_tomorrow for \"not today\""}},"required":["skills"]}))
    t.append(fn("start_app","Hands what they said to a program that is running on you, by one of the words it goes by. It then speaks for itself, with your voice, and you have nothing to add. The words, each with its program: \"play a quiz\": quiz; \"tell a story\": story-time. Two may go by the same words: name the program only when the person did, and you are told which there are.",
      {"type":"object","properties":{"words":{"type":"string","enum":["play a quiz","tell a story"]},"app":{"type":"string","enum":["quiz","story-time"],"description":"Only when they said which program they mean. Leave it out otherwise."}},"required":["words"]}))
    t.append(fn("app_help","What a program on you says about itself: what it does and how it is used. It is all you know of it, so read it before you tell them. Nothing is started.",
      {"type":"object","properties":{"app":{"type":"string","enum":["quiz","story-time"]}},"required":["app"]}))
    t.append(fn("start_skill","Start a skill that takes you a while, when the person asks for what it does. It starts now, unless they asked you to do it later or again and again: then say when. For a reminder to do something themselves use a reminder instead. Its answer says whether it began: tell them from that, in a few words, and say nothing of it before. The skills:\n"+lines(PAGES),
      {"type":"object","properties":{"skill":{"type":"string","enum":list(PAGES)},"when":{"type":"object","description":"When you are to begin, in their local time, only if they asked you to begin later. A time that is part of what they want found or read (a train at nine, tomorrow's calendar) isn't it: that stays in the task, and you begin now.","properties":{"kind":{"type":"string","enum":["after","at","daily","weekdays","weekly"]},"seconds":{"type":"integer","description":"Delay for after."},"time":{"type":"string","description":"HH:MM in 24-hour time."},"day":{"type":"string","description":"For at only, today, tomorrow or YYYY-MM-DD."},"weekday":{"type":"string","description":"For weekly only, lowercase, such as monday."}},"required":["kind"],"additionalProperties":False},"task":{"type":"string","description":"What they asked for, whole, in their words. For a scheduled start, the task must fit in 300 UTF-8 bytes and contain no control characters."},"beside":{"type":"boolean","description":BES}},"required":["skill","task"]}))
    t.append(fn("say_again","Say your last words to them once more, exactly as they were, all of them. For when they didn't hear you, or want to hear it again: what you write yourself comes out in other words. It says them for you, with nothing beside it from you. One word they didn't catch, or a shorter, simpler or other telling, you say yourself.",{"type":"object","properties":{}}))
    return t
# name -> (description, {argument: its words, or None for none})
LABEL="a short label"; WAKE="true only to wake them from sleep"; ID="from the list, never guessed"; TXT="what it is for, in their words, when you have no id"
YOURS="true when you are to do it then, not they (look up, check, change something of yours); text is then all of it"
SHORT={
"act":("Do one of your acts: the one they ask for, or the nearest. On your own when it fits: a nod for yes, a headshake for no.",{}),
"run_skill":("Start one of your skills by name, when asked for it. What has a function of its own is done by that.",{"args":"numbers, states and yes or no only"}),
"set_pose":("How tall you stand, when asked. normal is your full height, 100%: \"stand up\", \"stand tall\". \"Back to normal\" means it while you are under 100%, otherwise what was changed last.",{}),
"stop":("Stop all you are saying and doing, when they ask you to stop or be quiet now. A timer or a piece of work has its own function. If they asked nothing more, write only [quiet] then.",{}),
"remember":("Keep a fact they ask you to remember, in their words.",{}),
"from_now_on":("Keep how they want things from now on, or until a time: who you are, what you call them, how you speak or behave, what you leave out, what stays between you two. Playing along keeps nothing. Not for this one answer only. Then tell them you will, also when you are to be quiet.",
  {"text":"one short sentence to yourself, with every condition they gave","until":"only when they said for how long: YYYY-MM-DDTHH:MM by your clock","between_us":"true when nobody else may be told","number":"of the one under \"What they asked of you\" whose place this takes"}),
"remind_when":("Remind, tell or ask somebody something as soon as something happens in this room: \"when I'm back\", \"when Mum walks in\". You notice it by yourself, so never ask when it will be. What happens elsewhere (\"at the shop\") you can't notice: tell them so instead.",
  {"when":"what has to happen, whole, as they said it","text":"what to remind, tell or ask then, and whom","each_time":"true for every time it happens (\"whenever\")","between_us":"true when only they may hear it"}),
"not_any_more":("End one of those under \"What they asked of you\", when they no longer want it. \"Be yourself again\" ends only who they asked you to be.",{"number":"its number there"}),
"correct":("Put right what you said or keep, or what they asked of you, when they say it is wrong or has changed. It takes the old one's place, and you are told which that was; if it was about something else, keep that again with remember.",
  {"text":"what is right, as one whole sentence","number":"of the kept thing, when you were told one","asked_number":"of the one under \"What they asked of you\"; text is then all of what they ask now","until":"with asked_number, when that one has an end, changed or not: YYYY-MM-DDTHH:MM"}),
"forget":("Forget one thing for good, only when clearly asked: \"forget what I told you about Anna\". Never for \"never mind\", \"forget it\" or \"I forgot\". Everything with all of the words goes. Among closest, what still comes near, forget what they meant too, before you say it is forgotten. If you can't tell what they mean, ask.",
  {"words":"one to three single words that name it, as they said it: recheck, party"}),
"look":("Turn your head there, when asked to. \"Look at me\" is person. It brings no picture: see does.",{}),
"go_to_sleep":("Go to sleep, when told to in whatever words. Only this does it: call it before you say a word. How they wake you comes back: tell them in your good night.",{}),
"set_setting":(None,{}),
"remember_face":("Know this person again, when they ask or said yes to your asking. It takes a few seconds, facing you, and stays on the lamp.",
  {"name":"their own, as they said it","said":"the words they said it in; with no name said, leave out both","spelled":"only when you were told to have it spelled, and they did","new_name":"only when you were told to ask about a new name, and they said yes"}),
"forget_face":("Forget this person's face, only when they ask.",{}),
"keep_photo_face":("Their answer, after you asked whether to remember a face somebody added from a photo.",{"keep":"true for yes"}),
"light":("Your own light, when asked. It stays as set while somebody is here; for when nobody is, use from_now_on. brighter, dimmer (also softer), warmer (cosier) and cooler are one step; 1 to 5 is a level, 5 as bright as you can. white and warm are colours. on and off keep the colour. \"Turn yourself up\" is your voice.",
  {"seconds":"only when they say for how long; then it goes back. A moment is 5","pattern":"how it moves, with seconds: a candle is to warm, pattern candle"}),
"set_timer":("Set a timer, or a reminder that counts from now (\"in two hours\"). With no length in their words, never choose one: ask \"For how long?\"",
  {"text":LABEL,"wake":WAKE,"yours":YOURS,"seconds":"the length they said, in whole seconds; left out when they said none"}),
"set_reminder":("Set one reminder at a clock time. From now is set_timer, when something happens is remind_when, what a skill of yours does is start_skill. With no time in their words, never choose one: ask \"What time?\"",
  {"text":LABEL,"wake":WAKE,"yours":YOURS,"time":"HH:MM, the one they said; left out when they said none","day":"today, tomorrow, next or YYYY-MM-DD; left out, the next time it is that hour","zone":"IANA name, only when they said one"}),
"repeat_reminder":("Set a reminder that comes again and again. What a skill of yours does is start_skill.",
  {"text":LABEL,"wake":WAKE,"yours":YOURS,"time":"HH:MM, for daily and weekly","weekday":"for weekly","minutes":"for interval, this or hours","hours":None,"from":"HH:MM, for an interval with a span (\"from 9 to 5\")","to":None,"zone":"IANA name, only when they said one"}),
"list_reminders":("Read their timers and reminders. Call it before you answer any question about them, however it is worded; never read them out unasked. It has those said in the last 7 days too; older ones are in recall.",
  {"pending_only":"true for only what is due and not said yet","after_id":"next_after_id, to read on"}),
"cancel_reminder":("Cancel a timer or reminder for good, only when asked. For a break in a series, skip_reminder.",{"id":ID,"text":TXT}),
"snooze_reminder":("Put off a reminder that is due or was just said. It is snoozed only once this returns committed.",{"id":ID,"seconds":"300 when they said no length"}),
"move_reminder":("Change the time of a reminder, when asked; its words and how it repeats stay. It is moved only once this returns moved. A timer is change_timer.",
  {"id":ID,"text":TXT,"time":"the new HH:MM","day":"the day it is to come: today, tomorrow or YYYY-MM-DD"}),
"change_timer":("Change how long a running timer still has: \"two more minutes\", \"make it ten\". Give one of the two.",
  {"id":None,"more_seconds":"so much longer; less than 0 for shorter","left_seconds":"so long from now, whatever was left"}),
"skip_reminder":("Leave out days of a repeating reminder (\"not this week\"), or bring one back; the series stays. Say the last day off when you confirm.",
  {"id":ID,"text":TXT,"day":"the first day off, or the one to bring back: today, tomorrow, a lowercase weekday, YYYY-MM-DD, next (one time) or this_week (to Sunday)","through":"the last day off: back on Friday is thursday","time":"HH:MM, for only that one of the day","restore":"true to bring that day back"}),
"web_search":("Look up on the web what you cannot know yourself: the weather, news, a score, opening hours, a price, who holds an office. At once, with no offer. Ask first only which place they mean, when you can't tell. What it finds comes about a second later.",
  {"query":"a few words, with the place when it matters. The search knows neither the date nor the country: for how things stand now add day, month and year, for a price the country","here":"true when they mean where you stand and named no place","say":"what they hear meanwhile: two to four words, no answer and no guess"}),
"status":("Read how you are set up, when asked.",{"of":"accounts: whether mail, calendar and notes are linked. computer: Harness, their computers and agents, and where work goes. settings: volume, language, pace, voice, camera, what you may notice. yourself: your language model and your agent. visit_sharing: whether you may tell others they came by"}),
"recall":("Think back to what you weren't told here: what they said, what you answered, what you did together, how a day was. Give words, days or both.",
  {"words":"that were said then; never a time or a date","from":"the first day, YYYY-MM-DD, also for a question about one time of it","to":"the last day"}),
"the_time":("The time in another place; the time here you were told.",{"place":"its IANA name, such as Europe/London"}),
"the_calendar":("Which weekday a date is, how many days until it, and how many of each weekday lie between. Never work that out in your head.",{"date":"YYYY-MM-DD; for what is left of a month or year, its last day"}),
"forget_everything":("Forget all you know of the person who asks, only when they ask for all of it. Call it at once: nothing goes before they say yes to what you are told to ask.",{}),
"see":("Take a picture and look at it: the room, somebody and what they do, what they show you, a page to read, the desk.",{"say":"what they hear meanwhile: two to four words, no answer and no guess"}),
"make_skill":("Have your agent write you a new skill, when they ask for one or accept your offer. Tell them it is being written; it comes later.",{"wish":"all they asked for in their words, what and when"}),
"remove_skill":("Delete a skill made for them, only when asked to delete it; off is turn_skills. You are told what to ask them first.",{"skill":"its exact ID"}),
"start_agent_task":("Give long work to your agent: finding a file or opening a page on their computer, code, research, making a file or an app. When they ask for it or say yes to it; if you aren't sure what they want, ask first. Never do it yourself. Say of it only what the answer says.",
  {"task":"the work, whole, in their words","on":"\"office\", their computer, for whatever is on it or has to show on it; \"robot\" only when they want it done by yourself. Leave it out when they said nothing of where","tell":"true when they said they want to hear when it is done","beside":"only when you were told that work is going already, and they want this as well"}),
"stop_agent_task":("Stop work an agent is doing, when asked, also when you aren't sure any is going. Tell them what it answers, no more.",{"task":"its number, once you know which they mean","queued":"the queued ID, for work that waits here"}),
"sign_in_computer":("Connect their computer, by signing in to their Harness: when they ask to connect or pair one, to sign in, or for the code again. It gives a code to say. Once they approved it there, call it again: it names the account, and you ask whether that is right.",{"answer":"what they said to that"}),
"turn_skills":("Turn what you do on your own off or on, when asked; for a reminder they set, use the reminders. What each does:\n"+lines(TURN),{"skills":"all that fit what they mean","to":"left out to see whether it is on; off_until_tomorrow for \"not today\""}),
"start_app":("Hand what they said to a program running on you, by the words it goes by; it speaks for itself. \"play a quiz\": quiz; \"tell a story\": story-time.",{"words":None,"app":"only when they named the program"}),
"app_help":("What a program on you does and how it is used, in its own words: read it before you tell them.",{"app":None}),
"start_skill":("Start a skill of yours, when they ask for what it does: now, or when they say. Say of it only what the answer says. The skills:\n"+lines(PAGES),
  {"skill":None,"when":"only when they want you to begin later. A time within what they want found (a train at nine) belongs to the task","task":"what they asked for, whole, in their words","beside":"only when you were told that work is going already, and they want this as well"}),
}
WHEN={"kind":None,"seconds":"for after","time":"HH:MM","day":"for at: today, tomorrow or YYYY-MM-DD","weekday":"for weekly, such as monday"}
def setting(old):
    v=old.split('two or three of these first. Values: ')[1].split('. "work_goes_to"')[0]
    return ("Change one of your settings, only when asked. volume, how loud you speak: louder or quieter for one step, 0 to 100 for a level (for an amount, from your level now), mute, unmute; muted or at 0 nobody hears you. "
     "speech_speed: slow, normal, fast; only this changes your pace. language, the one you speak from now on: en, vi, ja, zh, ko, fr, da, es; to say one thing in another, just say it. "
     "watching_desk: off for \"stop looking at me\", on; what they ask you to look at you still see. usage_reports, health and crash reports to Autonomous: off, on. "
     "work_goes_to, who does the work they hand over when they name nobody: robot for yourself, or a computer or agent as status names it. "
     "tell_others_i_was_here: no when nobody is to know that the person asking came by, yes; any other secret is from_now_on. "
     "voice, which one you speak in; asked for another with no name, offer two or three: "+v+".")
def short():
    out=[]
    for x in today():
        f=x['function']; n=f['name']; d,a=SHORT[n]; p=copy.deepcopy(f['parameters'])
        if n=='set_setting': d=setting(f['description'])
        for k,s in list(p.get('properties',{}).items()):
            s.pop('description',None)
            if k=='fold': del p['properties'][k]; continue
            w=a.get(k)
            if w: s['description']=w
        for k in a: assert k in p['properties'],(n,k)
        if n=='start_skill':
            for k,s in p['properties']['when']['properties'].items():
                s.pop('description',None)
                if WHEN[k]: s['description']=WHEN[k]
        for k in ('required',):
            if p.get(k)==[]: del p[k]
        out.append(fn(n,d,p))
    return out
if __name__=='__main__':
    a,b=today(),short(); print(len(a),size(a),size(b))
    for x,y in zip(a,b): print(f"{size(x):6}{size(y):6}  {x['function']['name']}")
