#!/usr/bin/env python3
"""If the judge is told how sure the ear was of a person, does that number come in time, or would it have to be asked twice?

    python3 -B -I number_late.py --bus BUS... [--from HH:MM] [--to HH:MM]      BUS as changed.py; no model, no word printed
    python3 -B -I number_late.py --test

The judge is asked at a pause, with what `hearing/line` has then, and its answer stands at the line's end if nothing it was told has changed (`call.rs`, `still_applies`). `person_sure` is asked
for beside the words and nobody waits for it: today only its side of 50 counts, so a late 99 changes nothing. Told as it is, a number that comes behind the pause's words means a second question.
Of each line that was settled without a call by its name, and had the same words at its last pause and at its end:
  there with the pause                  asked once, with the number
  later, still before the end           the pause was told again with it
  only at the end                       asked again as the line ends: whoever waits for an answer waits for that
  another number at the end             the same
  never                                 asked as today
Beside it, for those at the end, how much later than the pause's words the end came: were the question put as the number comes and not before, that is how long there'd be for it.
Set before the run: of the lines for the lamp, "only at the end" and "another" together in at most 1 of 10, else the number has to come with the pause first, and the mend waits for that."""
import argparse, collections, datetime, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import changed

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("hearing/line", "call/verdict")
WHEN = ("there with the pause", "later, still before the end", "only at the end", "another number at the end", "never")


def lay_out(bus):
    pauses, over, to = {}, {}, {}
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        name = body.get("line")
        if topic == "hearing/line" and name and not body.get("since_name"):
            if body.get("final"):
                over.setdefault(name, (at, body))
            elif body.get("until_us") and body.get("words"):
                one = pauses.get(name)
                if one is None or (one["until"], one["words"]) != (body["until_us"], body["words"]):
                    pauses[name] = {"at": at, "until": body["until_us"], "words": body["words"], "first": body.get("person_sure"), "last": body.get("person_sure")}
                elif body.get("person_sure") is not None:
                    one["last"] = body["person_sure"]
        elif topic == "call/verdict" and name and body.get("settled"):
            called = body.get("called") or {}
            to[name] = "called by its name" if called.get("why") == "name" else "for the lamp" if called.get("open") else "for others or nobody"
    out, apart = [], collections.Counter()
    for name, (at, body) in over.items():
        if name not in to or not body.get("words"):
            continue
        if to[name] == "called by its name" or name not in pauses or changed.plain(pauses[name]["words"]) != changed.plain(body["words"]):
            apart["by its name" if to[name] == "called by its name" else "no pause with words" if name not in pauses else "other words at the end, asked again today too"] += 1
            continue
        one, end = pauses[name], body.get("person_sure")
        known = one["last"]
        when = WHEN[4] if known is None and end is None else WHEN[2] if known is None else WHEN[3] if end is not None and end != known else WHEN[0] if one["first"] is not None else WHEN[1]
        out.append({"to": to[name], "when": when, "gap": at - one["at"], "ms": (body.get("sound") or {}).get("for_ms") or 0})
    return out, apart


def tell(some, apart):
    out = [f"{len(some)} lines asked at a pause with the words of their end; not counted: " + (", ".join(f"{name} {n}" for name, n in apart.items()) or "none"), "", "| the number | for the lamp | for others or nobody |", "|---|---:|---:|"]
    count = lambda when, to: sum(one["when"] == when and one["to"] == to for one in some)
    out += [f"| {when} | {count(when, 'for the lamp')} | {count(when, 'for others or nobody')} |" for when in WHEN]
    late = [one for one in some if one["when"] in WHEN[2:4]]
    gaps, long = sorted(one["gap"] for one in late) or [0], sorted(one["ms"] for one in late) or [0]
    out += ["", f"late ones: the end came {gaps[len(gaps) // 2]} ms behind the pause's words in the middle, one in ten within {gaps[len(gaps) // 10]}; they were {long[len(long) // 2]} ms long in the middle"]
    lamps = [one for one in some if one["to"] == "for the lamp"]
    bad = sum(one["when"] in WHEN[2:4] for one in lamps)
    return "\n".join(out + ["", f"for the lamp {bad} of {len(lamps)} asked twice: " + ("under 20 lines, no verdict" if len(lamps) < 20 else "HELD" if 10 * bad <= len(lamps) else "MISSED: the number has to come with the pause first")])


def test():
    def line(n, first, later, end, to="for_me", said="secret", last="secret"):
        name, at = f"l{n}", n * 10_000
        rows = [(at, "hearing/line", {"line": name, "until_us": at, "words": said, "person_sure": first})]
        rows += [(at + 100, "hearing/line", {"line": name, "until_us": at, "words": said, "person_sure": later})] if later is not None else []
        return rows + [(at + 600, "hearing/line", {"line": name, "final": True, "words": last, "person_sure": end, "sound": {"for_ms": 900}}), (at + 700, "call/verdict", {"line": name, "settled": True, "called": {"open": to != "no", "why": None if to == "no" else to}})]
    bus = line(1, 99, None, 99) + line(2, None, 97, 97) + line(3, None, None, 98) + line(4, 60, None, 90, "no") + line(5, None, None, None) + line(6, 99, None, 99, "name") + line(7, 99, None, 99, said="secret other")
    some, apart = lay_out(bus)
    assert [one["when"] for one in some] == [WHEN[0], WHEN[1], WHEN[2], WHEN[3], WHEN[4]] and sum(apart.values()) == 2, (some, apart)
    text = tell(some * 6, apart)
    assert "| only at the end | 6 | 0 |" in text and "| another number at the end | 0 | 6 |" in text and "for the lamp 6 of 24 asked twice: MISSED" in text and "600 ms behind" in text and "secret" not in text, text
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
        asks.error("the bus of the hours to count")
    changed.WANTED = TOPICS
    inside = lambda at: args.begins <= datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M") < args.ends
    some, apart = lay_out([row for run in args.bus for row in changed.rows(run) if inside(row[0])])
    if not some:
        sys.exit("**NO RESULT:** no line was asked at a pause with the words of its end")
    print(tell(some, apart))


if __name__ == "__main__":
    main()
