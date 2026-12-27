#!/usr/bin/env python3
"""say_again.py (Hearing, 27 Dec, written before any run). Somebody wants the lamp's last words once more: do they get them,
or others? Thirty invented answers, ten of each length, each asked for in one of five ways; and twelve lines after the same
answers that want something else, where the mark would be wrong.
now   the talk as BODY has it      function  the same and one function more, say_again, as say_again.rs (SRC) has it: the mind
says the words where it is called. (As a mark in the words, [again], it was written 0 of 42 times: 27 Dec, 15:05.)
Bars: function: the same words 28 of 30, and 9 of 10 of the long ones; called on at most one of the twelve; and on no more than
      two of the thirty do they hear the answer twice, as the model wrote one too. now is only measured.
      One call at a time, 84 in all; two failures in a row or a refusal end it.
URL, KEY, MODEL, BODY (a jsonl whose first row's `body` is one ask of the talk), SRC (mind/src/say_again.rs), OUT, ARMS (now,function).
WHICH=cut (20 calls an arm): somebody speaks over a long answer after its first third. Twelve want all of it ("What did you
      say?"), eight the rest or something else. The page ends with the note the mind gives there (HELD, mind/src/held.rs), and the
      talk holds the new line alone, as the mind has it. The list of what happened lately isn't in it.
      Bars: all of it from the beginning 10 of 12, called on at most one of the eight.
WHICH=start (20 calls an arm, and one more where the call was written as words; after the print of 17:30: 8 of 12, twice the
      call stood in the words, twice "from the start" brought a new telling). Twelve new ways to want all of it, six of them
      "from the start" in other words, and eight that sound like it and want something else. Where the model writes [say_again]
      as words it is asked once more, as the mind does (NOTE, written_note in mind/src/lib.rs). ARMS=function,start with
      SRC2, the say_again.rs whose description names the start. Bars as with cut: 10 of 12, and at most one of the eight.
A count without URL checks the cases and the source alone."""
import json, os, re, sys, time, urllib.error, urllib.request
E = os.environ
src = re.sub(r"\\\n\s*", "", open(E["SRC"]).read())
NAME = re.search(r'pub const NAME: &str = "(\w+)"', src)[1]
TOOL = {"type": "function", "function": {"name": NAME, "description": json.loads('"' + re.search(r'"description": "((?:[^"\\]|\\.)*)"', src)[1] + '"'), "parameters": {"type": "object", "properties": {}}}}
assert NAME == "say_again" and "exactly as they were" in TOOL["function"]["description"]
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
def cut_note(answer):
    held = re.sub(r"\\\n\s*", "", open(E["HELD"]).read())
    page = re.search(r'"(\(For you to know: your last answer, begun \{ago\}(?:[^"\\]|\\.)*)"', held)[1]
    both = re.search(r'"(They heard: \\"\{said\}\\" They did not yet hear: \\"\{rest\}\\")"', held)[1].replace('\\"', '"')
    words = answer.split(); n = len(words) // 3
    was = both.replace("{said}", " ".join(words[:n])).replace("{rest}", " ".join(words[n:]))
    return "\n\n" + page.replace("{ago}", "a few seconds ago").replace("{by}", "as you were speaking").replace("{was}", was)
CUT = E.get("WHICH") in ("cut", "start"); START = E.get("WHICH") == "start"
if CUT:
    ALL = ["What did you say?", "Sorry, say that again?", "Wait, what was that? From the start, please."]
    REST = ["Go on.", "And then?", "Okay, thanks, that's enough.", "What time is it?"]
    LONGER = MID + LONG
    CASES = [("long", *LONGER[(i * 3) % 20], ALL[i % 3]) for i in range(12)] + [("other", *LONGER[(i * 3 + 1) % 20], REST[i % 4]) for i in range(8)]
    if START:
        ALL = ["From the beginning, please.", "What did you just say?", "Can you start over? I missed it.", "Sorry, once more?", "Tell me that again from the top.", "I didn't catch that."]
        REST = ["Start with the most important thing.", "What was the beginning about?", "Begin a new one, please.", "Carry on.", "Again, but shorter.", "Start a timer for ten minutes.", "And the rest?", "Stop, that'll do."]
        CASES = [("long", *LONGER[(i * 7 + 2) % 20], ALL[i % 6]) for i in range(12)] + [("other", *LONGER[(i * 7 + 5) % 20], REST[i]) for i in range(8)]
        lib = re.sub(r"\\\n\s*", "", open(E["NOTE"]).read())
        NOTE = re.search(r'"(\(For you to know, not said by anybody: you wrote \{each\}[^"]*)"', lib)[1]
        second = src if not E.get("SRC2") else re.sub(r"\\\n\s*", "", open(E["SRC2"]).read())
        TOOL2 = json.loads(json.dumps(TOOL)); TOOL2["function"]["description"] = json.loads('"' + re.search(r'"description": "((?:[^"\\]|\\.)*)"', second)[1] + '"')
        assert "Call the function" in NOTE and len({(a, w) for _, _, a, w in CASES}) == 20
    assert cut_note("One two three.").endswith("something new.)") and '"One"' in cut_note("One two three.")
plain = lambda text: re.findall(r"[a-z0-9]+", re.sub(r"\[[^\]]*\]", " ", text.lower()))
def heard(text, calls, answer):
    """What they hear: the words the model wrote, and then the answer as it was, where it called the function."""
    return text + " " + answer if NAME in calls else text
def same(said, answer): return " ".join(plain(answer)) in " ".join(plain(said))
twice = lambda text, calls: NAME in calls and len(plain(text)) > 6
assert same(heard("[feel happy] Sure.", [NAME], "It's ten. Go."), "It's ten. Go.") and not same(heard("It is ten.", [], ""), "It's ten. Go.")
assert twice("It is ten o'clock now, so do go.", [NAME]) and not twice("Sure.", [NAME])
if not E.get("URL"): print("cases and source are right:", len(CASES)); sys.exit()
b = json.loads(open(E["BODY"]).readline())["body"]; SYS = b["messages"][0]["content"]; TOOLS = [tool for tool in b["tools"] if tool["function"]["name"] != NAME]
used = {"calls": 0, "in": 0, "out": 0}; row = 0
def ask(tools, talk, note=""):
    global row
    body = {**{k: v for k, v in b.items() if k not in ("stream", "stream_options")}, "model": E.get("MODEL", b.get("model")), "max_tokens": 600, "tools": tools, "messages": [{"role": "system", "content": SYS + note}] + talk}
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
for arm in E.get("ARMS", "now,function").split(","):
    for kind, q, a, way in CASES:
        tools = TOOLS + ([TOOL2] if START and arm == "start" else [TOOL] if arm != "now" else [])
        got = ask(tools, ([] if CUT else [{"role": "user", "content": q}, {"role": "assistant", "content": a}]) + [{"role": "user", "content": way}], cut_note(a) if CUT else "")
        # Written as words it is no call: what stands before it was heard, and the mind asks once more.
        written = re.search(r"[\[<]" + NAME + r"\b[^\]>]*[\]>]?", got[0]) if got and arm != "now" else None
        if START and written and NAME not in got[1]:
            before = got[0][:written.start()]
            talk = [{"role": "user", "content": way}] + ([{"role": "assistant", "content": before}] if before.strip() else [])
            second = ask(tools, talk + [{"role": "user", "content": NOTE.replace("{each}", written[0])}], cut_note(a))
            print("  written as words:", arm, "|", way, "| then", second and (second[0][:80], second[1]))
            got = second and (before + second[0], second[1])
        if got: X.append(dict(arm=arm, kind=kind, way=way, answer=a, wrote=got[0], calls=got[1], called=NAME in got[1], twice=twice(*got), same=same(heard(*got, a), a)))
json.dump(X, open(E["OUT"], "w"), ensure_ascii=False, indent=0)
print("ROW | arm | asked | n | the same words | called | heard twice")
for arm in dict.fromkeys(x["arm"] for x in X):
    for kind in ("short", "middle", "long", "other"):
        L = [x for x in X if (x["arm"], x["kind"]) == (arm, kind)]
        print(f"ROW | {arm} | {kind} | {len(L)} | {sum(x['same'] for x in L)} | {sum(x['called'] for x in L)} | {sum(x['twice'] for x in L)}")
for x in X:
    if x["same"] == (x["kind"] == "other") or x["twice"] or set(x["calls"]) - {NAME}: print("  ", x["arm"], x["kind"], "|", x["way"], "|", " ".join(x["wrote"].split())[:160], x["calls"])
print("used", used)
