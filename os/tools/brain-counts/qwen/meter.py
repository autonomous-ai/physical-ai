#!/usr/bin/env python3
"""How much goes to our Qwen in an hour, today's build beside the new one? Asks, tokens read, tokens written and pictures, by question. "Nothing changed, nothing sent" (the product owner, 30 Dec).

    meter.py --old SHA 2026-12-30T18:00 2026-12-30T19:00 RECORD JOURNAL... --new SHA 2026-12-30T19:20 2026-12-30T20:20 RECORD JOURNAL...
    meter.py --old SHA FROM TO RECORD JOURNAL...        one build alone
    meter.py --test

RECORD: the folder of the thinking's day.*.jsonl of that build's memory. JOURNAL: `journalctl -o short-unix` of pai-thought and of pai-mind, also .gz. No model, no network, no word printed.
- *begun*: by the record, which has a step, a skill's question and "is it so" as they are asked, also those let go before an answer (dev.sh's `picture_meter.py`). The other questions are only in the journal, as they end: there begun is answered, and what was let go isn't seen. Such a row has a *
- *tokens read*: the service's own count for each answered one; one that was let go is reckoned as the mean of the answered ones of its question, as the service reads a page before it is let go
- *pictures*: as they were sent. By the record for the steps; for the others by the journal's own number where the build writes it, else "–"
- which questions go to our Qwen: all of pai-thought's by their names, and of pai-mind's those whose answer doesn't tell how much was known from before: the talk's service always tells it. The table names them all, so a wrong one can be seen
**No verdict in it.** It says "not whole" where a journal or a record doesn't cover the window, or all journals together have a hole of over two minutes, and then no saving is said."""
import argparse, collections, gzip, pathlib, re, sys, tempfile  # noqa: E401

import picture_meter
import the_way_or_the_service as way

THOUGHTS = ("a step", "whether a skill fits", "where a thing is", "what it sees", "the day so far", "a moment kept", "whether what they wait for is so")
SENT = re.compile(r", pictures (\d+) bytes\s*$")
RECORDED = tuple(picture_meter.QUESTIONS.values())
HOLE = 120_000


def journal(names, since, until):
    """[(what, tokens read or None, written or None, bytes of pictures or None, on our Qwen)], and what is wrong with the journals"""
    out, wrong, seen = [], [], []
    for name in names:
        times = []
        with (gzip.open(name, "rt", errors="replace") if str(name).endswith(".gz") else open(name, errors="replace")) as file:
            for text in file:
                try:
                    at = float(text.split(" ", 1)[0]) * 1000
                except ValueError:
                    continue
                times.append(at)
                found = way.ASK.search(text)
                if not found or not since <= at < until:
                    continue
                one, sent = found.groupdict(), SENT.search(text)
                what = one["what"] or "no name"
                ours = what in THOUGHTS or one["read"] is not None and one["known"] is None
                out.append((what, one["read"] and int(one["read"]), one["wrote"] and int(one["wrote"]), int(sent[1]) if sent else None, ours))
        seen.append([at for at in times if since <= at < until])
    # They are fetched together, so what is missing is missing in all of them. One alone may be still for long: that is what a lamp that asks less does.
    inside = [since] + sorted(at for times in seen for at in times) + [until]
    hole, after = max((b - a, a) for a, b in zip(inside, inside[1:]))
    if hole > HOLE:
        wrong.append(f"the journals: {hole / 1000:.0f} s without a line in any, from {picture_meter.show_time(int(after))[11:19]}")
    wrong += [f"{pathlib.Path(name).name}: not a line in the window" for name, times in zip(names, seen) if not times]
    return out, wrong


def side(sha, since, until, record, names):
    begun = picture_meter.read_record(record, since, until)
    asks, wrong = journal(names, since, until)
    if not begun.usable():
        wrong.append("the record: " + (", ".join(f"{name} {n}" for name, n in begun.audit.items() if name not in ("duplicates", "other rounds")) or "it doesn't reach over the window"))
    if not asks:
        wrong.append("the journals have not one ask")
    exact = any(one[3] is not None for one in asks)
    rows, elsewhere = {}, collections.Counter()
    kinds = collections.defaultdict(list)
    for one in asks:
        if one[4]:
            kinds[one[0]].append(one)
        else:
            elsewhere[one[0]] += 1
    for what in set(kinds) | {name for name, n in begun.asks.items() if n}:
        its = kinds.get(what, [])
        told = [one[1] for one in its if one[1] is not None]
        wrote = [one[2] for one in its if one[2] is not None]
        many = max(begun.asks[what], len(its)) if what in RECORDED else len(its)
        mean = sum(told) / len(told) if told else None
        pictures = begun.sizes[what] if what in RECORDED and not begun.missing[what] else sum(one[3] or 0 for one in its) / 1024 if exact else None
        rows[what] = {"begun": begun.rate(many), "answered": begun.rate(len(its)), "read": None if mean is None else begun.rate(mean * many), "wrote": begun.rate(sum(wrote)), "pictures": None if pictures is None else begun.rate(pictures)}
    every = {key: sum(row[key] or 0 for row in rows.values()) for key in ("begun", "answered", "read", "wrote", "pictures")}
    return {"sha": sha, "rows": rows, "all": every, "wrong": wrong, "elsewhere": elsewhere, "clock": begun.causes["clock"], "change": begun.causes["change"], "hours": (until - since) / 3_600_000}


def tell(sides):
    for one in sides:
        steps = one["clock"] + one["change"]
        print(f"- `{one['sha']}`, {one['hours']:.2f} h: " + ("whole" if not one["wrong"] else "**NOT WHOLE**: " + "; ".join(one["wrong"])) + (f"; of {steps} steps {one['clock']} by the clock, {one['change']} by a change" if steps else ""))
    whole = not any(one["wrong"] for one in sides)
    show = lambda value: "–" if value is None else f"{value:,.0f}"  # noqa: E731
    keys = ("begun", "answered", "read", "wrote", "pictures")
    print("\n| our Qwen, an hour | build | begun | answered | tokens read | written | pictures, KiB | tokens read, less by |\n|---|---|---:|---:|---:|---:|---:|---:|")
    first = sides[0]
    order = sorted({what for one in sides for what in one["rows"]}, key=lambda what: -max((one["rows"].get(what) or {}).get("read") or 0 for one in sides))
    said = {}
    for what in [*order, None]:
        for n, one in enumerate(sides):
            row = one["all"] if what is None else one["rows"].get(what) or dict.fromkeys(keys, 0)
            was = first["all"] if what is None else first["rows"].get(what)
            less = None if not n or not whole or not was or not was["read"] else 1 - (row["read"] or 0) / was["read"]
            name = "**all**" if what is None else what + ("" if what in RECORDED else " *")
            print(f"| {name} | {one['sha'][:10]} | " + " | ".join(show(row[key]) for key in keys) + f" | {'' if not n else '–' if less is None else f'{100 * less:.0f} of 100'} |")
            if n:
                said[what] = less
    print("\nOn the talk's service, not counted: " + " · ".join(f"{one['sha'][:10]} {sum(one['elsewhere'].values()) / one['hours']:.0f} an hour" for one in sides))
    return said


def test():
    import json, os  # noqa: E401
    base = 1_798_000_200_000 // 3_600_000 * 3_600_000

    def play(folder, every, dropped=0, weigh=False, hole=False):
        """An hour: a step each `every` s, `dropped` in ten of a skill's questions let go, and a look; the talk's beside it."""
        rows, lines, k = [], [], 0
        for s in range(0, 3_600, 5):
            at = base + s * 1000
            if s % every == 0:
                rows.append({"by": "stream", "what": "asked", "id": f"s{s}", "at_ms": at, "facts": {"round": 1, "cause": "clock", "model": "qwen", "pictures_kb": 100}})
                lines.append((at + 3_000, "a step, told 1 bytes, functions 0, lines 1; 10000 tokens, 0 known from before, 100 in the answer; headers at 1900 ms, begun at 1900 ms" + (", pictures 102400 bytes" if weigh else "")))
                k += 1
                rows.append({"by": "stream", "what": "asked", "id": f"f{s}", "at_ms": at + 1, "facts": {"round": 1, "cause": "skills", "model": "qwen", "pictures_kb": 0}})
                if k % 10 >= dropped:
                    lines.append((at + 2_000, "whether a skill fits, told 1 bytes, functions 0, lines 1; 4000 tokens, 200 in the answer; headers at 900 ms, begun at 2000 ms"))
            if s % 60 == 0:
                lines.append((at + 100, "what it sees, told 1 bytes, functions 0, lines 1; 500 tokens, 0 known from before, 50 in the answer; headers at 900 ms, begun at 900 ms" + (", pictures 51200 bytes" if weigh else "")))
                lines.append((at + 200, "who a line is for, told 1 bytes, functions 0, lines 1; 600 tokens, 256 known from before, 1 in the answer; headers at 300 ms, begun at 300 ms"))
                lines.append((at + 300, "whose words they are, told 1 bytes, functions 0, lines 1; 260 tokens, 15 in the answer; headers at 900 ms, begun at 900 ms"))
        rows += [{"by": "world", "at_ms": base - 1}, {"by": "world", "at_ms": base + 3_600_000}]
        folder = pathlib.Path(folder)
        folder.mkdir()
        (folder / "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
        lines = [one for one in sorted(lines) if not (hole and 600_000 < one[0] - base < 1_200_000)]
        (folder / "j.txt").write_text("".join(f"{at / 1000:.6f} lamp x[1]: pai-mind: an ask: {text}\n" for at, text in lines))
        return folder, folder / "j.txt"

    def measured(sha, folder, name):
        return side(sha, base, base + 3_600_000, folder, [name])
    with tempfile.TemporaryDirectory() as top:
        old = measured("old", *play(os.path.join(top, "a"), 5, dropped=6))
        new = measured("new", *play(os.path.join(top, "b"), 20, dropped=0, weigh=True))
        said = tell([old, new])
        assert (round(old["rows"]["a step"]["begun"]), round(old["rows"]["a step"]["read"]), round(old["rows"]["a step"]["pictures"])) == (720, 7_200_000, 72_000), old["rows"]["a step"]
        fits = old["rows"]["whether a skill fits"]
        assert (round(fits["begun"]), round(fits["answered"]), round(fits["read"])) == (720, 288, 2_880_000), fits
        assert round(said["a step"], 2) == 0.75 and round(said["whether a skill fits"], 2) == 0.75 and said["what it sees"] == 0 and 0.7 < said[None] < 0.76
        assert old["rows"]["what it sees"]["pictures"] is None and round(new["rows"]["what it sees"]["pictures"]) == 3_000
        assert "whose words they are" in old["rows"] and old["elsewhere"] == {"who a line is for": 60}
        broken = measured("hole", *play(os.path.join(top, "c"), 20, hole=True))
        assert broken["wrong"] and tell([old, broken])[None] is None
        still = os.path.join(top, "still.txt")
        with open(still, "w") as file:
            file.write(f"{base / 1000 + 5:.6f} lamp y[1]: pai-mind: up\n")
        assert not side("two", base, base + 3_600_000, os.path.join(top, "b"), [os.path.join(top, "b", "j.txt"), still])["wrong"], "one journal is still, the other isn't"
        assert side("late", base - 3_600_000, base + 3_600_000, os.path.join(top, "a"), [os.path.join(top, "a", "j.txt")])["wrong"]
    print("\ntest: green")


def main():
    if "--test" in sys.argv:
        return test()
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for name in ("old", "new"):
        parser.add_argument("--" + name, nargs="+", required=name == "old", metavar="SHA FROM TO RECORD JOURNAL...")
    args = parser.parse_args()
    sides = []
    for given in filter(None, (args.old, args.new)):
        if len(given) < 5:
            parser.error("each side is SHA FROM TO RECORD JOURNAL...")
        sha, since, until, record, *names = given
        sides.append(side(sha, picture_meter.time_ms(since), picture_meter.time_ms(until), record, names))
    tell(sides)


if __name__ == "__main__":
    main()
