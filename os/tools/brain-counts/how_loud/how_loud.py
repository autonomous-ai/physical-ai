#!/usr/bin/env python3
"""Does the judge let more of other people's talk go, and keep every faint call, once it is told how loud a line was over the room?

    URL=… KEY=… MODEL=… python3 -IB how_loud.py {RECORD of today, bus.jsonl[.gz]} {FOLDER of the runs}
    … --check       no model is asked: how many asks, and how loud each set is
Sets: today's lines the judge took, as two readers called them (`today.json`: ids and verdicts) · every line it took by its words in five played lists,
two of them soft (what it let go there isn't in, so nothing is won here) · made-up and faint: 20 single words in a talk with it, 16 requests, 16 not meant for it. Two wordings, three rounds, two asks at a time:
  now    as `for_me.rs` tells it since 4121b596fd: nothing of how loud it was
  loud   one line more: how many dB over the room, and what is usual for what is said to it. A fact for every line; no bar in it
The question is `for_me_yours.md` to the word. The room is rebuilt from `world/state`; how they stood isn't told. Prints counts, never a word.
Bars, before any call. All hold, or it's dropped: of today's not meant, let go at least half of those `now` takes · today's meant, played,
faint words, faint requests: each keeps as many as `now`, but for 1 in 48 asks (the model isn't the same twice)."""
import collections,concurrent.futures,gzip,json,os,pathlib,re,sys,time,urllib.request
HERE=pathlib.Path(__file__).resolve().parent
QUESTION=(HERE.parents[2]/'crates/mind/src/for_me_yours.md').read_text().rstrip()
LISTS=('t1228-soft15','f1-softer4','t1229d-friend24','t1229a-whom50','t1229c-pm-evening')
ONE,TWO,NOBODY='In view: one person.\n','In view: two people.\n','In view: nobody.\n'
LUNCH=((9,'voice A','Did you book the table for lunch?'),(5,'voice B',"Not yet, they don't pick up."))
PRINT=((14,'voice A','The printer is jammed again.'),(8,'voice B',"I'll have a look in a minute."))
TYPING=((48,'voice A','Okay.'),(21,'voice A','Hm.'))
PHONE=((12,'voice A','Yes, I got your mail this morning.'),(5,'voice A','No, Thursday is better for me.'))
PERU=((20,'voice A',"What's the capital of Peru?"),(17,'you',"It's Lima."))
TEA=((6,'you','Your tea must be cold by now. Shall I remind you next time?'),)
SAD=((15,'voice A','My cat died yesterday.'),(9,'you',"Oh no. I'm so sorry. What was she like?"))
LATE=((30,'you','You look tired. Are you all right?'),)
DOING=((7,'you','Do you want the light a bit warmer?'),)
WAX=((16,'voice A','How do I get wax out of a tablecloth?'),(8,'you','Let it harden, then scrape it off. Shall I go on?'))
WHO=((5,'you','Hm? Did you say something to me?'),)
WORD=((ONE,TEA,'voice A','Yes.',4),(ONE,TEA,'voice A','No.',3),(ONE,DOING,'voice A','Yeah.',3),(ONE,DOING,'voice A','No.',5),(ONE,DOING,'voice A','Please.',6),(ONE,WAX,'voice A','Yes.',2),(ONE,WAX,'voice A','Go on.',6),
 (ONE,WAX,'voice A','Mm-hmm.',4),(ONE,WHO,'voice A','Yes.',5),(ONE,WHO,'voice A','No.',4),(ONE,LATE,'voice A','Yeah.',7),(ONE,LATE,'voice A','No.',4),(ONE,LATE,'voice A','Tired.',5),(ONE,SAD,'voice A','Soft.',3),
 (ONE,SAD,'voice A','Old.',4),(ONE,PERU,'voice A','Thanks.',5),(ONE,PERU,'voice A','Okay.',6),(ONE,PERU,'voice A','Really?',7),(NOBODY,DOING,'somebody','Yes.',3),(NOBODY,WAX,'somebody','Okay.',5))
CALL=((ONE,TEA,'voice A','No, thanks.',6),(ONE,SAD,'voice A','She was sixteen.',5),(ONE,LATE,'voice A','Just a long day.',8),(ONE,PERU,'voice A','And of Chile?',6),(ONE,(),'voice A','Turn the light down a bit.',6),
 (NOBODY,(),'somebody','Turn the light off, please.',4),(NOBODY,(),'somebody','What time is it?',5),(NOBODY,(),'somebody','Set an alarm for seven.',7),(ONE,(),'voice A','Can you hear me?',4),
 (ONE,TYPING,'voice A','How long until my timer ends?',8),(TWO,LUNCH,'voice A',"What's the weather like at noon?",9),(ONE,(),'voice A','Can you be a bit quieter tonight?',5),(NOBODY,(),'somebody','Remind me at four to call the bank.',10),
 (ONE,WAX,'voice A','And if it has colour in it?',7),(ONE,TYPING,'voice A','Tell me something nice.',6),(TWO,PRINT,'voice A','Could you turn your light to the printer?',10))
NOT=((ONE,TYPING,'voice A','Oh.',2),(ONE,TYPING,'voice A','Thanks.',3),(ONE,TYPING,'voice A','Okay.',5),(ONE,TYPING,'voice A','Bye.',5),(ONE,(),'voice A','Hey.',2),(ONE,(),'voice A','Hm.',4),(NOBODY,(),'somebody','Yeah.',3),(NOBODY,(),'somebody','Mm-hmm.',8),
 (TWO,LUNCH,'voice A','Then try the other place.',9),(TWO,PRINT,'voice B','Right.',6),(TWO,PRINT,'voice A',"It's the left tray.",8),(ONE,PHONE,'voice A','Right.',7),(ONE,PHONE,'voice A','Let me check and call you back.',9),
 (NOBODY,(),'somebody','Thank you.',4),(TWO,(),'somebody','Are you coming?',6),(TWO,LUNCH,'voice B','Really?',7))
q=lambda w:'"'+' '.join(w.split()).replace('"',"'")+'"'
def told(case,how):
    view,before,who,words,db=case
    loud=f'This line was {db} dB louder than the room. What people say to you is mostly 14 to 25 dB louder.\n' if how=='loud' and db is not None else ''
    return view+'Said before, oldest first:\n'+(''.join(f'- {ago} s ago, {by} said: {q(said)}\n' for ago,by,said in before) or '- nothing\n')+loud+f'Just now, {who} said: {q(words)}'
def taken(path):
    """Every line of a record the judge took by its words: its id, and the room as it stood at the verdict."""
    path=str(path);path=path if os.path.exists(path) else path+'.gz';lines={};world=None;seen=set()
    with (gzip.open if path.endswith('.gz') else open)(path,'rt') as rows:
        for l in rows:
            if '"world/state"' in l[:160]: world=l;continue
            if not re.search('"(hearing/line|call/verdict)"',l[:160]): continue
            r=json.loads(l);b=r['b'];line=b.get('line')
            if r['t']=='hearing/line':
                if b.get('words'): lines[line]=b
            elif b.get('settled') and b['called'].get('open') and b['called'].get('why')=='for_me' and line not in seen and line in lines and world:
                seen.add(line);yield line,room(json.loads(world)['b'],lines[line])
def room(world,last):
    letters={};sound=last.get('sound') or {};over=last['start_us']+sound.get('for_ms',0)*1000
    def who(b):
        key=next((p['track'] for p in world.get('people') or [] if b.get('face') in (p.get('ids') or [])),b.get('face')) if b.get('face') else (b.get('sound') or {}).get('voice')
        return 'somebody' if key is None else letters.setdefault(key,'voice '+chr(65+len(letters)%26))
    before=[]
    for e in sorted((world.get('happened') or {}).get('entries') or [],key=lambda e:e['at_us']):
        h,s=e.get('heard') or {},e.get('said') or {}
        if e['at_us']>over or e.get('ref')==last['line']: continue
        if h.get('words'): before.append(((over-e['at_us'])//1_000_000,who(h),h['words']))
        elif s.get('text'): before.append(((over-e['at_us'])//1_000_000,'you',s['text']))
    faces=len(((world.get('signals') or {}).get('faces') or {}).get('faces') or [])
    return {0:NOBODY,1:ONE,2:TWO}.get(faces,f'In view: {faces} people.\n'),before,who(last),last['words'],sound.get('over_room_db')
def ask(text,within):
    body={'model':os.environ['MODEL'],'reasoning_effort':'none','max_tokens':16,'stream':False,'messages':[{'role':'system','content':QUESTION},{'role':'user','content':text}]}
    r=urllib.request.Request(os.environ['URL'].rstrip('/')+'/chat/completions',json.dumps(body).encode(),{'Content-Type':'application/json','User-Agent':'brain-counts/1.0','Authorization':'Bearer '+os.environ['KEY']})
    with urllib.request.urlopen(r,timeout=within) as a: said=json.load(a)['choices'][0]['message'].get('content') or ''
    return (re.findall('[a-z]+',said.lower()) or [''])[0]
def main():
    day,runs=[a for a in sys.argv[1:] if a!='--check'];marks=json.loads((HERE/'today.json').read_text())
    with concurrent.futures.ThreadPoolExecutor(3) as some:
        today=some.submit(lambda:dict(taken(day)));played=list(some.map(lambda n:list(taken(pathlib.Path(runs)/n/'bus.jsonl')),LISTS));today=today.result()
    sets={'today, not meant':[today[i] for i in marks['not'] if i in today],'today, meant':[today[i] for i in marks['meant'] if i in today],
          'played':[c for n in played for _,c in n],'faint word in talk':list(WORD),'faint request':list(CALL),'faint, not meant':list(NOT)}
    for k,cases in sets.items(): print(f'{k:17} {len(cases):3} · dB over the room:',*sorted(c[4] for c in cases if c[4] is not None))
    asks=[(how,kind,n,case) for _ in range(3) for how in ('now','loud') for kind,cases in sets.items() for n,case in enumerate(cases)]
    print(len(asks),'asks, the longest',max(len(told(c,h)) for h,_,_,c in asks),'letters')
    if '--check' in sys.argv: return
    took=collections.Counter();lost=row=0;first=True;began=time.time()
    with concurrent.futures.ThreadPoolExecutor(2) as two:
        for n in range(0,len(asks),2):
            some=asks[n:n+2];jobs=[two.submit(ask,told(c,h),60 if first else 20) for h,_,_,c in some];first=False
            for (h,k,i,_),job in zip(some,jobs):
                try: word=job.result();row=0
                except Exception as e:
                    lost+=1;row+=1;print('left out:',type(e).__name__,getattr(e,'code',''))
                    if getattr(e,'code',None) or row==2: print('ended');n=None;break
                    continue
                took[h,k,'lamp' if word=='lamp' else 'other']+=1;took[h,k,i]+=word=='lamp'
            if n is None: break
    print(f'{time.time()-began:.0f} s, left out {lost}')
    for k,cases in sets.items():
        for h in ('now','loud'):
            a,b=took[h,k,'lamp'],took[h,k,'other'];print(f"{h:5} {k:17} the lamp's {a:3} of {a+b:3} · each, of 3: {' '.join(str(took[h,k,i]) for i in range(len(cases)))}")
if __name__=='__main__': main()
