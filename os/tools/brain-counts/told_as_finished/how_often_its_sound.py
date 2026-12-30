#!/usr/bin/env python3
"""At a pause the mind asks whether they have finished, and is told how it sounded (`sound.finished`, contract 0.546). Nobody waits for that, so a line can go without. How often does it (Stage, #13270, 8231509083, 3)?

    python3 -B -I how_often_its_sound.py [--from HH:MM --to HH:MM] BUS ...      no model, no word printed
    python3 -B -I how_often_its_sound.py --test

Topic: hearing/line. Counted is the first message of each pause (`until_us`), which is the one the mind asks with; those cut out since the name aren't told it and don't count. Smart Turn is asked only of a line with 0.2 s of speech and more, so shorter ones stand apart.
Why it's missing, by two things the record has (after the first run, 0210):
  how much speech      Smart Turn is asked from 0.2 s of *counted* speech on, and `for_ms` runs from the first to the last of it, gaps and all: missing mostly in short lines, it was never asked
  how soon the line    behind the pause, over the soonest line of that reader: missing mostly in the soonest, the words overtook it; missing in late ones as much, it couldn't answer
Set before the second run: a third and less missing of what it is in the soonest quarter by the time of the latest quarter, the words overtake it. About as many in each quarter: it doesn't answer, and that's another fault.
Set on 31 December before any run: with it in 19 of 20 and more, nothing is to be done. Fewer: the mind judges those by their words alone, and it's a piece for the laptop team and Builder 4."""
import argparse, datetime, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import changed, why_it_took_them

ZONE = datetime.timezone(datetime.timedelta(hours=7))


def pauses(bus):
    seen, out = set(), []
    for at, topic, body in bus:
        pause = body.get("until_us")
        if topic != "hearing/line" or not pause or body.get("since_name") or not body.get("words") or (body["line"], pause) in seen:
            continue
        seen.add((body["line"], pause))
        sound = body.get("sound") or {}
        out.append((sound.get("heard_by") or "not told", (sound.get("for_ms") or 0) >= 200, sound.get("finished") is not None, sound.get("for_ms") or 0, at - pause / 1000))
    return out


def report(rows, out=print):
    out("| read by | pauses | told how it sounded | of 100 |\n|---|---:|---:|---:|")
    for by in sorted({row[0] for row in rows}):
        for long, name in ((True, by), (False, by + ", under 0.2 s of speech")):
            its = [row[2] for row in rows if row[:2] == (by, long)]
            if its:
                out(f"| {name} | {len(its)} | {sum(its)} | {100 * sum(its) / len(its):.0f} |")
    for by in sorted({row[0] for row in rows}):
        some = [row for row in rows if row[0] == by and row[1]]
        if len(some) < 40:
            continue
        cells = []
        for name, low, high in (("0.2 to 0.5 s", 200, 500), ("to 1 s", 500, 1_000), ("to 2 s", 1_000, 2_000), ("2 s and more", 2_000, 10**9)):
            its = [row[2] for row in some if low <= row[3] < high]
            cells.append(f"{name}: {its.count(False)} of {len(its)}")
        out(f"\n{by}, without it, by the line's length: " + " · ".join(cells))
        some.sort(key=lambda row: row[4])
        first, cells = some[0][4], []
        for n in range(4):
            its = some[n * len(some) // 4:(n + 1) * len(some) // 4]
            cells.append(f"{its[0][4] - first:.0f} to {its[-1][4] - first:.0f} ms: {sum(not row[2] for row in its)} of {len(its)}")
        out(f"{by}, without it, by how soon the line came, over the soonest one: " + " · ".join(cells))
    its = [row[2] for row in rows if row[1]]
    out("\n**" + ("nothing is to be done" if its and 20 * sum(its) >= 19 * len(its) else "too often without") + f": {sum(its)} of {len(its)}**")


def test():
    line = lambda name, pause, done, **more: (1, "hearing/line", {"line": name, "until_us": pause, "words": "a secret", "sound": {"for_ms": 900, "heard_by": "nova", **({} if done is None else {"finished": done})}, **more})
    rows = pauses([line("a", 5, 0), line("a", 5, None), line("a", 9, None), line("b", 5, 80, since_name=True), line("c", None, 3)])
    assert [row[:3] for row in rows] == [("nova", True, True), ("nova", True, False)], rows
    said = []
    report(rows, said.append)
    assert "too often without: 1 of 2" in said[-1] and "secret" not in "".join(said)
    report(rows[:1] * 20, said.append)
    assert "nothing is to be done" in said[-1]
    said.clear()
    report([("nova", True, n >= 20, 300 if n < 20 else 3_000, float(n)) for n in range(80)], said.append)
    assert "0.2 to 0.5 s: 20 of 20" in said[2] and "0 to 19 ms: 20 of 20 · 20 to 39 ms: 0 of 20" in said[3], said
    print("all as it should be")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("bus", nargs="*"), asks.add_argument("--from", dest="since"), asks.add_argument("--to", dest="until"), asks.add_argument("--test", action="store_true")
    given = asks.parse_args()
    if given.test:
        return test()
    if not given.bus:
        asks.error("which records?")
    changed.WANTED = ("hearing/line",)
    minute = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M")
    for name in given.bus:
        print(f"\n## {os.path.basename(name.rstrip('/'))}")
        report(pauses(sorted((row for row in why_it_took_them.rows([name]) if (not given.since or minute(row[0]) >= given.since) and (not given.until or minute(row[0]) < given.until)), key=lambda row: row[0])))


if __name__ == "__main__":
    main()
