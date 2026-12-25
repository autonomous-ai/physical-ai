"""20 mixes (a question to the lamp, a talking voice behind it) and 5 of that voice alone.
Files only: nothing is played. Clean 16 kHz mono S16. Times of the question's start and end go in mixes/index.json."""
import array, json, math, os, subprocess, sys, wave
from concurrent.futures import ThreadPoolExecutor
B = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else sys.exit("make.py OUT_DIR")
C, M, R = B + "/clips/", B + "/mixes/", 16000
Q=[("q1","Samantha","Hey Lamp, what is the capital of Norway?"),
   ("q2","Daniel","Hey Lamp, how many legs does a spider have?"),
   ("q3","Karen","Hey Lamp, set a timer for ten minutes."),
   ("q4","Moira","Hey Lamp, what is twelve times eleven?"),
   ("q5","Rishi","Hey Lamp, who painted the Mona Lisa?"),
   ("q6","Tessa","Hey Lamp, tell me a short joke."),
   ("q7","Samantha","Hey Lamp, how far away is the moon?")]
N=[("n1","Reed (English (UK))","The harbour authority said on Friday that the new ferry line will open in the spring. Tickets go on sale in February, and the crossing takes about forty minutes. Local shops along the pier expect more visitors than last year. The council is still looking at where the extra cars will park. A second boat may follow in the autumn if the numbers are good. In other news, the town library has finished its long repair and opens its doors on Monday morning."),
   ("n2","Shelley (English (US))","Good evening. Farmers in the valley report an early harvest after a warm and dry summer. Prices for apples have fallen a little, while pears remain where they were. The growers' association is asking for help with a new water store above the village. Engineers visited the site this week and will write their report by the end of the month. And now to sport, where the home team won by two goals in front of a full stadium.")]
def say(id,voice,text):
    a=C+id+".aiff"; w=C+id+".wav"
    subprocess.run(["say","-v",voice,"-o",a,text],check=True)
    subprocess.run(["ffmpeg","-v","error","-y","-i",a,"-ar",str(R),"-ac","1","-c:a","pcm_s16le",w],check=True)
def rd(id):
    with wave.open(C+id+".wav") as w: return array.array("h",w.readframes(w.getnframes()))
def rms(x):
    v=[s for s in x if abs(s)>150]; return math.sqrt(sum(s*s for s in v)/max(1,len(v)))
def level(x,db):
    g=10**(db/20)*32768/rms(x); return [s*g for s in x]
def span(x):
    on=[i for i,s in enumerate(x) if abs(s)>300]; return on[0],on[-1]
def wr(name,x):
    with wave.open(M+name+".wav","wb") as w:
        w.setnchannels(1);w.setsampwidth(2);w.setframerate(R)
        w.writeframes(array.array("h",(max(-32768,min(32767,int(s))) for s in x)).tobytes())
os.makedirs(C,exist_ok=True);os.makedirs(M,exist_ok=True)
with ThreadPoolExecutor(4) as p: list(p.map(lambda t:say(*t),Q+N))
q={i:rd(i) for i,_,_ in Q}; n={i:rd(i) for i,_,_ in N}; index=[]
PERSON=-24; LEAD=3*R; LONG=20*R
k=0
for db in (-18,-10,-4):          # the radio under the person, dB
    for i,(qi,_,text) in enumerate(Q):
        if k==20: break
        ni="n%d"%(1+(k%2)); start=(k*5//3%4)*R
        bed=level(n[ni],PERSON+db); bed=(bed[start:]+bed)[:LONG]; bed+= [0]*(LONG-len(bed))
        voice=level(q[qi],PERSON); a,b=span(q[qi])
        x=bed[:]
        for j,s in enumerate(voice): x[LEAD+j]+=s
        name="mix%02d"%(k+1); wr(name,x); k+=1
        index.append(dict(name=name,question=text,radio=ni,radio_db=db,q_start_s=round((LEAD+a)/R,3),q_end_s=round((LEAD+b)/R,3),length_s=LONG/R))
for i,(ni,db) in enumerate([("n1",-18),("n2",-10),("n1",-10),("n2",-4),("n1",0)]):
    bed=level(n[ni],PERSON+db); bed=(bed[i*2*R:]+bed)[:LONG]; wr("alone%d"%(i+1),bed)
    index.append(dict(name="alone%d"%(i+1),question=None,radio=ni,radio_db=db,length_s=LONG/R))
json.dump(index,open(M+"index.json","w"),indent=1); print(len(index),"made")
