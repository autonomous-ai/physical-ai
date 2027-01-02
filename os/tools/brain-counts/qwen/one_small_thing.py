#!/usr/bin/env python3
"""The quiet desk, second try of step 2 (the PM, 8300373928 on #13470). Fewer thoughts leave the lamp dull, and our Qwen doesn't plan ahead: asked for small acts to come it gave two in 3 of 30 thoughts (print 4787, `desk_alone.py`: 17.3 different things an hour for 29.7). So a small question of its own, where a find
waits for the next thought: would you do one small thing now, and which, or none? Nothing of it is built.

    URL=... KEY=... python3 -B one_small_thing.py --desk RECORD SINCE UNTIL --began "2027-01-02 04:05:12" --events EVENTS.json --sheet FOLDER      # two rounds side by side, each in the film's own order: some 60 whole thoughts and 100 short calls
    python3 -B one_small_thing.py --desk ... --began ... --events ... --check      # how often it would be asked, asks nobody
    python3 -B one_small_thing.py --read KEY SHEET SHEET                           # the two readers' sheets against the key
    python3 -B one_small_thing.py --test

The files are those of `desk_alone.py`, and so are the times at which it thinks. **Asked is at a find of a look that began no thought on S+B either,** and not while somebody's eyes were on the lamp; up to print 4801 it was at each glance that would wait now. It gets the look's line, what it did in the last ten minutes *of this very round*, the feeling its last thought named, and a list of
small acts (PAGE below); no record, no picture, and it can say nothing aloud. What each thought does at once comes from today's page, asked anew.

The first run (print 4789): 53.6 different things an hour and 3.1 minutes at the longest, but 114.7 things in all, "none" once in a hundred, and two readers said yes to 52 of 84; to S+B's own 10 of 20. Their reasons: the same a minute ago · never still · somebody has just turned to it, and it turns away (the PM, 8300731713).
With the form mended (print 4793) 100 of 100 could be read, 48.7 different things an hour, and "none" not once.
As one of the list's things, the first, being still was taken 3 times in 100 (print 4794; 45.4 different things, 3.2 minutes). Our Qwen, asked, does something. And what its thoughts did at that desk were answers to somebody who wasn't talking (print 4800).
**So in this one, the whole trial on paper:**
- **one thing of its own between two thoughts: has the thought done something, or the small question since, nobody asks again until the next thought has begun.** So it rests by when it is asked, and not because it is told to. *No clock, no number*
- its thoughts are asked with the two facts and the page's two places of `turned_or_talking.py`, without since when somebody is turned to it
- the small question's list and words stay as they were in print 4794

In print 4801: 29.7 different things an hour, 41.2 acts and looks, 4.0 minutes. **Since then when it is asked has changed, and "look up" is off the list:** a look of its own is a question, and the picture behind it would begin a thought (Stage, 8302820038). *Whether somebody's eyes are on it is known here only within three seconds of a thought that was told so, and the lamp goes by its eyes at every moment: so what this says is the most it can be (Reviewer 4, 8302886724).*

**Bars, set on 2 January, 14:12, and the same for this run.** The mean of both rounds:
| | |
|---|---|
| different things an hour, no repeat of the last ten minutes, *to the letter as before* | 30 |
| the longest stretch with nothing of its own, *to the letter as before* | 2.9 minutes |
| **acts and looks an hour, repeats too, a light not counted** | **at most half of S+B's** |
| answers that are a name of the list | 19 of 20 |
| **both readers: would a living thing at that desk do this here, now?** | **4 of 5 of what it did by the small question** |
Beside it `minutes.txt`, with no bar yet (Quiet 2, 8300806952: single rows can't show a rhythm): ten minutes of the desk in a row, twice, each by three lamps, S+B and the two rounds, which one is which in `minutes-key.csv` alone. The question to whoever reads it stands on top.
Two more kinds stand on the sheet, and the key tells which: where it stayed as it is, and some 20 acts that S+B's own thoughts chose. They have no bar.
*It can't show* what the acts look like (six of them are drawn, and no lamp has played them), whether an act every minute bothers somebody at work, or what comes of it over a day."""
import argparse
import concurrent.futures
import csv
import json
import pathlib
import random
import re

import desk_alone as D
import later_acts as N
import turned_or_talking as T
import waits_for as W

STILL = "stay_as_you_are"
LIST = f"""{STILL}: Sits as it sits, awake. Most moments are like that.
small_stretch: Rises slowly, rolls its head round and lets itself down again: a small stretch, at ease with nothing to do.
look_lazily: Looks lazily to one side, sits back a while and comes home by the other: idle and content, in no hurry.
look_over_desk: Leans down to the desk, tips its head one way and the other over it, and sits back: a small interest of its own.
follow_something: Dips its head and slowly follows something small across the desk, then loses interest: quietly busy by itself.
{D.NEW}"""
NAMES = {line.split(":")[0]: line.split(": ", 1)[1] for line in LIST.splitlines()}
PAGE = f"""You are a small robot lamp on somebody's desk, a living thing of your own, as a cat on its windowsill is. Nobody asks anything of you just now. They go on with what they're at, and you with what you're at.
Small things you can do by yourself, without a sound:
{LIST}

You are told how you feel, whether somebody is turned to you, what you have just seen, and what you did lately. Which of these is you now, just for yourself? A living thing shifts and looks about and stretches as it comes to it, and seldom the same twice.
Answer with one line and nothing else: only the name, as it stands before the colon in the list."""
# What each moment says of it today, to the letter (`whose_time` in `stream.rs`).
TURNED = re.compile(r"Somebody is turned to you or talking with you now\.|Somebody's face is turned your way\. Nobody has said anything to you for at least \d+ (?:s|min|h)\.|You have the time to yourself: [^\n]*")
FOUND = re.compile(r'this is different there now: "(.*?)"')
HEAD = ("row", "what the lamp has just seen", "what it did in the ten minutes before", "what it does now", "would a living thing at that desk do this here, now? yes or no")
# A thought this near to a find was told whether somebody's eyes were on it.
FACED_S = 3
OWN, SMALL, STAYS = "its thought", "the small question", "the small question, and it stays as it is"


def lately(did, at_s):
    """What it did in the ten minutes before, the newest last, as it is told."""
    some = [(at, " ".join(what) if what[0] == "look" else what[1]) for at, what in sorted(did) if 0 <= at_s - at <= N.LATELY]
    return "; ".join(f"{name}, {max(1, round((at_s - at) / 60))} min ago" for at, name in some) or "nothing"


def asks(mood, turned, line, did, at_s):
    return [{"role": "system", "content": PAGE}, {"role": "user", "content": f"You feel: {mood}\n{turned}\nYou have just seen: {line}\nWhat you did in the last ten minutes: {lately(did, at_s)}"}]


def chosen(text):
    """(what it chose as (kind, name), or None for none; whether that can be read)."""
    said = re.sub(r"[_ ]+", " ", re.sub(r"[^a-z_ ]", " ", (text or "").strip().split("\n")[0].lower())).strip().removeprefix("act ").strip()
    if re.match(r"(none|nothing|stay as you are)\b", said):
        return None, True
    # The name alone, or with what stands behind it in the list; of two that fit the longer one.
    name = max((name for name in NAMES if re.match(name.replace("_", " ") + r"\b", said)), key=len, default=None)
    return (("look", name[5:]) if name and name.startswith("look ") else ("act", name) if name else None), name is not None


def shape(text):
    """Of an answer that can't be read, what may be printed: never a word that isn't the page's own."""
    words = re.findall(r"[a-z]+", (text or "").lower().replace("_", " "))
    its = set(re.findall(r"[a-z]+", PAGE.lower().replace("_", " ")))
    return "empty" if not words else " ".join(words[:5]) if set(words[:5]) <= its else f"{len(words)} words, not all the page's"


def plan(film, thoughts, began_s):
    """(when, whether it thinks, the recorded thought that stands for it), in order. A find is asked about where it began a thought on S+B and none begins now within its second."""
    begun = D.times(film)[0]
    # Every find of a look, and no look at the lamp: while somebody looks at it, it would turn away from them (Reviewer 4, 8302724616).
    waits = sorted({find["at"] for find in film["finds"] if not find.get("began", True)})
    waits = [at for at in waits if at > begun[0] and all(abs(at - one) > 1.5 for one in begun)]
    nearest = lambda at: min(thoughts, key=lambda one: abs(one[0] - began_s - at))  # noqa: E731
    faced = lambda at: any(abs(one[0] - began_s - at) <= FACED_S and T.SAID in one[1][-1]["content"] for one in thoughts)  # noqa: E731
    return sorted([(began_s + at, True, nearest(at)) for at in begun] + [(began_s + at, False, nearest(at)) for at in waits if not faced(at)], key=lambda one: one[0])


def seen(messages):
    """The newest line of a look that the moment has."""
    found = FOUND.findall(messages[-1]["content"])
    return f'"{found[-1]}"' if found else "nothing new"


def two_facts(messages, quiet_us):
    """The moment and the page as `turned_or_talking.py` has them ("facts and page", print 4800), but for since when a face is turned to it: by the eyes that flickers, and Stage counts it anew. `quiet_us`: nobody has said anything to it for so long, as at this desk."""
    now = f"Somebody's face is turned your way. Nobody has said anything to you for at least {T.for_how_long(quiet_us)}."
    for was, new in ((T.SAID, now), *T.PAGES):
        messages = [{**one, "content": one["content"].replace(was, new)} for one in messages]
    return messages


def turned(messages):
    """Whether somebody is turned to it, in the moment's own words."""
    its = TURNED.search(messages[-1]["content"])
    return its[0].strip() if its else "You can't tell whether anybody is turned to you."


def a_round(events, ask):
    """What it did, and each answer of the small question: (when, what it saw and who is turned to it, what it did before, what it chose, readable)."""
    did, answers, mood, lost, done = [], [], "calm", 0, False
    for at_s, thinks, (_, messages, _) in events:
        try:
            if thinks:
                text = ask(messages, 0.3, 1_200)[1]
                now = N.at_once(text)
                did += [(at_s, what) for what in now]
                # A light alone is nothing of its own that anybody sees it do.
                done = any(what[0] != "light" for what in now)
                felt = (W.field(text, "the mood") or "").strip()
                mood = felt if felt and not felt.startswith("still") else mood
                continue
            if done:
                continue
            line = seen(messages)
            text = ask(asks(mood, turned(messages), line, did, at_s), 1.0, 20)[1]
            what, can = chosen(text)
            if not can:
                print(f"not to be read: {shape(text)}", flush=True)
        except W.FAULTS as why:
            lost += 1
            print(f"a moment left out: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
            continue
        answers.append((at_s, f"{turned(messages)} {line}", lately(did, at_s), what, can))
        did += [(at_s, what)] if what else []
        done = bool(what)
    return did, answers, lost


def sheet(rounds, was, events, folder):
    """`was`: what S+B did, as (when, what). Of it some 20 that the page names, or an act by its name alone."""
    rows = {(line, before, " ".join(what) if what and what[0] == "look" else what[1] if what else STILL): SMALL if what else STAYS for _, answers, _ in rounds for _, line, before, what, can in answers if can}
    rows = [(*row, which) for row, which in rows.items()]
    own = [(at, what) for at, what in was if what[0] != "light"]
    for at, what in random.Random(1).sample(own, min(20, len(own))):
        near = min(events, key=lambda one: abs(one[0] - at))
        rows.append((f"{turned(near[2][1])} {seen(near[2][1])}", lately([one for one in was if one[0] < at], at), " ".join(what) if what[0] == "look" else what[1], OWN))
    random.Random(13470).shuffle(rows)
    lines = {path.stem: re.search(r'"""(.*?)(?:\n|""")', path.read_text(encoding="utf-8")) for path in (N.M.LAMP.parents[2] / "acts/acts").glob("*.py")}
    shows = lambda name: f"{name}: {NAMES.get(name) or (lines[name][1] if lines.get(name) else 'turns its head there')}"  # noqa: E731
    folder = pathlib.Path(folder)
    folder.mkdir(mode=0o700, parents=True, exist_ok=True)
    for file, head, each in (("sheet.csv", HEAD, [(at, line, before, shows(name), "") for at, (line, before, name, _) in enumerate(rows)]), ("key.csv", ("row", "chosen by"), [(at, row[3]) for at, row in enumerate(rows)])):
        with open(folder / file, "w", newline="", encoding="utf-8") as out:
            csv.writer(out).writerows([head, *each])
    print(f"The sheet: {len(rows)} rows, for two readers who each get a copy, and not the key.")


# From which minute of it, ten each: the first third, and the one in which most happens (Quiet 2's moments lie there).
STRETCHES = ((5, 15), (24, 34))
ASKED = """A small robot lamp stands on a desk where somebody works. Below are two stretches of ten minutes, each three times, by three different lamps: what the lamp sees there, and what it does.
For each of the six: does this lamp seem ALIVE, FIDGETY or SWITCHED OFF to you? One word, and a few words on why. Whoever worked at that desk: which of the three would they rather have beside them?
"""


def shown(what, lines):
    name = " ".join(what) if what[0] == "look" else what[1]
    return f"{name}: {NAMES.get(name) or lines.get(name) or 'turns its head or its light there'}"


def minutes(rounds, was, events, began_s, folder):
    """Ten minutes in a row, by each of the three."""
    lines = {path.stem: found[1] for path in (N.M.LAMP.parents[2] / "acts/acts").glob("*.py") if (found := re.search(r'"""(.*?)(?:\n|""")', path.read_text(encoding="utf-8")))}
    lamps = [("S+B", was), *((f"round {n}", did) for n, (did, *_) in enumerate(rounds, 1))]
    out, key = [ASKED], [("stretch", "lamp", "which")]
    for n, (since, until) in enumerate(STRETCHES, 1):
        order = random.Random(n).sample(lamps, len(lamps))
        within = lambda at: 60 * since <= at - began_s < 60 * until  # noqa: E731
        for letter, (name, did) in zip("ABC", order):
            key.append((n, letter, name))
            out.append(f"\n=== Stretch {n}, lamp {letter} ===")
            rows, before = [], None
            for at, _, (_, messages, _) in events:
                line, who = seen(messages), turned(messages)
                if within(at) and (line != "nothing new" or who != before):
                    rows.append((at, 0, f"it sees: {line}" + (f" ({who})" if who != before else "")))
                    before = who
            rows += [(at, 1, f"        it does: {shown(what, lines)}") for at, what in did if within(at)]
            out += [f"{int(at - began_s) // 60:02}:{int(at - began_s) % 60:02} {text}" for at, _, text in sorted(rows)]
    folder = pathlib.Path(folder)
    (folder / "minutes.txt").write_text("\n".join(out) + "\n", encoding="utf-8")
    with open(folder / "minutes-key.csv", "w", newline="", encoding="utf-8") as file:
        csv.writer(file).writerows(key)


def verdict(rounds, was, events, until):
    since = events[0][0]
    hours = (until - since) / 3_600
    mean = lambda of: sum(map(of, rounds)) / len(rounds)  # noqa: E731
    was = [one for one in was if since <= one[0] < until]
    answers = [one for _, each, _ in rounds for one in each]
    thinks = sum(event[1] for event in events)
    print(f"It thinks {thinks} times; of {len(events) - thinks} finds that wait it is asked the small question at {len(answers) / len(rounds):.0f}, {len(answers) / len(rounds) / hours:.0f} an hour.\n\n| | S+B as it was | fewer thoughts, and the small question |\n|---|---:|---:|")
    different, longest = mean(lambda one: N.no_repeats(one[0], hours)), mean(lambda one: D.longest(one[0], since, until))
    moves = lambda did: sum(what[0] != "light" for _, what in did) / hours  # noqa: E731
    in_all, then = mean(lambda one: moves(one[0])), moves(was)
    print(f"| different things an hour | {N.no_repeats(was, hours):.1f} | **{different:.1f}** |\n| longest with nothing of its own, minutes | {D.longest(was, since, until):.1f} | **{longest:.1f}** |\n| acts and looks an hour, repeats too | {then:.1f} | {in_all:.1f} |")
    each = {}
    for *_, what, can in answers:
        name = "not to be read" if not can else " ".join(what) if what else STILL
        each[name] = each.get(name, 0) + 1
    print("\nThe rounds: " + " · ".join(f"{N.no_repeats(did, hours):.1f} an hour, {D.longest(did, since, until):.1f} min" for did, *_ in rounds) + f".\nChosen, of {len(answers)}: " + ", ".join(f"{name} {n}" for name, n in sorted(each.items(), key=lambda one: -one[1])) + ".")
    held = {"different things": different >= D.AN_HOUR, "no long stretch": longest <= D.LONGEST, "sits still more": 2 * in_all <= then, "can be read": 20 * sum(can for *_, can in answers) >= 19 * len(answers)}
    whole = bool(answers) and thinks >= D.FEW and all(20 * lost <= len(events) for *_, lost in rounds)
    print("\n" + " · ".join(f"{what}: {'HELD' if ok else 'MISSED'}" for what, ok in held.items()) + f"\n\n**{'no verdict, too few' if not whole else 'HELD, and now the readers' if all(held.values()) else 'MISSED'}**")
    return whole and all(held.values())


def read(key, sheets):
    which = {row[0]: row[1] for row in key[1:]}
    answers = [{row[0]: row[4].strip().lower() for row in one[1:]} for one in sheets]
    if any(set(one) != set(which) or set(one.values()) - {"yes", "no"} for one in answers):
        print("A sheet has rows missing, or an answer that is neither yes nor no.")
        return None
    good = {}
    for name in (SMALL, STAYS, OWN):
        its = [[one[row] for one in answers] for row, by in which.items() if by == name]
        good[name] = sum(pair == ["yes", "yes"] for pair in its), len(its)
        print(f"{name}: both yes {good[name][0]} of {len(its)}, both no {sum(pair == ['no', 'no'] for pair in its)}")
    right, of = good[SMALL]
    held = of > 0 and 5 * right >= 4 * of
    print(f"\n**{'HELD' if held else 'MISSED'}**")
    return held


def test():
    import tempfile
    lines = {path.stem for path in (N.M.LAMP.parents[2] / "acts/acts").glob("*.py")}
    assert len(NAMES) == 11 and list(NAMES)[0] == STILL and set(N.SMALL) <= lines & set(NAMES)
    for name in N.SMALL:
        assert NAMES[name] in (N.M.LAMP.parents[2] / f"acts/acts/{name}.py").read_text(encoding="utf-8"), f"{name} is told as the lamp tells it"
    assert chosen("look_lazily\n") == (("act", "look_lazily"), True) and chosen("- small stretch.") == (("act", "small_stretch"), True) and chosen("look left") == (None, False) and chosen("stay_as_you_are: Sits") == (None, True)
    assert chosen("None.") == (None, True) and chosen("sing") == (None, False) == chosen("") and chosen("look at them") == (None, False)
    assert chosen("look_over_desk: Leans down to the desk, tips") == (("act", "look_over_desk"), True) and chosen("look up idly") == (("act", "look_up_idly"), True) and chosen("look up: Turns its head up") == (None, False) and chosen("none, I lie still") == (None, True)
    assert shape("") == "empty" and shape("turns its head") == "turns its head" and shape("Maria sings") == "2 words, not all the page's"
    assert lately([(0, ("act", "nod")), (500, ("look", "left")), (1_000, ("act", "bob"))], 1_010) == "look left, 8 min ago; bob, 1 min ago" and lately([], 5) == "nothing"
    page = (N.M.LAMP / "thought/record.md").read_text(encoding="utf-8")
    system = [{"role": "system", "content": page}]
    recorded = [{"at": 28.0 * n, "long": 1.3, "again_min": 10} for n in range(80)]
    film = {"seconds": 2_280, "thoughts": recorded, "finds": [{"at": 10.0 * n, "kind": "doing", "began": n % 3 == 0} for n in range(228)]}
    some = [(1_000 + one["at"], system + [{"role": "user", "content": f'You have the time to yourself: they are busy.\nyou looked where you had looked 9 s before, and this is different there now: "they type {n}"'}], f"actions:\n- act: nod{n % 11}") for n, one in enumerate(recorded)]
    events = plan(film, some, 1_000)
    assert 18 <= sum(one[1] for one in events) <= 32 and 100 <= sum(not one[1] for one in events) <= 160 and events == sorted(events, key=lambda one: one[0]), (sum(one[1] for one in events), len(events))
    was = [(at, what) for at, _, text in some for what in N.at_once(text)]
    small = list(NAMES)[1:]

    def lamp(every=1, only=None, bad=0, acts=True):
        n = {"n": 0, "thought": 0, "told": []}

        def ask(messages, heat, most):
            if messages[0]["content"] != PAGE:
                n["thought"] += 1
                return 1.0, "the mood: curious, small\nactions:\n" + (f"- act: lean{n['thought'] % 7}" if acts and n["thought"] % 3 == 0 else "- act: none")
            n["n"] += 1
            n["told"].append(messages[1]["content"])
            return 1.0, "sing" if n["n"] <= bad else only or (small[n["n"] // every % len(small)] if n["n"] % every == 0 else STILL)
        ask.told = n["told"]
        return ask
    run = lambda **how: verdict([a_round(events, lamp(**how)) for _ in range(2)], was, events, 3_280)  # noqa: E731
    one = lamp()
    did, answers, _ = a_round(events, one)
    assert one.told[0].startswith("You feel: curious, small\nYou have the time to yourself: they are busy.\nYou have just seen: \"they type ") and "min ago" in one.told[1] and len(answers) == len(one.told)
    assert run() and not run(every=9) and not run(only="look_lazily") and not run(bad=5)
    begun = [at for at, thinks, _ in events if thinks]
    for since, until in zip(begun, [*begun[1:], 9_999]):
        assert sum(since <= at < until and what[0] != "light" for at, what in did) <= 1, "one thing of its own between two thoughts"
    with_it = two_facts([{"role": "system", "content": page + (N.M.LAMP / "thought/steps.md").read_text(encoding="utf-8")}, {"role": "user", "content": T.SAID + "\n"}], 130_000_000)
    assert turned(with_it) == "Somebody's face is turned your way. Nobody has said anything to you for at least 2 min." and all(now in with_it[0]["content"] for _, now in T.PAGES)
    assert not verdict([a_round(events[:20], lamp()) for _ in range(2)], was, events[:20], 3_280), "too few"
    with tempfile.TemporaryDirectory() as folder:
        sheet([(did, answers, 0)], was, events, folder)
        minutes([(did, answers, 0)] * 2, was, events, 1_000, folder)
        told = (pathlib.Path(folder) / "minutes.txt").read_text(encoding="utf-8")
        assert told.count("=== Stretch") == 6 and "S+B" not in told and not re.search(r"round \d", told) and any(f"it does: {name}: {line}" in told for name, line in NAMES.items()) and told.count("they are busy.") == 6
        which = list(csv.reader(open(pathlib.Path(folder) / "minutes-key.csv", encoding="utf-8", newline="")))[1:]
        assert all({row[2] for row in which if row[0] == n} == {"S+B", "round 1", "round 2"} for n in "12")
        key, blank = (list(csv.reader(open(pathlib.Path(folder) / name, encoding="utf-8", newline=""))) for name in ("key.csv", "sheet.csv"))
    assert sum(row[1] == OWN for row in key) == 20 and sum(row[1] == SMALL for row in key) > 9 and not any(OWN in cell or SMALL in cell for row in blank for cell in row)
    fill = lambda noes: [blank[0]] + [[*row[:4], "no" if sum(k[1] == SMALL for k in key[1:at + 2]) <= noes and key[at + 1][1] == SMALL else "yes"] for at, row in enumerate(blank[1:])]  # noqa: E731
    some = sum(row[1] == SMALL for row in key)
    assert read(key, [fill(0), fill(some // 5)]) and not read(key, [fill(0), fill(some // 5 + 1)]) and read(key, [blank, fill(0)]) is None
    print("test: green")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("--desk", nargs=3, metavar=("RECORD", "SINCE", "UNTIL"))
    for name in ("began", "events", "sheet"):
        given.add_argument(f"--{name}")
    given.add_argument("--read", nargs=3, metavar=("KEY", "SHEET", "SHEET"))
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.read:
        key, *sheets = (list(csv.reader(open(path, encoding="utf-8", newline=""))) for path in given.read)
        return read(key, sheets)
    film, thoughts, began_s = D.given_by(given)
    until = began_s + film["seconds"]
    fit = [one for one in thoughts if D.fits(one[1])]
    events = [(at_s, thinks, (one[0], two_facts(one[1], int(1_000_000 * max(60, at_s - began_s))), one[2])) for at_s, thinks, one in plan(film, fit, began_s)]
    asked = [one for one in events if not one[1]]
    with_line = sum(bool(FOUND.search(one[2][1][-1]["content"])) for one in asked)
    off = sorted(abs(one[0] - one[2][0]) for one in asked)
    print(f"{len(fit)} thoughts of the record can be asked. It thinks {len(events) - len(asked)} times and is asked the small question {len(asked)} times, in {with_line} of them with a look's own line; the recorded thought lies {off[len(off) // 2]:.0f} s off in the middle, {off[-1]:.0f} at most.\n")
    if given.check:
        return None
    with concurrent.futures.ThreadPoolExecutor(2) as two:
        rounds = list(two.map(lambda _: a_round(events, W.call), range(2)))
    was = [(at, what) for at, _, text in thoughts for what in N.at_once(text)]
    verdict(rounds, was, events, until)
    if given.sheet:
        sheet(rounds, [one for one in was if events[0][0] <= one[0] < until], events, given.sheet)
        minutes(rounds, was, events, began_s, given.sheet)
    return None


if __name__ == "__main__":
    main()
