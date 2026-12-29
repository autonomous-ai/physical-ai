#!/usr/bin/env python3
"""What if "have they finished?" went out only behind a "for me", in lines without the name while no talk is open? How much is asked less, and who'd wait longer.

    behind_for_me.py BUS.jsonl[.gz] YYYY-MM-DD HH:MM HH:MM MIND_JOURNAL[.gz]...      no model, no word printed; under a minute a day

From the bus: hearing/line (when it began, whose name), call/verdict (settled), world/state (`conversation_open`). From pai-mind's journal: how long each of the two questions took.
Today both go out at the pause, so somebody waits for the slower one. One behind the other they wait for both: longer by the quicker one.
Groups of lines, as they were settled: by its name or a hand · in a talk that was open as the line began · no talk open and for the lamp · no talk open and not for it."""
import bisect,collections,datetime,gzip,json,re,statistics,subprocess,sys
f,day,a,b,*journals=sys.argv[1:]
ms=lambda c:datetime.datetime.fromisoformat(f'{day}T{c}:00+07:00').timestamp()*1000
A,B=ms(a),ms(b);began={};settled={};flips=[];was=None
for l in (gzip.open(f,'rt') if f.endswith('.gz') else open(f)):
    head=l[:160]
    if '"world/state"' in head:
        m=re.search(r'"conversation_open": ?(true|false)',l)
        if m and (m[1]=='true')!=was: was=m[1]=='true';flips.append((json.loads(l)['at'],was))
    elif '"hearing/line"' in head or '"hearing/turn"' in head:
        r=json.loads(l);began.setdefault(r['b'].get('line'),r['at'])
    elif '"call/verdict"' in head:
        r=json.loads(l)
        if r['b'].get('settled'): settled.setdefault(r['b']['line'],r['b'])
def opened(at):
    i=bisect.bisect_right(flips,(at,True))-1
    return i>=0 and flips[i][1]
DONE=re.compile(r'^(\d+\.\d+) .*pai-call: line ([^ ,]+), quiet for (\d+) ms, finished: (\w+) \(asked, (\d+) ms\)')
WHOM=re.compile(r'^(\d+\.\d+) .*pai-call: line ([^ ,]+) was said to: (\w+) \(asked, (\d+) ms\)')
done=collections.defaultdict(list);whom=collections.defaultdict(list)
seen=set()        # the pieces of a day overlap
for l in (l for j in journals for l in (gzip.open(j,'rt',errors='replace') if j.endswith('.gz') else open(j,errors='replace')) if 'pai-call: line' in l):
    if l in seen: continue
    seen.add(l)
    m=DONE.match(l)
    if m: done[m[2]].append((float(m[1])*1000-int(m[5]),int(m[5]),m[4]));continue
    m=WHOM.match(l)
    if m: whom[m[2]].append((float(m[1])*1000-int(m[4]),int(m[4]),m[3]))
groups=collections.defaultdict(list)
for line,at in began.items():
    if not A<=at<=B or line not in settled or not (done[line] or whom[line]): continue
    c=settled[line]['called'];how=c.get('why') if c.get('open') else 'no'
    groups['its name, a hand' if how not in ('for_me','no') else 'a talk was open' if opened(at) else 'no talk, for the lamp' if how=='for_me' else 'no talk, not for it'].append(line)
q=lambda v,p:sorted(v)[min(len(v)-1,int(p*len(v)))] if v else 0
hours=(B-A)/3.6e6;total=sum(len(done[l]) for g in groups.values() for l in g);print(f'{day} {a}-{b}, {hours:.2f} h · "have they finished?" asked {total} times')
for g in ('its name, a hand','a talk was open','no talk, for the lamp','no talk, not for it'):
    v=groups[g];n=sum(len(done[l]) for l in v);print(f'  {g:22} {len(v):5} lines · asked {n:5} times, {100*n/max(1,total):3.0f} of 100')
w=[t for l in began for _,t,_ in whom[l]];d=[t for l in began for _,t,_ in done[l]]
print(f'an answer took: whom it is for {q(w,.5)} ms, one in ten over {q(w,.9)} · have they finished {q(d,.5)} ms, one in ten over {q(d,.9)}')
rows=[]
for l in groups['no talk, for the lamp']:
    pairs=[(x,y) for x in whom[l] for y in done[l] if abs(x[0]-y[0])<80]
    yes=[(x,y) for x,y in pairs if y[2]=='Yes'];rows.append((datetime.datetime.fromtimestamp(began[l]/1000).strftime('%H:%M:%S'),l,min(yes[-1][0][1],yes[-1][1][1]) if yes else None,max(yes[-1][0][1],yes[-1][1][1]) if yes else None,len(done[l])))
e=[r[2] for r in rows if r[2] is not None]
print(f'no talk, for the lamp: {len(rows)} lines, {len(rows)/hours:.1f} an hour · with both questions at one pause and a yes: {len(e)} · they would wait longer by {q(e,.5)} ms in the middle, {max(e,default=0)} at most; now {q([r[3] for r in rows if r[3]],.5)}')
for r in rows: print('   ',*r[:2],'· asked',r[4],'times ·','longer by',r[2],'ms' if r[2] is not None else '(no such pause)')
