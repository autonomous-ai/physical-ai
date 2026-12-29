#!/usr/bin/env python3
"""An empty room, and the judge says "to a person". How sure was the ear that anybody spoke, and how sure is it of people who really did?

    python3 -B -I sure_of_nobody.py --alone BUS [--from HH:MM] [--to HH:MM] --said CASES BUS [--said CASES BUS ...]
    python3 -B -I sure_of_nobody.py --test

BUS as changed.py, CASES as second_lines.py. No model, no word printed. In `--alone` nobody was there: each line read in it is one nobody said, or another lamp's (told apart by nothing here:
long and loud ones may be that). In `--said` only lines that begin while one of ours was played count: somebody said them.
`person_sure` goes with each line's end. Under 50 the judge has "nobody" among its answers and says it 841 times of 850 (#13122, 29 Dec); at 50 and more the word isn't offered (`noise_likelier`,
`for_me.rs`), so those told as a person's lie there by the code. What isn't known is *where* between 50 and 100, and whether real lines lie there too.
Set before the run: L is the number under which 1 of 20 of the said lines lie.
  half or more of the lines nobody said, and told as somebody's, under L     the ear's number parts them: told to the judge it can help
  fewer                                                                      it doesn't part them, and the words alone have to: a count of our Qwen says whether they can
Beside it how long and how loud they were, by the same L: another fact may part them better, and is told, not proposed."""
import argparse, collections, datetime, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import changed, second_lines

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("hearing/line", "call/verdict")
SOMEBODY = ("person", "phone", "self", "pet", "radio")
BANDS = ((0, 50), (50, 70), (70, 80), (80, 90), (90, 96), (96, 101))
FACTS = (("sure", "sure of a person, of 100"), ("ms", "how long, ms"), ("db", "over the room, dB"))


def lines_of(bus):
    lines, lag = {}, None
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        name = body.get("line")
        if topic == "hearing/line" and name and body.get("start_us"):
            lag = at - body["start_us"] / 1000 if lag is None else min(lag, at - body["start_us"] / 1000)
            if body.get("final"):
                sound = body.get("sound") or {}
                one = lines.setdefault(name, {"at": body["start_us"] / 1000, "words": 0, "to": "never settled"})
                one["words"] = max(one["words"], len((body.get("words") or "").split()))
                for key, value in (("sure", body.get("person_sure")), ("ms", sound.get("for_ms")), ("db", sound.get("over_room_db"))):
                    one[key] = value if value is not None else one.get(key)
        elif topic == "call/verdict" and name in lines and body.get("settled"):
            lines[name]["to"] = "lamp" if (body.get("called") or {}).get("open") else body.get("said_to") or "not told"
    return [{**one, "at": one["at"] + lag} for one in lines.values() if one["words"]]


def said_of(cases, bus):
    parts = [part for case in cases for part in case]
    return [line for line in lines_of(bus) if any(part["from"] - 300 <= line["at"] < part["to"] for part in parts)]


def low(values, share=0.05):
    values = sorted(value for value in values if value is not None)
    return values[int(share * len(values))] if values else None


def tell(alone, said):
    out = [f"{len(alone)} lines with words where nobody was, {len(said)} that somebody said", "", "| sure of a person | " + " | ".join(f"{a} to {b - 1}" for a, b in BANDS) + " | not told |", "|---|" + "---:|" * (len(BANDS) + 1)]
    groups = {"nobody there, told as somebody's": [one for one in alone if one["to"] in SOMEBODY], "nobody there, told as nobody's": [one for one in alone if one["to"] == "nobody"], "nobody there, taken for the lamp": [one for one in alone if one["to"] == "lamp"],
              "nobody there, else": [one for one in alone if one["to"] not in (*SOMEBODY, "nobody", "lamp")], "said by somebody, a word or two": [one for one in said if one["words"] <= 2], "said by somebody, three and more": [one for one in said if one["words"] > 2]}
    for name, its in groups.items():
        out.append(f"| {name}, {len(its)} | " + " | ".join(str(sum(one["sure"] is not None and a <= one["sure"] < b for one in its)) for a, b in BANDS) + f" | {sum(one['sure'] is None for one in its)} |")
    wrong = groups["nobody there, told as somebody's"]
    out += ["", "| the fact | L: 1 of 20 said lines lie under it | told as somebody's with nobody there: under L | middle | said: middle |", "|---|---:|---:|---:|---:|"]
    under = {}
    for key, name in FACTS:
        bar, have = low([one[key] for one in said]), [one[key] for one in wrong if one[key] is not None]
        under[key] = (sum(value < bar for value in have), len(have)) if bar is not None else (0, len(have))
        out.append(f"| {name} | {bar if bar is not None else 'not told'} | {under[key][0]} of {under[key][1]} | {low(have, 0.5) if have else '–'} | {low([one[key] for one in said], 0.5)} |")
    some, of = under["sure"]
    word = "UNDER 20 LINES: no verdict" if of < 20 or len(said) < 100 else "THE NUMBER PARTS THEM" if 2 * some >= of else "THE NUMBER DOESN'T PART THEM: the words alone have to"
    return "\n".join(out + ["", word])


def test():
    base = 1_798_000_000_000
    line = lambda ms, name, sure, said="secret", long=300, db=4: (base + ms, "hearing/line", {"line": name, "start_us": ms * 1000 + 1, "final": True, "words": said, "person_sure": sure, "sound": {"for_ms": long, "over_room_db": db}})
    says = lambda ms, name, to: (base + ms, "call/verdict", {"line": name, "settled": True, "called": {"open": to == "lamp"}, "said_to": None if to == "lamp" else to})
    empty = [row for n in range(20) for row in (line(n * 1000, f"e{n}", 60 if n < 12 else 99), says(n * 1000 + 100, f"e{n}", "person"))]
    empty += [line(30_000, "f", 5), says(30_100, "f", "nobody"), line(31_000, "g", 90), says(31_100, "g", "lamp"), line(32_000, "h", 70, None)]
    spoken = [line(n * 1000, f"s{n}", 97 if n % 30 else 50, "secret one two", 1500, 20) for n in range(120)] + [line(200_000, "x", 10)]
    cases = [[{"from": base + n * 1000 - 50, "to": base + n * 1000 + 900, "words": "secret"}] for n in range(120)]
    alone, said = lines_of(empty), said_of(cases, spoken)
    assert (len(alone), len(said)) == (22, 120), (len(alone), len(said))
    text = tell(alone, said)
    assert "| nobody there, told as somebody's, 20 | 0 | 12 | 0 | 0 | 0 | 8 | 0 |" in text and "| sure of a person, of 100 | 97 | 12 of 20 | 60 | 97 |" in text and text.endswith("THE NUMBER PARTS THEM") and "secret" not in text, text
    assert tell([{**one, "sure": 99} if one["to"] == "person" else one for one in alone], said).endswith("have to") and "no verdict" in tell(alone, said[:50])
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--test", action="store_true")
    asks.add_argument("--alone")
    asks.add_argument("--said", nargs=2, action="append", default=[], metavar=("CASES", "BUS"))
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    args = asks.parse_args()
    if args.test:
        return test()
    if not args.alone or not args.said:
        asks.error("the hour alone, and lists somebody was played in")
    changed.WANTED = TOPICS
    inside = lambda row: args.begins <= datetime.datetime.fromtimestamp(row[0] / 1000, ZONE).strftime("%H:%M") < args.ends
    alone, said = lines_of([row for row in changed.rows(args.alone) if inside(row)]), []
    for cases, bus in args.said:
        its = said_of(second_lines.cases_of(cases), list(changed.rows(bus)))
        # Which list it was, by its place alone.
        print(f"list {len(collections.Counter(one['list'] for one in said)) + 1}: {len(its)} lines said")
        said += [{**one, "list": bus} for one in its]
    if not alone or not said:
        sys.exit("**NO RESULT:** no line in one of the two")
    print(tell(alone, said))


if __name__ == "__main__":
    main()
