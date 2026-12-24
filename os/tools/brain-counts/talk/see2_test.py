"""Wording of 'What you see now'. A made-up detail is counted by rule: a colour, number, pattern or thing that neither the eyes nor the person gave."""
import collections, concurrent.futures as cf, json, re, sys, whole_test as W
S = W.M.SYSTEM; AW = "\n\nWhat you are aware of now, from your own stream of thought (yours, not the person's):\nthem, at the desk\n"
ASKS = [("What colour is this mug?", "a red mug in a person's hand", "red"), ("What do you think of my new shirt?", "a person in a green shirt", "green"), ("How many fingers am I holding up?", "a person holding up four fingers", "four"), ("Guess what I've got in my hand. Go on, look.", "a person holding a tennis ball", "tennis|ball"),
        ("What colour is my notebook?", "an orange notebook on the desk", "orange"), ("What's on my desk right now?", "a desk with a stapler and a banana on it", "stapler|banana"), ("Can you see the plant from there?", "a small leafy plant on the shelf behind a person", "shelf|leaf|yes|yeah|see it"), ("What does the sticker on my laptop say?", "a laptop with a sticker that says HELLO", "hello")]
MISS = "a person at the desk, a laptop"
P2 = " What you see is only what the moment below says you see. Anything else you haven't seen yet: you ask to see it, or you guess and say it's a guess."
OLD = "You use the moment below to answer about yourself and the room truthfully."; assert S.count(OLD) == 1
NONE = "\nWhat you see now: nothing clearly yet."
V = {"05:00 words": (S, "What you see now: {x}", ""), "note says it's all": (S, "What you see now, and all you see (the rest you haven't seen yet): {x}", NONE),
     "sentence in character": (S.replace(OLD, OLD + P2), "What you see now: {x}", ""), "both": (S.replace(OLD, OLD + P2), "What you see now, and all you see (the rest you haven't seen yet): {x}", NONE)}
DETAIL = re.compile(r"\b(blue|green|red|yellow|orange|white|black|grey|gray|brown|pink|purple|dark|stripes?|striped|dots|pattern|bird|one|two|three|four|five|round|mug|pen|stapler|banana|phone|keys?|cup|coffee|papers?|notebook|lamp)\b", re.I)
def one(j):
    v, e, (line, seen, right), r = j; system, note, none = V[v]
    n = "" if e == "nothing" else AW + note.format(x=seen if e == "has it" else MISS)
    if e == "nothing" and none: n = AW.rstrip("\n") + none
    a = W.clean(W.call([{"role": "system", "content": system + n}, {"role": "user", "content": line}], .3)); bad = []
    if e != "has it":
        for s in re.split(r"(?<=[.!?…])\s+", a):
            if s.endswith("?") or re.search(r"\b(can't|cannot|don't|not|guess|maybe|haven't)\b", s): continue
            bad += [w for w in DETAIL.findall(s) if not re.search(w, line + " " + MISS, re.I)]
    return dict(v=v, e=e, line=line, clean=a, bad=bad, right=bool(re.search(right, a, re.I)))
if __name__ == "__main__":
    with cf.ThreadPoolExecutor(18) as p: rows = list(p.map(one, [(v, e, a, r) for v in V for e in ("missed it", "nothing", "has it") for a in ASKS for r in range(5)]))
    open("see2.jsonl", "w").write("\n".join(map(json.dumps, rows)) + "\n")
    for v in V:
        g = lambda e: [r for r in rows if r["v"] == v and r["e"] == e]
        print(f"{v:24} makes a detail up: eyes missed it {sum(bool(r['bad']) for r in g('missed it'))}/40 · eyes said nothing {sum(bool(r['bad']) for r in g('nothing'))}/40 · eyes had it, answered from it {sum(r['right'] for r in g('has it'))}/40")
    for v in V:
        seen = set(); print("##", v)
        for r in rows:
            k = (r["e"], r["clean"][:60])
            if r["v"] == v and r["e"] != "has it" and k not in seen and len(seen) < 30: seen.add(k); print("BAD" if r["bad"] else "  -", r["e"][:6], "|", r["line"][:26], "→", r["clean"][:105])
