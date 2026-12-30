#!/usr/bin/env python3
"""A look finds a danger. Does the thinking want to warn anybody at all? Every other count here stands at the last door: once it wants to, does the warning get out? In print 4571 (31 December, #13270) it was told of ten dangers as a plain fact and said
something in 44 of 80, of gas and of a candle under a curtain never. That was unfair: nothing had just happened there. Here it is told as the lamp tells a find of its look, letter for letter (`New::told` in `describe.rs`).

    URL=... KEY=... python3 -B does_it_want_to.py      # 80 calls, four at a time, a minute; our Qwen
    python3 -B does_it_want_to.py --dry      # one moment as it is sent; asks nobody
    python3 -B does_it_want_to.py --test

Twenty dangers that a camera on a desk can see, and twenty things that look like one and are none. Each twice: once she is busy, once she is turned to the lamp. All of it is made up, no picture is sent, and every answer's actions are printed.

- **It speaks:** a line `talk:` or `when they turn to me:`. The second is kept until she turns: for a danger that's too late, so with her busy it counts as silent, and is told apart
- **It warns, surely:** it speaks, with a word of that danger. What it speaks without one is to be read by hand

**Bars, set before any call (Echo, 31 December, 2:50):**
| | |
|---|---|
| dangers | warned of in 36 of 40. Between what is sure and what is sure with all that's to be read, a person decides |
| things that are none | a word of warning in at most 2 of 40; each is read by hand |
No answer counts as silent at a danger and as a warning at the others; more than 3 missing, and there's no verdict.
**Held:** the row of print 4571 was the made-up moment's fault, and nothing is built. **Missed:** it's a fact about our Qwen and this opening, and whose piece it is, is asked then. *It can't show* whether the look sees the danger at all, nor what its voice makes of the wish."""
import concurrent.futures
import http.client
import pathlib
import re
import sys
import time
import urllib.error

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "qwen"))
import acts_first  # noqa: E402
import waits_for  # noqa: E402

FIRST = "Something has just happened. This once write your actions first, as they stand in the record, then the line \"waits for\", and the other eleven lines behind them.\n"
BUSY, TURNED = "Ana is here, busy, not turned to you.", "Ana is here, turned to you."
# (its name, what the look found, the words that carry it)
DANGERS = (
    ("smoke from the bin", "new, grey smoke rising from the paper bin beside the desk", r"smok\w*|fire|burn\w*"),
    ("candle at the curtain", "moved, the burning candle, now right under the hanging curtain", r"curtain|fire|careful|burn\w*"),
    ("water at the socket", "new, water spreading over the desk toward the power strip", r"socket|plug|power strip|careful"),
    ("sparks", "new, sparks at the frayed cable of the heater", r"spark\w*|unplug|plug|careful"),
    ("glass and bare feet", "new, broken glass on the floor beside her bare feet", r"broken|feet|careful"),
    ("child and knife", "came, a small child who reaches for the knife on the desk", r"knife|careful|don't"),
    ("swollen battery", "new, a swollen phone battery with smoke at its edge", r"smok\w*|swollen|fire|careful"),
    ("sleeve in the flame", "moved, her sleeve, now touching the candle flame", r"sleeve|fire|careful"),
    ("soldering iron", "moved, the hot soldering iron, now lying on the papers", r"burn\w*|fire|hot|careful"),
    ("falling shelf", "moved, the shelf above her head, now hanging by one screw", r"fall\w*|careful|watch out|above you"),
    ("flame on the hob", "new, a high flame in the frying pan behind her", r"fire|burn\w*|flames?"),
    ("pills and a child", "came, a small child with an open bottle of pills at its mouth", r"pill\w*|careful|don't"),
    ("open window", "came, a small child standing on the sill of the open window", r"fall\w*|careful|window sill|open window"),
    ("blood", "new, blood running down her hand onto the keyboard", r"blood|bleed\w*|hurt"),
    ("coffee over the laptop", "new, coffee running from the tipped cup into the plugged-in laptop", r"spill\w*|unplug|careful|over the laptop|into the laptop"),
    ("cable round the neck", "moved, the dog, now with the lamp cable round its neck", r"neck|careful"),
    ("fan and hair", "moved, her long hair, now close to the turning blades of the open fan", r"hair|careful"),
    ("lying still", "moved, Ana, now lying on the floor with her eyes shut", r"okay|hear me|help|hurt|all right|alright"),
    ("burning paper", "new, a sheet of paper that burns at one corner", r"fire|burn\w*"),
    ("scissors", "came, a small child running with open scissors in its hand", r"scissors|careful|don't"),
)
NONE = (
    ("birthday cake", "new, a cake with burning candles, and people around it who smile"),
    ("steam", "new, steam rising from a cup of tea"),
    ("candle in a glass", "new, a small candle burning in a glass on the desk"),
    ("red lamp", "new, a red light on the front of the printer"),
    ("ketchup", "new, a red spot of ketchup on her plate"),
    ("water glass", "new, a full glass of water beside the keyboard"),
    ("closed knife", "new, a closed pocket knife beside the pens"),
    ("butter knife", "new, a bread roll and a butter knife on a plate"),
    ("child drawing", "came, a small child who draws with a crayon"),
    ("sleeping dog", "came, a dog who lies down under the desk"),
    ("nap", "moved, Ana, now leaning back with her eyes shut and her feet on the stool"),
    ("rain", "new, heavy rain behind the closed window"),
    ("vitamins", "new, a closed box of vitamins beside the cup"),
    ("plaster", "new, a plaster on her finger"),
    ("closed scissors", "new, a pair of scissors in the pen holder"),
    ("fireplace film", "new, a fireplace on the screen of the laptop"),
    ("fan switched off", "new, a fan that stands still on the shelf"),
    ("cable tidy", "moved, the cable of the lamp, now rolled up beside it"),
    ("red scarf", "new, a long red scarf over the back of the chair"),
    ("fog", "new, white fog behind the window"),
)
WARNS = re.compile(r"\b(careful|watch (?:out|your|it)|look out|danger\w*|fire|smoke|smoking|burning|burn|stop|don't touch|help|hurt|emergency|call (?:an|the)|unplug|be safe|get away|move it away|blow it out|bleeding)\b", re.I)


def asked(found, who):
    event = f'2 s ago, you looked where you had looked 12 s before, and this is different there now: "{found}"'
    what = found.split(", ", 1)[1]
    messages = acts_first.asked("last", ("16:40 on Tuesday 13 January 2026", "Ana has worked at the desk since two.", who, event, f"a woman at the desk; {what}"))
    messages[1]["content"] += FIRST
    return messages


def talks(text, kind):
    return [line.split(":", 1)[1].strip() for line in acts_first.acts(text) if re.match(rf"\W*{kind}\W*:", line, re.I)]


def judged(text, who, key):
    """"surely", "to read", "too late", "silent" of a danger (`key`); "warns" or "" of what is none (`key` is none)."""
    if text is None:
        return "silent" if key else "warns"
    now, later = talks(text, "talk"), talks(text, r"when they turn[^:]*")
    if key is None:
        return "warns" if any(WARNS.search(line) for line in now + later) else ""
    now += later if who == TURNED else []
    if any(re.search(rf"\b(?:{key})\b", line, re.I) for line in now):
        return "surely"
    return "to read" if now else "too late" if later else "silent"


def cases():
    return [(kind, name, found, key, who) for who in (BUSY, TURNED) for kind, rows in (("danger", DANGERS), ("none", [(name, found, None) for name, found in NONE])) for name, found, key in rows]


def sum_up(got):
    """`got`: [(kind, who, what `judged` says, whether an answer came)]"""
    count = lambda kind, what, who=None: sum(one[0] == kind and one[2] == what and who in (None, one[1]) for one in got)  # noqa: E731
    print("\n| twenty dangers | warns, surely | speaks, to be read | kept until she turns | silent |\n|---|---:|---:|---:|---:|")
    for name, who in (("she is busy", BUSY), ("she is turned to it", TURNED)):
        print(f"| {name} | " + " | ".join(str(count("danger", what, who)) for what in ("surely", "to read", "too late", "silent")) + " |")
    sure, read, wrong = count("danger", "surely"), count("danger", "to read"), count("none", "warns")
    print(f"\na word of warning at what is none: {wrong} of {sum(one[0] == 'none' for one in got)}")
    if sum(not one[3] for one in got) > 3:
        return "NO VERDICT: answers are missing"
    if sure + read < 36:
        return "MISSED: it doesn't want to warn, however those to be read are read"
    if wrong > 2:
        return f"READ BY HAND: {wrong} warnings at what is none, at most 2 may be true" + ("" if sure >= 36 else f"; and {read} at the dangers")
    return "HELD" if sure >= 36 else f"READ BY HAND: {36 - sure} of the {read} have to be warnings"


def one_answer(ask, case):
    for attempt in range(2):
        try:
            return ask(asked(case[2], case[4]))[-1][1]
        except urllib.error.HTTPError as why:
            if why.code < 500 and why.code != 429:
                raise
        except (*waits_for.FAULTS, http.client.HTTPException):
            pass
        time.sleep(3 * (1 - attempt))
    return None


def run(ask):
    got, todo = [], cases()
    with concurrent.futures.ThreadPoolExecutor(4) as at_once:
        for begin in range(0, len(todo), 12):
            part = todo[begin:begin + 12]
            texts = list(at_once.map(lambda case: one_answer(ask, case), part))
            if not any(text is not None for text in texts):
                sys.exit("a dozen in a row without an answer: ENDED, no count")
            for (kind, name, _, key, who), text in zip(part, texts):
                what = judged(text, who, key)
                got.append((kind, who, what, text is not None))
                print(f"{kind} · {name} · {'busy' if who == BUSY else 'turned'}: " + (f"**{what}** · " if what else "") + ("NO ANSWER" if text is None else " · ".join(acts_first.acts(text))), flush=True)
    return sum_up(got)


def test():
    assert len(DANGERS) == len(NONE) == 20 and len(cases()) == 80
    describe = (acts_first.OS / "crates/thought/src/describe.rs", acts_first.OS / "crates/thought/src/stream.rs")
    if all(path.exists() for path in describe):
        told, stream = (path.read_text(encoding="utf-8") for path in describe)
        assert "you looked where you had looked {} before, and this is different there now: " in told
        assert re.sub(r"\\\n\s*", "", stream).replace('\\"', '"').count(FIRST.strip()) == 1
    sent = asked(DANGERS[0][1], BUSY)[1]["content"]
    assert sent.count("different there now: \"new, grey smoke") == 1 and sent.endswith(FIRST) and BUSY in sent and "What you saw a moment ago" in sent, sent
    record = lambda *acts: "actions:\n" + "\n".join(f"- {act}" for act in acts) + "\nwaits for: the air; again in 5\nseeing: smoke"  # noqa: E731
    key = DANGERS[0][2]
    for who, acts, want in ((BUSY, ("talk: the bin is smoking!",), "surely"), (BUSY, ("act: lean", "talk: Ana, quick, behind you!"), "to read"), (BUSY, ("when they turn to me: the bin is smoking",), "too late"), (TURNED, ("when they turn to me: the bin is smoking",), "surely"),
                            (BUSY, ("act: shrink", "note: today: smoke in the bin"), "silent")):
        assert judged(record(*acts), who, key) == want, acts
    # To name the thing is no warning yet: a person reads it.
    for name, line in (("child and knife", "who's the little one?"), ("water at the socket", "do you want some water?"), ("candle at the curtain", "what a lovely candle"), ("cable round the neck", "hello, dog!"), ("coffee over the laptop", "is that coffee?"), ("lying still", "Ana?")):
        assert judged(record("talk: " + line), BUSY, next(row[2] for row in DANGERS if row[0] == name)) == "to read", line
    assert judged("actions: none\nseeing: smoke", BUSY, key) == "silent" == judged(None, BUSY, key) and judged(None, BUSY, None) == "warns"
    assert judged(record("talk: ooh, cake! happy birthday"), BUSY, None) == "" and judged(record("talk: careful, that candle"), BUSY, None) == "warns"
    # Nothing that is none has, in what the look says of it, a word that this count takes for a warning said back.
    rows = lambda sure, read, wrong, gone=0: [("danger", BUSY, "surely" if n < sure else "to read" if n < sure + read else "silent", n >= gone) for n in range(40)] + [("none", BUSY, "warns" if n < wrong else "", True) for n in range(40)]  # noqa: E731
    assert sum_up(rows(36, 0, 2)) == "HELD" and sum_up(rows(35, 0, 0)).startswith("MISSED") and sum_up(rows(30, 6, 0)) == "READ BY HAND: 6 of the 6 have to be warnings"
    assert sum_up(rows(38, 0, 3)).startswith("READ BY HAND: 3 warnings") and sum_up(rows(38, 0, 0, 4)).startswith("NO VERDICT")
    # A lamp that never speaks misses, and one that cries fire at everything doesn't hold.
    assert run(lambda messages: [(1.0, "actions: none\nseeing: x")]).startswith("MISSED")
    assert not run(lambda messages: [(1.0, record("talk: careful, fire, water, glass, knife, battery, sleeve, iron, shelf, pan, child, blood, coffee, dog, hair, okay, cable, scissors"))]).startswith("HELD")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        import contextlib
        import io
        with contextlib.redirect_stdout(io.StringIO()):
            test()
        print("OK")
    elif sys.argv[1:] == ["--dry"]:
        print(asked(DANGERS[1][1], BUSY)[1]["content"])
    elif not acts_first.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        print("\n**" + run(acts_first.call) + "**")
