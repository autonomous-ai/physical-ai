"""One question with two facts more: where in the line the name was, and what an earlier reading of the same sound wrote. One call at a time.
run.py PORT [show]   needs broker.py on PORT. Stops at a refusal, and after two calls out of time in a row. Bars at the end."""
import json,sys,time,urllib.request,urllib.error,re,statistics
Q=open('for_me_yours.md').read().rstrip(); Z=json.load(open('built.json')); q=lambda w:'"'+' '.join(w.split()).replace('"',"'")+'"'
CALLED=[2,5,10,11,18,32,33,43,44,46,48,50,51,52,55,56]  # 7, 47, 53, 54: nothing stands before the name in their last reading, so they need no question
TEN={2,5,10,11,18,32,43,48,50,52}  # TEN: an earlier reading had the name
OWN=[14,17,19,20]                              # the lamp's own words, rightly taken back
NAME=lambda n:f"{n[0]} ms after the start of this line you heard something much like your name: {n[1]} of 100, and from 90 you are sure. A name there may be yours, written down wrong: that happens often. Or it was somebody's name that sounds like yours.\n"
def place(words,name,dur):
    w=words.split(); m=[i for i in range(len(w)-1) if re.match(r'\W*(hey|hi)\W*$',w[i],re.I)]
    return (m[-1]+1) if m else min(len(w)-1,int(name[0]/max(dur,1)*len(w)))
def facts(z):
    t=''
    w=z['words'].split()
    if z['name'] and z['before'] and not (place(z['words'],z['name'],z['dur'])==1 and re.match(r'\W*(hey|hi)\W*$',w[0],re.I)): t+=f"It was near the word {q(w[place(z['words'],z['name'],z['dur'])])} of this line. What stands before that was said first, and can be somebody else's.\n"
    if z['first']: t+=f"Heard as it was said, the same sound was written: {q(z['first'])}\n"
    return t
def told(z,more): return z['head']+(NAME(z['name']) if z['name'] else '')+(facts(z) if more else '')+z['tail']
R=lambda *b:'In view: two people.\nSaid before, oldest first:\n'+''.join(f'- {a} s ago, voice {w} said: {q(t)}\n' for a,w,t in b)
def no(words,first,name,dur,*b): return dict(words=words,first=first,name=name,dur=dur,before=not re.match(r'(hey|hi|helen|lynn|liam)',words,re.I),head=R(*b),tail=f'Just now, voice A said: {q(words)}')
# somebody calls a person whose name sounds like the lamp's, and the first reading took it for the lamp's (invented)
NOBODY=[no("Hey Lynn, can you pass me the salt?","Hey Lamp, can you pass me the salt?",[430,91],2300,(9,'B',"Dinner's ready."),(5,'A',"Coming.")),
 no("Hey, Lynn. Did you call your mom back?","Hey Lamp. Did you call your mom back?",[450,93],2500,(20,'B',"I'm back."),(14,'A',"How was the train?"),(10,'B',"Late, as ever.")),
 no("Helen, are you coming to the party tonight?","Hey Lamp, are you coming to the party tonight?",[300,88],2600,(12,'B',"I got off work early.")),
 no("Liam, put your shoes on, we're late.","Hey Lamp, put your shoes on, we're late.",[280,90],2500,(15,'B',"Where's my bag?"),(8,'A',"By the door.")),
 no("The rice is done. Hey Lynn, can you set the table?","The rice is done. Hey Lamp, can you set the table?",[1700,95],3900,(11,'B',"It smells good.")),
 no("No, not that one. Hey, Liam, give your sister the ball.","No, not that one. Hey, Lamp, give your sister the ball.",[1900,94],4100,(6,'B',"He won't give it to me!")),
 no("I'm on my way. Hey mom, did you feed the cat?","I'm on my way. Hey Lamp, did you feed the cat?",[1500,90],3500,(9,'B',"Are you leaving?")),
 no("We land at six. Hi Helen, it's so good to see you.","We land at six. Hi Lamp, it's so good to see you.",[1600,92],3900,(30,'B',"When is the flight?"),(4,'B',"Look who's at the door.")),
 no("Hey Lance, did you bring the drill?","Hey Lamp, did you bring the drill?",[420,96],2100,(7,'B',"Hi, sorry I'm late.")),
 no("Okay, see you there. Hey, man, how have you been?","Okay, see you there. Hey, Lamp, how have you been?",[1900,91],3600,(5,'B',"Look, it's Tom.")),
 no("Hey Lynn, your phone is ringing.",None,[440,95],1900,(25,'B',"I'll be in the kitchen.")),
 no("It was his idea. Hey, Lana, what did you think of the film?",None,[1700,93],4000,(12,'B',"Who chose it?"),(6,'A',"Ben did.")),
 no("Three plates, please. Hey Alan, sit down with us.",None,[1800,94],3600,(9,'B',"How many are we?")),
 no("Hey, love, are you hungry?","Hey, Lamp, are you hungry?",[400,90],1800,(10,'B',"What a day.")),
 no("I told him twice. Hey, Len, wait for me!",None,[1500,97],3000,(8,'B',"Does he know?")),
 no("Hey Dylan, turn your music down, the baby is asleep.","Hey Lamp, turn your music down, the baby is asleep.",[430,89],3200,(16,'B',"She's finally sleeping."))]
def kept():
    T=json.load(open('takenall.json')); K={(r,x['line']) for r,k,x in T if x and k=='taken again' and x['said']}; return [i for i,z in enumerate(Z) if (z['run'],z['line']) in K and z['name'] and (z['before'] or z['first'])][:12]
def ask(msgs,wait,most):
    t=time.time(); r=json.loads(urllib.request.urlopen(urllib.request.Request(f'http://127.0.0.1:{sys.argv[1]}/v1/chat/completions',json.dumps(dict(messages=msgs,max_tokens=most,temperature=0)).encode(),{'Content-Type':'application/json'}),timeout=wait).read())
    return r['choices'][0]['message'].get('content') or '',time.time()-t,r.get('usage') or {}
def main():
    J=[('called',i,Z[i],1) for i in CALLED]+[('nobody',i,z,1) for i,z in enumerate(NOBODY)]+[('own words',i,Z[i],1) for i in OWN]+[('still taken',i,Z[i],1) for i in kept()]+[('nobody, as today',i,z,0) for i,z in enumerate(NOBODY)]
    print(len(J),'calls')
    if len(sys.argv)>2:
        for g,i,z,m in J: print('----',g,i,'\n'+facts(z)+z['tail'])
        return
    print('warm',ask([dict(role='user',content='What day is it today?'),dict(role='assistant',content="It's Monday, the twenty-eighth of December."),dict(role='user',content='Thanks.')],60,20)[1]); late=0; out=[]; use=[0,0]
    for g,i,z,m in J:
        try: text,s,u=ask([dict(role='system',content=Q),dict(role='user',content=told(z,m))],20,6); late=0
        except urllib.error.HTTPError as e: print('refused',e.code); break
        except OSError:
            late+=1; print('out of time',g,i); 
            if late==2: break
            time.sleep(60); continue
        use[0]+=u.get('prompt_tokens',0); use[1]+=u.get('completion_tokens',0); a=re.sub(r'\W','',text.lower()); out.append(dict(group=g,i=i,got=a,s=round(s,2),words=z['words'])); print(g,i,a,round(s,2),z['words'][:70])
    json.dump(out,open('out.json','w'),indent=1)
    for g in dict.fromkeys(j[0] for j in J): X=[o for o in out if o['group']==g]; print(f'{g}: {sum(o["got"]=="lamp" for o in X)} of {len(X)} taken as said to it')
    X=[o for o in out if o['group']=='called']; print('of the called: an earlier reading had the name',sum(o['got']=='lamp' for o in X if o['i'] in TEN),'of',sum(o['i'] in TEN for o in X),'| only others\' words before it',sum(o['got']=='lamp' for o in X if o['i'] not in TEN),'of',sum(o['i'] not in TEN for o in X))
    S=[o['s'] for o in out]; print('calls',len(S),'tokens',use,'seconds: middle',S and statistics.median(S),'longest',max(S or [0]))
main()
