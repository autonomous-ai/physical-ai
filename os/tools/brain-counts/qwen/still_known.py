#!/usr/bin/env python3
"""A thought without a picture is quick only if the server still has its long text from the thought before. Is that so at the lamp's own pace: four seconds later, its history grown by one, and a look with a new picture asked in between?

    URL=… KEY=… python3 -B still_known.py       # four stretches of 14 thoughts, one every four seconds: 84 calls, one at a time, some four to six minutes, on a Mac (`sips`)
    python3 -B still_known.py --test

Cloud measured asks right behind one another: 0.34 s to the first word for a text it knows, 1.10 with a picture it hasn't seen (8170617501 on #12192), and said that how long a beginning stays known between two thoughts was not measured. `looks_beside.py` counts
what way C sees and wonders; its thoughts have no history behind them, so its seconds can't say this (Light, 8210792050).
The opening is this checkout's, twice over, some 9,000 tokens as on the lamp; behind it a history that grows by a moment and an answer each time, the same in both ways. In turns, a stretch each:
- `today`: the newest picture in the thought · `beside`: a look of its own first, a short ask with that picture; then the thought, told in words, with none
The first of each stretch isn't counted: there nothing can be known yet.
**Bars, set before any run, on `beside`:**
| | |
|---|---|
| the first word within 0.6 s | 9 of 10: it stays known. 3 of 10 and fewer: it doesn't, and way C brings no seconds, whatever it sees. Between: *sometimes*, as if two machines took turns; that's the server's, and named to its owner |
| the whole thought within 2 s | 9 of 10 |
| the look and the thought together | no bar; that's how old what it sees is when the thought is there |
*It can't show* the lamp's own road, nor other lamps on the same server at the time. No word of anybody: free photos, made-up moments."""
import base64
import json
import os
import pathlib
import sys
import tempfile
import time
import urllib.error

import how_large
from how_large import middle, pictures, with_me

EVERY_S = 4
MANY = 14
KNOWN_S = 0.6
MOMENT = "A new moment (clock), number {n}.\nIt is 14:{n:02d} on Tuesday.\n{seen}\nNothing heard or happened since your last step (4 s ago)."
SAID = "about: watching\nthought: number {n}, and the light on the wall has moved a little since the last time I looked at it\nseeing: a desk, a lamp and somebody who writes\nattending: thing, the light on the wall\nfeeling: calm\nactions: none"
LOOK = "You are the eyes of a small robot lamp. In three short lines: what is there, who and what they do, and what one would look at twice."


def picture(one):
    return {"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + one}}


def thought(way, n, made):
    """The `n`th thought of a stretch: the opening, all before it, and its own moment."""
    texts = with_me.texts(with_me.LAMP / "thought")
    opening = texts["character"] + "\n" + texts["steps"] + "\n\n" + texts["manners"] + "\n\n" + texts["record"]
    before = [one for k in range(n) for one in ({"role": "user", "content": MOMENT.format(n=k, seen="The room is quiet.")}, {"role": "assistant", "content": SAID.format(n=k)})]
    if way == "today":
        now = [{"type": "text", "text": MOMENT.format(n=n, seen="Your camera's newest picture is attached (0 s ago).")}, picture(made[n % len(made)])]
    else:
        now = MOMENT.format(n=n, seen="What your eyes saw a second ago: a desk, somebody at it who writes; the lamp's light on the wall.")
    return [{"role": "system", "content": opening + "\n\nYour day so far, as an example of how you think:\n" + opening}, *before, {"role": "user", "content": now}]


def stretch(way, made, ask, turn, clock=time.monotonic, sleep=time.sleep):
    """[(the look's seconds or 0, to the thought's first word, to its end)] of each thought but the first."""
    out, due = [], clock()
    for n in range(MANY):
        sleep(max(0.0, due - clock()))
        due = max(due, clock()) + EVERY_S
        try:
            look = 0.0
            if way == "beside":
                look = ask([{"role": "system", "content": LOOK}, {"role": "user", "content": [{"type": "text", "text": f"Picture {turn}.{n}"}, picture(made[(n + turn) % len(made)])]}])[1]
            first, whole = ask(thought(way, n, made[turn:] + made[:turn]))[:2]
        except (OSError, ValueError) as why:
            print(f"call failed: {way} {n} {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
            if isinstance(why, urllib.error.HTTPError) and why.code < 500:
                break
            continue
        if n:
            out.append((look, first, whole))
    return out


def tell(rows):
    print("| | thoughts | first word, s | known: within 0.6 s | the whole, s | nine in ten | within 2 s | the look, s | look and thought, s |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|")
    for way, its in rows.items():
        if its:
            whole = sorted(one[2] for one in its)
            print(f"| {way} | {len(its)} | {middle([one[1] for one in its]):.2f} | {sum(one[1] <= KNOWN_S for one in its)} | {middle(whole):.2f} | {whole[len(whole) * 9 // 10]:.2f} | {sum(one <= 2 for one in whole)} | {middle([one[0] for one in its]):.2f} | {middle([one[0] + one[2] for one in its]):.2f} |")
    for way, its in rows.items():
        print(f"\n{way}, the first word of each: " + " ".join(f"{one[1]:.2f}" for one in its))
    its = rows["beside"]
    if len(its) < 20:
        print("\n- **too few answers: no verdict**")
        return None
    known, quick = sum(one[1] <= KNOWN_S for one in its) / len(its), sum(one[2] <= 2 for one in its) / len(its)
    said = "stays known" if known >= 0.9 else "doesn't stay known" if known <= 0.3 else "sometimes known"
    print(f"\n- **its text {said}: {100 * known:.0f} of 100, bar 90** · **whole within 2 s: {100 * quick:.0f} of 100, bar 90, {'held' if quick >= 0.9 else 'missed'}**")
    return said, quick >= 0.9


def run(made, ask=how_large.call, **clocks):
    rows = {"today": [], "beside": []}
    for turn, way in enumerate(("today", "beside", "beside", "today")):
        rows[way] += stretch(way, made, ask, turn, **clocks)
    return tell(rows)


def test():
    made, now, had = [f"p{n}" for n in range(10)], [0.0], []

    def server(keeps, machines=1):
        """Knows what it was asked last, if no new picture is with it; each ask in turn to one of its machines."""
        kept, turn = [[] for _ in range(machines)], [0]

        def ask(messages):
            mine = turn[0] % machines
            turn[0] += 1
            last = messages[-1]["content"]
            known = keeps and isinstance(last, str) and kept[mine][:2] == messages[:2]
            if len(messages) > 2:
                kept[mine] = messages if isinstance(last, str) else []
            had.append((now[0], len(messages)))
            now[0] += (1.0 if len(messages) == 2 and not isinstance(last, str) else 0.3 if known else 1.1) + 0.9
            return (0.3 if known else 1.1), (0.3 if known else 1.1) + 0.9
        return ask
    clocks = {"clock": lambda: now[0], "sleep": lambda s: now.__setitem__(0, now[0] + s)}
    assert run(made, server(True), **clocks) == ("stays known", True)
    thoughts = [at for at, many in had if many > 2]
    assert len(had) == 84 and all(later - at >= 1.9 for at, later in zip(thoughts, thoughts[1:]))
    assert run(made, server(False), **clocks) == ("doesn't stay known", True)
    assert run(made, lambda messages: (0.4, 2.5), **clocks) == ("stays known", False)
    odd = iter(range(10**6))
    assert run(made, lambda messages: (0.3 if next(odd) % 4 < 2 else 1.1, 1.5), **clocks)[0] == "sometimes known"

    def broken(messages):
        raise OSError
    assert run(made, broken, **clocks) is None
    one, two = thought("beside", 3, made), thought("beside", 4, made)
    assert two[:7] == one[:7] and len(two) == len(one) + 2 and thought("today", 3, made)[:-1] == one[:-1] and isinstance(one[-1]["content"], str)
    print("ok")


def main():
    if "--test" in sys.argv:
        return test()
    photos = [one for one in json.loads((how_large.HERE.parents[1] / "see-count/questions.json").read_text(encoding="utf-8")) if one["kind"] == "doing" and one["people"]]
    folder = pathlib.Path(tempfile.mkdtemp(prefix="still-known-"))
    made = [base64.b64encode(pictures.as_the_lamp_sees(one, folder, longest=800)[0]).decode() for one in photos]
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    return run(made)


if __name__ == "__main__":
    main()
