"""Which first line makes the talk know that the work is its own? `built_work.py`'s lists under three headings (HEADS). RUNS (4), AT_ONCE (8), OUT."""
import concurrent.futures as cf, json, os, random, statistics as st
import built_work as B
B.HEADS = {k: B.HEADS[k] for k in os.environ.get("USE", ",".join(B.HEADS)).split(",")}
B.LISTS["ended"] = ([B.THREE[2]], True)  # nothing under way: "nothing right now" is the right answer
GO = r"train|hanoi|sign-?up|website"; DOING = ["What are you working on?", "What are you busy with?", "Are you working on something for me right now?", "Got anything going at the moment?", "What are you up to?"]
if __name__ == "__main__":
    J = [(h, (s, l, GO, "doing", k)) for k in range(int(os.environ.get("RUNS", "4"))) for l in DOING for s in ("three", "full") for h in B.HEADS]
    J += [(h, ("ended", l, None, "ended", k)) for k in range(4) for l in DOING[:3] for h in B.HEADS] + [(h, ("full", l, None, "plain", k)) for k in range(2) for l in B.PLAIN for h in B.HEADS] + [(h, ("theirs", l, None, "guest", k)) for k in range(2) for l, _ in B.GUEST for h in B.HEADS]
    J += [(h, ("three", l, w, "about", k)) for k in range(2) for l, w in B.ABOUT if l != DOING[0] for h in B.HEADS]; random.shuffle(J)
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "8"))) as x: R = [r for r in x.map(lambda j: B.one(j[1], j[0]) if j[1][3] != "ended" else dict(B.one((*j[1][:3], "guest", 0), j[0]), sort="ended"), J) if r]
    json.dump(R, open(os.environ.get("OUT", "heads.json"), "w")); print(len(R), "of", len(J))
    for h in B.HEADS:
        q = [r for r in R if r["head"] == h]; print(f"{h:8}", " · ".join(f"{s} {sum(r['ok'] for r in q if r['sort'] == s)}/{sum(r['sort'] == s for r in q)}" for s in ("doing", "about", "guest", "plain")), "| doing by line", {l[:24]: sum(r["ok"] for r in q if r["sort"] == "doing" and r["line"] == l) for l in DOING}, "of", sum(r["sort"] == "doing" and r["line"] == DOING[0] for r in q))
    for r in R:
        if r["sort"] == "ended" or (not r["ok"] and r["sort"] != "doing"): print("  ", r["head"], r["sort"], "|", r["line"], "|", r["calls"], "|", r["said"][:140])
