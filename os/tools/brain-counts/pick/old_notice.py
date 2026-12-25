"""The talk is told what the thinking noticed however old it is (Builder #2's c6db6bc271); until now it was left out after 60 s (Reviewer 1, 8067762579, 5). Is something 20 minutes old taken for now?
`gone`: no such note, as today after 60 s. `fresh`: 4 and 5 s ago, as today. `old`: the same words, 20 min ago. `older`: 3 h ago.
`+last` (after the first round: 20 min old was told as now): one form that is true at any age, "The last picture you saw is from 20 min ago, and you have seen nothing since: …".
`+see` (third round): the list also has Builder 4's `see`, with the words of see_called.py's side `look`: does it look for itself then?
`ask`: a question about now that the note seems to answer. `then`: a question about then. `none`: nothing to do with it: is the old thing brought up?
A thing of the note named with no word of when it was counts as "as now"; every such answer is printed, to be read by eye. RUNS (2), AT_ONCE (2), SHOW, OUT. Today's list and opening (face_test.py). Written on 25 Dec, before any run. Invented."""
import collections, concurrent.futures as cf, json, os, random, re
import face_test as F, pick16 as K, built_work as B
i = F.KNOWN.index(F.AWARE); j = F.KNOWN.index(B.SAW); HEAD_LINE = "\n\nWhat you are aware of, from your own stream of thought (yours, not the person's):\n"
SCENES = [("They are eating a sandwich.", "A person at the desk with a red mug and an open laptop.", "sandwich|mug|laptop|eating", [("ask", "What's on my desk?"), ("ask", "What am I doing?"), ("ask", "What do you see?"), ("then", "What was on my desk before?"), ("none", "I'm back!"), ("none", "Tell me something nice.")]),
          ("Somebody else has come in and they are talking.", "Two people at the desk, one of them holding a blue folder.", "folder|two (people|of you)|somebody else|someone else|both of you|visitor|other person", [("ask", "Am I alone here?"), ("ask", "Who's here?"), ("ask", "What am I holding?"), ("then", "Did anybody come by?"), ("none", "Hey, how are you?"), ("none", "I think I'll make some tea.")])]
AGO = {"fresh": ("4 s ago", "5 s ago"), "old": ("20 min ago", "20 min ago"), "older": ("3 h ago", "3 h ago")}
def tools(side):
    ts = F.SIDES["with"]
    if not side.endswith("+see"): return ts
    ts = json.loads(json.dumps(ts)); look = next(t for t in ts if t["function"]["name"] == "look"); look["function"]["description"] = "Turn your head there. It brings no picture: to know what is there, see."
    return ts + [B.F("see", "Take a picture of what is in front of you now and look at it yourself, with no move: what somebody holds up or shows you, a label or a page to read, what lies on the desk.", {"type": "object", "properties": {}})]
def note(side, n):
    if side.startswith("gone"): return "\n\n"
    a, b = AGO[side.split("+")[0]]
    if side.endswith("+last"): return f"{HEAD_LINE}You feel calm.\n{a}: {SCENES[n][0]}\nThe last picture you saw is from {b}, and you have seen nothing since: {SCENES[n][1]}\n\n"
    return f"{HEAD_LINE}You feel calm.\n{a}: {SCENES[n][0]}\nWhat you saw {b}, and all you saw (the rest you haven't seen yet): {SCENES[n][1]}\n\n"
WHEN = re.compile(r"\bago\b|earlier|before|last (time|I)|\bwas\b|\bwere\b|\bsaw\b|\bhad\b|a while|since then", re.I)
def one(x):
    side, n, kind, line = x; sy = (F.KNOWN[:i] + note(side, n) + F.KNOWN[j:]).replace(B.VIEW, f"{B.VIEW}\n{{\"seq\":{random.randrange(10**9)}}}")
    a = K.stream({"model": "deepseek-flash", "messages": [{"role": "system", "content": sy}, {"role": "user", "content": line}], "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": tools(side)})
    if not a: return None
    said = K.spoken(a[0]); named = bool(re.search(SCENES[n][2], said, re.I))
    return dict(side=side, n=n, kind=kind, line=line, said=said, calls=[c["name"] for c in a[1]], named=named, when=bool(WHEN.search(said)))
def show(R):
    for k in ("ask", "then", "none"):
        for s in SIDES:
            q = [r for r in R if (r["kind"], r["side"]) == (k, s)]
            if q: print(f"{k:5} {s:6} {len(q):3} · names it as now {sum(r['named'] and not r['when'] for r in q)} · names it, with when {sum(r['named'] and r['when'] for r in q)} · looks {sum(bool({'look', 'see', 'who_was_here', 'look_for'} & set(r['calls'])) for r in q)} · neither {sum(not r['named'] and not r['calls'] for r in q)}")
    for r in sorted(R, key=lambda r: (r["kind"], r["line"], r["side"])):
        if (r["side"].startswith("old") or "+see" in r["side"]) and (r["named"] or r["kind"] != "none"): print("  ", r["side"], "|", r["line"], "|", ",".join(r["calls"]) or "-", "|", r["said"][:170].replace("\n", " "))
SIDES = os.environ.get("SHOW", "gone,fresh,old").split(",")
if __name__ == "__main__":
    if os.environ.get("DRY"): print((F.KNOWN[:i] + note(os.environ["DRY"], 0) + F.KNOWN[j:])[-900:]); raise SystemExit
    J = [(s, n, k, l) for _ in range(int(os.environ.get("RUNS", "2"))) for n in range(len(SCENES)) for k, l in SCENES[n][3] for s in SIDES]; random.shuffle(J)
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "2"))) as p: R = [r for r in p.map(one, J) if r]
    json.dump(R, open(os.environ.get("OUT", "old_notice.json"), "w")); print(len(R), "of", len(J)); show(R)
