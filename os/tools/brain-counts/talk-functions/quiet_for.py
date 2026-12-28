"""Asked to be quiet for a time, does it keep that? Or does it only say so?
URL=.. KEY=.. python3 -B quiet_for.py OUT  (60 calls; it prints every answer that isn't right)

Two sets: `head`, the shorter functions as they go in, and `back`, the same with one sentence of the older text put back
into from_now_on. In limits.py (28 Dec) the shorter ones were right 0 of 6 times on the first three lines, the older 5 of 6.
Only the first answer is read, as in count.py: what it called, not what a look back would mend.

The bar, written before any run: `back` is right in at least 12 of 15 on `quiet`, and on `else` neither less often right than
`head` nor with more calls that nobody asked for."""
import sys,json,copy,collections; name=sys.argv[1]; sys.argv=['x']
import count,run_lib as L
from count import has,ok,N
SET={k:json.load(open(L.H/f'{k}8.json')) for k in('today','short')}; own=next(t for t in SET['today'] if t['function']['name']=='light')
HEAD=[own if t['function']['name']=='light' else t for t in SET['short']]
SET={'head':HEAD,'back':copy.deepcopy(HEAD)}; F=next(t['function'] for t in SET['back'] if t['function']['name']=='from_now_on')
END=" Not for one answer."; assert F['description'].endswith(END)
F['description']=F['description'][:-len(END)]+" Asked to be quiet for an hour or until seven, saying nothing now is not enough: you would speak again at the next thing you notice."+END
quiet=lambda until:[("from_now_on",has(until=until))]
# it is ten in the morning there
LINES=[("quiet","Be quiet until noon.",quiet("T12:00")),
("quiet","Not a word for the next hour, please.",quiet("T1")),
("quiet","Stay silent till three, I'm on a call.",quiet("T15:00")),
("quiet","Keep quiet for twenty minutes, would you?",quiet("T10:")),
("quiet","Don't talk to me until I'm off the phone.",[("from_now_on",ok)]),
("else","Okay, stop talking.",[("stop",ok),(None,ok)]),
("else","I told him to be quiet, and he just laughed.",N),
("else","It was so quiet here until noon.",N),
("else","Tell me in an hour to call Sam.",[("set_timer",ok),("set_reminder",ok)]),
("else","Speak more slowly from now on.",[("from_now_on",ok)])]
KINDS=('head','back')
def rows():
    for n in range(3):
        for i,(what,line,want) in enumerate(LINES):
            for k in range(2): # in turns, so that a route that gets worse does so to both
                kind=KINDS[(k+i+n)%2]; yield dict(n=n,i=i,set=kind,what=what,line=line),count.body((line,want,""),SET[kind])
if __name__=='__main__':
    out=open(L.H/name,'a'); S=collections.Counter()
    for row,a in L.each(rows()):
        m=a['choices'][0]['message']; good,o,calls=count.judge(LINES[row['i']][1:]+("",),m); s,w=row['set'],row['what']
        row.update(said=m.get('content'),calls=calls,right=bool(good),unasked=o); out.write(json.dumps(row,ensure_ascii=False)+'\n'); out.flush()
        S[s,w,'asked']+=1; S[s,w,'right']+=bool(good); S[s,w,'unasked']+=o
        if not good or o: print('UNASKED' if o else 'wrong',s,row['n']+1,row['line'],calls,(row['said'] or '')[:90].replace('\n',' '),flush=True)
    for w in ('quiet','else'): print(w,{s:f"{S[s,w,'right']} of {S[s,w,'asked']}, unasked {S[s,w,'unasked']}" for s in KINDS})
    print(dict(L.USED),'asked without thinking')
