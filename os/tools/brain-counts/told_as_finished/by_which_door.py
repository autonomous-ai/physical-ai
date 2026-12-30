#!/usr/bin/env python3
"""Lines by day that the lamp took for its own without its name, read by hand (`heard_unlifted.py --sheet`): those that weren't said to it, by which door did they come in (Builder 4, #13196, 8208234891)?

    python3 -B -I by_which_door.py --marks LN?... --day BUS HH:MM HH:MM [--day ...]      the very stretches and the marks of the sheet; no model, no word printed
    python3 -B -I by_which_door.py --test

For each number of the sheet: its mark, whether the ear's own way ends it, and the door as `why_it_took_them.py` has it: its way in, who had begun the talk, faces, how long nobody had been seen, how sure the ear was
of a person, whether it came over the lamp's voice. And what the judge was told beside the words: the sound of the name, how many lines were said in the minute before and how many of them were the lamp's,
how long ago the lamp last spoke.
A line that was taken and never answered has no decision of its own; it gets its door all the same, as it stood when it was settled.
Set by Builder 4 before the run: five of the six that the ear's way doesn't end by one door, and that is the row's next piece; by five doors, and there is none. A door is the way in with who had begun the talk."""
import argparse, collections, datetime, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import changed, heard_unlifted, why_it_took_them

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = tuple(dict.fromkeys((*heard_unlifted.TOPICS, *why_it_took_them.TOPICS)))


def doors(bus):
    """The door of each line taken, answered or not."""
    answered = {body.get("cause_id") for _, topic, body in bus if topic == "mind/decision" and (body.get("said") or body.get("acts"))}
    taken = [(at + 1, "mind/decision", {"id": f"unanswered-{body['line']}", "cause": "line", "cause_id": body["line"], "said": True}) for at, topic, body in bus
             if topic == "call/verdict" and body.get("settled") and body.get("line") and (body.get("called") or {}).get("open") and body["line"] not in answered]
    return {one["line"]: {**one, "answered": one["line"] in answered} for one in why_it_took_them.lay_out(bus + taken)}


def lay_out(stretches, marks):
    day = [(heard_unlifted.lines_of(bus), []) for bus in stretches]
    some = heard_unlifted.to_read(day)
    if len(marks) != len(some) or set(marks) - set("LN?"):
        sys.exit(f"**NO RESULT:** {len(some)} lines want {len(some)} marks of L, N or ?")
    found = {}
    for bus in stretches:
        found.update(doors(bus))
    out = []
    for n, ((line, gone), mark) in enumerate(zip(some, marks), 1):
        bus = next(bus for bus, (lines, _) in zip(stretches, day) if any(line is one for one in lines))
        lines = next(lines for lines, _ in day if any(line is one for one in lines))
        before = [one for one in lines if line["at"] - 60_000 <= one["at"] < line["at"] and one is not line]
        its = [at for at, topic, body in bus if topic == "voice/line" and body.get("text") and at < line["at"]]
        door = found.get(line["line"]) or {}
        out.append({"n": n, "mark": mark, "gone": gone, "at": line["at"], "sure": line["sure"], "way": door.get("way", "not in the record"), "begun": door.get("begun", "?"), "faces": door.get("faces"), "unseen": door.get("unseen"),
                    "over": door.get("over"), "answered": door.get("answered"), "why": door.get("why"), "score": door.get("score"), "before": len(before), "own": sum(at >= line["at"] - 60_000 for at in its), "last": line["at"] - its[-1] if its else None})
    return out


def report(some, out=print):
    out("| sheet | mark | the ear's way | at | way in | talk begun by | by the judge or | name's sound | faces | nobody seen for | sure of a person | over its voice | lines in the minute before | its own among them | it last spoke | answered |")
    out("|---:|---|---|---|---|---|---|---:|---:|---:|---:|---|---:|---:|---:|---|")
    ago = lambda ms: "" if ms is None else f"{ms / 1000:.0f} s"
    for one in some:
        out(f"| {one['n']} | {one['mark']} | {'ends it' if one['gone'] else 'keeps it'} | {datetime.datetime.fromtimestamp(one['at'] / 1000, ZONE):%H:%M:%S} | {one['way']} | {one['begun']} | {one['why'] or '?'} | {'' if one['score'] is None else round(one['score'], 2)} | "
            f"{'?' if one['faces'] is None else one['faces']} | {ago(one['unseen'])} | {one['sure']} | {'yes' if one['over'] else ''} | {one['before'] + one['own']} | {one['own']} | {ago(one['last'])} | {'yes' if one['answered'] else 'no'} |")
    out("")
    for name, its in (("not said to it, and the ear's way keeps them", [one for one in some if one["mark"] == "N" and not one["gone"]]), ("not said to it, and the ear's way ends them", [one for one in some if one["mark"] == "N" and one["gone"]]),
                      ("the lamp's", [one for one in some if one["mark"] == "L"])):
        kinds = collections.Counter((one["way"], one["begun"]) for one in its).most_common()
        out(f"{name}: {len(its)}. " + "; ".join(f"{way}, begun by {begun} {n}" for (way, begun), n in kinds))
    kept = collections.Counter((one["way"], one["begun"]) for one in some if one["mark"] == "N" and not one["gone"])
    most, all_of = (kept.most_common(1)[0][1] if kept else 0), sum(kept.values())
    out("")
    out("NOT COUNTED: none that it keeps" if not all_of else f"ONE DOOR, {most} of {all_of}" if 6 * most >= 5 * all_of else f"NO DOOR: {len(kept)} doors for {all_of}" if len(kept) >= 5 or len(kept) == all_of else f"between: {len(kept)} doors, {most} of {all_of} by the most used")
    return some


def test():
    base, bus = 1_798_509_600_000, []
    say = lambda at, topic, body: bus.append((base + at, topic, body))

    def line(n, at, speech, open_talk, why="for_me", answered=True):
        name = f"l{n}"
        say(at - 500, "world/state", {"at_ms": at - 500, "conversation_open": open_talk, "people_in_view": 1, "here": {}})
        say(at + 100, "ears/classes", {"status": "scored", "window": {"start_us": (at - 500) * 1000, "end_us": (at + 460) * 1000}, "scores": {"speech": speech}})
        say(at + 700, "hearing/line", {"line": name, "start_us": at * 1000, "final": True, "words": f"secret {n}", "person_sure": 88, "sound": {"for_ms": 400, "over_room_db": 4}})
        say(at + 800, "call/verdict", {"line": name, "settled": True, "score": 0.31, "called": {"open": True, "why": why}})
        if answered:
            say(at + 1_200, "mind/decision", {"id": f"d{n}", "cause": "line", "cause_id": name, "said": True, "acts": []})
            say(at + 3_000, "voice/line", {"text": "Yes?", "answers": name})
    line(0, 10_000, 0.9, False)
    line(1, 20_000, 0.02, True)
    line(2, 30_000, 0.9, True, answered=False)
    line(3, 200_000, 0.02, False)
    some = lay_out([bus], "NNLN")
    assert [(one["gone"], one["way"], one["begun"], one["answered"]) for one in some] == [(False, "no talk open", "the judge", True), (True, "its question", "the judge", True), (False, "its question", "the judge", False), (True, "no talk open", "the judge", True)], some
    assert (some[1]["before"], some[1]["own"], round(some[1]["last"])) == (1, 1, 7_700) and some[0]["score"] == 0.31, some[1]
    lines = []
    report(some, lines.append)
    text = "\n".join(lines)
    assert "keeps them: 1. no talk open, begun by the judge 1" in text and "ONE DOOR, 1 of 1" in text and "secret" not in text and "Yes?" not in text, text
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--test", action="store_true")
    asks.add_argument("--marks")
    asks.add_argument("--day", nargs=3, action="append", default=[], metavar=("BUS", "FROM", "TO"))
    args = asks.parse_args()
    if args.test:
        return test()
    if not (args.marks and args.day):
        asks.error("--marks and --day")
    changed.WANTED = TOPICS
    stretches = []
    for bus, begins, ends in args.day:
        rows = [row for row in why_it_took_them.rows([bus]) if begins <= datetime.datetime.fromtimestamp(row[0] / 1000, ZONE).strftime("%H:%M") < ends]
        missing = [topic for topic in TOPICS if not any(row[1] == topic for row in rows)]
        if missing:
            sys.exit(f"**NO RESULT:** nothing in {begins} to {ends} of " + ", ".join(missing))
        stretches.append(rows)
    report(lay_out(stretches, args.marks))


if __name__ == "__main__":
    main()
