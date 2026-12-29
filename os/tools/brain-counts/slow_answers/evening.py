#!/usr/bin/env python3
"""Row 2 and row 6 over a day among people, the four of these scripts in one print; the day is read once. No model, no word anybody said.

    python3 -B evening.py [--from HH:MM] [--to HH:MM] --journal FILE... RUN        RUN and FILE as slow.py reads them; the journal is `pai-mind`'s
    python3 -B evening.py --test

What each says, and its bar, all set on 28 and 29 December before this day:
  unanswered.py    lines said to the lamp that nobody ever answered: at most 1 in 50
  line_over.py     from their last word until their line is over: the mind's two parts under 0.3 s in the middle, and without them fewer than a sixth fewer answers over 4 s
  waited_for.py    answers that stood ready and waited 0.5 s or more for a question: for "the rest" at most 2 in 100, for any at most 5 in 100
  taken_for_it.py  lines taken by their words alone, with what they have in common: no bar, as somebody has to say first which were wrong
Under 50 lines or answers a bar is neither held nor missed: it says so."""
import argparse
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import among  # it and `unanswered` add their topics to what `slow` reads
import line_over
import slow
import taken_for_it
import unanswered
import waited_for

FEW = 50


def day(run, begins, ends):
    """All rows of it, by the clock. Of the world only who is in view: it is told several times a second."""
    told = []
    for at, topic, body in slow.rows(run):
        if begins <= slow.clock(at)[:5] < ends:
            told.append((at, topic, {"people_in_view": body.get("people_in_view")} if topic == "world/state" else body))
    return sorted(told, key=lambda one: one[0])


def verdict(name, some, most_in_100, of):
    if of < FEW:
        return f"BAR {name}: {some} of {of}, too few to tell"
    return f"BAR {name}: {some} of {of}, {100 * some / of:.1f} in 100, bar {most_in_100}: {'held' if 100 * some <= most_in_100 * of else 'MISSED'}"


def say(told, journals):
    print(f"{len(told)} rows\n\n# lines nobody ever answered")
    out, came = unanswered.tell(told, unanswered.journal_of(journals))
    print("\n".join(out))
    never = [one for one in came if one[2] in NEVER]
    print(verdict("never answered", len(never), 2, len(came)))
    print("\n# until their line is over")
    said = line_over.lay_out(told)
    for name, some in (("all", said), ("somebody else talked meanwhile", [one for one in said if one["among"]]), ("nobody else talked", [one for one in said if not one["among"]])):
        if some:
            print("\n".join(line_over.tell(name, some)))
    if len(said) < FEW:
        print(f"BAR until it is over: {len(said)} answers, too few to tell")
    print("\n# taken by their words alone")
    print("\n".join(taken_for_it.tell(told, {"wrong": [], "unsure": [], "right": []})[0]))
    print("\n# what an answer that stood ready waited for")
    kept, sys.argv = sys.argv, ["waited_for.py", *(part for name in journals for part in ("--journal", name))]
    try:
        waited_for.main()
    finally:
        sys.argv = kept


NEVER = ("the voice", "the mind", "newer unheard", "no decision")


def main(argv):
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("--journal", action="append", required=True)
    asks.add_argument("run")
    args = asks.parse_args(argv)
    say(day(args.run, args.begins, args.ends), args.journal)


def test():
    import base64
    import contextlib
    import io
    import json
    import tempfile
    base, rows = 1_798_000_000_000, []
    row = lambda at, topic, **body: rows.append({"header": {"topic": topic, "at_unix_ms": base + at}, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()})
    for n in range(60):
        at, name, heard = n * 60_000, f"line-{n}", n >= 3
        row(at + 1_400, "hearing/line", line=name, start_us=at * 1000, until_us=(at + 1_000) * 1000, words="secret")
        row(at + 1_900, "call/pause", line=name, until_us=(at + 1_000) * 1000, finished="yes", at_us=(at + 1_900) * 1000)
        row(at + 2_000, "hearing/line", line=name, final=True, start_us=at * 1000, words="secret", sound={"for_ms": 1_000})
        row(at + 2_010, "call/verdict", line=name, settled=True, called={"open": True, "why": "for_me"}, at_us=(at + 2_010) * 1000)
        if heard:
            row(at + 2_800, "act/progress", id=f"s-{name}", kind="speech", what="say", cause=f"d-{name}", status="started", took_ms=300, at_us=(at + 2_800) * 1000)
            row(at + 2_900, "mind/decision", id=f"d-{name}", cause="line", cause_id=name, acts=[], said=True)
        row(at + 3_000, "world/state", people_in_view=1, happened="secret")
    with tempfile.TemporaryDirectory() as folder:
        bus, mind = os.path.join(folder, "bus.jsonl"), os.path.join(folder, "mind.log")
        with open(bus, "w") as file:
            file.writelines(json.dumps(one) + "\n" for one in reversed(rows))
        with open(mind, "w") as file:
            # Two whose better words were read: the one asked something else and got a new talk, the other waited to hear that it's the same.
            for at, name, same in ((1, "line-3", 700), (2, "line-4", 800)):
                if same == 700:
                    file.write(f"{base / 1000 + at:.3f} pai-mind: line {name}: the talk begun beside the question is thrown away: other_words\n")
                file.write(f"{base / 1000 + at + 3:.3f} pai-mind: line {name}: answered; first words 900 ms, the end 3000 ms after it came; 0 acts; model 1: asked at 800 ms, begun at 900 ms, done at 1900 ms\n")
                file.write(f"{base / 1000 + at + 3:.3f} pai-mind: waits for {name}: the talk begun 0 ms, the same request {same} ms, their answer 0 ms, the rest 0 ms, not to be heard 1 ms\n")
        print_ = io.StringIO()
        with contextlib.redirect_stdout(print_):
            main(["--journal", mind, bus])
    text = print_.getvalue()
    # The lamp loses its power in the middle: its clock begins anew, and every answer keeps its times.
    cut = [json.loads(json.dumps(one)) for one in rows]
    for one in (one for one in cut if one["header"]["at_unix_ms"] >= base + 30 * 60_000):
        body = json.loads(base64.b64decode(one["payload_b64"]))
        for name in ("at_us", "start_us", "until_us"):
            if name in body:
                body[name] -= 1_700_000_000
        one["payload_b64"] = base64.b64encode(json.dumps(body).encode()).decode()
    read = lambda some: sorted(((one["header"]["at_unix_ms"], one["header"]["topic"], json.loads(base64.b64decode(one["payload_b64"]))) for one in some), key=lambda one: one[0])
    for lay_out in (lambda told: slow.answers(told, {}, []), among.lay_out):
        assert lay_out(read(cut)) == lay_out(read(rows)), "a second run of the lamp changes a time"
    assert "BAR never answered: 3 of 60, 5.0 in 100, bar 2: MISSED" in text and "57 answers" in text and "secret" not in text, text
    assert "| the same request | 1 | 50.0 | 800 |" in text and "asks something else | 1 | 50.0 | 700 |" in text and "| **any wait** | 1 | 50.0 | 800 |" in text, text
    assert "60 lines the judge took for the lamp by their words" in text, text
    assert verdict("x", 1, 2, 49).endswith("too few to tell") and verdict("x", 1, 2, 50).endswith("held")
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
