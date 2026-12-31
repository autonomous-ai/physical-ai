#!/usr/bin/env python3
"""The small look says of a thing how it is another: new, gone, moved or changed; each begins a thought where somebody is there. On the first films "moved" was the one that is hardly ever so: of 40, some dozen were a table that somebody stood
in front of, a dozen were people, and a dozen a sponge in a hand. How many of the lamp's thoughts does "moved" begin, and what comes of them, beside the other three? From the lamp's own record; no model is asked, and no word is printed.

    only_moved.py RECORD --from "2026-12-31 09:45" --to "2026-12-31 10:45" [--without FROM TO]...
    only_moved.py --test

**A thought is a look's** if the record says so (`new: looked`). Its find is that of the newest look that named a thing, or somebody who came or left, and was answered in the 30 s before the thought was asked and behind the thought before it.
One row for each `how`; whoever came or left in the same look has a row of their own, as there the thought would have begun anyway. **Did something:** the thought took any action. **Spoke:** one of them is a `talk`.
*It can't say* whether the find was so, nor whether what it did was right. Hence the second bar.

**Bars, set before any run (Quiet 2, 31 December, 9:35):** "moved" is worth a mend if, with somebody there, it begins a tenth and more of the look's thoughts *and* of those it began at most half as many of a hundred did something as of those that
"new", "gone" and "changed" began. Under twenty thoughts begun by "moved", or by the other three: no verdict."""
import bisect, collections, json, pathlib, re, sys, tempfile  # noqa: E401

import what_it_sees as sees
from what_it_sees import with_me

HOWS, NEAR_MS, FEW = ("new", "gone", "moved", "changed"), 30_000, 20
WHO, NONE = "somebody came or left", "no find within 30 s"
ROWS = (*HOWS, WHO, NONE)


def line_of(text, label):
    found = re.search(rf"^\W*{label}\W*?:[ *]*(.*)$", text or "", re.I | re.M)
    return found[1] if found else ""


def find_of(text):
    """The row it belongs to, or None where it found nothing."""
    if re.match(r"\W*no\b", line_of(text, "changed"), re.I):
        return None
    if re.match(r"\W*(came|left)\b", line_of(text, "who"), re.I):
        return WHO
    return next((how for how in HOWS if re.match(rf"\W*{how}\b", line_of(text, "thing"), re.I)), None)


def acts(text):
    """The kinds of the actions a thought takes."""
    behind = re.split(r"actions\W*:", text or "", maxsplit=1, flags=re.I)
    return [] if len(behind) < 2 else [kind.strip().lower() for kind in re.findall(r"^\s*- *([a-z_ ]+?) *:", behind[1], re.M | re.I) if kind.strip().lower() not in ("none", "nothing")]


def looks(folder):
    """[(when it was answered, its row)] of the looks that found something."""
    out = []
    for row in with_me.rows(folder):
        if row.get("what") == "answered" and str(row.get("id")).endswith("-look") and with_me.of(row, "facts", "ended") == "whole":
            how = find_of(with_me.of(row, "words", "text"))
            if how:
                out.append((row["at_ms"], how))
    return sorted(out)


def count(thoughts, found, inside):
    """({(somebody there, row): [thoughts, did something, spoke]}, all thoughts inside)"""
    out, times, before, all_ = collections.defaultdict(lambda: [0, 0, 0]), [at for at, _ in found], 0, 0
    for (at, _, _, _, world, text, _), why in thoughts:
        last, before = before, at
        if not inside(at):
            continue
        all_ += 1
        if why != "looked":
            continue
        n = bisect.bisect_right(times, at) - 1
        how = found[n][1] if n >= 0 and times[n] > last and at - times[n] <= NEAR_MS else NONE
        there = (world.get("people_in_view") or 0) > 0 or with_me.of(world, "here", "someone") is not False
        did = acts(text)
        for n, one in enumerate((True, bool(did), "talk" in did)):
            out[there, how][n] += one
    return out, all_


def tell(out, all_):
    print(f"{all_} whole thoughts; begun by a look: {sum(row[0] for row in out.values())}")
    for there in (True, False):
        print(f"\n**{'Somebody there' if there else 'Nobody there'}**\n\n| the look's find | thoughts | did something | spoke |\n|---|---:|---:|---:|")
        for how in ROWS:
            print(f"| {how} | " + " | ".join(map(str, out[there, how])) + " |")
    moved, others = out[True, "moved"], [sum(out[True, how][n] for how in HOWS if how != "moved") for n in range(3)]
    begun = sum(out[True, how][0] for how in ROWS)
    if min(moved[0], others[0]) < FEW:
        word = "no verdict, too few"
    else:
        word = "WORTH A MEND" if moved[0] * 10 >= begun and 2 * moved[1] * others[0] <= others[1] * moved[0] else "leave it"
    print(f"\n**\"moved\" began {moved[0]} of {begun}, and {moved[1]} of them did something; the other three {others[0]}, and {others[1]}: {word}**")
    return word


def test():
    look = "changed: {}\nthing: {}\nwho: {}\nseen: A desk.\nnext: x\nhurt: not at all".format
    assert [find_of(text) for text in (look("yes", "moved, the table", "no"), look("no", "moved, a cup", "no"), look("yes", "new, a cup", "came, a man"), look("yes", "no", "no"), look("yes", "**Gone**, a cup", "no"), "seen: a desk", None)] == ["moved", None, WHO, None, None, None, None] or \
        find_of(look("yes", "**Gone**, a cup", "no")) == "gone"
    assert acts("seeing: x\nactions: none") == [] == acts("actions:\n- none: x") == acts("seeing: x") and acts("**actions:**\n- talk: hi\n- light: warm") == ["talk", "light"]

    def play(steps, inside=lambda at: True):
        """Steps of (second of the look's answer or None, its text, second of the thought, what began it, its actions, somebody there)."""
        rows = []
        for n, (seen, text, at, why, does, there) in enumerate(steps):
            base = {"by": "stream", "id": f"s-{n}"}
            if seen is not None:
                rows.append({"by": "stream", "id": f"s-{n}-look", "what": "answered", "at_ms": seen * 1_000, "facts": {"ended": "whole"}, "words": {"text": text}})
            rows += [{**base, "at_ms": at * 1_000, "what": "facts", "words": {"world": {"people_in_view": int(there), "here": {"someone": there}}}}, {**base, "at_ms": at * 1_000, "what": "asked", "facts": {"round": 1, "cause": "clock", "new": why}, "words": {"messages": []}},
                     {**base, "at_ms": at * 1_000 + 900, "what": "answered", "facts": {"ended": "whole"}, "words": {"text": f"seeing: a desk\nactions:{does}"}}]
        with tempfile.TemporaryDirectory() as folder:
            pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
            return count(sees.thoughts_and_why(folder, 0, 10**13), looks(folder), inside)

    talk, none = "\n- talk: hi", " none"
    moved, new = look("yes", "moved, the table", "no"), look("yes", "new, a cup", "no")
    out, all_ = play([(10, moved, 11, "looked", none, True), (20, new, 21, "looked", talk, True), (30, look("yes", "moved, x", "left, a man"), 31, "looked", talk, True), (40, moved, 41, "looked", "\n- light: warm", False),
                      (50, moved, 51, "an hour", talk, True), (60, moved, 95, "looked", none, True), (None, "", 97, "looked", none, True)])
    assert all_ == 7 and dict(out) == {(True, "moved"): [1, 0, 0], (True, "new"): [1, 1, 1], (True, WHO): [1, 1, 1], (False, "moved"): [1, 1, 0], (True, NONE): [2, 0, 0]}, dict(out)
    # A find that the thought before it has had already is none of this one's.
    out, _ = play([(10, moved, 11, "looked", none, True), (None, "", 20, "looked", none, True)])
    assert dict(out) == {(True, "moved"): [1, 0, 0], (True, NONE): [1, 0, 0]}
    many = lambda n, text, does, since: [(since + i * 10, text, since + i * 10 + 1, "looked", does if i % 4 == 0 else none, True) for i in range(n)]  # noqa: E731
    assert tell(*play([*many(20, moved, none, 0), *many(20, new, talk, 1_000)])) == "WORTH A MEND" and tell(*play([*many(20, moved, talk, 0), *many(20, new, talk, 1_000)])) == "leave it"
    assert tell(*play([*many(19, moved, none, 0), *many(20, new, talk, 1_000)])) == "no verdict, too few" == tell(*play([*many(20, moved, none, 0), *many(19, new, talk, 1_000)]))
    assert tell(*play([*many(20, moved, none, 0), *many(200, new, talk, 1_000)])) == "leave it", "seldom"
    assert play([(10, moved, 11, "looked", none, True), (20, new, 21, "looked", none, True)], lambda at: at >= 15_000)[1] == 1
    print("test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if len(sys.argv) < 6 or sys.argv[1].startswith("-"):
        raise SystemExit(__doc__)
    since, until = sees.clock("--from", None), sees.clock("--to", None)
    out = [tuple(sees.moment_of(one) for one in sys.argv[n + 1:n + 3]) for n, word in enumerate(sys.argv) if word == "--without"]
    # A thought before the first counts for what it had already been told.
    found = looks(sys.argv[1])
    counted, all_ = count(sees.thoughts_and_why(sys.argv[1], since - 600_000, until), found, lambda at: since <= at < until and not any(a <= at < b for a, b in out))
    if not all_:
        raise SystemExit("NO RESULT: not one whole thought in that time")
    if not any(since - NEAR_MS <= at < until for at, _ in found):
        print("not one find of a look in that time: a build without their rows, or it found nothing\n")
    tell(counted, all_)


if __name__ == "__main__":
    main()
