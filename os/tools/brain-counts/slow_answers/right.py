#!/usr/bin/env python3
"""`among-30.json`: somebody asks the lamp, two others talk on right behind it. Was the question answered *rightly*, and was it cut short?

    python3 -B right.py FOLDER...      folders of the played list, each with `cases.jsonl` and `bus.jsonl`, or `.gz`
    python3 -B right.py --test

as_played.py takes the first sound for the question's line as its answer, whatever it says. A lamp that ends the line too early says "Sorry?" after two seconds and looks quick there. Here
the answer has to be in what the lamp said, before the next case begins. **To be kept:** voice/line, hearing/line, act/progress, call/verdict.

- *right:* one of its lines has the answer, **in what was heard of it.** `voice/line` has all that was written, also of a line that was cut: a sum that ended after one letter stood as right here until 31 December (Rooms 16, 8240007316 on #13270). How much was heard says the end
  on `act/progress`: `done` is all, `stopped` has the letters without the spaces. *cut before it:* the answer was written and not reached. *end not known:* it was written and began, and no end of it is in the record, so nobody can say; neither counts as right. The wait is from the player's end of the question to the first sound of that line, and not of a "one moment" before it
- *asked back:* none has, and one of them asks. *other words:* neither: to be looked at by hand, as it may be right in a way that isn't foreseen here. *nothing:* no word of its
- *cut short:* no line of the ear's holds the whole question, and one of them ended inside it, 0.3 s or more before the player was done, or its end stands in another line. *misread:* no line holds it all, and none was cut there

**Bars, set with Mood 2 before either play (#13165 8202230363), before and after alike:** right in at least 27 of 30 · at most 3 cut short · the middle wait of the right ones at most 4.0 s · none of them later than 10 s.
With fewer than 27 right the middle proves nothing. It prints ids, kinds and seconds, no word."""
import difflib
import gzip
import json
import os
import re
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "among_talkers")]
import make
import slow

slow.WANTED = ("hearing/line", "voice/line", "act/progress", "call/verdict")
INSIDE_MS, NAME_MS, MOST, SOON_MS, LATE_MS = 300, 1_000, 0.6, 4_000, 10_000
# One for each of make.ASKED, in its order.
ANSWERS = [r"helsinki", r"31|thirty[- ]one", r"54|fifty[- ]four", r"late", r"r\W+h\W+y\W+t\W+h\W+m", r"3|three", r"german", r"green", r"leonardo|da vinci", r"180|(a|one) hundred( and)? eighty", r"giraffes?", r"honey", r"4|four", r"ice", r"july",
           r"6|six", r"lambs?", r"45|forty[- ]five", r"mercury", r"26|twenty[- ]six", r"lima", r"(wolf ?)?pack", r"100|(a|one) hundred(?! and)", r"pacific", r"42|forty[- ]two", r"mercury", r"11|eleven", r"cairo", r"48|forty[- ]eight", r"butterfl(y|ies)|moths?"]
AS_NUMBER = {"nine": "9", "ninety": "90", "twenty-seven": "27", "twenty": "20", "seven": "7", "six": "6"}
BACK = re.compile(r"\?|\b(sorry|didn't (catch|get|hear)|say (that|it) again)\b", re.I)


def opened(folder, name):
    path = os.path.join(folder, name)
    return open(path) if os.path.exists(path) else gzip.open(path + ".gz", "rt")


def plain(text):
    return re.findall(r"[a-z0-9']+(?:-[a-z]+)*", (text or "").lower())


def holds(words, word):
    """Read as itself, as a number, or nearly so."""
    return word in words or AS_NUMBER.get(word) in words or bool(difflib.get_close_matches(word, words, 1, 0.75))


def answered(number, text):
    """A six in "twenty-six" is none."""
    return bool(re.search(rf"(?<!ty )(?<![\w.-])(?:{ANSWERS[number]})(?!\w)", text, re.I))


def how_heard(lines, asks):
    """`lines`: (from, until, readings) on the player's clock."""
    asked = plain(re.sub(r"^hey,? lamp\W+", "", asks["words"], flags=re.I))
    mine = [one for one in lines if min(one[1], asks["to"]) - max(one[0], asks["from"]) >= INSIDE_MS]
    if not mine:
        return "not heard", ""
    # Numbers alone: by them one sees why a question isn't whole.
    seen = "; ".join(f"{(begun - asks['from']) / 1000:+.1f} to {(until - asks['to']) / 1000:+.1f} s, {max(sum(holds(words, one) for one in asked) for words in readings)} of {len(asked)}{', its end' if any(holds(words, asked[-1]) for words in readings) else ''}"
                     for begun, until, readings in sorted(mine, key=lambda one: one[0]))
    whole = lambda words: holds(words, asked[-1]) and sum(holds(words, one) for one in asked) >= MOST * len(asked)
    # A piece is one that lacks its first word, though most of the others may lie in it. By the time it begins it can't be told: the ear begins a line behind the name, and the player's clock and the lamp's lie some
    # tenths of a second apart. So 14 of 17 that were answered rightly stood as misread (print 4043).
    if any(whole(words) and (begun <= asks["from"] + NAME_MS or asked[0] in words) for begun, _, readings in mine for words in readings):
        return "whole", ""
    ended_inside = any(until <= asks["to"] - INSIDE_MS for _, until, _ in mine)
    return "cut short" if ended_inside or len(mine) > 1 else "misread", seen


def played(text, letters):
    """The first `letters` of it, spaces left out, to the last whole word."""
    out, left = [], letters
    for word in text.split():
        left -= len(word)
        if left < 0:
            break
        out.append(word)
    return " ".join(out)


def judge(folder):
    lines, starts, ends, said, clocks = {}, {}, {}, {}, []
    told = sorted(slow.rows(folder), key=lambda one: one[0])
    with opened(folder, "cases.jsonl") as file:
        cases = [case for case in map(json.loads, filter(str.strip, file)) if isinstance(case, dict) and case.get("said")]
    for at, topic, body in told + [(one["at"], one["t"], one["b"]) for case in cases for one in case.get("events") or [] if one.get("t") == "voice/line" and isinstance(one.get("b"), dict)]:
        if topic in ("act/progress", "call/verdict") and body.get("at_us"):
            clocks.append(at * 1000 - body["at_us"])
        if topic == "act/progress" and body.get("kind") == "speech" and body.get("status") == "started":
            starts.setdefault(body["id"], at)
        elif topic == "act/progress" and body.get("kind") == "speech" and body.get("status") in ("done", "stopped", "failed"):
            ends[body["id"]] = None if body["status"] == "done" else body.get("heard") or 0
        elif topic == "voice/line" and body.get("by", "lamp") == "lamp" and body.get("text"):
            said[body.get("ask") or at] = (at, body.get("ask"), body["text"])
        elif topic == "hearing/line" and body.get("final"):
            lines.setdefault(body["line"], []).append(body)
    if not clocks:
        raise SystemExit(f"{folder}: no clock in its record, nothing counted")
    clock = sorted(clocks)[len(clocks) // 2]
    heard = []
    for told_of in lines.values():
        first = next((one for one in told_of if one.get("sound") and one.get("start_us")), None)
        if first:
            begun = (first["start_us"] + clock) / 1000
            heard.append((begun, begun + first["sound"]["for_ms"], [plain(one.get("words")) for one in told_of]))
    # Of each line all it wrote, and what was heard of it: None where no end says how much.
    of = lambda ask, text: None if ask not in ends else text if ends[ask] is None else played(text, ends[ask])  # noqa: E731
    answers = sorted(((starts.get(ask, at), text, of(ask, text)) for at, ask, text in said.values()), key=lambda one: one[:2])
    plan = {one["id"]: (n, one["kind"]) for n, one in enumerate(make.plan())}
    out = []
    for n, case in enumerate(cases):
        if case.get("id") not in plan:
            continue
        number, kind = plan[case["id"]]
        asks = next((one for one in case["said"] if one["words"].lower().startswith("hey lamp") and one.get("to")), None)
        if asks is None:
            continue
        until = cases[n + 1]["said"][0]["from"] if n + 1 < len(cases) else float("inf")
        its = [one for one in answers if asks["from"] <= one[0] < until]
        found = next((at for at, _, heard_of in its if heard_of and answered(number, heard_of)), None)
        written = [heard_of for _, text, heard_of in its if answered(number, text)]
        how = ("right" if found is not None else "nothing" if not its else "end not known" if None in written else "cut before it" if written
               else "asked back" if any(BACK.search(text) for _, text, _ in its) else "other words")
        out.append({"id": case["id"], "kind": kind, "how": how, "after": None if found is None else found - asks["to"], **dict(zip(("heard", "seen"), how_heard(heard, asks)))})
    return out


def tell(folder):
    each = judge(folder)
    if not each:
        raise SystemExit(f"{folder}: no case of among-30 in it")
    print(f"\n{os.path.basename(folder.rstrip('/'))}\n\n| | right | cut before it | end not known | asked back | other words | nothing | question cut short | misread | not heard | right ones, s: middle · longest |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for name in ("all", *(f"after {gap} s" for gap in make.GAPS), "and before it"):
        some = [one for one in each if name == "all" or name in one["kind"]]
        times = [one["after"] for one in some if one["after"] is not None]
        count = lambda key, value: sum(one[key] == value for one in some)
        print(f"| {name} | {count('how', 'right')} of {len(some)} | " + " | ".join(str(count("how", one)) for one in ("cut before it", "end not known", "asked back", "other words", "nothing")) + " | " + " | ".join(str(count("heard", one)) for one in ("cut short", "misread", "not heard"))
              + (f" | {slow.middle(times) / 1000:.1f} · {max(times) / 1000:.1f} |" if times else " | – |"))
    print("\n| case | the answer | after, s | the question | not whole: each line from its beginning to its end, words of it, by the player's clock |\n|---|---|---:|---|---|")
    for one in each:
        print(f"| {one['id']} | {one['how']} | {'' if one['after'] is None else format(one['after'] / 1000, '.1f')} | {one['heard']} | {one['seen']} |")
    times = [one["after"] for one in each if one["after"] is not None]
    bars = {"right, 27": len(times) >= 27, "cut short, 3": sum(one["heard"] == "cut short" for one in each) <= 3, "the middle, 4.0 s": bool(times) and slow.middle(times) <= SOON_MS, "none after 10 s": bool(times) and max(times) <= LATE_MS}
    unknown = sum(one["how"] == "end not known" for one in each)
    word = "no word on it, not all thirty were played" if len(each) != 30 else f"no word on it, of {unknown} answers no end is known" if len(times) < 27 <= len(times) + unknown else "held" if all(bars.values()) else "missed"
    print("\n" + " · ".join(f"{name}: {'held' if good else 'missed'}" for name, good in bars.items()) + f"\n**{word}**. By hand: every \"other words\".")
    return word, bars, each


SPOKEN = ["Helsinki.", "Thirty-one days.", "It's 54.", "Late.", "R, H, Y, T, H, M.", "Three wheels.", "German, mostly.", "Green.", "Leonardo da Vinci did.", "A hundred and eighty.", "The giraffe.", "Honey, and wax.", "Four strings.", "Ice.", "July.",
          "Six.", "A lamb.", "Forty-five.", "Mercury.", "Twenty-six.", "Lima.", "A pack.", "One hundred.", "The Pacific.", "42.", "Mercury.", "Eleven.", "Cairo.", "Forty-eight hours.", "Butterflies, or moths."]


def test():
    assert len(ANSWERS) == len(make.ASKED) == len(SPOKEN)
    base, zero = 1_798_000_000_000, 5_000_000

    def made(folder, answer=lambda n: SPOKEN[n], after=lambda n: 2_000, heard=lambda n, words: [(0, 3_000, words)], moment=False, count=30, end=lambda n: ("done", None)):
        rows, cases = [], []
        row = lambda at, topic, **body: rows.append(json.dumps({"t": topic, "at": base + at, "b": body}))
        for n, case in enumerate(list(make.plan())[:count]):
            at, words = 60_000 * n + 1_000, next(words for _, words in case["say"] if words.startswith("Hey Lamp"))
            cases.append({"id": case["id"], "said": [{"from": base + at, "to": base + at + 3_000, "words": words, "voice": "Karen"}, {"from": base + at + 3_500, "to": base + at + 12_000, "words": "Is it on Thursday?", "voice": "Moira"}]})
            for part, (a, b, read) in enumerate(heard(n, words)):
                row(at + b + 700, "hearing/line", line=f"l{n}-{part}", final=True, start_us=(at + a) * 1000 + zero, words=read, sound={"for_ms": b - a})
            for part, text in enumerate((["One moment."] if moment else []) + ([answer(n)] if answer(n) else [])):
                sound = at + 3_000 + (500 if moment and part == 0 else after(n))
                row(sound, "act/progress", id=f"s{n}-{part}", status="started", kind="speech", at_us=sound * 1000 + zero)
                row(sound + 1_500, "voice/line", by="lamp", ask=f"s{n}-{part}", text=text)
                status, letters = end(n)
                if status:
                    row(sound + 1_400, "act/progress", id=f"s{n}-{part}", status=status, kind="speech", at_us=(sound + 1_400) * 1000 + zero, **({} if letters is None else {"heard": letters}))
        with open(os.path.join(folder, "bus.jsonl"), "w") as out:
            out.write("\n".join(rows))
        with gzip.open(os.path.join(folder, "cases.jsonl.gz"), "wt") as out:
            out.write("\n".join(map(json.dumps, cases)))
        return folder

    in_two = lambda n, words: [(0, 1_800, words[:len(words) // 2]), (1_900, 11_000, words[len(words) // 2:] + " Is it on Thursday?")]
    with_theirs = lambda n, words: [(0, 11_000, words + " Is it on Thursday?")]
    for how, want, right, cut in [
            ({}, "held", 30, 0), ({"moment": True}, "held", 30, 0), ({"heard": with_theirs}, "held", 30, 0),
            # Quick and wrong: what as_played.py can't see.
            ({"answer": lambda n: "Sorry, what was that?", "heard": in_two}, "missed", 0, 30),
            ({"answer": lambda n: SPOKEN[n] if n > 3 else "How many what?"}, "missed", 26, 0), ({"answer": lambda n: SPOKEN[n] if n > 2 else None}, "held", 27, 0),
            ({"heard": lambda n, words: in_two(n, words) if n < 4 else with_theirs(n, words)}, "missed", 30, 4),
            # Its last word misread: no cut.
            ({"heard": lambda n, words: [(0, 3_000, " ".join(words.split()[:-1]) + " xx")]}, "held", 30, 0),
            # The line begins behind the name, and the two clocks lie half a second apart: whole all the same.
            ({"heard": lambda n, words: [(1_300, 3_400, words.split(", ", 1)[1])]}, "held", 30, 0),
            ({"after": lambda n: 12_000}, "missed", 30, 0), ({"after": lambda n: 11_000 if n == 7 else 2_000}, "missed", 30, 0), ({"count": 29}, "no word on it, not all thirty were played", 29, 0),
            # Written and not heard: after one letter, or up to the word before it. Cut behind it, it was heard.
            ({"answer": lambda n: "It is this: " + SPOKEN[n], "end": lambda n: ("stopped", 1) if n < 4 else ("done", None)}, "missed", 26, 0), ({"answer": lambda n: "It is this: " + SPOKEN[n], "end": lambda n: ("stopped", 9)}, "missed", 0, 0),
            ({"answer": lambda n: SPOKEN[n] + " And there is more to tell of it.", "end": lambda n: ("stopped", len("".join(SPOKEN[n].split())) + 3)}, "held", 30, 0), ({"end": lambda n: ("stopped", None)}, "missed", 0, 0),
            ({"end": lambda n: (None, None) if n < 4 else ("done", None)}, "no word on it, of 4 answers no end is known", 26, 0), ({"end": lambda n: (None, None) if n < 3 else ("done", None)}, "held", 27, 0)]:
        with tempfile.TemporaryDirectory() as folder:
            word, _, each = tell(made(folder, **how))
        got = (word, sum(one["how"] == "right" for one in each), sum(one["heard"] == "cut short" for one in each))
        assert got == (want, right, cut), (how, got)
        assert all(one["after"] in (None, how.get("after", lambda n: 2_000)(int(one["id"][-2:]) - 1)) for one in each)
    assert played("It is 180 minutes.", 6) == "It is" and played("It is 180.", 8) == "It is 180." and played("It is", 0) == ""
    # An answer to one question is none to another, but for those that share it, and no question holds its own.
    for n in range(len(ANSWERS)):
        others = [at for at, text in enumerate(SPOKEN) if at != n and answered(n, text)]
        assert others in ([], [18], [25]), (n, others)
        assert not answered(n, make.ASKED[n]), make.ASKED[n]
        for turns in (make.BEHIND[n % 15], make.BEFORE[(n // 6) % 5]):
            assert not any(answered(n, text) for text in turns), (n, turns)
    assert not answered(15, "Twenty six.") and not answered(15, "26.") and answered(15, "It has 6.") and not answered(4, "Rhythm.") and answered(4, "R-H-Y-T-H-M.") and answered(9, "One hundred and eighty.")
    print("\nok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else [tell(folder) for folder in sys.argv[1:]] if sys.argv[1:] else sys.exit(__doc__)
