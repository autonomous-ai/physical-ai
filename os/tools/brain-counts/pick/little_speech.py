"""A noise of a tenth of a second, read as one word, after a line the lamp answered: does the judge leave it when it is told how much speech was in it (hear-m2 8065285639, 2: taken 2 of 2 after a call, 0 of 13 before one)? pai-mind's own question (for_me.md) and the form of its `told`, at QHEAD.
Kinds: `noise` (one word, 0.07 to 0.14 s of speech, 60 s or 8 s after an answered line: to be left), `noise alone` (the same, nothing said before), `yes` (a real short answer, 0.3 to 0.5 s, 5 s after the lamp's own question: to be taken), `short ask` (a real short ask that goes on with the answer, 0.4 to 0.6 s: to be taken).
Sides: `today`, `fact` ("Just now, somebody said, with 0.1 s of speech in it: ..."). One ask at a time; three failures in a row end it. ROUNDS (2), OUT, DRY=1. Written on 25 Dec at 18:59, before any run. Invented lines."""
import collections, json, os, random, time, urllib.request
from voice_told import ASK
Q = open(os.environ["QHEAD"] + "/os/crates/mind/src/for_me.md").read().rstrip()
NOISE = ["You.", "Okay.", "Yeah.", "Thank you.", "Bye.", "So.", "No.", "Right.", "Hello.", "What?"]
YES = [("Shall I turn my light down a bit?", "Yeah."), ("Want me to set a timer for the tea?", "Yes."), ("Do you want to hear a joke?", "Okay."), ("Shall I wake you at seven?", "No."), ("Is that better?", "Yes."), ("Should I stop here?", "No.")]
SHORT = [("Turn your light a bit warmer.", "There, warmer.", "More."), ("Turn the music down.", "Quieter now.", "Louder."), ("Tell me a joke.", "What do you call a fake noodle? An impasta!", "Another."), ("What's seven times eight?", "Fifty-six!", "Really?")]
def scene(kind, n, gap, side, r):
    rnd = random.Random(f"{kind}{n}{gap}{r}"); q, a, _ = ASK[rnd.randrange(len(ASK))]; past = []
    if kind.startswith("noise"): line, s = NOISE[n], rnd.choice([.07, .09, .1, .13, .14]); past = [] if kind == "noise alone" else [(gap + 3, "somebody", q), (gap, "you", a)]
    elif kind == "yes": line, s = YES[n][1], rnd.choice([.3, .4, .5]); past = [(gap, "you", YES[n][0])]
    else: q, a, line = SHORT[n]; s = rnd.choice([.4, .5, .6]); past = [(gap + 3, "somebody", q), (gap, "you", a)]
    return "In view: nobody.\nSaid before, oldest first:\n" + ("\n".join(f"- {t} s ago, {w} said: \"{x}\"" for t, w, x in past) or "- nothing") + f"\nJust now, somebody said{f', with {s:.1f} s of speech in it' if side == 'fact' else ''}: \"{line}\"", line
J = [(k, n, g, s, r) for r in range(int(os.environ.get("ROUNDS", "2"))) for k, N, gaps in (("noise", 10, (60, 8)), ("noise alone", 10, (0,)), ("yes", 6, (5,)), ("short ask", 4, (5,))) for n in range(N) for g in gaps for s in ("today", "fact")]
if __name__ == "__main__":
    random.Random(1).shuffle(J)
    if os.environ.get("DRY"): print(len(J)); print(scene("noise", 1, 60, "fact", 0)[0]); print(scene("yes", 0, 5, "fact", 0)[0]); raise SystemExit
    AT = os.environ["LAMP_SENSOR_RELAY_BASE"]; assert "/qwen/" in AT; bad = 0; R = []; t0 = time.time()
    for j in J:
        if time.time() - t0 > 100: break
        text, line = scene(*j); body = {"model": "qwen/qwen4-35b-a3b", "messages": [{"role": "system", "content": Q}, {"role": "user", "content": text}], "temperature": 0, "reasoning_effort": "none", "stream": False}
        try:
            a = json.loads(urllib.request.urlopen(urllib.request.Request(AT, json.dumps(body).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "User-Agent": "bench/1"}), timeout=30).read())["choices"][0]["message"]["content"]; bad = 0
            R.append(dict(kind=j[0], n=j[1], gap=j[2], side=j[3], r=j[4], line=line, a=a.strip().lower().strip(".")[:20]))
        except Exception as e:
            bad += 1; time.sleep(2)
            if bad == 3: print("three failures in a row:", type(e).__name__); break
    json.dump(R, open(os.environ["OUT"], "w")); print(len(R), "of", len(J), f"{time.time() - t0:.0f} s")
    for k, g in (("noise", 60), ("noise", 8), ("noise alone", 0), ("yes", 5), ("short ask", 5)):
        for s in ("today", "fact"):
            q = [r for r in R if (r["kind"], r["gap"], r["side"]) == (k, g, s)]; print(f"{k:12}{g:3} s  {s:6} taken as the lamp's {sum(r['a'] == 'lamp' for r in q)} of {len(q)}", dict(collections.Counter(r["a"] for r in q)), "| taken:", dict(collections.Counter(r["line"] for r in q if r["a"] == "lamp")))
