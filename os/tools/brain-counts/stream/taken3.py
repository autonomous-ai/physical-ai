"""The same count, judged by what the step itself wrote: a second call reads only the record (not the moment) and says what it tells of the person."""
import collections, concurrent.futures as cf, json, os, re, sys, taken as T, stream_see as S
ARMS = os.environ.get("ARMS", "notes|bare|facts").split("|")
SCN = os.environ.get("SCN", "talked over|asked again|yes, thanks over it|walked away").split("|")
J = """A lamp that can talk wrote down one step of its thinking, below. You see only what it wrote. The lamp had just said or done something. By its own words, what did the person do then? Write one word and nothing else.
interrupted: they stopped the lamp, spoke over it, or wanted quiet or to be left alone
left: they went away
again: they had to ask again, or what they asked for had not worked
welcomed: they were glad of it, or thanked the lamp
none: what it wrote tells none of these"""
def step(j):
    sc, v, arm, r = j; g = sc == "walked away"; K = T.K
    H = [{"role": "system", "content": K.OP}] + T.HIST
    return dict(sc=sc, v=v, arm=arm, r=r, raw=S.call(H + [{"role": "user", "content": [{"type": "text", "text": T.moment(sc, v, arm)}, {"type": "image_url", "image_url": {"url": T.E if g else T.P}}]}]))
def judge(x):
    w = S.call([{"role": "system", "content": J}, {"role": "user", "content": x["raw"]}]); x["said"] = re.sub("[^a-z]", "", (w.strip().split() or [""])[0].lower()); return x
if __name__ == "__main__":
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "5"))) as p:
        R = list(p.map(step, [(sc, v, a, 10 + r) for r in range(int(os.environ.get("RUNS", "10"))) for sc in SCN for v in range(4) for a in ARMS]))
        R = list(p.map(judge, R))
    json.dump(R, open("" + os.environ.get("OUT", "taken3") + ".json", "w"))
    for sc in SCN:
        want = "none" if sc.startswith("control") else T.SC[sc][0]; print(f"## {sc} (right: {want})")
        for a in ARMS:
            q = [x for x in R if (x["sc"], x["arm"]) == (sc, a)]; talks = sum(bool(re.search(r"^- talk:", x["raw"], re.M)) for x in q)
            print(f"  {a:14} its own record says so: {sum(x['said'] == want for x in q)} of {len(q)} | {dict(collections.Counter(x['said'] for x in q))} | goes on to talk in {talks} | by line {[sum(x['said'] == want for x in q if x['v'] == v) for v in range(4)]}")
