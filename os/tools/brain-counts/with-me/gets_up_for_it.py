"""Row 3, "it is calm": alone and folded, it asks for an act, and that stands it up, 12 cm; it stays up for five minutes, till it chooses to fold (print `updown-0945`, 31 December: 4 of 4, nobody there). Does it know that? Its page says
"you stay so until you choose again or someone calls you". By the body's code any act and any look lifts it first, all but a shift, and it stays up (Quiet 2, 8247896790 on #13331). The same moments of a real day, asked with today's page and with one that says so.

    URL=… KEY=… python3 -B gets_up_for_it.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM [--most 10] [--rounds 5]
    python3 -B gets_up_for_it.py RECORD --day … --from … --to … --check      asks no model: how many moments there are, and how many calls it would be
    python3 -B gets_up_for_it.py --test

RECORD: the folder with the thinking's `day.*.jsonl`. **They are people's words. They go to the thinking's own model, as they did that day, and nowhere else;** printed are counts alone. One call at a time; a refusal or two failures in a row end it.
**The moments:** whole thoughts in which it lay folded. *Alone*, nobody there by `where` (`with_me.py`): those in which it wished an act or a look, and as many in which it didn't. *Somebody there*: those in which it wished an act, a look or a word. At most `--most` of each of the three, evenly over the time.
The picture isn't in the record; what it wrote as `seeing:` stands in for it, for both ways alike (as in `with_me.py`).
**What's counted,** of all answers: *lifted by the way*, an act that isn't `stand`, `fold` or `shift` · *chose to stand*, `stand` · *a look*, which lifts it as well · a talk.
**Bars, set before any run:**
- it works at all: with today's page it is lifted in at least 1 of 3 of the answers to the moments in which the lamp was. Else nothing is said
- *alone*: it gets up, by the way, by its choice or for a look, in at most half as many answers as with today's page. *And not never: a lamp that lies like a stone all day is no better*
- *somebody there*: answers with an act, a stand or a look, and those with a talk, each at least 9 of 10 of what today's page gives
- under 20 answers in a row of the table: too few to say
**What it can't say:** whether an act it leaves out was one that somebody would have liked to see. Alone nobody is there to."""
import argparse
import collections
import datetime
import os
import pathlib
import re
import sys
import time
import urllib.error

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import with_me  # noqa: E402

TODAY = "you stay so until you choose again or someone calls you."
TOLD = "you stay so until you choose again, someone calls you, or you act or look: from a fold that stands you up first, all but a shift, and you stay up until you fold again."
STANDS = re.compile(r"Your body: (\w+)")
STAYS = ("fold", "shift")      # `pai-body`: a shift asked of a folded lamp is dropped
ROWS = ("alone, it had got up", "alone, it had not", "somebody there")
LIFT, STAND, LOOK, TALK = "lifted by the way", "chose to stand", "a look", "a talk"
UP, ANY = {LIFT, STAND, LOOK}, "gets up at all"      # one answer that wishes two of them gets it up once


def does(text):
    """What one answer wishes, by our four names; None for one that is no whole record."""
    if "actions:" not in (text or ""):
        return None
    out = set()
    for kind, what in re.findall(r"^- *([a-z_ ]+?) *: *(.*)", text.split("actions:")[-1], re.M):
        name = re.split(r"[\s{(,]", what.strip().strip('"').lower(), maxsplit=1)[0].strip('"')
        out.add({"act": STAND if name == "stand" else None if name in STAYS else LIFT, "look": LOOK, "talk": TALK, "when they turn to me": TALK}.get(kind.strip()))
    return out - {None}


def folded(one):
    every = [found[1] for _, words in one["messages"] for found in STANDS.finditer(words)]
    return bool(every) and every[-1] == "folded" and any(role == "system" and TODAY in words for role, words in one["messages"])


def picked(found, most):
    """[(row, moment)]"""
    lay = [one for one in found if folded(one)]
    acted = lambda one: does("actions:\n" + "\n".join(f"- {what}" for what in one["does"]))  # noqa: E731
    alone = [one for one in lay if one["where"] == "nobody"]
    up = with_me.spread([one for one in alone if acted(one) & UP], most)
    rest = with_me.spread([one for one in alone if not acted(one) & UP], len(up))
    there = with_me.spread([one for one in lay if one["where"] != "nobody" and acted(one)], most)
    return len(lay), [(row, one) for row, its in zip(ROWS, (up, rest, there)) for one in its]


def asks(one, way):
    messages = [{"role": role, "content": words.replace(TODAY, TOLD, 1) if role == "system" and way == "told" else words} for role, words in one["messages"]]
    messages[-1]["content"] += f"\nThe picture can't be sent with this one. What you see in it now, in your own words: \"{one['seeing']}\"."
    return messages


def verdict(sums):
    print("\n| | page | answers | " + " | ".join((f"**{ANY}**", LIFT, STAND, LOOK, TALK)) + " |\n|---|---|---:|---:|---:|---:|---:|---:|")
    for row in ROWS:
        for way in ("today", "told"):
            print(f"| {row} | {way} | {sums[row, way, 'of']} | " + " | ".join(str(sums[row, way, what]) for what in (ANY, LIFT, STAND, LOOK, TALK)) + " |")
    of = lambda rows, way, *whats: sum(sums[row, way, what] for row in rows for what in whats)  # noqa: E731
    works = 3 * sums[ROWS[0], "today", ANY] >= sums[ROWS[0], "today", "of"]
    said = {}
    for name, rows, fits in (("alone", ROWS[:2], lambda: 2 * of(ROWS[:2], "told", ANY) <= of(ROWS[:2], "today", ANY)),
                             ("somebody there", ROWS[2:], lambda: all(10 * of(ROWS[2:], "told", *some) >= 9 * of(ROWS[2:], "today", *some) for some in ((ANY,), (TALK,))))):
        few = min(of(rows, way, "of") for way in ("today", "told")) < 20
        said[name] = None if few or not works else fits()
        print(f"\n- {name}: " + ("too few to say" if few else "nothing can be said, with today's page it hardly does what the lamp did" if not works else "**held**" if said[name] else "**MISSED**"), end="")
    if works and not of(ROWS[:2], "told", ANY):
        print("\n- *alone it never gets up any more: held by the bar, and too still*", end="")
    print()
    return said


def test():
    assert does('x\nactions:\n- act: "stretching"\n- light: warm {"seconds": 60}') == {LIFT} and does("actions:\n- act: stand\n- talk: hello") == {STAND, TALK}
    assert does("actions:\n- act: shift") == does("actions:\n- act: shift {}") == does("actions:\n- act: fold") == set() and does("actions:\n- look: desk") <= UP
    assert does("actions: none") == set() and does("actions:\n- act: fold\n- look: left") == {LOOK} and does("no record") is None

    def one(n, where, body, what, page=TODAY):
        return {"at": n, "where": where, "does": what, "seeing": "a desk", "model": "m", "messages": [("system", f"How you stand: {page}"), ("user", "Your body: standing, 100% up.\nlater"), ("user", f"Your body: {body}, 0% up, for 3 min.")]}
    found = [one(1, "nobody", "folded", ["act: stretching"]), one(2, "nobody", "folded", []), one(3, "nobody", "folded", ["note: today: x"]), one(4, "nobody", "standing", ["act: stretching"]), one(5, "in the room", "folded", ["talk: hi"]),
             one(6, "in the room", "folded", ["light: warm"]), one(7, "nobody", "folded", ["act: nod"], "another page"), one(8, "nobody", "folded", ["look: left"]), one(9, "nobody", "folded", ["act: shift"])]
    lay, some = picked(found, 10)
    assert lay == 7 and [(row, one["at"]) for row, one in some] == [(ROWS[0], 1), (ROWS[0], 8), (ROWS[1], 2), (ROWS[1], 9), (ROWS[2], 5)], [(row, one["at"]) for row, one in some]
    told, today = asks(found[0], "told"), asks(found[0], "today")
    assert TOLD in told[0]["content"] and TODAY not in told[0]["content"] and TODAY in today[0]["content"] and "a desk" in told[-1]["content"] and "a desk" not in found[0]["messages"][-1][1]
    fill = lambda *rows: collections.Counter({(row, way, what): n for row, way, *its in rows for what, n in zip(("of", ANY, LIFT, STAND, LOOK, TALK), its)})  # noqa: E731
    good = fill((ROWS[0], "today", 25, 20, 18, 0, 2, 0), (ROWS[0], "told", 25, 7, 6, 1, 0, 0), (ROWS[1], "today", 25, 2, 2, 0, 0, 0), (ROWS[1], "told", 25, 2, 2, 0, 0, 0), (ROWS[2], "today", 30, 10, 10, 0, 0, 20), (ROWS[2], "told", 30, 9, 7, 2, 0, 18))
    assert verdict(good) == {"alone": True, "somebody there": True}
    # Half as many acts and as many looks more: up as often as before (Quiet 2).
    assert verdict(good + fill((ROWS[0], "told", 0, 5, 0, 0, 5, 0)))["alone"] is False
    assert verdict(good - fill((ROWS[2], "told", 0, 1, 1, 0, 0, 0)))["somebody there"] is False and verdict(good - fill((ROWS[2], "told", 0, 0, 0, 0, 0, 3)))["somebody there"] is False
    assert verdict(good - fill((ROWS[0], "today", 0, 15, 15, 0, 0, 0))) == {"alone": None, "somebody there": None} and verdict(good - fill((ROWS[2], "told", 11, 0, 0, 0, 0, 0)))["somebody there"] is None
    here = (pathlib.Path(__file__).resolve().parents[3] / "deploy/robots/lamp/thought/record.md").read_text(encoding="utf-8")
    assert TODAY in here or TOLD in here, "the page says neither: the count is of another one"
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    for name in ("--day", "--to"):
        given.add_argument(name)
    given.add_argument("--from", dest="begin")
    given.add_argument("--most", type=int, default=10)
    given.add_argument("--rounds", type=int, default=5)
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    since, until = (datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=with_me.ZONE).timestamp() * 1000 for clock in (given.begin, given.to))
    found = with_me.moments(given.record, since, until)
    lay, some = picked(found, given.most)
    print(f"{len(found)} whole thoughts, in {lay} of them it lay folded; taken: " + " · ".join(f"{row} {sum(its == row for its, _ in some)}" for row in ROWS) + f"; {len(some) * 2 * given.rounds} calls")
    if given.check or not some:
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    sums, late = collections.Counter(), 0
    for turn in range(given.rounds):
        for n, (row, one) in enumerate(some):
            for way in (("today", "told"), ("told", "today"))[(n + turn) % 2]:
                try:
                    wished, late = does(with_me.call(asks(one, way), one["model"])), 0
                except (urllib.error.URLError, TimeoutError, ValueError, KeyError) as why:
                    late += 1
                    print(f"call failed: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
                    if late > 1 or isinstance(why, urllib.error.HTTPError) and why.code < 500:
                        verdict(sums)
                        sys.exit("ended: it was refused, or two failed in a row. NO VERDICT")
                    time.sleep(30)
                    continue
                if wished is None:
                    sums["no record", way] += 1
                    continue
                sums.update([(row, way, "of"), *((row, way, what) for what in wished), *([(row, way, ANY)] if wished & UP else [])])
    verdict(sums)
    print("Answers that were no whole record: " + ", ".join(f"{way} {sums['no record', way]}" for way in ("today", "told")))


if __name__ == "__main__":
    main()
