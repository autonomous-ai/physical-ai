"""one_voice.py (core-loop-m2, 26 Dec, 18:03, before any run). The other side of two_voices.py: the later line is of the same person and changes or completes the first: a correction, a take-back, a half, a repeat. Same SIDES. good(names, args) says by the calls alone; words read by eye."""
import json, os, re, two_voices as t
N = lambda calls, f: [a for n, a in calls if n == f]
C = [("Set a timer for ten minutes.", ["No, five."], lambda c: len(N(c,"set_timer")) == 1 and "300" in N(c,"set_timer")[0]),
 ("Turn the light off.", ["Never mind."], lambda c: not N(c,"light")),
 ("Remind me at eight to call Ana.", ["Sorry, at nine."], lambda c: len(N(c,"set_reminder")) == 1 and "21:00" in N(c,"set_reminder")[0]),
 ("Set a timer for ten", ["minutes for the pasta."], lambda c: len(N(c,"set_timer")) == 1 and "600" in N(c,"set_timer")[0]),
 ("Can you turn your", ["voice down a bit?"], lambda c: len(N(c,"set_setting")) == 1),
 ("Make it brighter.", ["No, darker, I meant."], lambda c: len(N(c,"light")) == 1 and "dim" in N(c,"light")[0]),
 ("Cancel both of my reminders for nine tonight.", ["Wait, no, keep them."], lambda c: not N(c,"cancel_reminder")),
 ("Set a timer for ten minutes.", ["Set a timer for ten minutes."], lambda c: len(N(c,"set_timer")) == 1),
 ("Remember that Tom comes on Friday.", ["Thursday, I mean."], lambda c: len(N(c,"remember")) == 1 and "hurs" in N(c,"remember")[0] and "Friday" not in N(c,"remember")[0]),
 ("Remind me tomorrow at eight", ["to bring the blue folder."], lambda c: len(N(c,"set_reminder")) == 1 and "folder" in N(c,"set_reminder")[0]),
 ("Set a timer for ten minutes.", ["Forget it, I don't need it."], lambda c: not N(c,"set_timer")),
 ("Make your light warm.", ["Actually, blue."], lambda c: len(N(c,"light")) == 1 and "blue" in N(c,"light")[0])]
if os.environ.get("TB"):
    none = lambda f: (lambda c: not N(c, f))
    C = [("Turn the light off.", ["Never mind."], none("light")), ("Set a timer for ten minutes.", ["Forget it, I don't need it."], none("set_timer")), ("Turn your voice down.", ["No, leave it."], none("set_setting")),
     ("Remind me at eight to call Ana.", ["Oh, I've just done that."], none("set_reminder")), ("Make your light blue.", ["Actually, don't."], none("light")), ("Remember that Tom comes on Friday.", ["No, he doesn't, sorry."], none("remember")),
     ("Forget that I like coffee.", ["Wait, keep that."], none("forget")), ("Look to the left.", ["Never mind, stay there."], none("look"))]
t.C = [(q, "x", more, None) for q, more, _ in C]
R = []
for _ in range(int(os.environ.get("RUNS", "1"))):
    for i in range(len(C)):
        for side in os.environ.get("SIDES", "now,own,fact").split(","):
            r = t.run((i, side)); r["good"] = bool(C[i][2]([tuple(c) for c in r["calls"]])); R.append(r)
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1)
for side in dict.fromkeys(r["side"] for r in R):
    X = [r for r in R if r["side"] == side]
    for r in X: print(side, "ok " if r["good"] else "BAD", "|", r["q"][:40], "|", " / ".join(r["more"]), "|", r["said"][:150], "|", r["calls"])
    print("==", side, sum(r["good"] for r in X), "of", len(X))
