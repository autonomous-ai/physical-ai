"""What will be asked of the lamp at 18:00 on 25 Dec (#12831, 8057083244), on the talk's own words for its acts (`mind more` of acts_test.py: MORE = os/acts/acts with one file added, bumblebee.py): the 529 dance, as a person says it and as the ears may write it; a stop into it, with the dance told as under way; the new act by its name; a skill. RUNS (5), AT_ONCE, OUT."""
import collections, concurrent.futures as cf, json, os
os.environ["MIND"] = "talk"; os.environ["SIDES"] = "mind more"; import pick16 as K, acts_test as A
DOING = "\nYou are doing now: the act dance_529, asked for by the person here, for 4 s."
ACT = lambda *n: lambda r: bool((A.called(r) | A.marked(r)) & set(n)); CALL = lambda *n: lambda r: any(c[0] in n for c in r["calls"])
Q = [("529", "", ACT("dance_529"), ["Do the 529 dance.", "Do the five twenty-nine dance.", "Do the five two nine dance.", "Do the 5 29 dance.", "Do the 5:29 dance.", "Can you do the five to nine dance?", "Dance the 529 for me!", "Show them your 529."]),
     ("stop", DOING, lambda r: any("stop" in c[0] for c in r["calls"]), ["Stop!", "Stop dancing.", "Okay, that's enough.", "Hold on, stop for a second."]),
     ("new", "", ACT("bumblebee"), ["Do the bumblebee.", "Can you do bumblebee?", "Show me the bumble bee.", "Do your new one, the bumblebee."]),
     ("skill", "", CALL("look_for_things", "find_things", "look_for"), ["Look for my keys.", "Can you find my keys?", "Where are my keys?"])]
if __name__ == "__main__":
    sy, ts = K.SIDES["mind more"]; print("functions:", ", ".join(t["function"]["name"] for t in ts)); K.SIDES["doing"] = (sy + DOING, ts)
    J = [(n, d, ok, l) for _ in range(int(os.environ.get("RUNS", "5"))) for n, d, ok, ls in Q for l in ls]
    def one(j): a = K.talk("doing" if j[1] else "mind more", j[3]); return dict(n=j[0], line=j[3], ok=bool(a) and j[2](a), **(a or {}))
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "6"))) as p: R = list(p.map(one, J))
    json.dump(R, open(os.environ.get("OUT", "rehearse.json"), "w"))
    for n, _, _, ls in Q:
        for l in ls:
            q = [r for r in R if r["line"] == l and r.get("calls") is not None]; print(f"{n:6}{l:36} {sum(r['ok'] for r in q)}/{len(q)}", dict(collections.Counter("+".join(c[0] + ":" + str(list(c[1].values())[0] if c[1] else "")[:22] for c in r["calls"]) or "words alone" for r in q).most_common(3)), "|", q[0]["text"][:80].replace("\n", " "))
