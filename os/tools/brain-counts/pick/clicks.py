"""Clicks read as one word (hear-m2 8065518565: 14 of 26 taken as said to the lamp in an empty office): does the judge leave them when it is told of the sound, in the words pai-mind has already for a sound without words (held.rs, `sound()`), or when it also may answer that it was a noise? A second look after little_speech.py, where "with 0.1 s of speech in it" did nothing.
pai-mind's own question (for_me.md) and the form of its `told`, at QHEAD. Sides: `today`; `sound` (a line more: "Of that sound you know: ..."); `noise` (that, and `noise` as one more answer, with what it means); `answer` (the answer alone, no fact).
Kinds: `click` (one word, 0.01 to 0.14 s, 30 s or 2 min after an answered line: to be left), `yes` (a real short answer, 0.3 to 0.5 s, 5 s after the lamp's own question), `quick yes` (the same in 0.2 s), `short ask` (0.4 to 0.6 s, goes on with the answer), `stop` (a real "stop", 0.3 s, while a story goes on): all but the clicks are to be taken. The loudness over the room is drawn alike for all, 10 to 24 dB, so it can't give them away.
One ask at a time; three failures in a row end it. ROUNDS (1), FROM, SHOW, OUT, DRY=1, SCORE=files. Written on 25 Dec at 19:12, before any run. Invented lines."""
import collections, json, os, random, time, urllib.request
from voice_told import ASK
from little_speech import NOISE, YES, SHORT
Q = open(os.environ["QHEAD"] + "/os/crates/mind/src/for_me.md").read().rstrip()
END = "Answer with one word: lamp, person, phone, self, pet or radio."
assert Q.count(END) == 1
QN = Q.replace(END, "A click or a knock can be read as a word too: then nobody said it, and it was a noise. " + "Answer with one word: lamp, person, phone, self, pet, radio or noise.")
# 19:21, after the first round (clicks taken: today 15 of 15, sound 14 of 14, noise 11 of 14, answer 14 of 14): the question begins with "Somebody in the room just said something", which says already that somebody spoke.
OPEN = "Somebody in the room just said something. Decide who it was said to."
assert Q.count(OPEN) == 1
QF = Q.replace(OPEN, "There was a sound in the room just now, and words were read out of it. Decide first whether anybody said them. A click, a knock or a creak is over sooner than a word can be said, and words are read out of it all the same: then nobody said them, and the answer is noise. If somebody did say them, decide who it was said to.").replace(END, "Answer with one word: noise, lamp, person, phone, self, pet or radio.")
STORY = [("Tell me a long story.", "Once there was a lighthouse that was afraid of the dark.", "Stop."), ("Play some music.", "Here's something slow.", "Stop.")]
SIDES = os.environ.get("SHOW", "today,sound,noise,answer").split(",")
KINDS = {"click": (10, (30, 120)), "yes": (6, (5,)), "quick yes": (6, (5,)), "short ask": (4, (5,)), "stop": (2, (4,))}
def scene(kind, n, gap, side, r):
    rnd = random.Random(f"{kind}{n}{gap}{r}"); q, a, _ = ASK[rnd.randrange(len(ASK))]
    if kind == "click": line, s = NOISE[n], rnd.choice([.01, .05, .07, .09, .1, .14])
    elif kind in ("yes", "quick yes"): (a, line), q, s = YES[n], None, .2 if kind == "quick yes" else rnd.choice([.3, .4, .5])
    else: (q, a, line), s = (SHORT if kind == "short ask" else STORY)[n], .3 if kind == "stop" else rnd.choice([.4, .5, .6])
    past = ([f"- {gap + 3} s ago, somebody said: \"{q}\""] if q else []) + [f"- {gap} s ago, you said: \"{a}\""]
    text = "In view: nobody.\nSaid before, oldest first:\n" + "\n".join(past) + f"\nJust now, somebody said: \"{line}\""
    if side == "read": text = text.replace(f'Just now, somebody said: "{line}"', f'Just now there was a sound. What sounded like speech in it lasted {s:.1f} s; it was {rnd.randint(10, 24)} dB louder than the room. The words read out of it: "{line}"')
    if side in ("sound", "noise", "first"): text += f"\nOf that sound you know: what sounded like speech in it lasted {s:.1f} s; it was {rnd.randint(10, 24)} dB louder than the room."
    return text, line
def told(R):
    for k, (_, gaps) in KINDS.items():
        for s in SIDES:
            q = [r for r in R if (r["kind"], r["side"]) == (k, s)]
            if q: print(f"{k:10}{s:7} taken as the lamp's {sum(r['a'] == 'lamp' for r in q):2} of {len(q)}", dict(collections.Counter(r["a"] for r in q)), "| left:" if k != "click" else "| taken:", dict(collections.Counter(r["line"] for r in q if (r["a"] == "lamp") == (k == "click"))))
if __name__ == "__main__":
    if os.environ.get("SCORE"): told([r for f in os.environ["SCORE"].split(",") for r in json.load(open(f))]); raise SystemExit
    f = int(os.environ.get("FROM", "0")); J = [(k, n, g, s, r) for r in range(f, f + int(os.environ.get("ROUNDS", "1"))) for k, (m, gaps) in KINDS.items() for n in range(m) for g in gaps for s in SIDES]; random.Random(f).shuffle(J)
    if os.environ.get("DRY"): print(len(J)); print(scene("click", 1, 30, "sound", 0)[0]); print(scene("quick yes", 0, 5, "noise", 0)[0]); print(QN[-190:]); raise SystemExit
    AT = os.environ["LAMP_SENSOR_RELAY_BASE"]; assert "/qwen/" in AT; bad = 0; R = []; t0 = time.time()
    for j in J:
        if time.time() - t0 > 95: break
        text, line = scene(*j); body = {"model": "qwen/qwen4-35b-a3b", "messages": [{"role": "system", "content": QF if j[3] in ("first", "read") else QN if j[3] in ("noise", "answer") else Q}, {"role": "user", "content": text}], "temperature": 0, "reasoning_effort": "none", "stream": False}
        try:
            a = json.loads(urllib.request.urlopen(urllib.request.Request(AT, json.dumps(body).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "User-Agent": "bench/1"}), timeout=30).read())["choices"][0]["message"]["content"]; bad = 0
            R.append(dict(kind=j[0], n=j[1], gap=j[2], side=j[3], r=j[4], line=line, a=a.strip().lower().strip(".*")[:20]))
        except Exception as e:
            bad += 1; time.sleep(2)
            if bad == 3: print("three failures in a row:", type(e).__name__); break
    json.dump(R, open(os.environ["OUT"], "w")); print(len(R), "of", len(J), f"{time.time() - t0:.0f} s"); told(R)
