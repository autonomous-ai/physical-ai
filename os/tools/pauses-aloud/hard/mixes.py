"""Quiet's cases (8085479250 on #12964) as sound: who speaks when, in f/ and set.json, by macOS's own voices. Plays nothing.
Run in an empty folder."""
import os
for one in ("w", "f"): os.makedirs(one, exist_ok=True)
import subprocess,wave,array,os,json,math
V=['Samantha','Daniel','Karen','Rishi','Moira','Tessa']
def say(v,t):
    f='w/%s-%08x.wav'%(v,__import__('zlib').crc32(t.encode()))
    if not os.path.exists(f): subprocess.run(['say','-v',v,'-o',f,'--data-format=LEI16@16000',t],check=True)
    w=wave.open(f); a=array.array('h',w.readframes(w.getnframes()))
    b=[i for i in range(0,len(a),160) if max(map(abs,a[i:i+160]),default=0)>200]
    return a[b[0]:b[-1]+160]
def rms(a):
    l=[x*x for x in a if abs(x)>100]; return math.sqrt(sum(l)/len(l))
NEWS=["The transport ministry said on Friday that the northern line will stay closed until spring. Engineers found cracks in two of the older bridges, and repairs have begun. A spokesman said that buses will run every ten minutes. In other news, the city council has approved a new plan for the harbour, with homes, shops and a public garden. The weather tomorrow will be cloudy at first, with some sunshine in the afternoon.",
"Well, when we started the company there were only three of us in a garage, and nobody believed that anybody would ever pay for it. Then one morning the phone rang, and it was a hospital in Leeds that wanted two hundred of them by the end of the month. I remember that I had to sit down. After that nothing was ever quiet again, and honestly I miss the garage sometimes."]
AD="This weekend only, all garden furniture is half price at Miller and Sons. Come and see our new tables, chairs and parasols, and bring the whole family. Miller and Sons, on the ring road, open until eight. Miller and Sons, because summer is short."
BO="Unbelievable. What did you do then? I would have called him right away and told him what I think of it, and then I would have gone home and never spoken to him again. You are far too patient with these people, you always were."
Q=["what's the weather tomorrow?","set a timer for five minutes.","what time is it?","play some jazz.","how do I boil an egg so that the middle stays soft?","remind me to call the bank tomorrow morning when I'm up."]
ANA="He said that he would come at nine and then he only came at eleven, without a word, and then he just left."
SR=16000
class T:
    def __init__(s,sec): s.m=[0.0]*int(sec*SR); s.who=[]
    def put(s,at,a,db,who,ref=2500.0):
        g=ref/rms(a)*10**(db/20); i0=int(at*SR); n=min(len(a),len(s.m)-i0)
        for i in range(n): s.m[i0+i]+=a[i]*g
        s.who.append([who,round(at*1000),round((at+n/SR)*1000)]); return at+n/SR
def cut(a,f,t): return a[int(f*SR):int(t*SR)]
S={}
L=open('list.tsv','w')
def save(id,t,**k):
    a=array.array('h',[max(-32768,min(32767,int(x)+((i*7919)%7)-3)) for i,x in enumerate(t.m)])
    open(f'f/{id}.raw','wb').write(a.tobytes()); L.write(f'{id}\tf/{id}.raw\n'); S[id]=dict(who=t.who,**k)
n=0
for i,k in enumerate(V):
  for j in (1,2):
    r=V[(i+j)%6]; x=V[(i+j+2)%6]; x=x if x not in(k,r) else V[(i+j+3)%6]; q=Q[n%6]; db=(-10,-4)[n%2]
    A=say(k,"Hey Lamp, "+q); d=len(A)/SR; R=say(r,NEWS[0]); I=say(x,NEWS[1]); off=(n*1.7)%8
    N=6.0; e=N+d
    def t(): return T(e+7)
    a=t(); a.put(0,cut(R,off,off+e+7),db,'o'); a.put(N,A,0,'a'); save(f'one-{n}',a,name=N*1000,end=e*1000,k=k,r=r,db=db)
    # two in the radio: X until 0.5 s before the name, then Y through the question, then X goes on
    a=t(); a.put(0,cut(R,off,off+2.6),db,'o'); a.put(2.7,cut(I,1,1+2.6),db,'o'); a.put(5.4,cut(R,off+4,off+4+e-5.4-.3),db,'o'); a.put(e-.2,cut(I,5,12.2),db,'o'); a.put(N,A,0,'a'); save(f'talk-{n}',a,name=N*1000,end=e*1000,k=k,r=r,x=x,db=db)
    a=t(); a.put(0,cut(R,off,off+e-.2),db,'o'); a.put(e,cut(say(x,AD),0,7),db,'o'); a.put(N,A,0,'a'); save(f'ad-{n}',a,name=N*1000,end=e*1000,k=k,r=r,x=x,db=db)
    a=t(); a.put(1.0,cut(say(k,ANA),0,4.9),0,'a'); a.put(N,A,0,'a'); a.put(e+.2,cut(say(r,BO),0,6.8),0,'o'); save(f'bo-{n}',a,name=N*1000,end=e*1000,k=k,r=r,db=0)
    w=say(k,"Wait a second."); a=t(); a.put(0,cut(R,off,off+e+7),db,'o'); a.put(N-.3-len(w)/SR,w,0,'a'); a.put(N,A,0,'a'); save(f'wait-{n}',a,name=N*1000,end=e*1000,k=k,r=r,db=db)
    a=t(); a.put(N-1.2,cut(R,off,off+e-N+1.2+7),db,'o'); a.put(N,A,0,'a'); save(f'fresh-{n}',a,name=N*1000,end=e*1000,k=k,r=r,db=db)
    B=say(k,"Hey Lamp, do me a favour and tell me, "); C=say(k,"hey Lamp, how warm is it outside today, and will it rain?"); a=T(1+len(B)/SR+len(C)/SR+3); m=a.put(1,B,0,'a')+.15; z=a.put(m,C,0,'a'); save(f'twice-{n}',a,name=m*1000,end=z*1000,k=k,db=0)
    B=say(k,"It is really easy to use, my mother has one too. You just say"); C=say(k,"Hey Lamp, and it answers. It's really nice, and it never gets tired."); a=T(1+len(B)/SR+len(C)/SR+3); m=a.put(1,B,0,'a')+.1; z=a.put(m,C,0,'a'); save(f'phone-{n}',a,name=m*1000,end=z*1000,k=k,db=0)
    F=say(k,"Hey Lamp, turn on the light"); G=say(k,"in the kitchen, and make it warm."); e2=N+len(F)/SR+2+len(G)/SR; a=T(e2+7); a.put(0,cut(R,off,off+e2+7),db,'o'); m=a.put(N,F,0,'a'); a.put(m+2,G,0,'a'); save(f'think-{n}',a,name=N*1000,end=e2*1000,mid=m*1000,k=k,r=r,db=db)
    n+=1
json.dump(S,open('set.json','w')); print(len(S),n)
