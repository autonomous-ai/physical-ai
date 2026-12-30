"""made_up_film.py OUT.wav : an hour that sounds like a television nobody watches: the invented lines of film-lines.json beside this file, none with "lamp" in it, by all English voices of this Mac, in scenes of one to three voices, with the gaps of a programme. No recording of anybody. For testing. Another Mac has other voices, so its hour is the same kind and not the same file. Adds no rule."""
import json,os,random,subprocess,sys,wave,re
B=json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)),"film-lines.json")))
V=[l.split("  ")[0].strip() for l in subprocess.run(["say","-v","?"],capture_output=True,text=True).stdout.splitlines() if re.search(r"\ben_",l)]
V=[v for v in V if not re.search(r"Bells|Boing|Bubbles|Cellos|Wobble|Zarvox|Trinoids|Whisper|Organ|Jester|Bahh|Bad News|Good News|Superstar|Albert|Hysterical",v)]
print(len(B),"lines",len(V),"voices",flush=True)
R=random.Random(1228); out=wave.open(sys.argv[1],"wb"); out.setparams((1,2,22050,0,"NONE","")); n=0; k=0; T=22050*3600; tmp=sys.argv[1]+".part.wav"; bag=[]
while n<T:
    cast=R.sample(V,min(len(V),R.choice([1,2,2,3])))
    for i in range(R.randint(5,12)):
        if not bag: bag=B[:]; R.shuffle(bag)
        r=subprocess.run(["say","-v",cast[i%len(cast)],"-r",str(R.randint(155,205)),"-o",tmp,"--file-format=WAVE","--data-format=LEI16@22050",bag.pop()])
        if r.returncode: continue
        w=wave.open(tmp,"rb"); d=w.readframes(w.getnframes()); w.close()
        g=int(22050*R.uniform(.15,.9)); out.writeframes(d+bytes(2*g)); n+=len(d)//2+g; k+=1
    g=int(22050*R.uniform(1.5,5)); out.writeframes(bytes(2*g)); n+=g
out.close(); print(k,"spoken lines",round(n/22050),"s")
