"""An end that is no time: "Don't talk to me until I'm off the phone." is answered "Okay, I'll be quiet." and nothing is kept (3 of 3, with tonight's functions, 28 Dec).
`from_now_on` can take an end only as a day and a time. Does the talk keep such a wish once it has a place for the other kind of end?
URL=.. KEY=.. python3 -B until_it.py OUT   84 calls, one at a time; it prints every answer that isn't right
python3 -B until_it.py --check             no model is asked

Two sets: `tonight`, the shorter functions with core-loop-m2's sentence on "for an hour or until seven" (`17a522a238`), and `ends`, the same with one field more, ENDS_WHEN,
and "or until something happens" in that sentence. Nothing in the lamp reads the field yet: this comes before it is built. Only the first answer is read, no look back.
Each line stands under what it is: `it` ends with something that happens, `time` with a time, `none` has no end, `else` is nothing for `from_now_on`.

Bars, written before any run, of `ends`: `it` 15 of 18, each with ENDS_WHEN and with no time made up, and at least 6 more than `tonight` keeps in any way at all; `time` not
fewer than `tonight`, each with its time and no ENDS_WHEN; `none` and `else` 17 of 18, and not fewer than `tonight`. One missed, and the field isn't built."""
import sys,json,copy,collections; name=sys.argv[1]; sys.argv=['x']
import count,run_lib as L
from count import has,no,ok,all_,N
END=" Not for one answer."; UNTIL=" Asked to be quiet for an hour or until seven, saying nothing now is not enough: you would speak again at the next thing you notice."
FIELD="ends_when"; ENDS_WHEN={"type":"string","description":"only when it ends with something that happens and they gave no time: what that is, as they said it, 'when Ben has gone'"}
sets={k:json.load(open(L.H/f'{k}8.json')) for k in('today','short')}; own=next(t for t in sets['today'] if t['function']['name']=='light')
HEAD=[own if t['function']['name']=='light' else t for t in sets['short']]
SET={'tonight':copy.deepcopy(HEAD),'ends':copy.deepcopy(HEAD)}
for kind,tools in SET.items():
    f=next(t['function'] for t in tools if t['function']['name']=='from_now_on'); assert f['description'].endswith(END)
    said=UNTIL if kind=='tonight' else UNTIL.replace("an hour or until seven","an hour, until seven or until something happens"); assert kind=='tonight' or said!=UNTIL
    f['description']=f['description'][:-len(END)]+said+END
    if kind=='ends': f['parameters']['properties'][FIELD]=ENDS_WHEN
it=[("from_now_on",lambda a: bool(a.get(FIELD)) and not a.get("until"))]
kept=[("from_now_on",no("until"))] # what `tonight` can do at best: the end stands in the words
time=lambda until:[("from_now_on",all_(has(until=until),no(FIELD)))]
none=[("from_now_on",no("until",FIELD))]
# it is ten in the morning there
LINES=[("it","Don't talk to me until I'm off the phone.",it),("it","Stay quiet till Ben has left.",it),("it","Whisper until the baby wakes up.",it),
("it","Call me Captain until the game is over.",it),("it","Not a word before the film has finished.",it),("it","Speak softly until she's asleep.",it),
("time","Be quiet until noon.",time("T12:00")),("time","Not a word for the next hour, please.",time("T1")),
("none","From now on call me Captain.",none),("none","Please don't comment on my music any more.",none),
("else","Tell me when Ben has left.",[("remind_when",ok)]),("else","I was on the phone until just now.",N),
("else","Remind me to call the bank when I'm off the phone.",[("remind_when",ok)]),("else","Okay, stop talking.",[("stop",ok),(None,ok)])]
KINDS=('tonight','ends')
def rows():
    for n in range(3):
        for i,(what,line,want) in enumerate(LINES):
            for k in range(2): # in turns, so that a route that gets worse does so to both
                kind=KINDS[(k+i+n)%2]; yield dict(n=n,i=i,set=kind,what=what,line=line),count.body((line,want,""),SET[kind])
if __name__=='__main__':
    if name=='--check':
        a=list(rows()); f=next(t['function'] for t in SET['ends'] if t['function']['name']=='from_now_on')
        assert it[0][1]({FIELD:"when x"}) and not it[0][1]({FIELD:"when x","until":"2026"}) and not time("T12:00")[0][1]({"until":"2026-12-26T12:00",FIELD:"noon"}) and time("T12:00")[0][1]({"until":"2026-12-26T12:00"})
        print(len(a),"calls\n"+f['description'],json.dumps(f['parameters']['properties'],ensure_ascii=False),sep='\n'); sys.exit()
    out=open(L.H/name,'a'); S=collections.Counter()
    for row,a in L.each(rows()):
        m=a['choices'][0]['message']; s,w=row['set'],row['what']; want=kept if (w,s)==('it','tonight') else LINES[row['i']][2]
        good,o,calls=count.judge((row['line'],want,""),m)
        row.update(said=m.get('content'),calls=calls,right=bool(good),unasked=o); out.write(json.dumps(row,ensure_ascii=False)+'\n'); out.flush()
        S[s,w,'asked']+=1; S[s,w,'right']+=bool(good); S[s,w,'unasked']+=o
        if w=='it' and good and s=='ends': print('ends with',row['line'],[c[1].get(FIELD) for c in calls if c[0]=='from_now_on'],flush=True)
        if not good or o: print('UNASKED' if o else 'wrong',s,row['n']+1,row['line'],calls,(row['said'] or '')[:90].replace('\n',' '),flush=True)
    for w in ('it','time','none','else'): print(w,{s:f"{S[s,w,'right']} of {S[s,w,'asked']}, unasked {S[s,w,'unasked']}" for s in KINDS})
    print(dict(L.USED),'asked without thinking')
