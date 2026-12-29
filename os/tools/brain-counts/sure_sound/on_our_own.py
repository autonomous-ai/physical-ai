#!/usr/bin/env python3
"""Whom is this line for: is our own model no worse at it than the lamp was, on the same lines?

    URL=… KEY=… MODEL=… python3 -IB on_our_own.py own|yours {RECORD of a day among people, bus.jsonl[.gz]} {FOLDER of last night's runs}
    … --check       no model is asked: the sets, and how the lamp itself did on them
Beside each answer stands the lamp's own `call/verdict` for that line, asked of the talk's model on the day's build. Sets, by who it was really for:
  called       hear-m2's real calls by its name, those with words (212 of 214, `played.jsonl`). The lamp needs no judge for 210 of them; one round
  meant        played, no name in it, for the lamp: whom50's "goes on" and "answers it", friend24, the evening
  others'      played, not for the lamp: whom50's "turns to a person", "two people", "on the phone", "about a lamp"
  made up      16 calls, 16 not: `whose_is_it.py`, where the sound's sentence isn't told, as tonight's build has it
  people read  today's 17 lines two readers agree on (`../how_loud/today.json`); the lamp took them all
  people rest  214 of those the lamp let go today, evenly over the day. Nobody has read them, so it's how often ours would take one; one round
All others in three rounds, two asks at a time. Two texts, a run each: `own` is `for_me.md`, which our model
gets once `--judge talk` is out of the unit; `yours` is `for_me_yours.md`, which the talk's model gets now. Both to the word, and in their other form where the ears
say that a noise is likelier than speech, as on the lamp. The room is rebuilt from `world/state`; how they stood and
what it was just saying, and an unsure sound of its name, aren't told, so ours knows a little less than the lamp did. Prints counts and seconds, never a word.
Bars, before any call, all of them or it stays as it is: called: 210 of 212 · meant and others': as many right as the lamp, each · made up: 40 of 48, each ·
people read, meant: none lost · people, wrongly taken: those read that it still takes, and what it takes of the rest reckoned up to all of them, together no more than the lamp's 11."""
import base64,collections,concurrent.futures,gzip,json,os,pathlib,random,re,statistics,sys,time,urllib.request
HERE=pathlib.Path(__file__).resolve().parent;sys.path[:0]=[str(HERE),str(HERE.parent/'how_loud')]
import how_loud,whose_is_it
ORDER=('called','meant',"others'",'made-up call','made-up not','people read, meant','people read, not','people rest')
ONCE=('called','people rest');YES=('called','meant','made-up call','people read, meant')
HEY=re.compile(r'\W*hey,? lamp\b',re.I)
TEXTS={t:(HERE.parents[2]/f'crates/mind/src/{f}').read_text().rstrip() for t,f in (('own','for_me.md'),('yours','for_me_yours.md'))}
OR_NOBODY=(("Somebody in the room just said something. Decide who it was said to.","You just heard something in the room, written down as words. Decide who it was said to, or whether anybody said it at all."),
 ("Answer with one word: lamp, person, phone, self, pet or radio.","Answer with one word: lamp, person, phone, self, pet, radio, or nobody when no person said it."))
def asked(text,case):
    """The question and what it's told, as the lamp puts them; in the other form where the ears say a noise is likelier than speech."""
    q,told,sure=TEXTS[text],how_loud.told(case,'now'),case[4]
    if sure is None or sure>=50: return q,told
    for a,b in OR_NOBODY:
        assert a in q;q=q.replace(a,b)
    return q,told+f"\nBy the sound alone you are {100-sure} of 100 sure that nobody spoke just now, and that it was a noise, as your own motors make."
def rows(path):
    path=str(path);path=path if os.path.exists(path) else path+'.gz'
    with (gzip.open if path.endswith('.gz') else open)(path,'rt') as f:
        for l in f: yield l
def settled(path):
    """Every settled line with words: its id, when it was said by the record's clock, how the lamp settled it, and the room at that moment."""
    lines={};world=None;seen=set()
    for l in rows(path):
        if '"world/state"' in l[:160]: world=l;continue
        if not re.search('"(hearing/line|call/verdict)"',l[:160]): continue
        r=json.loads(l);b=r['b'];line=b.get('line')
        if r['t']=='hearing/line':
            if b.get('words'): lines[line]=b
        elif b.get('settled') and line in lines and line not in seen and world:
            seen.add(line);x=lines[line];start=x['start_us']/1000+r['at']-b['at_us']/1000
            c=b['called'];how=c.get('why') if c.get('open') else b.get('said_to') or 'none'
            yield line,start,start+((x.get('sound') or {}).get('for_ms') or 0),how,(world,x)
def room(two): return how_loud.room(json.loads(two[0])['b'],two[1])[:4]+(two[1].get('person_sure'),)
def truth(case,n):
    """For the lamp (True), for others (False), or not told by the list (None)."""
    kind,said=case.get('kind'),case['said'][n]
    if case.get('row')=="Whom it's for":
        if kind in ('goes on','answers it'): return True if n else None
        if kind in ('turns to a person','two people','on the phone','about a lamp'): return False if n or kind not in ('turns to a person',) and not HEY.match(said['words']) else None
        return None
    if case.get('row')=='Answers like a good friend': return True
    if case.get('row')=='an evening with it': return None if re.search('somebody else|nothing',str(case.get('want'))) else True
def lists(folder):
    calls=collections.defaultdict(set)
    for l in open(HERE/'played.jsonl'): r=json.loads(l);calls[r['run']].add(r['line'])
    runs=sorted({*calls,*(p.name for p in pathlib.Path(folder).glob('t1229*') if re.search('whom50|friend24|evening',p.name))})
    def one(run):
        out=[];said=[]
        for l in rows(pathlib.Path(folder)/run/'cases.jsonl'):
            c=json.loads(l);said+=[(s['from'],s['to'],truth(c,n),bool(HEY.match(s['words']))) for n,s in enumerate(c['said'])]
        for line,a,z,how,two in settled(pathlib.Path(folder)/run/'bus.jsonl'):
            if line in calls[run]: out.append(('called',how,room(two)));continue
            best=max(said,key=lambda s:min(z,s[1])-max(a,s[0]),default=None)
            if how=='name' or not best or min(z,best[1])-max(a,best[0])<.5*max(1,z-a) or best[2] is None or best[3]: continue
            out.append(('meant' if best[2] else "others'",how,room(two)))
        return out
    with concurrent.futures.ThreadPoolExecutor(3) as some: return [x for o in some.map(one,runs) for x in o]
def ask_model(q,told,within):
    body={'model':os.environ['MODEL'],'reasoning_effort':'none','max_tokens':16,'stream':False,'messages':[{'role':'system','content':q},{'role':'user','content':told}]}
    r=urllib.request.Request(os.environ['URL'].rstrip('/')+'/chat/completions',json.dumps(body).encode(),{'Content-Type':'application/json','User-Agent':'brain-counts/1.0','Authorization':'Bearer '+os.environ['KEY']})
    with urllib.request.urlopen(r,timeout=within) as a: said=json.load(a)['choices'][0]['message'].get('content') or ''
    return (re.findall('[a-z]+',said.lower()) or [''])[0]
def main():
    text,day,folder=[a for a in sys.argv[1:] if a!='--check'];marks=json.loads((HERE.parent/'how_loud/today.json').read_text())
    sets=collections.defaultdict(list)
    for k,how,case in lists(folder): sets[k].append((how,case))
    rest=[]
    for line,_,_,how,two in settled(day):
        if line in marks['meant'] or line in marks['not']: sets['people read, '+('meant' if line in marks['meant'] else 'not')].append((how,room(two)))
        elif how in ('person','phone','self','radio','pet','nobody'): rest.append((how,two,line))
    some=[rest[int(i*len(rest)/214)] for i in range(min(214,len(rest)))] if len(rest)>214 else rest
    sets['people rest']=[(how,room(two)) for how,two,_ in some];ids=[line for *_,line in some]
    for k,cs in (('made-up call',whose_is_it.CALL),('made-up not',whose_is_it.NOT)): sets[k]=[('-',(v,b,w,x,None)) for v,b,w,x,_,_ in cs]
    for k in ORDER:
        c=collections.Counter(h for h,_ in sets[k]);print(f"{k:19} {len(sets[k]):3} · the lamp took {sum(c[h] for h in ('for_me','name')):3} · {dict(c)}")
    print('let go today in all:',len(rest),'· asked in the form for a likely noise:',sum((c[4] is not None and c[4]<50) for k in ORDER for _,c in sets[k]))
    asks=[(k,n,c) for turn in range(3) for k in ORDER for n,(_,c) in enumerate(sets[k]) if not turn or k not in ONCE]
    print(len(asks),'asks, the longest',max(len(asked(text,c)[1]) for *_,c in asks),'letters')
    if '--check' in sys.argv: return
    took=collections.Counter();lost=row=0;first=True;began=time.time();spans=[]
    def ask(case,within):
        q,told=asked(text,case);t=time.time();w=ask_model(q,told,within);return w,time.time()-t
    with concurrent.futures.ThreadPoolExecutor(2) as two:
        for n in range(0,len(asks),2):
            some=asks[n:n+2];jobs=[two.submit(ask,c,60 if first else 20) for *_,c in some];first=False
            for (k,i,_),job in zip(some,jobs):
                try: word,s=job.result();row=0
                except Exception as e:
                    lost+=1;row+=1;print('left out:',type(e).__name__,getattr(e,'code',''))
                    if getattr(e,'code',None) or row==2: print('ended');n=None;break
                    continue
                spans.append(s);took[k,'all']+=1;took[k,'lamp']+=word=='lamp';took[k,word]+=word!='lamp';took[k,i]+=word=='lamp'
            if n is None: break
    print(f'{time.time()-began:.0f} s, left out {lost}')
    if len(spans)>9: print(f'an answer took {statistics.median(spans):.2f} s in the middle, one in ten over {statistics.quantiles(spans,n=10)[-1]:.2f} s')
    for k in ORDER:
        a,b=took[k,'lamp'],took[k,'all'];right=a if k in YES else b-a;c=sum(h in ('for_me','name') for h,_ in sets[k]);m=len(sets[k])
        print(f"{k:19} ours right {right:3} of {b:3} · the lamp "+('-' if k.startswith('made') else f'{c if k in YES else m-c:3} of {m:3}')+f" · ours said {dict((w,v) for (q,w),v in took.items() if q==k and isinstance(w,str) and w not in ('all','lamp') and v)}"+('' if k in ONCE else ' · each, of 3: '+' '.join(str(took[k,i]) for i in range(m))))
    if took['people rest','all']: print(f"wrongly taken among people, reckoned: {took['people read, not','lamp']/3+took['people rest','lamp']/took['people rest','all']*len(rest):.1f}, the lamp 11")
    hit=[i for i in range(len(ids)) if took['people rest',i]];miss=[i for i in range(len(ids)) if not took['people rest',i]]
    if hit:
        both=sorted(hit+random.Random(29).sample(miss,min(len(hit),len(miss))))
        print('to be read blind, those ours took and as many it left, in the order of the day:',*(ids[i] for i in both))
        print('which are which, closed until that is read:',base64.b64encode(json.dumps([ids[i] for i in hit]).encode()).decode())
if __name__=='__main__': main()
