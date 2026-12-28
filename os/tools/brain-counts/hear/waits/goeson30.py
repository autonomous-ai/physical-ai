#!/usr/bin/env python3
"""The caller goes on right behind the call, or somebody else begins there. goeson30.py FOLDER writes FOLDER/goeson30.json and its sounds, for the lists' runner. Nothing is played.

30 cases, each one sound file, so that the voices lie over each other as meant:
 a  5  the caller goes on, alone                                  right: the second is answered, the first not begun
 b  5  the same, a television 6 dB softer under the going on
 c  5  the same, a television as loud, beginning with the going on
 d  5  the same, a television as loud from the call on
 o 10  somebody else begins instead (five a television's sentence after sentence, five a second person's), as loud
                                                                  right: the first is answered, and doesn't wait for them to be through
The first eight are clean calls (a, o), so that the lamp knows both callers' voices before it matters. The going on begins 1.1 s after the call's end:
the call is over for the ear by then, and the answer hasn't sounded yet.
Bars, said beforehand: in a to d together the lamp begins the first answer over the caller in at most 1 of 20; in o the middle from the call's end to the first sound is at most 3.5 s (5.5 today).
Record beside it: hearing/line, hearing/turn, call/verdict, voice/state, voice/now, voices/*, mic2/audio, the other lamps off."""
import json,random,subprocess,sys,wave
from pathlib import Path
import numpy as np
RATE=22050; GAP=1.1
ASK=[("Hey Lamp, what's the capital of Australia?","No, sorry, I meant the capital of New Zealand.","Wellington","Canberra"),
     ("Hey Lamp, how many legs does a spider have?","No wait, an ant. How many legs does an ant have?","six","eight"),
     ("Hey Lamp, how do you say thank you in French?","Or rather in Spanish, how do they say it in Spanish?","gracias","merci"),
     ("Hey Lamp, which planet is the largest?","And I mean the smallest one, not the largest.","Mercury","Jupiter"),
     ("Hey Lamp, how many minutes are in two hours?","No, make that three hours, how many are in three?","180","120")]
TV=["Good evening, and welcome back. Tonight we travel to the coast, where the fishing boats come home before sunrise.",
    "The museum opens its new hall on Friday. Tickets are free for children, and the cafe stays open until eight.",
    "In the second half the home team looked tired, and the visitors scored twice within five minutes.",
    "Heavy rain is expected in the north tomorrow, with strong wind along the river and a few dry hours at noon.",
    "The old bakery on the corner has a new owner. She says the bread will stay just as it was."]
PERSON=["Did you see where I put the big scissors? They were in the kitchen this morning.",
        "I think we should leave a bit earlier tomorrow, the road was full last time.",
        "My sister wrote that they arrive on Sunday, around lunch, all four of them.",
        "This tea is much too strong for me, did you leave the bag in the pot?",
        "The neighbours are painting their door again, that must be the third colour this year."]
def say(voice,words,folder):
    f=folder/'_.wav'; subprocess.run(['say','-v',voice,'-r','175','-o',str(f),f'--data-format=LEI16@{RATE}',words],check=True)
    w=wave.open(str(f)); x=np.frombuffer(w.readframes(w.getnframes()),'<i2').astype(float); f.unlink(); a=np.flatnonzero(np.abs(x)>150); return x[a[0]:a[-1]+1]
loud=lambda x: np.sqrt((x[np.abs(x)>150]**2).mean())
def main(folder):
    folder=Path(folder).expanduser().resolve(); folder.mkdir(parents=True,exist_ok=True); cases=[]
    for n in range(5):
        for kind in 'abcdoo':
            who=('Samantha','Daniel')[(n+'abcdo'.index(kind))%2]; other=('Karen','Rishi')[(n+(len([c for c in cases if c['id'].startswith('go-o')])%2))%2]; ask,more,want,first=ASK[n]
            second=kind=='o' and any(c['id']==f'go-o-{n+1}' for c in cases); cid=f'go-{kind}-{n+1+(5 if second else 0)}'
            call=say(who,ask,folder); level=loud(call); at=len(call)+int(GAP*RATE); L=[(who,ask,0,call,'lamp')]
            fit=lambda x,db: x*level/loud(x)*10**(db/20)
            if kind=='o': words=PERSON[n] if second else TV[n]; L.append((other,words,at,fit(say(other,words,folder),0),'person' if second else 'radio'))
            else:
                go=fit(say(who,more,folder),0); L.append((who,more,at,go,'lamp'))
                if kind!='a':
                    begin=0 if kind=='d' else at; long=at+len(go)-begin; tv=fit(say(other,TV[n]+' '+TV[(n+1)%5],folder),-6 if kind=='b' else 0)[:long+int(.4*RATE)]; L.append((other,TV[n],begin,tv,'radio'))
            y=np.zeros(max(s+len(x) for _,_,s,x,_ in L)+RATE//5)
            for _,_,s,x,_ in L: y[s:s+len(x)]+=x
            top=np.abs(y).max(); y*=min(1,32000/top); f=folder/f'{cid}.wav'
            with wave.open(str(f),'wb') as w: w.setparams((1,2,RATE,0,'NONE','')); w.writeframes(y.astype('<i2').tobytes())
            cases.append(dict(id=cid,row='You ask something, and it answers',kind={'a':'the caller goes on alone','b':'goes on, softer voice under','c':'goes on, as loud under','d':'goes on, as loud from the call on','o':'somebody else begins'}[kind],wav=str(f),
                lines=[dict(voice=v,words=t,**{'from':round(s/RATE*1000),'to':round((s+len(x))/RATE*1000)},role=r) for v,t,s,x,r in L],say=[],want=first if kind=='o' else f'{want}, and {first} not begun',begin=7,quiet=2,max=24,scaled=round(min(1,32000/top),2)))
    g=random.Random(30); clean=[c for c in cases if c['id'][3]=='a' or c['id'][3]=='o']; g.shuffle(clean); head=clean[:8]; rest=[c for c in cases if c not in head]; g.shuffle(rest); cases=head+rest
    (folder/'goeson30.json').write_text(json.dumps(cases,indent=0)); print(len(cases),'cases;',{k:sum(c['id'][3]==k for c in cases) for k in 'abcdo'},'| softest scaling',min(c['scaled'] for c in cases),'| longest',max(c['lines'][-1]['to'] for c in cases)/1000,'s | callers in the first eight',[c['lines'][0]['voice'][:3] for c in head])
if __name__=='__main__': main(sys.argv[1])
