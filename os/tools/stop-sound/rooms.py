"""Stories in invented rooms with "Stop" laid over them, for rooms.sh: the microphone (16 kHz) and what the speaker played
(24 kHz), plan.json beside them. A Mac's voices; four stories, three tellers and rooms, a speaker that distorts or not."""
import json,subprocess,wave,numpy as np
from concurrent.futures import ThreadPoolExecutor
TX=["The baker opened her shop at five each morning, long before the town was awake. She liked the quiet of it, and the smell of the first bread. One winter a boy began to wait outside the door, never asking for anything, only warming his hands on the glass. She gave him a roll, and the next day another. By spring he could shape a loaf himself, and when she grew old he kept the shop, and opened it at five each morning, and somebody small was always waiting outside.",
"High up in the mountains there is a lake that nobody has ever measured. People say that a bell lies at the bottom, from a church that slid into the water a very long time ago. On still evenings you can hear it, though perhaps it is only the ice. My grandmother rowed out once with a lantern and a long rope, and when she came back she would not say what she had seen, but she laughed for the rest of the week.",
"There was a robot that had been built to sort letters, and it was very good at it. But every so often it found a letter with no address at all, and those it kept in a drawer. When the drawer was full it asked for a day off, which no robot had ever done. It walked through the whole city, knocking at doors, and asked each person whether they had been waiting for something. And nearly every one of them had.",
"Two snails set off to see the sunrise from the top of the garden wall. They talked about the weather, and about cabbages, and about whether stars were hot. By the time they reached the top it was evening, and they had missed the sunrise by a whole day. So they watched the sunset instead, and agreed that it was the same thing told backwards, and that they would not mind waiting up there for the other one."]
TELL=("Samantha","Daniel","Karen"); VOICES=("Daniel","Karen","Moira","Rishi","Samantha","Tessa","Fred","Kathy")
def rd(f):
    with wave.open(f) as w: return np.frombuffer(w.readframes(w.getnframes()),"<i2").astype(float)
def say(v,i,rate):
    n=f"s{i}-{v}-{rate}"; subprocess.run(["say","-v",v,"-o",n+".aiff",TX[i]],check=True); subprocess.run(["afconvert","-f","WAVE","-d",f"LEI16@{rate}","-c","1",n+".aiff",n+".wav"],check=True); return rd(n+".wav")
with ThreadPoolExecutor(6) as p:
    st={(i,v):(p.submit(say,v,i,24000),p.submit(say,v,i,16000)) for i in range(4) for v in TELL}; st={k:tuple(x.result() for x in t) for k,t in st.items()}
for v in VOICES:
    subprocess.run(["say","-v",v,"-o",f"w-{v}.aiff","Stop."],check=True); subprocess.run(["afconvert","-f","WAVE","-d","LEI16@16000","-c","1",f"w-{v}.aiff",f"w-{v}.wav"],check=True)
wo={v:rd(f"w-{v}.wav") for v in VOICES}
def loud(x):
    f=x[:len(x)//1600*1600].reshape(-1,1600); e=np.sqrt((f**2).mean(1)); return np.sqrt((e[e>e.max()/10]**2).mean())
rng=np.random.default_rng(11); plan=[]
def room(rt,d):
    n=6400; r=rng.normal(size=n)*np.exp(-np.arange(n)/16000*6.9/rt)*.12; r[:d]=0; r[d]=1; return r
for (i,v),(a24,a16) in st.items():
    rt=(.25,.4,.6)[TELL.index(v)]; k=5400/loud(a16); n=min(len(a16)//160,len(a24)//240); a16,a24=a16[:n*160]*k,a24[:n*240]*k
    for hard,knee in (("hard",16000),("clean",1e6)):
        echo=np.convolve(np.tanh(a16/knee)*knee,room(rt,160))[:len(a16)]*.7; hear=room(rt,60)
        for db in (None,6,0,-6):
            x=echo+rng.normal(0,12,len(a16)); at=[]
            if db is not None:
                for j,w0 in enumerate(np.roll(VOICES,i)):
                    t=int((4+3*j+rng.uniform(0,.5))*16000); w=np.convolve(wo[w0],hear); w*=10**(db/20)*loud(echo)/loud(w)
                    if t+len(w)+9600<len(x): x[t:t+len(w)]+=w; at.append((str(w0),t/16000,len(wo[w0])/16000))
            name=f"{i}{v}-{hard}-{db}"; np.clip(x,-32768,32767).astype("<i2").tofile(name+".mic"); a24.astype("<i2").tofile(name+".ren"); plan.append(dict(name=name,hard=hard,db=db,at=at,s=len(x)/16000))
json.dump(plan,open("plan.json","w"))
