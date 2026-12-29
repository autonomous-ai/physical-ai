#!/usr/bin/env python3
"""24 of 100 thoughts are the same as one of the last ten minutes, 1 of 100 the same as the one right before (29 Dec, print 3354). What do they have in common? From the lamp's own record; no model is asked.

    what_it_repeats.py RECORD --from "2026-12-29 08:02" --to "2026-12-29 09:01"
    what_it_repeats.py --test

Prints numbers alone, never a word. What a thought is, and when two are the same, is `what_it_sees.py`'s, beside this. Of each repeated thought its *twin* is the newest one that it is the same as. Three causes, and each would want another mend:

- **it copies:** the twin's own words still stand in what the model was sent. Shown its thoughts it writes them again (`a_new_thought.py`, 29 Dec 00:16). *The mend: what of its own it is shown*
- **it stays with a thing:** it attended to the same as when the twin was thought. *The mend: how it comes to turn to another*
- **there are so many:** neither. The twins lie as far back as any other thought, and the more of the last thoughts one is held against, the more are the same. *No line in what it is told mends that. It would be how often it thinks, or that more goes on around it*

Beside each share stands what chance gives: the same asked of every thought of the last ten minutes, not of the twin alone.
**Set before the run,** over fifty repeats and more: a cause is one if it holds for at least half of the repeats *and* at least one and a half times as often as chance. Both: the one further above chance leads. None: it is the third, and that is said, with the table by how many it is held against.
*It can't say* whether the room had changed: the pictures aren't kept."""
import collections
import json
import pathlib
import sys
import tempfile

import what_it_sees as sees
from what_it_sees import with_me

BACK = (5, 20, 60)
AGAINST = (10, 30, 100, None)


def plain(words):
    return " ".join(words.lower().replace('"', "'").split())


def thoughts(folder, since, until):
    """(when, its thought, what it attended to, all that it was sent as one text) of each whole step."""
    parts, asked, held = {}, {}, ""
    for row in with_me.rows(folder):
        what, name = row.get("what"), row.get("id")
        if what == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif what == "asked" and row["facts"].get("round") == 1 and row["facts"].get("cause") in ("clock", "change"):
            asked[name] = row["at_ms"], plain(" ".join(with_me.told(one.get("content"), parts) or "" for one in with_me.of(row, "words", "messages") or []))
        elif what == "answered" and name in asked:
            at, sent = asked.pop(name)
            text = with_me.of(row, "words", "text") or ""
            if (row.get("facts") or {}).get("ended") != "whole":
                continue
            # `still`, or no line of it at all: it goes on with what it had.
            on = plain(sees.field(text, "attending"))
            held = on if on and on != "still" else held
            if since <= at < until:
                yield at, sees.field(text, "thought"), held, sent


def count(found):
    """[(how many thoughts back the twin is, is the twin sent, does it attend to the same, the share of chance of both)] of the repeats, how many thoughts there were, and the repeats by how many of the last ones each is held against."""
    late, repeats, of, against = collections.deque(), [], 0, collections.Counter()
    for at, words, held, sent in found:
        while late and at - late[0][0] > sees.TEN_MIN:
            late.popleft()
        now = sees.bag(words)
        if len(now) < 2:
            continue
        of += 1
        same = [n for n, past in enumerate(reversed(late), 1) if sees.alike(now, past[1])]
        for most in AGAINST:
            against[most] += bool(same) and (most is None or same[0] <= most)
        if same:
            twin = late[-same[0]]
            is_sent = [past[2] in sent for past in late]
            is_held = [bool(held) and past[3] == held for past in late]
            repeats.append((same[0], twin[2] in sent, bool(held) and twin[3] == held, sum(is_sent) / len(late), sum(is_held) / len(late), len(late)))
        late.append((at, now, plain(words), held))
    return repeats, of, against


def tell(repeats, of, against):
    n = len(repeats)
    print(f"{n} of {of} thoughts are the same as one of the last ten minutes\n")
    if not n:
        return None
    share = lambda some: 100 * some / n  # noqa: E731
    middle = sorted(row[5] for row in repeats)[n // 2]
    sent, held = share(sum(row[1] for row in repeats)), share(sum(row[2] for row in repeats))
    sent_by, held_by = share(sum(row[3] for row in repeats)), share(sum(row[4] for row in repeats))
    print("| of 100 repeats | the twin | any thought of those ten minutes | times chance |\n|---|---:|---:|---:|")
    causes = {"it copies: the words still stand in what it is sent": (sent, sent_by), "it stays with a thing: it attends to the same": (held, held_by)}
    for name, (its, chance) in causes.items():
        print(f"| {name} | {its:.0f} | {chance:.0f} | {its / chance if chance else float('inf'):.1f} |")
    print("\n| how many thoughts back the twin is | repeats |\n|---|---:|")
    edges = (0, *BACK, None)
    for low, high in zip(edges, edges[1:]):
        print(f"| {low + 1} to {high} | " if high else f"| more than {low} | ", sum(low < row[0] and (high is None or row[0] <= high) for row in repeats), " |", sep="")
    print(f"\nIn the middle there were {middle} thoughts in those ten minutes.\n\n| held against the last | the same | new, of 100 |\n|---|---:|---:|")
    for most in AGAINST:
        print(f"| {most or 'ten minutes'} | {against[most]} of {of} | {100 * (of - against[most]) / of:.0f} |")
    leads = [(its / chance if chance else float("inf"), name) for name, (its, chance) in causes.items() if its >= 50 and its >= 1.5 * chance]
    lead = max(leads)[1] if leads else "there are so many: neither of the two"
    print("\n- " + ("fewer than fifty: too few to say" if n < 50 else f"**{lead}**"))
    return None if n < 50 else lead


def test():
    def day(steps):
        rows = []
        for n, (words, attending, sent) in enumerate(steps):
            base = {"by": "stream", "id": f"s-{n}", "at_ms": 1_000 + n * 3_000}
            rows += [{**base, "what": "asked", "facts": {"round": 1, "cause": "clock"}, "words": {"messages": [{"role": "user", "content": sent}]}},
                     {**base, "what": "answered", "facts": {"ended": "whole"}, "words": {"text": f"seeing: x\nthought: {words}\nattending: {attending}\nactions: none"}}]
        with tempfile.TemporaryDirectory() as folder:
            pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
            return count(thoughts(folder, 0, 10**13))

    word = lambda n: "".join(chr(97 + int(digit)) for digit in str(n))  # noqa: E731
    new = lambda n: f"wonder {word(n)}q {word(n)}w {word(n)}e {word(n)}r"  # noqa: E731
    # Each fourth is the one of three before.
    steps = [(new(n - 3 if n % 4 == 3 else n), "thing, the mug" if n % 4 in (0, 3) else f"thing, {word(n)}", new(n - 3) if n % 4 == 3 else "nothing") for n in range(240)]
    repeats, of, against = day(steps)
    assert (len(repeats), of, against[10], against[None]) == (60, 240, 60, 60) and all(row[0] == 3 and row[1] and row[2] for row in repeats), (len(repeats), of, against, repeats[:3])
    assert tell(repeats, of, against).startswith("it copies")
    # Not sent any more, but the same mug each time; and then neither.
    assert tell(*day([(words, on, "nothing") for words, on, _ in steps])).startswith("it stays with a thing")
    assert tell(*day([(words, f"thing, {word(n)}", "nothing") for n, (words, _, _) in enumerate(steps)])).startswith("there are so many")
    # All attend to one thing: the twin does too, and that says nothing.
    assert tell(*day([(words, "thing, the mug", "nothing") for words, _, _ in steps])).startswith("there are so many")
    # `still` goes on with the last one; a sent text in capitals or with other quotes is the same text.
    assert day([("a red cup", "thing, the mug", ""), ("a grey sky", "still", ""), ("a red cup", "still", 'You: "A Red  Cup"')])[0] == [(2, True, True, 0.5, 1.0, 2)]
    assert tell(*day(steps[:8])) is None and day([])[1] == 0
    print("test: green")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    else:
        tell(*count(thoughts(sys.argv[1], sees.clock("--from", "2026-01-01 00:00"), sees.clock("--to", "2099-01-01 00:00"))))
