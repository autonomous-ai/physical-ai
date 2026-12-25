#!/usr/bin/env python3
"""made-lift.py KIND SEED FOLDER: scenes for "You call it, and its light lifts at once", made from a number, as made-scene.py makes its own.
Writes parts.json (scenes one after another on one lamp, each with its speed), model.json, thought.json (kind 6), cues.json (lights set by a person,
on light/command, by scene time) and cases.json."""
import json,random,sys
COL=("yellow","red","green","blue","cyan","purple","orange","pink","white","warm")
CALLS=("Hey Lamp.","Hey Lamp.","Hey Lamp, are you there?","Hey Lamp, can you hear me?","Hey Lamp, what do you think?")
TOPICS=("the history of lamps","the sea","the moon","old trains","how bread is made","the desert","volcanoes","bees")
LONG="It goes back a very long way, further than most people think. At first nobody wrote any of it down, so we only know it from what was left behind. Then came the first people who looked closely, and they argued about it for years. After them it changed quickly, one step after another, and each step looked small at the time. Today we take nearly all of it for granted, and yet there is a lot in it that nobody has explained."
TALK=("so did you see the new budget","yes and I think we should cut the travel part","my sister is moving to the coast in spring","I told him twice and he still forgot the keys","we could take the early train instead","the meeting went on for two hours","she said the garden is full of snow","I never liked that restaurant very much","did you send the letter to the bank","the coffee machine is broken again")
at=lambda s:f"{int(s)//60}:{s-int(s)//60*60:04.1f}"
def make(kind,seed):
    d=random.Random(f"{kind}-{seed}"); ev=[];cues=[];cases=[];turns=[];t=6.0
    model=lambda:{"model":"lamp-mind","turns":turns+[{"again":True,"first_ms":400,"say":"Yes, I'm here."}]}
    def end(): ev.append((t,"end")); return [{"speed":1,"events":sorted(ev,key=lambda e:e[0])}]
    if kind in("view","unseen","set","dim"):
        if kind!="unseen": ev+= [(2,d.choice(("arrive","arrive left","arrive right"))),(4,"sit")]
        for n in range(5):
            own=None
            if kind=="set": own={"on":True,"colour":d.choice(COL),"level":d.choice((2,3,4,5))} if d.random()<.6 else {"on":True,"colour":d.choice(("white","warm")),"level":d.choice((3,4,5))}
            if kind=="dim": own={"on":d.random()>.25,"colour":d.choice(COL),"level":1}
            if own: cues.append({"at":t,"light":own})
            c=t+4+d.random()*3; ev.append((c,"say "+d.choice(CALLS))); cases.append({"at":round(c,1),"part":0}); t=c+30
        return end(),model(),None,cues,cases
    if kind=="asleep":
        parts=[]
        for n in range(5):
            stay=d.choice((20,30,40)); gone=stay+6; parts.append({"speed":10,"events":[(2,"arrive"),(5,"sit"),(stay,"stand"),(gone,"leave"),(gone+960+d.choice((0,20,40)),"end")]})
            c=2+d.random()*2; parts.append({"speed":1,"events":[(c,"say "+d.choice(CALLS)),(c+32,"end")]}); cases.append({"at":round(c,1),"part":len(parts)-1})
        return parts,model(),None,cues,cases
    if kind=="talks":
        ev+=[(2,"arrive"),(4,"sit")]
        for topic in d.sample(TOPICS,5):
            turns.append({"when":topic,"first_ms":500,"every_ms":30,"say":LONG}); ev.append((t,f"say Hey Lamp, tell me about {topic}."))
            c=t+7+d.random()*5; ev.append((c,"say "+d.choice(CALLS[:4]))); cases.append({"at":round(c,1),"part":0}); t=c+32
        return end(),model(),None,cues,cases
    if kind=="others":
        if d.random()<.6: cues.append({"at":3,"light":{"on":True,"colour":"white","level":d.choice((2,3))}})
        ev+=[(2,"arrive"),(4,"sit"),(5,"another arrives"),(7,"look away")]; t=10; lines=d.sample(TALK,5)
        turns.append({"when":"what time is it","first_ms":400,"say":"It's just after two."})
        for n,line in enumerate(lines):
            if n==3: t+=8; ev+=[(t,"look back"),(t+1,"say Hey Lamp, what time is it?"),(t+6,"look away")]; t+=8.5
            long=2+d.random()*2; ev.append((t,f"speak {at(t+long)} {line}")); cases.append({"at":round(t,1),"long":round(long,1),"part":0,"after_answer":n>=3}); t+=long+(4.5 if n>=3 else 7)
        t+=6; think=lambda s:f"seeing: two people at the desk, looking at each other\nlistening: {s}\nthe people: two\nthe mood: calm\nawareness: two people talking to each other\nthought: nothing\nhabits: nothing\naction selection: stay out of it\nlearning: nothing\nactions: nothing"
        th=[{"when":"Just now, somebody said","again":True,"first_ms":300,"every_ms":10,"say":"person"}]+[{"when":l,"first_ms":300,"every_ms":10,"say":think("not for me: they talk to each other")} for l in lines]+[{"again":True,"first_ms":200,"every_ms":10,"say":think("nothing")}]
        return end(),model(),{"model":"lamp-stream","turns":th},cues,cases
if __name__=="__main__":
    k,s,f=sys.argv[1:]; parts,m,th,cues,cases=make(k,s)
    for n,p in enumerate(parts): open(f"{f}/p{n}.scene","w").write(f"# made-lift.py {k} {s}, part {n}\n"+"".join(f"{at(w)} {x}\n" for w,x in p["events"]))
    json.dump([p["speed"] for p in parts],open(f"{f}/parts.json","w")); json.dump(m,open(f"{f}/model.json","w"),indent=1); json.dump(cues,open(f"{f}/cues.json","w")); json.dump({"kind":k,"seed":s,"cases":cases},open(f"{f}/cases.json","w"))
    if th: json.dump(th,open(f"{f}/thought.json","w"),indent=1)
