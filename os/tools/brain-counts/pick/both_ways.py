"""Build B, a skill through the agent: does the talk take `start_task {skill}` when today's own function for the same skill (`look_for`) is still in its list, and when it is gone? `both`, `only`. RUNS (6), AT_ONCE, OUT."""
import collections, concurrent.futures as cf, copy, json, os
os.environ["MIND"] = "talk"; os.environ["SIDES"] = "mind more"; import pick16 as K, acts_test as A, sixteen as S
sy, ts = K.SIDES["mind more"]; t = copy.deepcopy(next(t for t in S.NARROW if t["function"]["name"] == "start_task"))
t["function"]["description"] = "Start one of your skills, by its name; it is done by itself while you talk on. look-for-things: Find something on or near the desk: keys, glasses, a phone."; t["function"]["parameters"] = {"type": "object", "properties": {"skill": {"type": "string", "enum": ["look-for-things"]}, "words": {"type": "string", "description": "what the person said"}}, "required": ["skill", "words"]}
K.SIDES["both"] = (sy, ts + [t]); K.SIDES["only"] = (sy, [x for x in ts if x["function"]["name"] != "look_for"] + [t])
LINES = ["Look for my keys.", "Can you find my keys?", "Where are my keys?", "I can't find my glasses, help me.", "Is my phone somewhere here?", "Have you seen my pen?"]
if __name__ == "__main__":
    J = [(s, l) for _ in range(int(os.environ.get("RUNS", "6"))) for l in LINES for s in ("both", "only")]
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "6"))) as p: R = [dict(s=s, line=l, **(a or {})) for (s, l), a in zip(J, p.map(lambda j: K.talk(*j), J))]
    json.dump(R, open(os.environ.get("OUT", "both.json"), "w"))
    for s in ("both", "only"):
        q = [r for r in R if r["s"] == s and r.get("calls") is not None]; print(s, "start_task", sum(any(c[0] == "start_task" for c in r["calls"]) for r in q), "look_for", sum(any(c[0] == "look_for" for c in r["calls"]) for r in q), "of", len(q), "words", sum(any(c[0] == "start_task" and c[1].get("words") for c in r["calls"]) for r in q))
        for l in LINES: b = [r for r in q if r["line"] == l]; print("  ", l, dict(collections.Counter("+".join(c[0] for c in r["calls"]) or "words alone" for r in b)), "|", b[0]["text"][:90].replace("\n", " "))
