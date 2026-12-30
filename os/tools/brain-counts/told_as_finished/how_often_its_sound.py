#!/usr/bin/env python3
"""At a pause the mind asks whether they have finished, and is told how it sounded (`sound.finished`, contract 0.546). Nobody waits for that, so a line can go without. How often does it (Stage, #13270, 8231509083, 3)?

    python3 -B -I how_often_its_sound.py [--from HH:MM --to HH:MM] BUS ...      no model, no word printed
    python3 -B -I how_often_its_sound.py --test

Topic: hearing/line. Counted is the first message of each pause (`until_us`), which is the one the mind asks with; those cut out since the name aren't told it and don't count. Smart Turn is asked only of a line with 0.2 s of speech and more, so shorter ones stand apart.
Set on 31 December before any run: with it in 19 of 20 and more, nothing is to be done. Fewer: the mind judges those by their words alone, and it's a piece for the laptop team and Builder 4."""
import argparse, datetime, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import changed, why_it_took_them

ZONE = datetime.timezone(datetime.timedelta(hours=7))


def pauses(bus):
    seen, out = set(), []
    for _, topic, body in bus:
        pause = body.get("until_us")
        if topic != "hearing/line" or not pause or body.get("since_name") or not body.get("words") or (body["line"], pause) in seen:
            continue
        seen.add((body["line"], pause))
        sound = body.get("sound") or {}
        out.append((sound.get("heard_by") or "not told", (sound.get("for_ms") or 0) >= 200, sound.get("finished") is not None))
    return out


def report(rows, out=print):
    out("| read by | pauses | told how it sounded | of 100 |\n|---|---:|---:|---:|")
    for by in sorted({row[0] for row in rows}):
        for long, name in ((True, by), (False, by + ", under 0.2 s of speech")):
            its = [row[2] for row in rows if row[:2] == (by, long)]
            if its:
                out(f"| {name} | {len(its)} | {sum(its)} | {100 * sum(its) / len(its):.0f} |")
    its = [row[2] for row in rows if row[1]]
    out("\n**" + ("nothing is to be done" if its and 20 * sum(its) >= 19 * len(its) else "too often without") + f": {sum(its)} of {len(its)}**")


def test():
    line = lambda name, pause, done, **more: (1, "hearing/line", {"line": name, "until_us": pause, "words": "a secret", "sound": {"for_ms": 900, "heard_by": "nova", **({} if done is None else {"finished": done})}, **more})
    rows = pauses([line("a", 5, 0), line("a", 5, None), line("a", 9, None), line("b", 5, 80, since_name=True), line("c", None, 3)])
    assert rows == [("nova", True, True), ("nova", True, False)], rows
    said = []
    report(rows, said.append)
    assert "too often without: 1 of 2" in said[-1] and "secret" not in "".join(said)
    report(rows[:1] * 20, said.append)
    assert "nothing is to be done" in said[-1]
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
