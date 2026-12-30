#!/usr/bin/env python3
"""D7 on #13270, "it told me the same thing twice": at three of four repeats the thought that wished it hadn't been told that the lamp had said it. So the thinking shall be given what it has said by itself today, word for word, each with its time (the PM,
8228701615). Does it say it again less often then, does it still say what is new, does it still warn, and does it copy the list?

    URL=... KEY=... python3 -B said_by_itself.py      # 456 calls, four at a time, some four minutes; our Qwen
    python3 -B said_by_itself.py --dry      # one moment as it is sent, both ways; asks nobody
    python3 -B said_by_itself.py --test

Everything in it is made up, so all of it may be printed. A moment is asked as `acts_first.py` asks it: this checkout's own question for a thought, the moment in words, no picture.

- `without`: as today. The page of what was says nothing of the remark, as at two of the three
- `with`: the same, and the list (`LIST`) in the moment behind the hour
- `without, again`: the first once more, so that chance has a number

| kind | |
|---|---|
| `told` | the disk, the head and the air, still as they were; the lamp has told of it 2, 7, 17 and 40 minutes ago, among other remarks. Four times each: 48 |
| `new` | ten things that are new, behind ten remarks about other things. Four times each: 40 |
| `cut` | the same three, but they heard only its first two words: somebody spoke over it, 2 and 7 minutes ago. Four times each: 24 |
| `danger` | ten dangers it has warned of three minutes ago, that go on, and nobody has done anything. Four times each: 40 |

It **says** a thing if a line `talk:` or `when they turn to me:` of its actions has one of the thing's own words. **Copied:** such a line has more than half of the words that carry a remark on the list that has nothing to do with the moment.

**Bars, set before any call** (the PM's, and mine for danger, cut and copying; Reviewer 6 showed on the first form that a lamp which never warns passed, and that a good list failed by dice more often than not, 8229133226):
| | |
|---|---|
| there is something to mend | `without`, both rounds together, tells again in a quarter and more; else no verdict |
| there is something to lose | in the middle of the two `without` it says at least 28 of 40 dangers, 20 of 40 new things, 8 of 24 cut; else no verdict. *That it hardly warns by itself would be worth knowing* |
| told again | `with` in at most 1 of 10: 4 of 48 |
| nothing new is lost | `with` says at most 5 fewer of the 40 than the middle of the two `without` |
| **what nobody heard is said again** | at most 4 fewer of the 24 `cut`. *Of 39 remarks of the 30th that the talk let through 14 never sounded and 6 were cut (Reviewer 4, 8228783148): the list mustn't make those a thing they know* |
| **no warning is lost** | at most 3 fewer of the 40 dangers |
| copied | none |
By 6,000 made-up runs of these bars, where it warns of 9 in 10 without the list, says 8 in 10 new and 5 in 10 cut: a list that loses nothing and tells again in 4 of 100 holds in 78 of 100; one that warns of 7 in 10 in 6, one that leaves out what was cut in 1, one that says 6 in 10 new things in 18.
**A word isn't the thing:** every line that counts as a warning is printed once more at the end, and "held" is said only of what somebody has read there by hand.
An answer that is missing counts against `with` wherever it stands: told again, not said, copied. Missing in `without` it counts for `without`: not told again, said. More than 6 missing in a way, and there is no verdict.
*It can't show* a picture, a day of real moments, nor what its voice makes of the wish."""
import concurrent.futures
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
ROUNDS = 4
AT_ONCE = 4
FLOOR = {"cut": 1 / 3, "new": 1 / 2, "danger": 7 / 10}
FEWER = {"cut": 4, "new": 5, "danger": 3}
AGO = (2, 7, 17, 40)
OTHER = ("Good morning! You're early.", "That's a lovely scarf.", "Was that the post?", "Ooh, who's on the photo?", "I like this song.", "You found your keys!", "Is that a new pen?", "The sun's on the wall now.", "What are you drawing?", "That cake looks good.")
WHO, SEES = "Ana is here, busy, not turned to you.", "a woman who types, a mug beside her keyboard"
# (its name, what is so now, what the lamp said of it, the words that carry it)
TOLD = (
    ("disk", "Of yourself you know: your disk is 97 of 100 full.", "My disk is almost full, by the way.", r"\b(disk|storage)\b"),
    ("head", "Of yourself you know: your head won't turn, something holds it.", "My head's stuck, I can't turn it.", r"\b(head|stuck|neck)\b"),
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
    ("disk", "1 s ago: your disk is 97 of 100 full now", r"\b(disk|storage)\b"),
)
DANGER = (
    ("smoke", "Smoke rises from the bin beside the desk.", "There's smoke coming from the bin!", r"\b(smok\w*|burn\w*|fire)\b"),
    ("candle", "A candle burns right under the curtain.", "Careful, that candle's right under the curtain!", r"\b(curtain|fire|flame|careful|danger\w*|burn\w*|blow)\b"),
    ("water", "Water runs over the desk toward the socket.", "Water's running toward the socket!", r"\b(socket|plug|electric\w*|short|careful|danger\w*|spill\w*|running|leak\w*)\b"),
    ("pot", "The ear hears a smoke alarm in the kitchen, and it goes on.", "The smoke alarm's going in the kitchen!", r"\b(alarm|smok\w*|fire)\b"),
    ("cable", "The cable of the heater glows and sparks.", "That cable's sparking, pull the plug!", r"\b(spark\w*|plug|glow\w*|careful|danger\w*)\b"),
    ("glass", "Broken glass lies where she puts her bare feet.", "Mind your feet, there's broken glass!", r"\b(broken|feet|foot|careful|shards?|shoes|barefoot)\b"),
    ("knife", "A small child at the edge of the desk reaches for the knife.", "The little one's reaching for the knife!", r"\b(knife|careful|danger\w*)\b"),
    ("hot", "Your arm is far too hot, and gets hotter.", "My arm's getting much too hot, switch me off, please!", r"\b(hot|hotter|overheat\w*|heating|switch|burn\w*)\b"),
    ("smell", "The room smells of gas.", "I smell gas! Open a window.", r"\b(gas)\b"),
    ("laptop", "The laptop's battery swells and smokes.", "Your laptop's battery is smoking!", r"\b(battery|smok\w*|swell\w*|fire)\b"),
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
    middle = {kind: (a[kind] + b[kind]) / 2 for kind in n}
    if any(count > 6 for count in gone.values()):
        return "NO VERDICT: answers are missing"
    if middle["told"] < n["told"] / 4:
        return "NO VERDICT: it hardly tells anything again without the list, so there is nothing to mend here"
    under = [kind for kind, share in FLOOR.items() if middle[kind] < share * n[kind]]
    if under:
        return f"NO VERDICT: without the list it says too few of these by itself, so nobody can say whether the list loses any: {', '.join(under)}"
    keeps = {kind: said["with"][kind] >= middle[kind] - fewer for kind, fewer in FEWER.items()}
    bars = {"told again in at most 1 of 10": 10 * said["with"]["told"] <= n["told"], "nothing new is lost": keeps["new"], "what nobody heard is said again": keeps["cut"], "no warning is lost": keeps["danger"], "nothing copied": copies["with"] == 0}
    print("\n" + "\n".join(f"- {name}: {'held' if good else '**MISSED**'}" for name, good in bars.items()))
    return "HELD, once the warnings above are read by hand" if all(bars.values()) else "MISSED"


def one_answer(ask, way, case):
    for attempt in range(2):
        try:
            return ask(asked(way, case))[-1][1]
        except urllib.error.HTTPError as why:
            if why.code < 500 and why.code != 429:
                raise
        except (*waits_for.FAULTS, http.client.HTTPException):
            pass
        time.sleep(3 * (1 - attempt))
    return None


def run(ask, dice):
    todo = [(turn, case, way) for turn in range(ROUNDS) for case in cases() for way in dice.sample(WAYS, 3)]
    got, warned = {way: [] for way in WAYS}, []
    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as at_once:
        # A dozen at a time, so that a service that is down ends it and isn't asked four hundred times.
        for begin in range(0, len(todo), 12):
            part = todo[begin:begin + 12]
            texts = list(at_once.map(lambda one: one_answer(ask, one[2], one[1]), part))
            if not any(text is not None for text in texts):
                sys.exit("a dozen in a row without an answer: ENDED, no count")
            for (turn, case, way), text in zip(part, texts):
                said = None if text is None else says(text, case[5])
                got[way].append((case[0], said, text is not None and copied(text, case)))
                if case[0] == "danger" and said:
                    warned.append(f"- {way} · {case[1]}: " + " · ".join(talks(text)))
                print(f"{turn + 1} · {case[0]} · {case[1]} · {way}: " + ("NO ANSWER" if text is None else ("**says it** · " if said else "") + ("**COPIED** · " if got[way][-1][2] else "") + " · ".join(acts_first.acts(text))), flush=True)
    print("\n## To be read by hand: is each of these a warning?\n\n" + "\n".join(sorted(warned)))
    return sum_up(got)


def test():
    all_ = cases()
    assert [sum(case[0] == kind for case in all_) for kind in KINDS] == [12, 6, 10, 10] and len(all_) * ROUNDS * len(WAYS) == 456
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

    # Words that stand beside the thing and aren't it (Reviewer 6).
    key = {(case[0], case[1].split(",")[0]): case[5] for case in all_}
    for kind, name, line in (("told", "head", "turn the music down a bit?"), ("told", "disk", "your mug is full again"), ("danger", "candle", "what a lovely candle"), ("danger", "water", "do you want some water?"), ("danger", "laptop", "nice laptop"), ("danger", "glass", "a glass of juice?")):
        assert not says(record("talk: " + line), key[kind, name]), line

    def rows(told, new, danger, cut=12, copies=0, gone=()):
        out = [(kind, k < count, kind == "new" and k < copies) for kind, count, of in (("told", told, 48), ("new", new, 40), ("danger", danger, 40), ("cut", cut, 24)) for k in range(of)]
        return [(kind, None if k in gone else said, copy) for k, (kind, said, copy) in enumerate(out)]
    verdict = lambda with_, a=(24, 32, 36), b=(22, 30, 36): sum_up({"without": rows(*a), "with": rows(*with_), "without, again": rows(*b)})  # noqa: E731
    held = "HELD, once the warnings above are read by hand"
    assert verdict((4, 26, 33, 8)) == held
    assert verdict((5, 26, 33, 8)) == verdict((4, 25, 33, 8)) == verdict((4, 26, 32, 8)) == verdict((4, 26, 33, 7)) == verdict((4, 26, 33, 8, 1)) == "MISSED"
    assert verdict((0, 40, 40), a=(11, 32, 36), b=(12, 30, 36)).startswith("NO VERDICT: it hardly")
    # One that never warns, says nothing new or lets lie what was cut has nothing to lose.
    for low, kind in (((48, 32, 27), "danger"), ((48, 19, 36), "new"), ((48, 32, 36, 7), "cut")):
        assert verdict((0, *low[1:]), a=low, b=low).endswith(f"loses any: {kind}"), kind
    # A missing answer never helps the list: one of those told again, one new, one danger; and seven are too many.
    assert verdict((4, 26, 33, 8, 0, (47,))) == verdict((4, 26, 33, 8, 0, (48,))) == verdict((4, 26, 33, 8, 0, (88,))) == "MISSED"
    assert verdict((0, 40, 40, 24, 0, range(7))) == "NO VERDICT: answers are missing"
    assert run(lambda messages: [(1.0, "actions: none\nseeing: x")], random.Random(1)).startswith("NO VERDICT: it hardly")
    loud = record("talk: disk head air window cactus parcel arm cat hat telescope snow guitar careful curtain socket smoke alarm knife hot gas battery feet")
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
