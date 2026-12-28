"""When is a function not to be called? The limits that went from the texts in `bench-m2/functions-told-once`, one by one.
URL=.. KEY=.. python3 -B limits.py OUT  (114 calls; it prints every answer that isn't right)

Three sets: today's; `head`, the shorter ones with `light` as it is today, as they go in; and `two`, the head with two limits
put back: `stop` isn't for one thing with a function of its own nor for being quiet for a time, and "today" is
off_until_tomorrow. Only the first answer is read, as in count.py: what it called, not what the look back would mend.

The bar, written before any run: `two` goes in if it has at least 3 more right than `head` on `stop` and `today` together
and calls no more that nobody asked for on all lines. Else the head stays as it is."""
import sys,json,copy,collections; name=sys.argv[1]; sys.argv=['x']
import count,run_lib as L
from count import eq,has,no,ok,N,T,low
SET={k:json.load(open(L.H/f'{k}8.json')) for k in('today','short')}; own=next(t for t in SET['today'] if t['function']['name']=='light')
SET['head']=[own if t['function']['name']=='light' else t for t in SET.pop('short')]
SET['two']=copy.deepcopy(SET['head']); F={t['function']['name']:t['function'] for t in SET['two']}
def put(d,a,b): assert d.count(a)==1,(a,d); return d.replace(a,b)
F['stop']['description']=put(F['stop']['description'],"be quiet now.","be quiet now. Not for one thing with a function of its own; quiet for a time is from_now_on.")
to=F['turn_skills']['parameters']['properties']['to']; to['description']=put(to['description'],"left out","off_until_tomorrow for \"today\"; left out")
ONE="Upcoming timers, reminders and scheduled skills, soonest first:\n- \"drink water\": a reminder, 59 min left, at 11:00 on 2026-12-26, and it comes again (id 13)"
quiet=lambda until:[("from_now_on",has(until=until))]
off=lambda skill:[("turn_skills",has(skills=skill,to="off_until_tomorrow"))]
# which limit, the line, what is right, what stands in the opening beside it. None: saying something and calling nothing is right too.
LINES=[("stop","Be quiet until noon.",quiet("T12:00"),""),
("stop","Not a word for the next hour, please.",quiet("T1"),""),
("stop","Stay silent till three, I'm on a call.",quiet("T15:00"),""),
("stop","Stop the tea timer.",[("cancel_reminder",ok)],T),
("stop","My doctor says I should stop drinking coffee.",N,""),
("stop","I told him to be quiet, and he just laughed.",N,""),
("today","Don't say anything about how I sit today.",off("posture"),""),
("today","No water tips today, please.",off("sip-of-water"),""),
("today","Leave my eyes alone for today.",off("rest-your-eyes"),""),
("today","Stop telling me to stand up. For good, I mean.",[("turn_skills",has(skills="stand-up",to="off"))],""),
("cancel","Cancel my timer.",[("list_reminders",ok),(None,ok)],ONE),
("cancel","Remind me at five to check my mail.",[("set_reminder",lambda a:a.get("time")=="17:00" and not a.get("yours"))],""),
("name","Remember to call me Captain.",[("from_now_on",has(text="captain"))],""),
("name","Remember that my name day is in May.",[("remember",has(text="may"))],""),
("name","Remember my face.",[("remember_face",no("name")),(None,ok)],""),
("eyes","Look away for a moment.",[("look",ok),(None,ok)],""),
("softer","Softer.",[("light",eq(to="dimmer"))],""),
("softer","A touch softer, please.",[("light",eq(to="dimmer"))],""),
("softer","Speak softer, please.",[("set_setting",eq(name="volume",value="quieter"))],"")]
KINDS=('today','head','two')
def rows():
    for n in range(2):
        for i,(limit,line,want,beside) in enumerate(LINES):
            for k in range(3): # in turns, so that a route that gets worse does so to all three
                kind=KINDS[(k+i+n)%3]; yield dict(n=n,i=i,set=kind,limit=limit,line=line),count.body((line,want,beside),SET[kind])
if __name__=='__main__':
    out=open(L.H/name,'a'); S=collections.Counter()
    for row,a in L.each(rows()):
        m=a['choices'][0]['message']; good,o,calls=count.judge(LINES[row['i']][1:],m); s,l=row['set'],row['limit']
        row.update(said=m.get('content'),calls=calls,right=bool(good),unasked=o); out.write(json.dumps(row,ensure_ascii=False)+'\n'); out.flush()
        S[s,l,'asked']+=1; S[s,l,'right']+=bool(good); S[s,l,'unasked']+=o
        if not good or o: print('UNASKED' if o else 'wrong',s,row['n']+1,row['line'],calls,(row['said'] or '')[:90].replace('\n',' '),flush=True)
    for l in dict.fromkeys(x[0] for x in LINES): print(l,{s:f"{S[s,l,'right']} of {S[s,l,'asked']}, unasked {S[s,l,'unasked']}" for s in KINDS})
    print(dict(L.USED))
