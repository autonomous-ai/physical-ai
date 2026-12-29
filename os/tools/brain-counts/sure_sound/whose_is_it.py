#!/usr/bin/env python3
"""A sure sound of its name, and no name in the words: how is the judge told of the sound, so that it lets other people's talk go and keeps a call?

    URL=… KEY=… MODEL=… python3 -IB whose_is_it.py {RECORD of today, bus.jsonl[.gz]} {FOLDER of last night's runs}
    … --check       no model is asked: how many asks there are
Made-up lines (16 calls, 16 not) and the real ones of `people.jsonl` and `played.jsonl` that the judge now gets, three rounds, in three wordings, two asks at a time:
  now       as `for_me.rs` tells it: how sure it was, and "a name there may be yours, written down wrong: that happens often"
  unwritten "It sounded like your name, and it isn't among the words."
  nothing   the sound isn't told
The question is `for_me_yours.md` to the word. Of the real lines the room is rebuilt from `world/state`; how they stood isn't told. Prints counts, never a word.
Bars, before any call: real people's lines taken at most 2 of 7 in the middle of the rounds · made-up not: 40 of 48 let go · made-up calls: 40 of 48 kept.
The best of those that hold both is built. If none does, the one that lets most go of those with 40 calls kept; the name written, which settles 210 of 214 calls, asks nobody."""
import collections,concurrent.futures,json,os,pathlib,re,sys,time,urllib.request
HERE=pathlib.Path(__file__).resolve().parent;sys.path.insert(0,str(HERE))
import how_settled
QUESTION=(HERE.parents[2]/'crates/mind/src/for_me_yours.md').read_text().rstrip()
ONE,TWO,NOBODY='In view: one person.\n','In view: two people.\n','In view: nobody.\n'
LUNCH=((9,'voice A','Did you book the table for lunch?'),(5,'voice B',"Not yet, they don't pick up."))
PRINT=((14,'voice A','The printer is jammed again.'),(8,'voice B',"I'll have a look in a minute."))
RADIO=((11,'somebody','And now the traffic on the northern ring road.'),(4,'somebody','Expect delays of up to twenty minutes.'))
PHONE=((12,'voice A','Yes, I got your mail this morning.'),(5,'voice A','No, Thursday is better for me.'))
LAMPS=((20,'voice A',"Hey Lamp, what's the capital of Peru?"),(17,'you',"It's Lima."))
CALL=((ONE,(),'voice A','What time is it?',-620,97),(ONE,(),'voice A','Set a timer for five minutes.',-540,96),(ONE,(),'voice A','Land, play some music.',40,95),
 (ONE,(),'voice A','Turn the light down a bit.',-700,98),(TWO,LUNCH,'voice A',"What's the weather like at noon?",-480,96),(TWO,PRINT,'voice B','And, how do I clear a paper jam?',60,94),
 (NOBODY,(),'somebody','Is anyone there?',-300,99),(NOBODY,(),'somebody','Remind me at four to call the bank.',-650,97),(ONE,LAMPS,'voice A','And of Chile?',-450,95),
 (ONE,(),'voice A','Can you hear me?',-520,98),(TWO,PRINT,'voice A','Tell us a joke.',-390,96),(ONE,(),'voice A','A lap, good morning.',20,93),(ONE,(),'voice A','Dance.',-560,97),
 (TWO,LUNCH,'voice B','Later, find me the number of that place.',30,94),(ONE,(),'voice A','Look at this.',-610,96),(ONE,LAMPS,'voice A','Louder, please.',-430,95))
NOT=((TWO,LUNCH,'voice A','Then try the other place.',700,96),(TWO,LUNCH,'voice B','Glad to.',90,95),(TWO,PRINT,'voice A',"It's the left tray.",320,94),(TWO,PRINT,'voice B','Yeah.',0,97),
 (NOBODY,RADIO,'somebody','Back to you in the studio.',850,96),(NOBODY,RADIO,'somebody','It landed late last night.',210,98),(ONE,PHONE,'voice A','Let me check and call you back.',60,95),
 (ONE,PHONE,'voice A','Right.',0,93),(ONE,(),'voice A','Hm.',0,94),(NOBODY,(),'somebody','And.',10,97),(TWO,(),'somebody','Plan.',0,96),(TWO,LUNCH,'voice B','Anna, are you coming?',260,95),
 (NOBODY,(),'somebody','The.',0,99),(TWO,PRINT,'voice A','Somebody left the lid open.',640,96),(ONE,(),'somebody','Thank you.',120,94),(TWO,LUNCH,'voice A','Lunch.',0,96))
q=lambda w:'"'+' '.join(w.split()).replace('"',"'")+'"'
def told(case,how):
    view,before,who,words,at,score=case
    sound={'now':f"{abs(at)} ms {'before' if at<0 else 'after'} the start of this line you heard something much like your name: {score} of 100, and from 90 you are sure. A name there may be yours, written down wrong: that happens often. Or it was somebody's name that sounds like yours.\n",
           'unwritten':"It sounded like your name, and it isn't among the words.\n",'nothing':''}[how]
    return view+'Said before, oldest first:\n'+(''.join(f'- {ago} s ago, {by} said: {q(said)}\n' for ago,by,said in before) or '- nothing\n')+sound+f'Just now, {who} said: {q(words)}'
def real(listed,where):
    rows,got,tell=how_settled.read(listed,where)
    for row in rows:
        run,line=row.get('run'),row['line']
        if how_settled.how(got[run,line])!='judge': continue
        last=[b for b in got[run,line] if b.get('final') and b.get('words')][-1];over=last['start_us']+(last.get('sound') or {}).get('for_ms',0)*1000
        names=[];world=None;shift=None
        for m in tell[run]:
            if isinstance(m,str):
                if shift is None: world=m
                continue
            if m['t']=='name/heard' and shift is None: names.append(m)
            if m['t']=='call/verdict' and m['b']['line']==line and m['b'].get('settled'): shift=m['at']*1000-m['b']['at_us']
        near=[((m['at']-m['b'].get('ago_ms',0))*1000-shift-last['start_us'],m['b'].get('score') or 0) for m in names]
        at,_=max((n for n in near if -2e6<n[0]<over-last['start_us']+1e6),key=lambda n:n[1],default=(0,0))
        world=json.loads(world)['b'];letters={}
        def who(b):
            key=next((p['track'] for p in world.get('people') or [] if b.get('face') in (p.get('ids') or [])),b.get('face')) if b.get('face') else (b.get('sound') or {}).get('voice')
            return 'somebody' if key is None else letters.setdefault(key,'voice '+chr(65+len(letters)%26))
        faces=len((((world.get('signals') or {}).get('faces') or {}).get('it') or {}).get('faces') or world.get('people') or [])
        before=[]
        for e in sorted((world.get('happened') or {}).get('entries') or [],key=lambda e:e['at_us']):
            if e['at_us']<=over and e.get('ref')!=line:
                h,s=e.get('heard') or {},e.get('said') or {}
                if h.get('words'): before.append(((over-e['at_us'])//1_000_000,who(h),h['words']))
                elif s.get('text'): before.append(((over-e['at_us'])//1_000_000,'you',s['text']))
        yield {0:NOBODY,1:ONE,2:TWO}.get(faces,f'In view: {faces} people.\n'),before,who(last),last['words'],int(at//1000),round(row['score']*100)
def ask(text,within):
    body={'model':os.environ['MODEL'],'reasoning_effort':'none','max_tokens':16,'stream':False,'messages':[{'role':'system','content':QUESTION},{'role':'user','content':text}]}
    r=urllib.request.Request(os.environ['URL'].rstrip('/')+'/chat/completions',json.dumps(body).encode(),{'Content-Type':'application/json','User-Agent':'brain-counts/1.0','Authorization':'Bearer '+os.environ['KEY']})
    with urllib.request.urlopen(r,timeout=within) as a: said=json.load(a)['choices'][0]['message'].get('content') or ''
    return (re.findall('[a-z]+',said.lower()) or [''])[0]
def main():
    args=[a for a in sys.argv[1:] if a!='--check']
    sets={'made-up call':list(CALL),'made-up not':list(NOT),'people today':list(real(HERE/'people.jsonl',args[0])),'real call':list(real(HERE/'played.jsonl',args[1]))}
    print({k:len(v) for k,v in sets.items()})
    asks=[(how,kind,n,case) for _ in range(3) for how in ('now','unwritten','nothing') for kind,cases in sets.items() for n,case in enumerate(cases)]
    print(len(asks),'asks, the longest',max(len(told(c,h)) for h,_,_,c in asks),'letters')
    if '--check' in sys.argv: return
    took=collections.Counter();lost=0;row=0;first=True;began=time.time()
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
    for h in ('now','unwritten','nothing'):
        for k,cases in sets.items():
            a,b=took[h,k,'lamp'],took[h,k,'other'];print(f"{h:10} {k:13} the lamp's {a:2} of {a+b:2} · each, of 3: {' '.join(str(took[h,k,i]) for i in range(len(cases)))}")
if __name__=='__main__': main()
