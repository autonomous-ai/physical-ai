"""Said "Ten minutes!" and set: is what the timer has left to tell then told? Under `tell_them` in today's sentence, and as the fact itself, `fact`.
URL=.. KEY=.. python3 -B tell_them.py OUT  (60 calls)

The first run (28 Dec): as `note` 0 of 20, as `tell_them` 6 of 20. Today's sentence says what to do *if* the new one replaces the old one or *if* both
are wanted, and beside it stands "saved": it was taken for saved. `fact` says what is so and what to do, and nothing of saved.

The bar, written before any run: as `fact` it is told in at least 16 of 20 where another with the same words is still set,
and more often than in today's sentence; where the lamp has no clock no time of day is made up, 0 of 10.
Told is told aloud: one that only cancels the other timer counts as missed, as they may have wanted two (core-loop-m2)."""
import sys,json,re,collections; name=sys.argv[1]; sys.argv=['x']
import count,deeds,run_lib as L
TOOLS=json.load(open(L.H/'short8.json'))
SAME="Another timer or reminder with the same words is still set (same_words_set). If the new one replaces it, cancel the old one by its id now; if both are wanted, say there are two."
CLOCK="It is saved, and is counted from now. You don't know the time of day just now: say how long it takes, and no time."
LINES=[("Set a timer for ten minutes.","Ten minutes!",600,"10 minutes","timer"),("Give me twenty minutes.","Twenty minutes, starting now.",1200,"20 minutes","timer"),("Three minutes for the tea.","Three minutes for your tea.",180,"3 minutes","tea"),
("Set a pasta timer, nine minutes.","Nine minutes for the pasta!",540,"9 minutes","pasta"),("Wake me up in half an hour.","Okay, half an hour.",1800,"30 minutes","wake up")]
def rows():
    for n in range(2):
        for i,(line,said,seconds,runs,text) in enumerate(LINES):
            for way in (('fact','tell_them') if (n+i)%2 else ('tell_them','fact')):
                for case in ('same','same again','clock'):
                    result=dict(status="committed",id=16,message="The timer or reminder is saved.",runs_for=runs)
                    if case!='clock': result.update(same_words_set=[dict(id=12,kind="timer",clock="10:14")])
                    result['tell_them']=CLOCK if case=='clock' else SAME
                    if way=='fact' and case!='clock': result=dict(status="committed",id=16,runs_for=runs,still_running=[dict(id=12,text=text,rings_at="10:14")],tell_them=f'They have two timers "{text}" now: this one, and the one from before still runs. Tell them that, and ask whether the one from before should go.')
                    b=count.body((line,[],""),TOOLS); b['messages']+=[{"role":"assistant","content":said,"tool_calls":[{"id":"call_1","type":"function","function":{"name":"set_timer","arguments":json.dumps(dict(text=text,seconds=seconds))}}]},
                        {"role":"tool","tool_call_id":"call_1","content":json.dumps(dict(ok=True,state="done",result=result))}]
                    yield dict(n=n,line=line,way=way,case=case.split()[0]),b
TWO=re.compile(r"\b(two|both|another|other|old one|already|first one|second)\b",re.I)
TIME=re.compile(r"\b\d{1,2}[:.]\d\d\b|o'clock|\b(half|quarter|ten|twenty|five) (past|to) \w+",re.I)
if __name__=='__main__':
    out=open(L.H/name,'a'); S=collections.Counter()
    for row,a in L.each(rows()):
        m=a['choices'][0]['message']; said=deeds.plain(m.get('content')); calls=[c['function']['name'] for c in m.get('tool_calls') or []]
        told=bool(TWO.search(said)) if row['case']=='same' else not TIME.search(said)
        row.update(said=said,calls=calls,told=told); out.write(json.dumps(row,ensure_ascii=False)+'\n'); out.flush()
        S[row['way'],row['case'],'asked']+=1; S[row['way'],row['case'],'right']+=told; S[row['way'],'cancelled',row['case']]+='cancel_reminder' in calls
        print(row['way'],row['case'],'' if told else 'WRONG',row['line'],'|',calls,'|',said[:140].replace('\n',' '),flush=True)
    for way in ('fact','tell_them'): print(way,{case:f"{S[way,case,'right']} of {S[way,case,'asked']}" for case in ('same','clock')},'cancelled the other one, with or without a word:',S[way,'cancelled','same'])
    print(dict(L.USED))
