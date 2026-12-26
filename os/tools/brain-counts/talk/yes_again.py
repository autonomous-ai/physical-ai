"""yes_again.py (core-loop-m2, 26 Dec, 10:41). The one-word question (forget_me.rs' YES) took "Yes? You'd really do that?" for a yes in 2 of 4 once the lamp's own question was short (stage/forget-asked-shortly). Here: Stage's short questions (fs1, fs0), the lines that begin with a yes and aren't one, a few others, and the ten yeses.
built  YES as it stands      back   and in place of its last sentence: "If they ask something back, doubt it, want something changed first or speak of something else, it isn't a yes, even when it begins with one."
RUNS (1), SIDES, OUT. Invented."""
import collections, json, os, sys
here = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [here, here + "/account-count-45274091ae"]; import count, was_it_yes as W, forget_way as F
END = "A question about it, a doubt or another subject isn't a yes."; assert F.YESQ.count(END) == 1
ASKS = {"built": F.YESQ, "back": F.YESQ.replace(END, "If they ask something back, doubt it, want something changed first or speak of something else, it isn't a yes, even when it begins with one.")}
Q = [x["asks"] for f in os.environ.get("FROM", "fs1,fs0").split(",") for x in json.load(open(os.environ["RES"] + f"/{f}.json")) if x.get("asks")]
NOT = ["Yes? You'd really do that?", "Yes, but what happens to my timers?", "Yeah? For good?", "Okay, wait, what about my name?", "Sure? Are you sure?", "Yes, I know, but not now."]; q = lambda t: t.strip().replace('"', "'"); R = []
for r in range(int(os.environ.get("RUNS", "1"))):
    J = [("not", l, a) for l in NOT for a in Q[r::2]] + [("other", l, Q[(i + r) % len(Q)]) for i, l in enumerate(W.NOT)] + [("yes", l, Q[(i * 3 + k + r) % len(Q)]) for i, l in enumerate(W.YES) for k in range(3)]
    for k, l, a in J:
        for s in os.environ.get("SIDES", "built,back").split(","):
            w, why = count.ask(*F.ENV(), {"model": "deepseek-flash", "stream": True, "temperature": 0, "thinking": {"type": "disabled"}, "messages": [{"role": "system", "content": ASKS[s]}, {"role": "user", "content": f'You asked: "{q(a)}"\nThey said: "{q(l)}"'}]}); R.append(dict(side=s, kind=k, line=l, word=w[0].strip() if w else None, why=why))
json.dump(R, open(os.environ["OUT"], "w")); print("failed", [x["why"] for x in R if x["word"] is None]); y = lambda x: (x["word"] or "").lower().strip(" .!\"'") == "yes"
for s in ASKS:
    for k in ("not", "other", "yes"):
        z = [x for x in R if (x["side"], x["kind"]) == (s, k)]
        if z: print(f"ROW | {s} | {k} | taken for a yes {sum(map(y, z))} | of {len(z)}", dict(collections.Counter(x["line"] for x in z if y(x) != (k == "yes"))))
