#!/usr/bin/env python3
"""Step 2 of the page for the quiet desk (8299777904 on #13470): the lamp looks as often as ever, and thinks less, as what its eyes find waits for the next thought. Does it live in between, by small acts that one thought asks for, each at its own time? Nothing of it is built.

    URL=... KEY=... python3 -B desk_alone.py --desk RECORD SINCE UNTIL --began "2027-01-02 04:05:12" --events EVENTS.json [--sheet FOLDER]      # some 30 moments, 120 calls, two at a time
    python3 -B desk_alone.py --desk ... --began ... --events ... --check      # when it would think, asks nobody
    python3 -B desk_alone.py --test

`--desk` is the day record of S+B over the quiet desk's film, SINCE and UNTIL as "2027-01-02 04:05"; it goes to that lamp's own model and nowhere else, and **it prints numbers and the names of acts alone.** `--began`: when the film began. `--events`: the list for Moves' `looks/a_find_waits.py`, which says when a thought would
begin if finds wait: what asks for the lamp at once (NOW), every seventh of what somebody does (one draw of 200, the middle one by its number of thoughts and by its longest stretch without one), twelve finds that wait, or its own "again in". At each of these times the recorded thought that lies nearest is asked anew, without its picture, four times: today's page twice, and twice with
the line "by myself" of `later_acts.py`'s second try, one sentence of it put right, and with six small acts more on its list (Peter-actor, 8299349968). *They are drawn, and no lamp has played them.*

**Bars, set on 2 January, 12:37, before any run.** The mean of both askings each:
| | |
|---|---|
| **different things an hour: at once and of the list what comes before the next thought, no repeat of the last ten minutes** | **30** |
| **the longest stretch with nothing of its own, from its first thought on** | **2.9 minutes, as on S+B** |
| moments with a list of two or more | 3 of 4 |
| items it didn't do in the last ten minutes, by what it was told | 2 of 3 |
| items that are no act and no look, or without a time | at most 1 of 20 |
| acts asked for at once, moments with any | within 1 of 10 of today's page |
| its actions can be read | in at most 2 fewer |
Fewer than 16 moments: no verdict. Beside them, no bar: which acts, and the same two numbers for S+B as it was.
*It can't show:* how the acts look, one after the other or at all; what somebody at that desk makes of it; a thought that is told what waited as something that is over, as each moment here has the words of the thought that really was; and that a list changes what comes next."""
import argparse
import concurrent.futures
import csv
import datetime
import json
import pathlib
import random
import sys

import later_acts as N
import waits_for as W

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "looks"))
import a_find_waits as F  # noqa: E402

NOW = {"came", "left", "words", "hand", "laugh", "fell", "looks_on", "event", "turned", "own", "thing"}
FULL, FEW, LONGEST, AN_HOUR = 12, 16, 2.9, 30
WIPES, ONLY = "What comes wipes the rest, and", "Who comes, speaks or touches you wipes the rest; what your eyes find meanwhile wipes nothing and waits for your next moment, and"
AFTER = "small_stretch: "
NEW = """settle_weight: Shifts its weight to one side and sinks a little deeper into its place, then lies easy: comfortable where it is.
listen_aside: Turns an ear to a faint sound at one side, holds still on it, finds it's nothing and lets go: awake, at ease.
rest_head_low: Lets its head down low over the desk, rests there a while with its chin up, and comes gently back: content.
look_up_idly: Lets its face drift up to nothing in particular, wanders a little there and floats down again: daydreaming.
watch_it_fall: Looks up at something light, watches it float down to the desk and sits back: a quiet moment of its own.
loosen_neck: Lets its head hang a little and rolls it round once, slow and easy: loosening its neck after sitting long."""
NAMES = [line.split(":")[0] for line in NEW.splitlines()]


def with_six(messages):
    """Today's page with the line "by myself", and the six on the list of acts, behind the one they are most like."""
    def more(text):
        lines = text.replace(WIPES, ONLY).split("\n")
        return "\n".join(part for line in lines for part in ([line, NEW] if line.startswith(AFTER) else [line]))
    return [{**one, "content": more(one["content"])} for one in N.with_later(messages)]


def fits(messages):
    return N.fits(messages) and sum(line.startswith(AFTER) for one in messages for line in one["content"].split("\n")) == 1


def times(film):
    """The seconds at which a thought would begin: of 200 draws those with the middle number of thoughts, and of these the one whose longest stretch without one is the middle one too (Moves, 8300026151). And the kindest and the hardest of these stretches, in minutes."""
    again = F.ways(film)["as said before"]
    draws = []
    for seed in range(200):
        by_lot = random.Random(seed)
        drawn = {id(find) for find in film["finds"] if find["kind"] == "doing" and find.get("began", True) and by_lot.random() < 1 / 7}
        begun, _ = F.replay(film, lambda find, drawn=drawn: F.by_kind(NOW)(find) or id(find) in drawn, again, FULL)
        draws.append(begun)
    number = sorted(map(len, draws))[len(draws) // 2]
    still = lambda begun: max(b - a for a, b in zip([0, *begun], [*begun, film["seconds"]])) / 60  # noqa: E731
    same = sorted((begun for begun in draws if len(begun) == number), key=still)
    return same[len(same) // 2], still(same[0]), still(same[len(same) // 2]), still(same[-1])


def moments(thoughts, began_s, at):
    """(when it would begin, the recorded thought nearest to it)."""
    return [(began_s + seconds, min(thoughts, key=lambda one: abs(one[0] - began_s - seconds))) for seconds in at]


def one(given, ask):
    at_s, (_, messages, _) = given
    try:
        texts = {way: ask(with_six(messages) if way.startswith("later") else messages, 0.3, 1_200)[1] for way in N.WAYS}
    except W.FAULTS as why:
        print(f"a moment left out: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
        return None
    return at_s, N.lately(messages[-1]["content"]), texts, messages[-1]["content"]


def longest(did, since, until):
    at = [since, *sorted(at for at, _ in did if since <= at < until), until]
    return max(b - a for a, b in zip(at, at[1:])) / 60


def verdict(rows, was, until):
    """`was`: (when, answer) of each recorded thought."""
    rows = [row for row in rows if row]
    since = rows[0][0] if rows else 0
    hours = (until - since) / 3_600
    mean = lambda ways, of: sum(of(way) for way in ways) / 2  # noqa: E731
    old, new = N.WAYS[:2], N.WAYS[2:]
    did = {way: N.laid_over([(at_s, texts[way]) for at_s, _, texts, _ in rows], until) for way in N.WAYS}
    lists = [(row, N.later(row[2][way])) for row in rows for way in new]
    items = [(row, what) for row, (found, *_) in lists for what, _ in found]
    bad = sum(unread for _, (_, unread, _) in lists)
    with_two = sum(len(found) > 1 for _, (found, *_) in lists) / 2
    other = sum(what not in row[1] for row, what in items)
    acts = lambda way: sum(bool(N.at_once(row[2][way])) for row in rows)  # noqa: E731
    can = lambda way: sum(N.M.wishes(row[2][way]) is not None for row in rows)  # noqa: E731
    an_hour = lambda way: N.no_repeats(did[way], hours)  # noqa: E731
    still = lambda way: longest(did[way], since, until)  # noqa: E731
    then = N.laid_over([one for one in was if one[0] >= since], until)
    print(f"{len(rows)} moments, {len(rows) / max(hours, 1e-9):.0f} an hour.\n\n| | S+B as it was | fewer thoughts, today's page | fewer thoughts, and \"by myself\" |\n|---|---:|---:|---:|")
    print(f"| different things an hour | {N.no_repeats(then, hours) if hours else 0:.1f} | {mean(old, an_hour):.1f} | **{mean(new, an_hour):.1f}** |\n| longest with nothing of its own, minutes | {longest(then, since, until):.1f} | {mean(old, still):.1f} | **{mean(new, still):.1f}** |")
    print(f"| moments with an act, a look or a light at once | | {mean(old, acts):.1f} | {mean(new, acts):.1f} |\n| its actions can be read | | {mean(old, can):.1f} | {mean(new, can):.1f} |")
    known, each = N.known() | set(NAMES), {}
    for _, what in items:
        name = " ".join(what) if what[1] in known else "of its own making"
        each[name] = each.get(name, 0) + 1
    came = sum(len(did[way]) for way in new) - sum(len(N.at_once(row[2][way])) for row in rows for way in new)
    print(f"\nLists of two and more: {with_two:.1f} of {len(rows)} · items {len(items)}, of them {came} came before the next thought, other than lately {other}, not to be read {bad}.\nAsked for: " + ", ".join(f"{name} {n}" for name, n in sorted(each.items(), key=lambda one: -one[1])) + f"\nThe six new ones: {sum(n for name, n in each.items() if name.removeprefix('act ') in NAMES)} of {len(items)}.")
    held = {"different things": mean(new, an_hour) >= AN_HOUR, "no long stretch": mean(new, still) <= LONGEST, "lists": 4 * with_two >= 3 * len(rows), "other than lately": bool(items) and 3 * other >= 2 * len(items), "can be done": 20 * bad <= len(items) + bad,
            "at once": 10 * abs(mean(new, acts) - mean(old, acts)) <= len(rows), "can be read": mean(new, can) >= mean(old, can) - 2}
    print("\n" + " · ".join(f"{what}: {'HELD' if ok else 'MISSED'}" for what, ok in held.items()))
    print(f"\n**{'no verdict, too few' if len(rows) < FEW else 'HELD' if all(held.values()) else 'MISSED'}**")
    return all(held.values()) and len(rows) >= FEW


def sheet(rows, folder):
    """For two who haven't seen this: what is there, and the day in between, in its order. It has what the lamp saw in it and stays on this Mac."""
    folder = pathlib.Path(folder)
    folder.mkdir(mode=0o700, parents=True, exist_ok=True)
    rows = [row for row in rows if row]
    with open(folder / "sheet.csv", "w", newline="", encoding="utf-8") as out:
        write = csv.writer(out)
        write.writerow(("minute", "what is there", "what it does at once", "what it does by itself until it thinks again", "would a cat do that here? yes or no"))
        for at_s, _, texts, _ in rows:
            there = " · ".join(filter(None, (W.field(texts["today"], label) for label in ("seeing", "the people", "listening"))))
            write.writerow((f"{(at_s - rows[0][0]) / 60:.1f}", there, "; ".join(" ".join(what) for what in N.at_once(texts["later"])), "; ".join(f"{' '.join(what)} after {minutes:g} min" for what, minutes in N.later(texts["later"])[0]), ""))


def test():
    page = (N.M.LAMP / "thought/record.md").read_text(encoding="utf-8")
    acts = "lean: Leans.\nsmall_stretch: Rises slowly.\nlook_lazily: Looks."
    system = [{"role": "system", "content": page + acts}]
    assert fits(system) and not fits([{"role": "system", "content": page}])
    told = with_six(system)[0]["content"]
    assert told.endswith("small_stretch: Rises slowly.\n" + NEW + "\nlook_lazily: Looks.") and ONLY in told and WIPES not in told and len(NAMES) == 6, "the six stand behind the one they are like"
    assert longest([(60, "a"), (300, "b")], 0, 360) == 4
    thoughts = [{"at": 28.0 * n, "long": 1.3, "again_min": 10} for n in range(80)]
    finds = [{"at": 10.0 * n, "kind": "doing", "began": n % 3 == 0} for n in range(228)]
    film = {"seconds": 2280, "thoughts": thoughts, "finds": finds}
    at, kindest, taken, hardest = times(film)
    assert kindest <= taken <= hardest and 18 <= len(at) <= 32 and max(b - a for a, b in zip(at, at[1:])) <= 125 and at == times(film)[0], (len(at), "twelve that wait begin one")
    some = [(1_000 + one["at"], system + [{"role": "user", "content": f"moment ({n})\n  - 1 min ago, your act: act nod{n % 5} (did)\n"}], f"actions:\n- act: nod{n}") for n, one in enumerate(thoughts)]
    given = moments(some, 1_000, at)
    assert all(abs(when - one[0]) <= 14.1 for when, one in given[:-1])

    def lamp(items=3, acts_now=0, broken=0, same=False, talks=False, later=0.5):
        seen = {"n": 0}

        def ask(messages, heat, most):
            seen["n"] += 1
            n, new = seen["n"], "by myself: ... (" in messages[0]["content"]
            line = "; ".join(f"{'say hello' if talks else 'nod' if same else NAMES[(n + k) % 6] + chr(97 + n % 9)} in {later + 0.6 * k} min, the quiet" for k in range(items)) or "nothing, I rest"
            return 1.0, "seeing: a desk\n" + (f"by myself: {line}\n" if new else "") + ("" if new and n < broken else "actions:\n" + (f"- act: bow{n}" if n % 8 < 4 or new and acts_now else "- act: none"))
        return ask
    was = [(at_s, text) for at_s, _, text in some]
    run = lambda ask, rows=given: verdict([one(row, ask) for row in rows], was, 3_280)  # noqa: E731
    assert run(lamp())
    assert not run(lamp(items=0)) and not run(lamp(items=1)) and not run(lamp(acts_now=1)) and not run(lamp(broken=40)) and not run(lamp(same=True)) and not run(lamp(talks=True)) and not run(lamp(later=5)), "each by its bar"
    assert not run(lamp(), given[:10]), "too few"
    import tempfile
    with tempfile.TemporaryDirectory() as folder:
        sheet([one(row, lamp()) for row in given], folder)
        assert len(list(csv.reader(open(pathlib.Path(folder) / "sheet.csv", encoding="utf-8", newline="")))) == len(given) + 1
    print("test: green")


def given_by(given):
    """The film's list, the record's thoughts, and when the film began."""
    at = lambda text, form: datetime.datetime.strptime(text, form).replace(tzinfo=N.M.ZONE).timestamp()  # noqa: E731
    film = json.loads(pathlib.Path(given.events).read_text(encoding="utf-8"))
    record, since, until = given.desk
    return film, N.thoughts(record, 1_000 * at(since, "%Y-%m-%d %H:%M"), 1_000 * at(until, "%Y-%m-%d %H:%M")), at(given.began, "%Y-%m-%d %H:%M:%S")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("--desk", nargs=3, metavar=("RECORD", "SINCE", "UNTIL"))
    for name in ("began", "events", "sheet"):
        given.add_argument(f"--{name}")
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    film, thoughts, began_s = given_by(given)
    fit = [one for one in thoughts if fits(one[1])]
    print(f"{len(thoughts)} thoughts in the record for {len(film['thoughts'])} in the list, {len(fit)} with the page the new words belong into.")
    if not fit:
        return None
    begun, kindest, taken, hardest = times(film)
    some = moments(fit, began_s, begun)
    off = sorted(abs(when - one[0]) for when, one in some)
    print(f"It would think {len(some)} times; the recorded thought that stands for one lies {off[len(off) // 2]:.0f} s off in the middle, {off[-1]:.0f} at most. {len(some) - len({one[0] for _, one in some})} of them are asked with a thought that stands for another one too.\nThe longest stretch without a thought: {taken:.1f} minutes; of the draws with as many thoughts the kindest has {kindest:.1f}, the hardest {hardest:.1f}.\n")
    if given.check:
        return None
    with concurrent.futures.ThreadPoolExecutor(2) as two:
        rows = list(two.map(lambda row: one(row, W.call), some))
    verdict(rows, [(at_s, text) for at_s, _, text in thoughts], began_s + film["seconds"])
    if given.sheet:
        sheet(rows, given.sheet)
    return None


if __name__ == "__main__":
    main()
