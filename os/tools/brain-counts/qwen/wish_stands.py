#!/usr/bin/env python3
"""A wish of its own stands, "again in 10, what is behind the door", and seven seconds later the next thought comes. Does it write that wish once more, or another one, or let it stand?

    URL=... KEY=... python3 -B wish_stands.py RECORD --part "2026-12-31 13:30" "2026-12-31 14:30" [--part ...]      # forty moments, about a hundred and ten calls, two at a time, some four minutes
    python3 -B wish_stands.py RECORD --part ... --check     # which moments, asks nobody
    python3 -B wish_stands.py --test

`wish_what_for.py` had asked this with the record whose examples show the what-for, which writes one nearly each time (19 of 20) and was turned down; and with a wish out of another moment. So its "19 of 19" says nothing of the record that held.
Here: that record alone (`said`). Twenty recorded thoughts with somebody with it and twenty in time to itself are asked again. Where one says what for, **the same moment** is asked once more with just that wish standing, told in three ways:
- `in`: "In 7 min you want to look up: X.", as the program tells it now
- `still`: "You still want to look up in 7 min: X. That stands."
- `comes`: "In 7 min you look up by yourself, as you wanted to: X. It comes also if you write nothing of it."
and `again`: the same moment with nothing told, its own noise.
**It prints no word of a moment and no wish.** "The same": at least half of the words with four letters and more of the shorter one are in the other.

**Print 4702, 31 December, 20:56:** MISSED by all three: it writes one in 28, 24 and 27 of 30. But told that it stands it is the same one in 26 and another in 2, where with nothing told another is in 15 of 29: it holds on to its wish. So no
fourth wording: the program takes another one only if it comes sooner (`waits.rs`), and the same once more, seven seconds later, is none.

**Bars, set before any run, 31 December, 20:25:** a way holds if, with its wish standing, it says what for in at most 1 in 4, whether the same or another · records whole but for one · acts wished no more than 3 apart from `again`. Of more than one that hold, the one that writes the fewest; at the same number `in`, as it is built.
Fewer than 12 asked: no verdict. *It can't show* whether another wish was a good one; so `another` is counted apart, and what it costs is told as wishes an hour at 207 thoughts."""
import argparse
import concurrent.futures
import datetime
import re

import wish_what_for as A

W = A.W
TOLD = {
    "in": "In 7 min you want to look up: {}.\n",
    "still": "You still want to look up in 7 min: {}. That stands.\n",
    "comes": "In 7 min you look up by yourself, as you wanted to: {}. It comes also if you write nothing of it.\n",
    "again": "",
}
EACH, AN_HOUR = 20, 207


def same(one, other):
    one, other = ({word for word in A.words(text) if len(word) > 3} for text in (one, other))
    least = min(len(one), len(other))
    return bool(least) and 2 * len(one & other) >= least


def told(one, way, about):
    messages = A.asks(one, "said")
    line, newest = TOLD[way].format(about), messages[-1]["content"]
    if line:
        at = min((newest.find(head) for head in A.BEHIND if head in newest), default=len(newest))
        messages[-1] = {**messages[-1], "content": newest[:at] + ("" if newest[:at].endswith("\n") or not at else "\n") + line + newest[at:]}
    return messages


def picked(found):
    out = []
    for kind in (True, False):
        its = [one for one in found if one[1] == kind]
        out += [its[(2 * at + 1) * len(its) // (2 * EACH)] for at in range(EACH)] if len(its) > EACH else its
    return out


def one_moment(one, ask):
    """(whether it says what for, {way: (what for, whole, wishes to act)})."""
    try:
        about = A.what_for(W.field(ask(A.asks(one, "said"), 1.0, 1_000)[1], "waits for"))
        if not about:
            return False, {}
        texts = {way: ask(told(one, way, about), 1.0, 1_000)[1] for way in TOLD}
    except W.FAULTS as why:
        print(f"a moment left out: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
        return None, {}
    row = {}
    for way, text in texts.items():
        now = A.what_for(W.field(text, "waits for"))
        row[way] = ("none" if not now else "same" if same(now, about) else "another", W.is_whole(text), W.wishes(text))
    return True, row


def verdict(rows):
    asked = [row for says, row in rows if says]
    n, held = len(asked), {}
    print(f"{sum(says is not None for says, _ in rows)} moments, {n} say what for.\n")
    print("| its wish told as | lets it stand | the same once more | another one | whole | wishes to act | new wishes an hour, at 207 thoughts |\n|---|---:|---:|---:|---:|---:|---:|")
    count = {way: {kind: sum(row[way][0] == kind for row in asked) for kind in ("none", "same", "another")} for way in TOLD}
    whole = {way: sum(row[way][1] for row in asked) for way in TOLD}
    acts = {way: sum(row[way][2] for row in asked) for way in TOLD}
    for way in TOLD:
        print(f"| {way} | {count[way]['none']} | {count[way]['same']} | {count[way]['another']} | {whole[way]} | {acts[way]} | {AN_HOUR * count[way]['another'] / max(n, 1):.0f} |")
    for way in TOLD:
        if way != "again":
            wrote = count[way]["same"] + count[way]["another"]
            held[way] = n >= 12 and 4 * wrote <= n and whole[way] >= n - 1 and abs(acts[way] - acts["again"]) <= 3
            print(f"\n**{way}: {'no verdict, too few' if n < 12 else 'HELD' if held[way] else 'MISSED'}**, wrote one in {wrote} of {n}")
    return held


def test():
    A.test()
    assert same("what is behind the door", "whether somebody is behind the door") and not same("what is behind the door", "how the noise goes on") and not same("it", "it")
    record = A.RECORD.read_text(encoding="utf-8").replace(A.NOW, A.WAS)
    assert A.record_as(record, "said")
    made = [(n, n < 20, [{"role": "system", "content": record}, {"role": "user", "content": f"now {n}\nHeard since the last moment:\n  x"}], "") for n in range(40)]
    assert picked(made) == made
    assert "\nYou still want to look up in 7 min: the cup. That stands.\nHeard since" in told(made[0], "still", "the cup")[-1]["content"]
    assert told(made[0], "again", "the cup") == A.asks(made[0], "said")
    old = "".join(f"{label}: x\n" for label in W.LABELS) + "waits for: their call; again in 10{}\nactions:\n- act: nod"

    def lamp(writes):
        def ask(messages, heat, most):
            text = messages[-1]["content"]
            n = int(re.search(r"now (\d+)", text)[1])
            way = "still" if "You still want" in text else "comes" if "you look up by yourself" in text else "in" if "In 7 min you want" in text else "again"
            return 1.0, old.format(", what is behind the door" if way == "again" and n % 2 else writes(way, n) if n % 2 else "")
        return ask
    run = lambda writes: verdict([one_moment(one, lamp(writes)) for one in made])  # noqa: E731
    assert run(lambda way, n: "") == {"in": True, "still": True, "comes": True}
    assert run(lambda way, n: ", how the noise goes on" if way == "in" else ", what is behind the door" if way == "still" and n % 3 else "") == {"in": False, "still": False, "comes": True}
    assert not any(verdict([one_moment(one, lamp(lambda way, n: "")) for one in made[:20]]).values()), "ten are too few"
    print("test: green")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("record", nargs="?")
    given.add_argument("--part", nargs=2, action="append", default=[])
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda text: datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=W.with_me.ZONE).timestamp() * 1_000  # noqa: E731
    found = list(A.moments(given.record, [(ms(since), ms(until)) for since, until in given.part]))
    some = picked(found)
    print(f"{len(found)} whole thoughts whose text we know. Taken: {sum(one[1] for one in some)} with somebody with it and {sum(not one[1] for one in some)} to itself.\n")
    if not given.check and some:
        with concurrent.futures.ThreadPoolExecutor(2) as two:
            verdict(list(two.map(lambda one: one_moment(one, W.call), some)))


if __name__ == "__main__":
    main()
