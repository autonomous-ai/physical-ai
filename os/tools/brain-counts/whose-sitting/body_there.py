#!/usr/bin/env python3
"""A near face is lost inside the picture while the lamp's head is slow (`where_lost.py`): was there still a head at that place, by the finder of bodies, and were its eyes and nose clear? No picture needed. Counts only: no name, no number of a face.

    body_there.py --day YYYY-MM-DD --from HH:MM --to HH:MM FACES JOINTS BODIES      records of humans/faces/tracked, body/joint_states, humans/bodies/tracked
    body_there.py --test

For each moment the looks for bodies `AROUND` ms about its middle; a head (nose, eyes, ears) within one width and one height of where the face should have been. *Clear*: the least sure of nose and both eyes has `CLEAR` or more.
The finder gives at most one body for each look (`pai_msgs::Bodies`). So a place with no head is *empty* only when no look had a body anywhere; with one elsewhere in the picture it's *not known*, as somebody at the place would have been passed over (the laptop team, #13196 8208033763).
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
        """None: no look; else the share of looks with a head there, whether any look had a body anywhere, and the least sure of nose and eyes"""
        some=bodies[bisect.bisect_left(T,at-span):bisect.bisect_right(T,at+span)]
        if not some or not box: return None
        cx,cy=(box["xmin"]+box["xmax"])/2,(box["ymin"]+box["ymax"])/2; W,H=box["xmax"]-box["xmin"],box["ymax"]-box["ymin"]
        hit=0; nose=[]; anybody=False
        for _,bs in some:
            anybody|=any(one["score"]>=.2 for one in bs)
            best=None
            for one in bs:
                k=one["keypoints"]
                if one["score"]<0.2: continue
                hx=sum(p["x"] for p in k[:5])/5; hy=sum(p["y"] for p in k[:5])/5
                if abs(hx-cx)<=W and abs(hy-cy)<=H: best=one if best is None or one["score"]>best["score"] else best
            if best:
                hit+=1; k=best["keypoints"]; nose.append(min(p["score"] for p in k[:3]))
        return hit/len(some), anybody, (st.median(nose) if nose else None)
    def show(name,got):
        got=[g for g in got if g]
        if not got: print(f"| {name} | 0 | | | | | |"); return
        gone=sum(g[0]==0 and not g[1] for g in got); other=sum(g[0]==0 and g[1] for g in got); t=[g for g in got if g[0]>0]
        c=[sum(lo<=(g[2] or 0)<hi for g in t) for lo,hi in ((CLEAR,9),(HALF,CLEAR),(-1,HALF))]
        n=len(got); print(f"| {name} | {n} | "+" | ".join(f"{x} = {100*x/n:.0f}" for x in (gone,other,*c))+" |")
    print("| | how many | no body in any look | a body, but elsewhere: not known | there, eyes and nose clear | half clear | hardly or not |\n|---|---:|---:|---:|---:|---:|---:|")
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
    # `beside`: the one body is a neighbour's. `late`: nobody is found before 5 s. `eyes`: how sure those are, the nose apart.
    def play(sure,beside=False,late=False,eyes=None):
        with tempfile.TemporaryDirectory() as folder:
            def put(name,topic,rows):
                with gzip.open(os.path.join(folder,name),"wt") as out:
                    for at,body in rows: out.write(json.dumps({"header":{"topic":topic,"at_unix_ms":int(zero+at)},"payload_b64":base64.b64encode(json.dumps(body).encode()).decode()})+"\n")
                return os.path.join(folder,name)
            face={"id":"a","xmin":.45,"xmax":.55,"ymin":.4,"ymax":.6}
            f=put("f.gz",lt.FACES,[(at,{"faces":[face] if at<1200 else []}) for at in range(5,7000,250)])
            j=put("j.gz",ot.JOINTS,[(at,{"name":["base_yaw","head_pitch","shoulder","elbow"],"position":[0.0]*4}) for at in range(0,7000,50)])
            b=put("b.gz","humans/bodies/tracked",[(at,{"stamp":(zero+at)/1000,"bodies":[{"score":.6,"keypoints":[{"x":.9 if beside else .5,"y":.5,"score":eyes if eyes is not None and k in (1,2) else sure} for k in range(17)]}] if sure and at>=5000*late else []}) for at in range(0,7000,200)])
            told=io.StringIO()
            with contextlib.redirect_stdout(told): main("2026-12-29","10:00","10:01",f,j,b)
            return next(line for line in told.getvalue().splitlines() if line.startswith("| face lost, still"))
    want=lambda *n:"| face lost, still | 1 | "+" | ".join(f"{x} = {100*x}" for x in n)+" |"
    for how,said in (((.7,),(0,0,1,0,0)),((.1,),(0,0,0,0,1)),((0,),(1,0,0,0,0)),
                     ((.7,True),(0,1,0,0,0)),  # the neighbour's body, clear as it is: whether anybody is at the place isn't known
                     ((.7,False,True),(1,0,0,0,0)),  # there, but only later than AROUND
                     ((.7,False,False,.1),(0,0,0,0,1)),((.7,False,False,.3),(0,0,0,1,0))):  # a sure nose, eyes that aren't
        assert play(*how)==want(*said),(how,play(*how))
    print("test: green")


if __name__=="__main__":
    if sys.argv[1:]==["--test"]: test()
    else:
        ask=argparse.ArgumentParser(); ask.add_argument("--day",required=True); ask.add_argument("--from",dest="since",required=True); ask.add_argument("--to",required=True); ask.add_argument("files",nargs=3)
        args=ask.parse_args(); main(args.day,args.since,args.to,*args.files)
