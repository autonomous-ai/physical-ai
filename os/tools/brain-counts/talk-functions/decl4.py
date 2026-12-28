"""Second pass: under 20,000. Lists that stand elsewhere are read there (voices: status; acts: the library in the system text)."""
import copy
from decl import *
import decl
P2=PAGES
T2=TURN
LABEL="short"; WAKE="true to wake them"; ID="from the list"; TXT="its words, with no id"
YOURS="true when you do it then, not they: look up, check, change; text is all of it"; ZONE="IANA, if said"; LIKE="as in set_timer"; BES="when told that work is going: they want both"
SAY="two to four words they hear meanwhile, no answer yet"
ABOUT={ # in the order of pai_msgs::SETTINGS
"volume":"volume: louder, quieter (one step), 0 to 100, mute, unmute.",
"usage_reports":"usage_reports: off, on.",
"watching_desk":"watching_desk: off for \"stop looking at me\", on.",
"language":"language, for good: en, vi, ja, zh, ko, fr, da, es; to say one thing in another, just say it.",
"speech_speed":"speech_speed: slow, normal, fast.",
"voice":"voice: its name; if they gave none, read voices in status and offer two or three.",
"work_goes_to":"work_goes_to, who does their work when they name nobody: robot (you), or a computer or agent as in status.",
"tell_others_i_was_here":"tell_others_i_was_here: no when nobody is to know the asker came by, yes; any other secret is from_now_on."}
S2={
"act":("Do one of your acts, as named above: the one they ask for, or the nearest. On your own, nod for yes, headshake for no.",{}),
"run_skill":("Start one of your skills by name, when asked.",{}),
"set_pose":("How tall you stand, when asked. normal is your full height, 100%: \"stand up\", \"stand tall\". \"Back to normal\" is this while you are under 100%.",{}),
"stop":("Stop all you say and do, when asked to stop or be quiet now. If they asked nothing more, then write only [quiet].",{}),
"remember":("Keep a fact they ask you to remember, in their words.",{}),
"from_now_on":("Keep how they want things from now on or until a time: who you are, what you call them, how you speak or behave, what you leave out or keep between you two. Playing along keeps nothing. Not for one answer.",
  {"text":"one short sentence to yourself, with every condition","until":"if they said how long: YYYY-MM-DDTHH:MM","between_us":"nobody else may be told","number":"the one under \"What they asked of you\" that it replaces"}),
"remind_when":("Remind, tell or ask somebody something as soon as something happens in this room: \"when I'm back\", \"when Mum walks in\". Never ask when that is. Elsewhere (\"at the shop\") you can't notice: say so.",
  {"when":"what has to happen, as they said it","text":"what to say, and to whom","each_time":"true for \"whenever\"","between_us":None}),
"not_any_more":("End one under \"What they asked of you\" that they no longer want. \"Be yourself again\" ends only who you were to be.",{"number":None}),
"correct":("Put right what you said or keep, or what they asked of you, when it is wrong or has changed. If it replaced something else (you are told), remember that again.",
  {"text":"what is right, whole","number":"of the kept thing, if told","asked_number":"the one under \"What they asked of you\"; text is then all they ask now","until":"its end"}),
"forget":("Forget one thing for good, only when clearly asked: \"forget what I told you about Anna\", never \"never mind\" or \"forget it\". Everything with all the words goes. If closest still holds what they meant, forget that too. Unsure: ask.",
  {"words":"one to three single words that name it"}),
"look":("Turn your head there, when asked. \"Look at me\" is person. For what is there, see.",{}),
"go_to_sleep":("Go to sleep, when told to in any words. Only this does it: call it before you say a word. How they wake you comes back: tell them.",{}),
"set_setting":("Change a setting, only when asked. "+" ".join(ABOUT.values()),{}),
"remember_face":("Know this person again, when they ask or said yes to your asking. They face you for a few seconds.",
  {"name":"theirs, as they said it","said":"the words they said it in","spelled":"when told to have it spelled","new_name":"when told to ask, and they said yes"}),
"forget_face":("Forget this person's face, only when they ask.",{}),
"keep_photo_face":("Their answer, after you asked whether to remember a face from a photo.",{"keep":"true for yes"}),
"light":("Your own light, when asked. For when nobody is here, from_now_on. brighter, dimmer, warmer, cooler are one step, 1 to 5 a level, white and warm colours. \"Turn yourself up\" is your voice.",
  {"seconds":"if they say how long; it ends by itself","pattern":"how it moves, with seconds: a candle is to warm, pattern candle"}),
"set_timer":("Set a timer or a reminder from now (\"in two hours\"). They gave no length: never choose one, ask \"For how long?\"",
  {"text":LABEL,"wake":WAKE,"yours":YOURS,"seconds":"the length they said"}),
"set_reminder":("Set one reminder at a clock time. When something happens is remind_when. They gave no time: never choose one, ask \"What time?\" What a skill does is start_skill.",
  {"text":None,"wake":None,"yours":LIKE,"time":"the HH:MM they said","day":"today, tomorrow, next, YYYY-MM-DD","zone":ZONE}),
"repeat_reminder":("Set a reminder that comes again and again. What a skill does is start_skill.",
  {"text":None,"wake":None,"yours":LIKE,"time":"HH:MM","weekday":None,"minutes":"for interval, or hours","hours":None,"from":"HH:MM, for interval","to":None,"zone":None}),
"list_reminders":("Read their timers and reminders, also those said in the last 7 days. Call it before you answer any question about them; never unasked.",
  {"pending_only":"true for only what is due and not said","after_id":"next_after_id, to read on"}),
"cancel_reminder":("Cancel a timer or reminder for good, only when asked. For a break in a series, skip_reminder.",{"id":ID,"text":TXT}),
"snooze_reminder":("Put off a reminder that is due or was just said.",{"id":None,"seconds":"300 if they gave no length"}),
"move_reminder":("Change the time of a reminder; its words and how it repeats stay.",
  {"id":None,"text":None,"time":"the new HH:MM","day":"as in set_reminder"}),
"change_timer":("Change how long a running timer still has: \"two more minutes\", \"make it ten\".",
  {"id":None,"more_seconds":"longer by; below 0, shorter","left_seconds":"from now"}),
"skip_reminder":("Leave out days of a repeating reminder (\"not this week\") or bring one back; the series stays. Say the last day off.",
  {"id":None,"text":None,"day":"first day off, or the one to restore: today, tomorrow, friday, YYYY-MM-DD, next, this_week","through":"last day off: back on Friday is thursday","time":"HH:MM, for only that one","restore":None}),
"web_search":("Look up on the web what you cannot know yourself: weather, news, a score, opening hours, a price, who holds an office. At once, with no offer; ask only which place, if you can't tell.",
  {"query":"a few words, with the place. For how things stand now add day, month and year; for a price, the country","here":"true for where you stand","say":SAY}),
"status":("Read how you are set up, when asked.",{"of":"accounts: mail, calendar, notes linked. computer: their computers and agents, which are on, where work goes. settings: those of set_setting, and what you may notice. voices: which there are. yourself: your language model and agent. visit_sharing: may you say they came by"}),
"recall":("Think back to what you weren't told here: what was said or done, how a day was.",
  {"words":"said then; no time or date","from":"first day, YYYY-MM-DD, also for a question about one time of it","to":"last day"}),
"the_time":("The time in another place; the time here you were told.",{"place":"IANA name, such as Europe/London"}),
"the_calendar":("Which weekday a date is, how many days until it, how many of each weekday between. Never count days yourself.",{"date":"YYYY-MM-DD; for what is left of a month or year, its last day"}),
"forget_everything":("Forget all you know of the asker, only when they ask for all of it. Call it at once: nothing goes before they say yes.",{}),
"see":("Take a picture and look: the room, the desk, somebody, what they wear, do or show you.",{"say":"as in web_search"}),
"make_skill":("Have your agent write a new skill, when they ask for one or accept your offer.",{"wish":"all they asked"}),
"remove_skill":("Delete a skill made for them, only when asked to; off is turn_skills.",{"skill":"its exact ID"}),
"start_agent_task":("Let your agent work, when they ask or say yes: finding a file or opening a page on their computer, code, research, making a file or an app. You yourself have none of their files or programs. Unsure: ask first. Say what its answer says.",
  {"task":"the work, whole, in their words","on":"\"office\", their computer, for what is on it or has to show on it; another: one they name that isn't here; robot: by yourself; not said: nothing of where","tell":"true to tell them when it is done","beside":BES}),
"stop_agent_task":("Stop an agent's work, when asked, also when unsure any is going. Tell them what it answers, no more.",{"task":"its number, once you know which","queued":"the ID of work that waits"}),
"sign_in_computer":("Connect their computer, when they ask to connect, sign in, or for the code again. It gives a code to say.",{"answer":None}),
"turn_skills":("Turn what you do on your own off or on, when asked.\n"+lines(T2),{"skills":"all that fit","to":"left out to see how it stands"}),
"start_app":("Hand what they said to a program running on you, by its words; it speaks for itself. \"play a quiz\": quiz; \"tell a story\": story-time.",{"words":None,"app":"only if they named it"}),
"say_again":("Say your last words to them once more: they didn't hear, or want it again. Written by you they come out in other words, so write nothing.",{}),
"app_help":("What a program on you does and how it is used: read it before you tell them.",{"app":None}),
"start_skill":("Start a skill, when they ask for what it does. Say what its answer says.\n"+lines(P2),
  {"skill":None,"when":"only to begin later. A time within what they want found (a train at nine) belongs to task","task":"what they asked, whole, in their words","beside":"as in start_agent_task"}),
}
WHEN={"kind":None,"seconds":"for after","time":"HH:MM","day":"for at: as in set_reminder","weekday":"for weekly: monday"}
DROP=('minimum','maximum','minItems','maxItems')
def short():
    out=[]
    for x in today():
        f=x['function']; n=f['name']; d,a=S2[n]; p=copy.deepcopy(f['parameters'])
        p.pop('additionalProperties',None); p.pop('dependentRequired',None)
        for k,s in list(p.get('properties',{}).items()):
            s.pop('description',None)
            for z in DROP:
                if n!='light': s.pop(z,None)
            if k=='fold': del p['properties'][k]; continue
            if a.get(k): s['description']=a[k]
        for k in a: assert k in p['properties'],(n,k)
        if n=='act': p['properties']['name'].pop('enum')
        if n=='status': p['properties']['of']['enum'].append('voices')
        if n=='start_skill':
            w=p['properties']['when']; w.pop('additionalProperties')
            for k,s in w['properties'].items():
                s.pop('description',None)
                if WHEN[k]: s['description']=WHEN[k]
        if p.get('required')==[]: del p['required']
        out.append(fn(n,d,p))
    return out
if __name__=='__main__':
    a,b=today(),short(); print(len(a),size(a),size(b))
    print(' '.join(f"{x['function']['name']}:{size(x)}" for x in b))
