"""The earlier reading alone, told to the judge; on lines it hasn't seen in the first count. run2.py PORT [show]"""
import sys,io,contextlib,json
a=sys.argv[:]; sys.argv=['x','1','show']
with contextlib.redirect_stdout(io.StringIO()): g={}; exec(open('lost_calls_ask.py').read(),g)
sys.argv=a; g['sys'].argv=a; q=g['q']; NAME=g['NAME']; no=g['no']; Z=g['Z']
told=lambda z,m: z['head']+(NAME(z['name']) if z['name'] else '')+(f"Heard as it was said, the same sound was written: {q(z['first'])}\n" if m and z['first'] else '')+z['tail']
P=[("Hey Lynn, where did you put the scissors?",[440,92],2300,(18,'B',"I'll be right there.")),
 ("Helen, your tea is getting cold.",[290,89],2000,(22,'B',"Just one more page.")),
 ("Hey, Liam, get down from there!",[430,95],1700,(9,'B',"Look how high I am!")),
 ("Hey, Alan. How was your day?",[450,91],2000,(6,'B',"I'm home.")),
 ("Hey Lana, can I borrow your charger?",[430,93],2200,(30,'B',"I'm off in ten minutes.")),
 ("Hi Helen, thanks for coming over.",[350,90],2100,(5,'A',"I'll get the door.")),
 ("Hey, mom, are we having soup again?",[440,87],2300,(12,'B',"Dinner in five minutes!")),
 ("That's the last box. Hey Lynn, hold the door for me.",[1700,94],3700,(10,'B',"Is there more in the car?")),
 ("I can't find it. Hey, Dylan, did you take my keys?",[1500,92],3600,(8,'B',"Aren't you late?")),
 ("You go first. Hey, Lance, wait your turn.",[1300,95],3000,(7,'B',"Can I have a go?"),(4,'B',"Me too!")),
 ("She's asleep. Hey, love, could you turn off the TV?",[1200,91],3300,(11,'B',"Is she still up?")),
 ("It's not my turn. Hey Colin, you do the dishes.",[1500,90],3400,(14,'B',"The sink is full.")),
 ("We won! Hey, Len, did you see that goal?",[1000,96],2900,(3,'B',"Yes!")),
 ("No sugar for me. Hey, ma'am, is this seat taken?",[1600,93],3500,(9,'B',"Coffee or tea?"))]
import re
def lamp(t): return re.sub(r"(Hey|Hi),? (Lynn|Liam|Alan|Lana|Helen|mom|Dylan|Lance|love|Colin|Len|ma'am)\b",r'\1 Lamp',t) if re.search(r'\b(Hey|Hi)\b',t) else re.sub(r'^\w+','Hey Lamp',t)
N=[no(w,lamp(w),n,d,*b) for w,n,d,*b in P]; OLD=[g['NOBODY'][i] for i in (4,5,6,7,9)]
J=[('called, words in front',i,Z[i],1) for i in (18,43,48,50)]+[('a person, words in front, again',i,z,1) for i,z in enumerate(OLD)]+[(f'a person, new, {"told" if m else "as today"}',i,z,m) for m in (1,0) for i,z in enumerate(N)]
print(len(J),'calls')
if len(a)>2:
    for x in J: print(x[0],x[1],told(x[2],x[3])[-330:].replace('\n',' / '))
    sys.exit()
ask=g['ask']; Q=g['Q']; print('warm',ask([dict(role='user',content='What day is it today?'),dict(role='assistant',content="It's Monday, the twenty-eighth of December."),dict(role='user',content='Thanks.')],60,20)[1]); out=[]; late=0; use=[0,0]
import time,urllib.error,statistics
for k,i,z,m in J:
    try: t,s,u=ask([dict(role='system',content=Q),dict(role='user',content=told(z,m))],20,6); late=0
    except urllib.error.HTTPError as e: print('refused',e.code); break
    except OSError:
        late+=1; print('out of time',k,i)
        if late==2: break
        time.sleep(60); continue
    w=re.sub(r'\W','',t.lower()); use[0]+=u.get('prompt_tokens',0); use[1]+=u.get('completion_tokens',0); out.append((k,i,w,round(s,2))); print(k,i,w,round(s,2),z['words'][:60])
json.dump(out,open('out2.json','w'))
for k in dict.fromkeys(x[0] for x in J): X=[o for o in out if o[0]==k]; print(f'{k}: {sum(o[2]=="lamp" for o in X)} of {len(X)}')
print('calls',len(out),'tokens',use,'middle',out and statistics.median(o[3] for o in out))
