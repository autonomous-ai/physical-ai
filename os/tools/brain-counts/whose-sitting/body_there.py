#!/usr/bin/env python3
"""A near face is lost inside the picture while the lamp's head is slow (`where_lost.py`): was there still a head at that place, by the finder of bodies, and were its eyes and nose clear? No picture needed. Counts only: no name, no number of a face.

    body_there.py --day YYYY-MM-DD --from HH:MM --to HH:MM FACES JOINTS BODIES      records of humans/faces/tracked, body/joint_states, humans/bodies/tracked
    body_there.py --test

For each moment the looks for bodies `AROUND` ms about its middle; a head (nose, eyes, ears) within one width and one height of where the face should have been. *Clear*: the least sure of nose and both eyes has `CLEAR` or more.
Beside it the same for near faces that were found, and for the lost ones' places at some other time, which is what chance gives.
What it can't say: both finders look at the same picture, so one that is blurred hides the face from both; and a head there may be somebody else's."""
import argparse,base64,bisect,datetime,gzip,json,random,statistics as st,sys  # noqa: E401
import where_lost as w, lost_in_a_turn as lt
ot=w.ot
AROUND,CLEAR,HALF=600,.4,.25
def main(day,a,b,F,J,BO):
    ends=[datetime.datetime.fromisoformat(f"{day}T{x}:00").replace(tzinfo=ot.ZONE).timestamp()*1000 for x in (a,b)]
    rows=sorted((r for n in (F,J) for r in ot.messages(n,(lt.FACES,)) if r[1] in (lt.FACES,ot.JOINTS) and ends[0]<=r[0]<=ends[1]),key=lambda r:r[0])
    mom=[]; did=w.count(rows,mom)
    D=w.Day(rows,0)
    bodies=[]
    for l in gzip.open(BO,"rt"):
        try: j=json.loads(l); at=j["header"]["at_unix_ms"]
        except Exception: continue
        if not ends[0]<=at<=ends[1]: continue
        d=json.loads(base64.b64decode(j["payload_b64"])); bodies.append((d.get("stamp",at/1000)*1000,d.get("bodies") or []))
    bodies.sort(key=lambda x:x[0]); T=[x[0] for x in bodies]
    gaps=[y-x for x,y in zip(T,T[1:])]
    print(f"{a}-{b}: {len(bodies)} looks for bodies, one each {st.median(gaps):.0f} ms; {len(mom)} moments")
    def at_place(box,at,span=AROUND):
        """None: no look; else share of looks with a head there, and the head's turn (nose off the ears' middle, in ear distances)"""
        some=bodies[bisect.bisect_left(T,at-span):bisect.bisect_right(T,at+span)]
        if not some or not box: return None
        cx,cy=(box["xmin"]+box["xmax"])/2,(box["ymin"]+box["ymax"])/2; W,H=box["xmax"]-box["xmin"],box["ymax"]-box["ymin"]
        hit=0; nose=[]
        for _,bs in some:
            best=None
            for one in bs:
                k=one["keypoints"]
                if one["score"]<0.2: continue
                hx=sum(p["x"] for p in k[:5])/5; hy=sum(p["y"] for p in k[:5])/5
                if abs(hx-cx)<=W and abs(hy-cy)<=H: best=one if best is None or one["score"]>best["score"] else best
            if best:
                hit+=1; k=best["keypoints"]; nose.append(min(p["score"] for p in k[:3]))
        return hit/len(some), None, (st.median(nose) if nose else None)
    def show(name,got):
        got=[g for g in got if g]
        if not got: print(f"| {name} | 0 | | | |"); return
        gone=sum(g[0]==0 for g in got); t=[g for g in got if g[0]>0]
        c=[sum(lo<=(g[2] or 0)<hi for g in t) for lo,hi in ((CLEAR,9),(HALF,CLEAR),(-1,HALF))]
        n=len(got); print(f"| {name} | {n} | "+" | ".join(f"{x} = {100*x/n:.0f}" for x in (gone,*c))+" |")
    print("| | how many | no head there in any look | there, eyes and nose clear | half clear | hardly or not |\n|---|---:|---:|---:|---:|---:|")
    for how in ("in a turn","still"):
        show(f"face lost, {how}",[at_place(box,(x+y)/2) for h,x,y,box in mom if h==how])
    rnd=random.Random(3); near=[(at,one) for at,fs in D.looks for one in fs.values() if one["ymax"]-one["ymin"]>=lt.NEAR]
    s=rnd.sample(near,min(400,len(near)))
    show("face found (how it should be)",[at_place(o,at) for at,o in s])
    show("chance: a lost face's place, another time",[at_place(box,rnd.choice(D.times)) for h,x,y,box in mom for _ in range(3)])


def test():
    import contextlib,io,os,tempfile
    zero=datetime.datetime(2026,12,29,10,0,tzinfo=ot.ZONE).timestamp()*1000
    # A face at .4 to .6 that is lost after 1.2 s, the head still; a body stays there, its eyes clear, hardly seen, or not at all.
    def play(sure):
        with tempfile.TemporaryDirectory() as folder:
            def put(name,topic,rows):
                with gzip.open(os.path.join(folder,name),"wt") as out:
                    for at,body in rows: out.write(json.dumps({"header":{"topic":topic,"at_unix_ms":int(zero+at)},"payload_b64":base64.b64encode(json.dumps(body).encode()).decode()})+"\n")
                return os.path.join(folder,name)
            face={"id":"a","xmin":.45,"xmax":.55,"ymin":.4,"ymax":.6}
            f=put("f.gz",lt.FACES,[(at,{"faces":[face] if at<1200 else []}) for at in range(5,7000,250)])
            j=put("j.gz",ot.JOINTS,[(at,{"name":["base_yaw","head_pitch","shoulder","elbow"],"position":[0.0]*4}) for at in range(0,7000,50)])
            b=put("b.gz","humans/bodies/tracked",[(at,{"stamp":(zero+at)/1000,"bodies":[{"score":.6,"keypoints":[{"x":.5,"y":.5,"score":sure}]*17}] if sure else []}) for at in range(0,7000,200)])
            told=io.StringIO()
            with contextlib.redirect_stdout(told): main("2026-12-29","10:00","10:01",f,j,b)
            return next(line for line in told.getvalue().splitlines() if line.startswith("| face lost, still"))
    assert play(.7)=="| face lost, still | 1 | 0 = 0 | 1 = 100 | 0 = 0 | 0 = 0 |",play(.7)
    assert play(.1)=="| face lost, still | 1 | 0 = 0 | 0 = 0 | 0 = 0 | 1 = 100 |",play(.1)
    assert play(0)=="| face lost, still | 1 | 1 = 100 | 0 = 0 | 0 = 0 | 0 = 0 |",play(0)
    print("test: green")


if __name__=="__main__":
    if sys.argv[1:]==["--test"]: test()
    else:
        ask=argparse.ArgumentParser(); ask.add_argument("--day",required=True); ask.add_argument("--from",dest="since",required=True); ask.add_argument("--to",required=True); ask.add_argument("files",nargs=3)
        args=ask.parse_args(); main(args.day,args.since,args.to,*args.files)
