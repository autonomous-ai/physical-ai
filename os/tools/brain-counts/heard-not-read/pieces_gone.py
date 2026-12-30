#!/usr/bin/env python3
"""In a talk the better reader hears a line in pieces and in one piece. The pieces had words, the one piece none, and the line is over without any. Were they made of a noise, or did somebody speak (hear-m2, #13270, 8228488475, 2)?

    python3 -B -I pieces_gone.py [--from HH:MM --to HH:MM] BUS ...      no model, no word printed
    python3 -B -I pieces_gone.py --test

Topic: hearing/line. Counted are finished lines of every length that aren't read a second time (`again`) and didn't fail, had words while they were open, and none at the end: how many words the longest of their messages had, how long the speech was, and how sure the ears are of a person.
Our own played lines are in it, where there are any.
Set on 31 December before any run: half and more with one or two words and under a second of speech, then it's a chair's noise, and what they said isn't told to the thinking. Half and more with five words and more over two seconds: then it's told, as with a called line (contract 0.577). Between: the number goes to the PM, and
nothing is built."""
import argparse, collections, datetime, os, statistics, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "told_as_finished"))
import changed, second_lines, why_it_took_them

ZONE = datetime.timezone(datetime.timedelta(hours=7))


def gone(bus):
    lines = {}
    for at, topic, body in bus:
        if topic != "hearing/line" or not body.get("line"):
            continue
        one = lines.setdefault(body["line"], {"words": 0, "over": None})
        if body.get("final"):
            one["over"] = one["over"] or body
        else:
            one["words"] = max(one["words"], len(second_lines.plain(body.get("words"))))
    out = []
    for one in lines.values():
        over = one["over"]
        if over and one["words"] and not over.get("words") and not over.get("words_unknown") and not over.get("again"):
            sound = over.get("sound") or {}
            out.append({"words": one["words"], "s": (sound.get("for_ms") or 0) / 1000, "sure": over.get("person_sure"), "by": sound.get("heard_by")})
    return out


def report(rows, out=print):
    out(f"{len(rows)} lines, read by " + ", ".join(f"{by or 'not told'} {n}" for by, n in collections.Counter(row["by"] for row in rows).most_common()))
    if not rows:
        return
    out("| words it had had | lines | under 1 s of speech | 1 to 2 s | 2 s and more | seconds, the middle | a person, 90 and more of 100 |\n|---|---:|---:|---:|---:|---:|---:|")
    for name, low, high in (("one or two", 1, 2), ("three or four", 3, 4), ("five and more", 5, 10**6)):
        its = [row for row in rows if low <= row["words"] <= high]
        if its:
            out(f"| {name} | {len(its)} | {sum(row['s'] < 1 for row in its)} | {sum(1 <= row['s'] < 2 for row in its)} | {sum(row['s'] >= 2 for row in its)} | {statistics.median(row['s'] for row in its):.1f} | {sum((row['sure'] or 0) >= 90 for row in its)} |")
    noise, spoke = sum(row["words"] <= 2 and row["s"] < 1 for row in rows), sum(row["words"] >= 5 and row["s"] >= 2 for row in rows)
    word = "a chair's noise: nothing is told" if 2 * noise >= len(rows) else "somebody spoke: it's told as with a called line" if 2 * spoke >= len(rows) else "between: the number goes to the PM, nothing is built"
    out(f"\none or two words under a second {noise}, five and more over two seconds {spoke}, of {len(rows)}\n**{word}**" + (" *(fewer than 20 lines)*" if len(rows) < 20 else ""))


def test():
    def line(name, before, after, ms, **more):
        return [(1, "hearing/line", {"line": name, "final": False, "words": before}), (2, "hearing/line", {"line": name, "final": True, "words": after, "person_sure": 95, "sound": {"for_ms": ms, "heard_by": "nova"}, **more})]
    bus = line("a", "a secret told to one of us", None, 5_000) + line("b", "Uh", None, 200) + line("c", "a secret", "a secret", 900) + line("d", "a secret", None, 900, again="coming") + line("e", "secret", None, 900, words_unknown=True) + line("f", None, None, 900)
    rows = gone(bus)
    assert [(row["words"], row["s"]) for row in rows] == [(7, 5.0), (1, .2)], rows
    said = []
    report(rows[:1] * 20 + rows[1:] * 5, said.append)
    assert "somebody spoke" in said[-1] and "secret" not in "".join(said)
    report(rows[1:] * 30, said.append)
    assert "a chair's noise" in said[-1]
    report([dict(rows[0], words=3)] * 30, said.append)
    assert "between" in said[-1]
    print("all as it should be")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("bus", nargs="*"), asks.add_argument("--from", dest="since"), asks.add_argument("--to", dest="until"), asks.add_argument("--test", action="store_true")
    given = asks.parse_args()
    if given.test:
        return test()
    if not given.bus:
        asks.error("which records?")
    changed.WANTED, every = ("hearing/line",), []
    minute = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M")
    for name in given.bus:
        rows = gone(sorted((row for row in why_it_took_them.rows([name]) if (not given.since or minute(row[0]) >= given.since) and (not given.until or minute(row[0]) < given.until)), key=lambda row: row[0]))
        print(f"\n## {os.path.basename(name.rstrip('/'))}")
        report(rows)
        every += rows
    if len(given.bus) > 1:
        print("\n## all together")
        report(every)


if __name__ == "__main__":
    main()
