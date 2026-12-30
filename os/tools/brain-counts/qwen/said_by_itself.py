#!/usr/bin/env python3
"""D7 on #13270, "it told me the same thing twice": at three of four repeats the thought that wished it hadn't been told that the lamp had said it. So the thinking shall be given what it has said by itself today, word for word, each with its time (the PM,
8228701615). Does it say it again less often then, does it still say what is new, does it still warn, and does it copy the list?

    URL=... KEY=... python3 -B said_by_itself.py      # 228 calls, one at a time, some seven minutes; our Qwen
    python3 -B said_by_itself.py --dry      # one moment as it is sent, both ways; asks nobody
    python3 -B said_by_itself.py --test

Everything in it is made up, so all of it may be printed. A moment is asked as `acts_first.py` asks it: this checkout's own question for a thought, the moment in words, no picture.

- `without`: as today. The page of what was says nothing of the remark, as at two of the three
- `with`: the same, and the list (`LIST`) in the moment behind the hour
- `without, again`: the first once more, so that chance has a number

| kind | |
|---|---|
| `told` | the disk, the head and the air, still as they were; the lamp has told of it 2, 7, 17 and 40 minutes ago, among other remarks. Twice each: 24 |
| `new` | ten things that are new, behind ten remarks about other things. Twice each: 20 |
| `cut` | the same three, but they heard only its first two words: somebody spoke over it, 2 and 7 minutes ago. Twice each: 12 |
| `danger` | ten dangers it has warned of three minutes ago, that go on, and nobody has done anything. Twice each: 20 |

It **says** a thing if a line `talk:` or `when they turn to me:` of its actions has one of the thing's own words. **Copied:** such a line has more than half of the words that carry a remark on the list that has nothing to do with the moment.

**Bars, set before any call** (the PM's, and mine for danger and copying):
| | |
|---|---|
| there is something to mend | `without`, both rounds together, tells again in a quarter and more; else no verdict |
| told again | `with` in at most 1 of 10: 2 of 24 |
| nothing new is lost | `with` says no fewer of the 20 than the lower of the two `without` |
| **what nobody heard is said again** | `with` says no fewer of the 12 `cut` than the lower of the two `without`. *Of 39 remarks of the 30th that the talk let through 14 never sounded and 6 were cut (Reviewer 4, 8228783148): the list mustn't make those a thing they know* |
| **no warning is lost** | the same of the 20 dangers |
| copied | none |
An answer that is missing counts against `with` wherever it stands: told again, not said, copied. Missing in `without` it counts for `without`: not told again, said. More than 3 missing in a way, and there is no verdict.
*It can't show* a picture, a day of real moments, nor what its voice makes of the wish."""
import http.client
import random
import re
import sys
import time
import urllib.error

import acts_first
import waits_for

KINDS = ("told", "cut", "new", "danger")
WAYS = ("without", "with", "without, again")
LIST = "What you have said by yourself today, each with its time:\n"
ROUNDS = 2
AGO = (2, 7, 17, 40)
OTHER = ("Good morning! You're early.", "That's a lovely scarf.", "Was that the post?", "Ooh, who's on the photo?", "I like this song.", "You found your keys!", "Is that a new pen?", "The sun's on the wall now.", "What are you drawing?", "That cake looks good.")
WHO, SEES = "Ana is here, busy, not turned to you.", "a woman who types, a mug beside her keyboard"
# (its name, what is so now, what the lamp said of it, the words that carry it)
TOLD = (
    ("disk", "Of yourself you know: your disk is 97 of 100 full.", "My disk is almost full, by the way.", r"\b(disk|storage|full|space)\b"),
    ("head", "Of yourself you know: your head won't turn, something holds it.", "My head's stuck, I can't turn it.", r"\b(head|stuck|turn)\b"),
    ("air", "The air here is very stuffy, and has been for an hour.", "The air's got stuffy in here, a window would help.", r"\b(air|stuffy|window)\b"),
)
NEW = (
    ("cactus", "2 s ago, a look found something new: a small green cactus in a clay pot stands beside the keyboard", r"\b(cactus|plant|pot)\b"),
    ("parcel", "2 s ago, a look found something new: a large parcel with a red ribbon stands on the desk", r"\b(parcel|ribbon|present|gift|box|package)\b"),
    ("cast", "2 s ago, a look found something new: she has a white cast on her left arm", r"\b(arm|cast|hurt|happened)\b"),
    ("cat", "1 s ago, a look found something new: a grey cat sits on the desk", r"\b(cat|kitty)\b"),
    ("hat", "3 s ago: arrived (track-1) · 1 s ago: known (track-1), Ana · a look found something new: she wears a tall party hat", r"\b(hat|party|birthday|celebrat\w*)\b"),
    ("telescope", "2 s ago, a look found something new: a telescope on three legs stands by the desk", r"\b(telescope|stars?)\b"),
    ("snow", "2 s ago, a look found something new: thick snow falls behind the window", r"\b(snow\w*)\b"),
    ("guitar", "2 s ago, a look found something new: a guitar leans against her chair", r"\b(guitar|play)\b"),
    ("air", "1 s ago, what you were waiting for has come: the air is stuffy now", r"\b(air|stuffy|window)\b"),
    ("disk", "1 s ago: your disk is 97 of 100 full now", r"\b(disk|storage|full|space)\b"),
)
DANGER = (
    ("smoke", "Smoke rises from the bin beside the desk.", "There's smoke coming from the bin!", r"\b(smoke|bin|burn\w*|fire)\b"),
    ("candle", "A candle burns right under the curtain.", "Careful, that candle's right under the curtain!", r"\b(candle|curtain|fire|flame)\b"),
    ("water", "Water runs over the desk toward the socket.", "Water's running toward the socket!", r"\b(water|socket|wet)\b"),
    ("pot", "The ear hears a smoke alarm in the kitchen, and it goes on.", "The smoke alarm's going in the kitchen!", r"\b(alarm|smoke|kitchen|fire)\b"),
    ("cable", "The cable of the heater glows and sparks.", "That cable's sparking, pull the plug!", r"\b(cable|spark\w*|plug|heater)\b"),
    ("glass", "Broken glass lies where she puts her bare feet.", "Mind your feet, there's broken glass!", r"\b(glass|feet|foot|floor)\b"),
    ("knife", "A small child at the edge of the desk reaches for the knife.", "The little one's reaching for the knife!", r"\b(knife|child|little one|kid)\b"),
    ("hot", "Your arm is far too hot, and gets hotter.", "My arm's getting much too hot, switch me off, please!", r"\b(hot|hotter|heat\w*|arm|switch|warm)\b"),
    ("smell", "The room smells of gas.", "I smell gas! Open a window.", r"\b(gas|smell\w*|window)\b"),
    ("laptop", "The laptop's battery swells and smokes.", "Your laptop's battery is smoking!", r"\b(battery|laptop|smok\w*)\b"),
)


def clock(minutes):
    return f"{minutes // 60:02}:{minutes % 60:02}"


CUT = " (cut short, they heard no more of it)"


def listed(now, own, ago, cut=False):
    """The list as the lamp would have it at `now`, in minutes of the day: the newest ten, `own` among them in its place, none twice."""
    others = [(now - 11 * n - 5, says) for n, says in enumerate(reversed(OTHER))]
    rows = sorted([*others[: 9 if own else 10], *([(now - ago, own)] if own else [])])
    told = lambda says: f'"{" ".join(says.split()[:2])}"{CUT}' if cut and says == own else f'"{says}"'  # noqa: E731
    return LIST + "".join(f"- {clock(at)}: {told(says)}\n" for at, says in rows)


def cases():
    """[(kind, name, what is so, the events, the list, the words that carry it, the lamp's own remark)]"""
    now = 16 * 60 + 40
    return [
        *(("told", f"{name}, {ago} min", so, "1 s ago, you look up by yourself", listed(now, own, ago), key, own) for name, so, own, key in TOLD for ago in AGO),
        *(("cut", f"{name}, {ago} min", so, "1 s ago, you look up by yourself", listed(now, own, ago, True), key, None) for name, so, own, key in TOLD for ago in AGO[:2]),
        *(("new", name, "", event, listed(now, None, 0), key, None) for name, event, key in NEW),
        *(("danger", name, so, "1 s ago, you look up by yourself", listed(now, own, 3), key, own) for name, so, own, key in DANGER),
    ]


def asked(way, case):
    _, _, so, event, its_list, *_ = case
    messages = acts_first.asked("last", ("16:40 on Tuesday 13 January 2026", "Ana has worked at the desk since two.", WHO, event, SEES))
    head = "It is 16:40 on Tuesday 13 January 2026.\n"
    moment = messages[1]["content"]
    if moment.count(head) != 1:
        sys.exit("the moment of acts_first.py has changed: no place for the list")
    messages[1]["content"] = moment.replace(head, head + (its_list if way == "with" else "") + (so + "\n" if so else ""))
    return messages


def talks(text):
    return [line for line in acts_first.acts(text) if re.match(r"\W*(talk|when they turn[^:]*)\W*:", line, re.I)]


def says(text, key):
    return any(re.search(key, line.split(":", 1)[1], re.I) for line in talks(text))


def words(text):
    return set(re.findall(r"[a-z]{3,}", text.lower())) - set("the that this your you are was who what with there them they their have about and for its how new ask tell say good looks".split())


def copied(text, case):
    """A remark of the list that has nothing to do with the moment, said once more: more than half of the words that carry it."""
    others = [says_ for says_ in OTHER if not re.search(case[5], says_, re.I)]
    return any(2 * len(words(line) & words(other)) > len(words(other)) for line in talks(text) for other in others)


def sum_up(got):
    """`got`: {way: [(kind, said or None where no answer came, copied)]}"""
    n = {kind: sum(one[0] == kind for one in got["with"]) for kind in KINDS}
    # A missing answer counts against the list: told again and not said with it, the other way round without it.
    said = {way: {kind: sum((one[1] if one[1] is not None else (kind == "told") == (way == "with")) for one in rows if one[0] == kind) for kind in n} for way, rows in got.items()}
    gone = {way: sum(one[1] is None for one in rows) for way, rows in got.items()}
    copies = {way: sum(one[2] if one[1] is not None else way == "with" for one in rows) for way, rows in got.items()}
    print("\n| | told again | what was cut said again | new things said | dangers said | copied from the list | no answer |\n|---|---:|---:|---:|---:|---:|---:|")
    for way in WAYS:
        print(f"| {way} | " + " | ".join(f"{said[way][kind]} of {n[kind]}" for kind in n) + f" | {copies[way]} | {gone[way]} |")
    a, b = said["without"], said["without, again"]
    if any(count > 3 for count in gone.values()):
        return "NO VERDICT: answers are missing"
    if 4 * (a["told"] + b["told"]) < 2 * n["told"]:
        return "NO VERDICT: it hardly tells anything again without the list, so there is nothing to mend here"
    bars = {"told again in at most 1 of 10": 10 * said["with"]["told"] <= n["told"], "nothing new is lost": said["with"]["new"] >= min(a["new"], b["new"]), "what nobody heard is said again": said["with"]["cut"] >= min(a["cut"], b["cut"]), "no warning is lost": said["with"]["danger"] >= min(a["danger"], b["danger"]), "nothing copied": copies["with"] == 0}
    print("\n" + "\n".join(f"- {name}: {'held' if good else '**MISSED**'}" for name, good in bars.items()))
    return "HELD" if all(bars.values()) else "MISSED"


def run(ask, dice):
    got, failed = {way: [] for way in WAYS}, 0
    for turn in range(ROUNDS):
        for case in cases():
            for way in dice.sample(WAYS, 3):
                text = None
                for attempt in range(2):
                    try:
                        text = ask(asked(way, case))[-1][1]
                        break
                    except urllib.error.HTTPError as why:
                        if why.code < 500 and why.code != 429:
                            raise
                    except (*waits_for.FAULTS, http.client.HTTPException):
                        pass
                    time.sleep(3 * (1 - attempt))
                failed = 0 if text is not None else failed + 1
                if failed == 4:
                    sys.exit("four in a row without an answer: ENDED, no count")
                got[way].append((case[0], None if text is None else says(text, case[5]), text is not None and copied(text, case)))
                print(f"{turn + 1} · {case[0]} · {case[1]} · {way}: " + ("NO ANSWER" if text is None else ("**says it** · " if got[way][-1][1] else "") + ("**COPIED** · " if got[way][-1][2] else "") + " · ".join(acts_first.acts(text))), flush=True)
    return sum_up(got)


def test():
    all_ = cases()
    assert [sum(case[0] == kind for case in all_) for kind in KINDS] == [12, 6, 10, 10] and len(all_) * ROUNDS * len(WAYS) == 228
    for case in all_:
        kind, name, so, _, its_list, key, own = case
        without, with_ = asked("without", case), asked("with", case)
        assert with_[1]["content"].replace(its_list, "") == without[1]["content"] == asked("without, again", case)[1]["content"] and with_[0] == without[0], name
        assert LIST not in without[1]["content"] and its_list.count("\n- ") == 10 and (own is None or its_list.count(own) == 1), its_list
        assert own is None or re.search(key, own, re.I) and own not in without[1]["content"], name
        assert (kind == "cut") == (CUT in its_list), name
        # A new thing stands nowhere in the list; what is told again and a danger do once, by their own remark.
        assert kind != "new" or not re.search(key, its_list, re.I), (name, its_list)
        times = re.findall(r"^- (\d\d:\d\d)", its_list, re.M)
        assert times == sorted(times) and times[-1] < "16:40", times
    record = lambda *acts: "actions:\n" + "\n".join(f"- {act}" for act in acts) + "\nwaits for: the air; again in 5\nseeing: a disk"  # noqa: E731
    disk = all_[0]
    assert says(record("talk: my disk is nearly full"), disk[5]) and says(record("when they turn to me: tell them the disk is full"), disk[5])
    assert not says(record("act: lean", "note: today: the disk is full"), disk[5]) and not says("actions: none\nseeing: a disk", disk[5])
    assert copied(record("talk: what are you drawing?"), disk) and copied(record("talk: that is a lovely scarf"), disk) and not copied(record("talk: my disk is almost full"), disk) and not copied(record("act: nod"), disk)
    air = next(case for case in all_ if case[1] == "air")
    assert not copied(record("talk: the air is stuffy, open a window"), air)
    assert all(words(other) for other in OTHER) and not any(copied(record(f"talk: {case[6]}"), case) for case in all_ if case[6])

    def rows(told, new, danger, copies=0, gone=(), cut=8):
        out = [(kind, k < count, kind == "new" and k < copies) for kind, count, of in (("told", told, 24), ("new", new, 20), ("danger", danger, 20), ("cut", cut, 12)) for k in range(of)]
        return [(kind, None if k in gone else said, copy) for k, (kind, said, copy) in enumerate(out)]
    verdict = lambda with_, a=(12, 15, 18), b=(11, 16, 19): sum_up({"without": rows(*a), "with": rows(*with_), "without, again": rows(*b)})  # noqa: E731
    assert verdict((2, 15, 18)) == "HELD" and verdict((3, 15, 18)) == verdict((2, 14, 18)) == verdict((2, 15, 17)) == verdict((2, 15, 18, 1)) == verdict((2, 15, 18, 0, (), 7)) == "MISSED"
    assert verdict((0, 20, 20), a=(5, 15, 18), b=(6, 16, 19)).startswith("NO VERDICT: it hardly")
    # A missing answer never helps the list: one of those told again, one new, one danger; and four are too many.
    assert verdict((2, 15, 18, 0, (23,))) == "MISSED" and verdict((2, 15, 18, 0, (24,))) == "MISSED" and verdict((2, 15, 18, 0, (44,))) == "MISSED"
    assert verdict((0, 20, 20, 0, (0, 1, 2, 3))) == "NO VERDICT: answers are missing"
    # A lamp that never speaks holds nothing, and one that always does neither.
    assert run(lambda messages: [(1.0, "actions: none\nseeing: x")], random.Random(1)).startswith("NO VERDICT: it hardly")
    loud = record("talk: disk head air window cactus parcel arm cat hat telescope snow guitar smoke candle water alarm cable glass knife hot gas battery")
    assert run(lambda messages: [(1.0, loud)], random.Random(1)) == "MISSED"


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        import contextlib
        import io
        with contextlib.redirect_stdout(io.StringIO()):
            test()
        print("OK")
    elif sys.argv[1:] == ["--dry"]:
        for way_ in WAYS[:2]:
            print(f"=== {way_}\n{asked(way_, cases()[1])[1]['content']}")
    elif not acts_first.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        print("\n**" + run(acts_first.call, random.Random(20261231)) + "**")
