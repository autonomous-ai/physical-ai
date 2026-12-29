#!/usr/bin/env python3
"""How sure is the ear that a person speaks, over a day among people? What it would cost to tell the judge so at 50 and more as well, and offer it "nobody".

    python3 -B -I sure_by_day.py --bus BUS... [--from HH:MM] [--to HH:MM]      BUS as changed.py; no model, no word printed
    python3 -B -I sure_by_day.py --test

In an empty room 55 of 66 lines told as somebody's lay between 50 and 95, of 257 really said 3 (print 3536). But those were played near and loud. Real words by day, by what is surely a person's:
  called, "lamp" written          somebody called it: the surest there are, as the lamp's own noise writes no name
  for the lamp, else              its judge took them
  told as somebody's, long        three words and more, a second and more: a noise is hardly ever that long
  told as somebody's, short       may be either
Each by how sure the ear was, and once more those hardly over the room (under 8 dB): a soft voice or a far one.
Set before the run: of the first three together, those under 96 are what a mend might lose. Under 1 in 20: it costs little and may be built. 1 in 20 to 1 in 5: only if the judge is shown to keep
them by their words. More: it isn't built. The soft ones are held to the same by themselves, from 20 lines on."""
import argparse, collections, datetime, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import changed, sure_of_nobody

BANDS = ((0, 50), (50, 80), (80, 96), (96, 101))
SOFT_DB = 8
KINDS = ("called, \"lamp\" written", "for the lamp, else", "told as somebody's, long", "told as somebody's, short", "told as nobody's")


def kind_of(line):
    if line["to"] == "lamp":
        return KINDS[0] if line["named"] else KINDS[1]
    if line["to"] in sure_of_nobody.SOMEBODY:
        return KINDS[2] if line["words"] >= 3 and (line["ms"] or 0) >= 1000 else KINDS[3]
    return KINDS[4] if line["to"] == "nobody" else None


def lines_of(bus):
    named = {body["line"] for _, topic, body in bus if topic == "hearing/line" and body.get("final") and body.get("line") and "lamp" in (body.get("words") or "").lower().replace(",", " ").replace(".", " ").replace("?", " ").replace("!", " ").split()}
    lines, out = {}, []
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        name = body.get("line")
        if topic == "hearing/line" and name and body.get("final"):
            sound, one = body.get("sound") or {}, lines.setdefault(name, {"words": 0, "to": None, "sure": None, "ms": None, "db": None, "named": name in named})
            one["words"] = max(one["words"], len((body.get("words") or "").split()))
            for key, value in (("sure", body.get("person_sure")), ("ms", sound.get("for_ms")), ("db", sound.get("over_room_db"))):
                one[key] = value if value is not None else one[key]
        elif topic == "call/verdict" and name in lines and body.get("settled"):
            lines[name]["to"] = "lamp" if (body.get("called") or {}).get("open") else body.get("said_to")
    return [{**one, "kind": kind} for one in lines.values() if one["words"] and (kind := kind_of(one))]


def tell(some):
    head = " | ".join(f"{a} to {b - 1}" for a, b in BANDS)
    out = [f"{len(some)} lines read and settled", "", f"| sure of a person, of 100 | lines | {head} | not told | 50 to 95, of 100 told |", "|---|---:|" + "---:|" * (len(BANDS) + 2)]
    share = {}

    def row(name, its):
        have = [one["sure"] for one in its if one["sure"] is not None]
        lost = sum(50 <= sure < 96 for sure in have)
        out.append(f"| {name} | {len(its)} | " + " | ".join(str(sum(a <= sure < b for sure in have)) for a, b in BANDS) + f" | {len(its) - len(have)} | {100 * lost / len(have) if have else 0:.0f} |")
        return lost, len(have)
    soft = [one for one in some if one["db"] is not None and one["db"] < SOFT_DB]
    for title, its in (("", some), (", soft or far", soft)):
        for kind in KINDS:
            row(kind + title, [one for one in its if one["kind"] == kind])
        share[title] = row(f"**surely a person's{title}**", [one for one in its if one["kind"] in KINDS[:3]])

    def word(lost, of):
        if of < 20:
            return "under 20 lines, no verdict"
        return "COSTS LITTLE" if 20 * lost < of else "ONLY IF THE WORDS KEEP THEM" if 5 * lost <= of else "NOT TO BE BUILT"
    return "\n".join(out + ["", f"all: {word(*share[''])} · soft or far: {word(*share[', soft or far'])}"])


def test():
    row = lambda n, sure, to, said, ms=1500, db=15: [(n * 10, "hearing/line", {"line": f"l{n}", "final": True, "words": said, "person_sure": sure, "sound": {"for_ms": ms, "over_room_db": db}}),
                                                     (n * 10 + 5, "call/verdict", {"line": f"l{n}", "settled": True, "called": {"open": to == "lamp"}, "said_to": None if to == "lamp" else to})]
    bus = [one for n in range(40) for one in row(n, 99 if n % 8 else 70, "person", "secret one two")] + row(50, 99, "lamp", "Hey Lamp, secret") + row(51, 60, "lamp", "secret") + row(52, 90, "phone", "secret", 300) + row(53, 10, "nobody", "secret") + row(54, 80, "person", "secret one two", 1500, 5) + row(55, None, "person", "secret one two")
    some = lines_of(bus)
    assert collections.Counter(one["kind"] for one in some) == {KINDS[2]: 42, KINDS[0]: 1, KINDS[1]: 1, KINDS[3]: 1, KINDS[4]: 1}, some
    text = tell(some)
    assert "| told as somebody's, long | 42 | 0 | 5 | 1 | 35 | 1 | 15 |" in text and "| **surely a person's** | 44 | 0 | 6 | 1 | 36 | 1 | 16 |" in text and "all: ONLY IF THE WORDS KEEP THEM · soft or far: under 20" in text and "secret" not in text, text
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--test", action="store_true")
    asks.add_argument("--bus", nargs="+", default=[])
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    args = asks.parse_args()
    if args.test:
        return test()
    if not args.bus:
        asks.error("the bus of the day")
    changed.WANTED = sure_of_nobody.TOPICS
    inside = lambda at: args.begins <= datetime.datetime.fromtimestamp(at / 1000, sure_of_nobody.ZONE).strftime("%H:%M") < args.ends
    some = lines_of([row for run in args.bus for row in changed.rows(run) if inside(row[0])])
    if not some:
        sys.exit("**NO RESULT:** no line was read and settled in these hours")
    print(tell(some))


if __name__ == "__main__":
    main()
