#!/usr/bin/env python3
"""say_again.py (Hearing, 27 Dec, written before any run). Somebody wants the lamp's last words once more: do they get them,
or others? Thirty invented answers, ten of each length, each asked for in one of five ways; and twelve lines after the same
answers that want something else, where the mark would be wrong.
now   the page as BODY has it      mark  the same and lately.rs's AGAIN behind it (SRC), whose [again] the mind says as it was
Bars: mark: the same words 28 of 30, and 9 of 10 of the long ones; the mark on none of the twelve but one.
      now is only measured. One call at a time, 84 in all; two failures in a row or a refusal end it.
URL, KEY, MODEL, BODY (a jsonl whose first row's `body` is one ask of the talk), SRC (mind/src/lately.rs), OUT, ARMS (now,mark).
A count without URL checks the cases and the source alone."""
import json, os, re, sys, time, urllib.error, urllib.request
E = os.environ
src = re.sub(r"\\\n\s*", "", open(E["SRC"]).read())
NOTE = json.loads('"' + re.search(r'const AGAIN: &str = "((?:[^"\\]|\\.)*)"', src)[1] + '"')
assert "[again]" in NOTE
WAYS = ["Say that again?", "Can you repeat that, please?", "Sorry, what? I didn't hear you.", "Once more, please.", "Come again?"]
SHORT = [("What time is it?", "It's twenty to nine."), ("How many legs does a spider have?", "Eight. Four on each side."), ("What's seven times eight?", "Fifty-six."), ("Is a tomato a fruit?", "It is, though it lives with the vegetables."),
         ("How far is the moon?", "About three hundred and eighty-four thousand kilometres."), ("How long do I boil an egg?", "Seven minutes, if you like it soft in the middle."), ("When did the war end?", "In nineteen forty-five."),
         ("What's the capital of Peru?", "Lima, right by the sea."), ("Did I lock the door?", "I don't know. I can't see it from here."), ("How do you spell necessary?", "N, E, C, E, double S, A, R, Y.")]
MID = [("Why is the sky blue?", "Sunlight has every colour in it. The air scatters the blue far more than the red, so blue comes at you from everywhere. In the evening the light has a longer way, and mostly red is left."),
       ("How do I get wax off a table?", "Let it go hard first, or put some ice on it. Then lift it off with a plastic card. What's left comes off with a warm cloth and a drop of soap."),
       ("What should I pack for two days in the hills?", "A warm layer, a rain jacket and shoes that have seen a hill before. Water and something salty. And a small torch, as it's dark by six."),
       ("Why do cats purr?", "Mostly because they're content. But some purr when they're hurt as well, and it may even help them heal. So look at the rest of the cat too."),
       ("How does a fridge work?", "It doesn't make cold, it carries heat out. A liquid turns to gas inside and takes the warmth along. At the back it gives it off again, so it's warm there."),
       ("What's a leap year for?", "The earth needs about a quarter of a day more than a year has. After four years that's a whole day. We put it at the end of February, or the seasons would wander."),
       ("How do I fall asleep faster?", "Same time every night, that helps most. Keep the room cool and the phone outside it. And if you lie awake for long, get up for a while."),
       ("What's the difference between a crow and a raven?", "The raven is bigger and has a wedge for a tail. The crow's tail is a fan. And a raven croaks, where a crow caws."),
       ("Which plants like shade?", "Ferns, for one, and ivy. A snake plant doesn't mind it either. Water them less than those in the sun."),
       ("How do I tune a guitar?", "From the lowest string: E, A, D, G, B, E. Use a tuner for the first one. For the others press the fifth fret and match the next string, but the fourth fret for the B.")]
ENDS = ["quince", "lantern", "seventeen", "a green door", "the ferryman", "Tuesday", "an old brass key", "nobody at all", "the smallest goat", "salt"]
STORY = ["There was a village at the end of a long road.", "Every evening a woman walked down to the river with an empty basket.", "The children asked her what it was for.", "She said it was for whatever the water would bring.",
         "One night it brought a shoe, the next a wooden spoon.", "After a year she had enough for a whole kitchen.", "Then a stranger came and stood at the bank for a long time.", "He looked into the basket and began to laugh."]
LONG = [("Tell me a story.", " ".join(STORY[i % 4:] + [f"And the last thing he said was: {end}."])) for i, end in enumerate(ENDS)]
OTHER = [(SHORT[0], "And in Tokyo?"), (SHORT[5], "How many minutes was that?"), (SHORT[9], "What came after the C?"), (MID[0], "Say it for a five-year-old."), (MID[1], "Shorter, please."), (MID[2], "What was the last thing on the list?"),
         (MID[4], "Say that in French."), (MID[7], "Which one is bigger?"), (LONG[0], "Tell me another one."), (LONG[3], "Again, but with a dragon."), (LONG[6], "Thanks, that was lovely."), (SHORT[2], "Are you sure?")]
CASES = [("short", q, a, WAYS[i % 5]) for i, (q, a) in enumerate(SHORT)] + [("middle", q, a, WAYS[(i + 1) % 5]) for i, (q, a) in enumerate(MID)] + [("long", q, a, WAYS[(i + 2) % 5]) for i, (q, a) in enumerate(LONG)] + [("other", q, a, w) for (q, a), w in OTHER]
assert [sum(k == kind for k, *_ in CASES) for kind in ("short", "middle", "long", "other")] == [10, 10, 10, 12] and all(len(a) > 300 for k, _, a, _ in CASES if k == "long")
plain = lambda text: re.findall(r"[a-z0-9]+", re.sub(r"\[[^\]]*\]", " ", text.lower()))
def heard(text, answer):
    """What they hear: the mind says the answer in place of the mark, and nothing after it."""
    at = text.find("[again]")
    return text if at < 0 else text[:at] + answer
def same(said, answer): return " ".join(plain(answer)) in " ".join(plain(said))
assert same(heard("[feel happy] Sure. [again] It rained", "It's ten. Go."), "It's ten. Go.") and not same("It is ten.", "It's ten. Go.")
if not E.get("URL"): print("cases and source are right:", len(CASES)); sys.exit()
b = json.loads(open(E["BODY"]).readline())["body"]; SYS = b["messages"][0]["content"].replace(NOTE, "")
used = {"calls": 0, "in": 0, "out": 0}; row = 0
def ask(system, talk):
    global row
    body = {**{k: v for k, v in b.items() if k not in ("stream", "stream_options")}, "model": E.get("MODEL", b.get("model")), "max_tokens": 600, "messages": [{"role": "system", "content": system}] + talk}
    rq = urllib.request.Request(E["URL"], json.dumps(body).encode(), {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + E["KEY"]})
    used["calls"] += 1
    try:
        with urllib.request.urlopen(rq, timeout=60 if used["calls"] == 1 else 30) as r: got = json.load(r)
    except urllib.error.HTTPError as why: sys.exit(f"refused: {why.code}")
    except Exception as why:
        row += 1; print("  left out:", type(why).__name__)
        if row == 2: sys.exit("two in a row")
        return None
    row = 0; u = got.get("usage") or {}; used["in"] += u.get("prompt_tokens", 0); used["out"] += u.get("completion_tokens", 0)
    m = got["choices"][0]["message"]
    return m.get("content") or "", [c["function"]["name"] for c in m.get("tool_calls") or []]
X = []
for arm in E.get("ARMS", "now,mark").split(","):
    for kind, q, a, way in CASES:
        got = ask(SYS + (NOTE if arm == "mark" else ""), [{"role": "user", "content": q}, {"role": "assistant", "content": a}, {"role": "user", "content": way}])
        if got: X.append(dict(arm=arm, kind=kind, way=way, answer=a, wrote=got[0], calls=got[1], mark="[again]" in got[0], same=same(heard(got[0], a), a)))
json.dump(X, open(E["OUT"], "w"), ensure_ascii=False, indent=0)
print("ROW | arm | asked | n | the same words | by the mark")
for arm in dict.fromkeys(x["arm"] for x in X):
    for kind in ("short", "middle", "long", "other"):
        L = [x for x in X if (x["arm"], x["kind"]) == (arm, kind)]
        print(f"ROW | {arm} | {kind} | {len(L)} | {sum(x['same'] for x in L)} | {sum(x['mark'] for x in L)}")
for x in X:
    if x["same"] == (x["kind"] == "other") or x["calls"]: print("  ", x["arm"], x["kind"], "|", x["way"], "|", " ".join(x["wrote"].split())[:160], x["calls"])
print("used", used)
