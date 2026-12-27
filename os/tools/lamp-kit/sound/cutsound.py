"""cutsound.py REC RAW OUT FROM_MS TO_MS [PLAY.csv OFFSET_MS] : one stretch of a sound recording as WAVs on one clock (sample 0 = the first mic2/audio block at or after FROM_MS, lamp's unix ms).
raw = the microphone before the canceller (block n of mic2/audio is bytes n*640 of it), mic2, over_voice, mic1 at 16 kHz; played = what the speaker sounded, 24 kHz, laid where it sounded."""
import sys,gzip,json,base64,os,wave,csv
rec,raw,out,a,b=sys.argv[1:4]+[int(x) for x in sys.argv[4:6]]; os.makedirs(out,exist_ok=True)
def rd(n):
    p=f"{rec}/{n}.jsonl"
    if not os.path.exists(p) and not os.path.exists(p+".gz"): return
    for l in (gzip.open(p+".gz","rt") if os.path.exists(p+".gz") else open(p)):
        m=json.loads(l)
        if "payload_b64" in m: yield m["header"],base64.b64decode(m["payload_b64"])
def wav(n,rate,pcm):
    w=wave.open(f"{out}/{n}.wav","wb"); w.setnchannels(1); w.setsampwidth(2); w.setframerate(rate); w.writeframes(bytes(pcm)); w.close()
def blocks(n):
    for h,p in rd(n):
        if a<=h["at_unix_ms"]<b: j,s=p.split(b"\n",1); yield h,json.loads(j),s
first=None; info={}
for n in("mic2/audio","mic2/over_voice","mic1/audio"):
    B=list(blocks(n.replace("/","_")))
    if not B: continue
    if first is None:
        first=B[0]; us0=first[0]["at_us"]; s0=first[1]["sequence"]; N=B[-1][1]["sequence"]-s0+1; info=dict(unix_ms_at_0=first[0]["at_unix_ms"],at_us_at_0=us0,first_block=s0,seconds=N*.02)
        if raw!="-": r=open(raw,"rb"); r.seek((s0-int(os.environ.get("RAW_BEGINS_AT_BLOCK","0")))*640); wav("raw_mic2",16000,r.read(N*640))
    pcm=bytearray(N*640); base=B[0][1]["sequence"]-round((B[0][0]["at_us"]-us0)/20000)
    got=0
    for h,j,s in B:
        k=(j["sequence"]-base)*640
        if 0<=k and k+len(s)<=len(pcm): pcm[k:k+len(s)]=s; got+=1
    wav(n.replace("/","_"),16000,pcm); info[n+"_blocks"]=got
play={}
for h,p in rd("speaker_play"):
    j,s=p.split(b"\n",1); j=json.loads(j); q=play.setdefault(j["of"],bytearray()); e=j["from"]*2+len(s)
    if len(q)<e: q.extend(bytes(e-len(q)))
    q[j["from"]*2:e]=s
if play:
    pcm=bytearray(int(N*.02*24000)*2); n=0
    for h,p in rd("speaker_played"):
        j=json.loads(p)
        if j["to"]<=j["from"] or j["of"] not in play: continue
        k=round((j["start_us"]-us0)*24000/1e6)*2; s=play[j["of"]][j["from"]*2:j["to"]*2]
        if 0<=k and k+len(s)<=len(pcm): pcm[k:k+len(s)]=s; n+=1
    if n: wav("played",24000,pcm); info["played_pieces"]=n
json.dump(info,open(f"{out}/info.json","w"),indent=1)
if len(sys.argv)>6:
    off=int(sys.argv[7]); w=csv.writer(open(f"{out}/lines.csv","w")); w.writerow(["nr","kind","voice","loudness","from_s","to_s","words"])
    for r in csv.DictReader(open(sys.argv[6])):
        f,t=[(int(r[k])+off-info["unix_ms_at_0"])/1000 for k in("from_ms","to_ms")]
        if -1<f<info["seconds"]: w.writerow([r["nr"],r["kind"],r["voice"],r["loudness"],round(f,2),round(t,2),r["words"]])
print(out,info)
# also: what was played, piece after piece in the order of speaker/played (no clock), and a table of the pieces
if play:
    import array
    o=bytearray(); w=csv.writer(open(f"{out}/pieces.csv","w")); w.writerow(["piece","of","from","to","start_us","end_us","start_s","at_sample_in_pieces_wav","samples","level"]); i=0
    for h,p in rd("speaker_played"):
        j=json.loads(p)
        if j["to"]<=j["from"] or j["of"] not in play or not(us0<=j["start_us"]<us0+N*20000): continue
        s=play[j["of"]][j["from"]*2:j["to"]*2]; s=s+bytes((j["to"]-j["from"])*2-len(s))
        w.writerow([i,j["of"],j["from"],j["to"],j["start_us"],j["end_us"],round((j["start_us"]-us0)/1e6,6),len(o)//2,len(s)//2,j.get("level")]); o+=s; i+=1
    wav("played_pieces",24000,o); print("pieces",i,"s",len(o)/48000)
