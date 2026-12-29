#!/usr/bin/env python3
"""How often does the lamp ask a room about something nobody said to it?

    asks_about_nothing.py --test
    asks_about_nothing.py BUS.jsonl[.gz] [MORE …] [--from "2026-12-29 08:02"] [--to "2026-12-29 18:57"]     # no model, seconds; numbers, times and codes, no word

At 11:45 on 29 December it had taken something for a stop, and asked aloud whether it had been one, into the talk of others (#13122, 8176149275). They all turn round for that: it's worse than a false look.

Three things in the program lead to such a question, and each is a row:
- a line it took for a call though no words came of it: "you can ask for it to be said again" (`held.rs`, `called_no_words`)
- a line in which something sounded like a stop: "if you cannot tell, ask them whether you should stop" (`lib.rs`, `over_note`)
- a wish it had taken from something said near it, and a job a stop had come before: it asks by itself (`owed.rs`)

Of each: did it say anything, and was there a question in that? A question counts as **about nothing** when all of this is so:
- nobody called it by a hand on it, or by typing
- in the ten seconds before that line began nobody had said anything to it with words
- the line had no word, or its words were not surely for it: its name wasn't confirmed in them
What else is known stands beside it: whether the ears are sure of a person in it (`person_sure` over 50), whether others spoke within the ten seconds before or until it had asked, whether anybody said something to it within ten seconds after.

"About what it heard" goes by a few words in the lamp's own question ("stop", "say", "hear", "catch", "mean", "me?"): rough, so each one is listed by its time, for whoever may read the record.

And what it was taken for a call by (`why`), with whether its first reader had made words of it that the better one then took back: `pai-mind` lets such a line go on as "somebody spoke to you" since contract 0.540
(`read_better`), though the yes "that was for me" was given on those very words. `turned`: somebody was turned to the lamp as it came (`faced`).

**A line it took for its own by words that were gone again** gets a look and no word from Wednesday's build on (`read_better`). That's right among others, and it may cost something inside a talk with it, where the talk speaks for the lamp too and not
the words alone (Builder 4, #13122 8178246516). So these stand in a table of their own, by whether a talk with it was open just before, with what became of them. *No bar:* where they had to say it again inside a talk, somebody looks at each.

**Bar, set before the first run, over the two days together:** six or more about nothing, by the rough words too: a row of its own. Two or fewer: one evening's oddity. Between: whoever leads the rows says."""
import argparse
import collections
import contextlib
import datetime
import gzip
import io
import json
import re
import sys
import tempfile

ZONE = datetime.timezone(datetime.timedelta(hours=7))
BEFORE, AFTER, SURE = 10_000, 10_000, 50
TOPICS = ("hearing/line", "call/verdict", "voice/line", "act/request", "mind/decision", "world/state")
OWED = {"ask whether they meant you with something they said": "a wish it wasn't sure was one", "ask whether you still should do what a stop came before": "a job a stop came before"}
HEARD = re.compile(r"\b(stop|said|say|saying|hear|heard|catch|caught|mean|meant|(for|to|at|call\w*|need\w*) me)\b", re.I)


def rows_of(paths):
    for path in paths:
        with (gzip.open(path, "rt") if str(path).endswith(".gz") else open(path)) as lines:
            for line in lines:
                if not any(topic in line for topic in TOPICS):
                    continue
                try:
                    one = json.loads(line)
                except ValueError:
                    continue
                topic, at, body = one.get("t", one.get("topic")), one.get("at", one.get("at_unix_ms")), one.get("b", one.get("body"))
                if topic in TOPICS and at is not None and isinstance(body, dict):
                    yield at / 1000 if at > 1e14 else at, topic, body


def questions(text):
    return [one for one in re.findall(r"[^.!?…]*[.!?…]+", text) if one.strip().endswith("?")]


def print_by(by_why):
    days = sorted({day for _, day in by_why})
    if days:
        print(f"| a line with no words taken for a call, by | {' | '.join(days)} |\n|---|{'---:|' * len(days)}")
        for by in sorted({by for by, _ in by_why}):
            print(f"| {by} | {' | '.join(str(by_why[by, day]) for day in days)} |")
        print()


def count(paths, since=0, until=float("inf")):
    lines, verdicts, replies, owed, says, asked = {}, {}, collections.defaultdict(list), {}, {}, {}
    worded_once, for_me, open_talk, looked = set(), set(), {}, False
    for at, topic, body in sorted(rows_of(paths), key=lambda one: one[0]):
        if topic == "world/state":
            looked = body.get("conversation_open") is True
        if topic == "hearing/line" and body.get("line") not in open_talk:
            open_talk[body.get("line")] = looked  # as it stood before the line was anybody's
        if topic == "call/verdict" and (body.get("called") or {}).get("why") == "for_me":
            for_me.add(body.get("line"))
        if topic == "hearing/line" and (body.get("words") or "").strip():
            worded_once.add(body.get("line"))
        if topic == "hearing/line" and body.get("final"):
            lines[body.get("line")] = (lines.get(body.get("line"), (at,))[0], body)  # its first end, its last words
        elif topic == "call/verdict" and body.get("settled") and body.get("line"):
            verdicts[body["line"]] = body  # the last one counts
        elif topic == "voice/line" and body.get("text") and body.get("by") != "person":
            if body.get("answers"):
                replies[body["answers"]].append((at, body["text"]))
            if body.get("ask"):
                asked[body["ask"]] = (at, body["text"])
        elif topic == "act/request" and (kind := OWED.get((body.get("action") or {}).get("what"))):
            owed.setdefault(body.get("id"), (at, kind))
        elif topic == "mind/decision":
            says.update({said: body.get("cause_id") for said in body.get("says") or []})
    if not verdicts:
        raise SystemExit("No settled verdict in this record.")

    def opens(name):
        return bool((verdicts.get(name, {}).get("called") or {}).get("open"))
    spoken = [(at - ((body.get("sound") or {}).get("for_ms") or 0), at, name, opens(name)) for name, (at, body) in lines.items() if body.get("words")]
    tally, listed = collections.defaultdict(collections.Counter), []

    by_why, day = collections.Counter(), lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%d %b")

    def add(kind, begun, ended, name, said, hand, sure_for_it, person, by="-", turned="-"):
        its = tally[kind]
        its["lines"] += 1
        if not said:
            return
        its["said something"] += 1
        put = [one for _, text in said for one in questions(text)]
        if not put:
            return
        its["asked"] += 1
        last = said[-1][0]
        to_it = any(over >= begun - BEFORE and start < begun and mine and whose != name for start, over, whose, mine in spoken)
        if hand or sure_for_it or to_it:
            return
        rough = any(HEARD.search(one) for one in put)
        others = any(over >= begun - BEFORE and start < last and not mine and whose != name for start, over, whose, mine in spoken)
        answered = any(last <= over and start <= last + AFTER and mine and whose != name for start, over, whose, mine in spoken)
        its["about nothing"] += 1
        its["… by its words about what it heard"] += rough
        its["… into others' talk"] += others and rough
        its["… somebody said something to it then"] += answered and rough
        if rough:
            clock = datetime.datetime.fromtimestamp(ended / 1000, ZONE).strftime("%d %b %H:%M:%S")
            listed.append((ended, f"| {clock} | {kind} | {by} | {turned} | {person} | {'yes' if others else 'no'} | {'yes' if answered else 'no'} |"))

    for name, (at, body) in lines.items():
        if not since <= at < until or not opens(name):
            continue
        verdict, sure = verdicts[name], body.get("person_sure")
        why = verdict["called"].get("why")
        worded = bool((body.get("words") or "").strip())
        by = f"{why}, its words taken back" if not worded and name in worded_once else str(why)
        if not worded:
            by_why[by, day(at)] += 1
        if worded and not verdict.get("stop_sound"):
            continue
        person = "not said" if sure is None else "a person" if sure > SURE else "no person"
        kind = "words, and something like a stop in them" if worded else f"no words, taken for a call ({person} by the ears)"
        add(kind, at - ((body.get("sound") or {}).get("for_ms") or 0), at, name, replies[name], why in ("touch", "typed"), worded and bool(verdict.get("name_confirmed")), person, by, "yes" if body.get("faced") else "no")
    for ask, (at, kind) in owed.items():
        if since <= at < until:
            said = [asked[one] for one in asked if one == ask or says.get(one) == ask]
            add(kind, at, at, ask, said, False, False, "-")
    gone = collections.Counter()
    for name, (at, body) in lines.items():
        if since <= at < until and name in for_me and name in worded_once and not (body.get("words") or "").strip():
            where = "a talk with it was open" if open_talk.get(name) else "none was open"
            again = any(at < over and start <= at + AFTER and mine and whose != name for start, over, whose, mine in spoken)
            gone[where, "lines"] += 1
            gone[where, "it said something"] += bool(replies[name])
            gone[where, "nothing said, and they spoke to it within 10 s"] += again and not replies[name]
    kinds = ("lines", "it said something", "nothing said, and they spoke to it within 10 s")
    print(f"| taken for its own by words that were gone again | {' | '.join(kinds)} |\n|---|---:|---:|---:|")
    for where in ("a talk with it was open", "none was open"):
        print(f"| {where} | {' | '.join(str(gone[where, kind]) for kind in kinds)} |")
    print()
    print_by(by_why)
    names = ["lines", "said something", "asked", "about nothing", "… by its words about what it heard", "… into others' talk", "… somebody said something to it then"]
    print(f"| what it goes back to | {' | '.join(names)} |\n|---|{'---:|' * len(names)}")
    for kind in sorted(tally):
        print(f"| {kind} | {' | '.join(str(tally[kind][name]) for name in names)} |")
    if listed:
        print("\n| when the line was over | what it goes back to | taken for a call by | turned to it | by the ears | others spoke | somebody said something to it then |\n|---|---|---|---|---|---|---|")
        print("\n".join(row for _, row in sorted(listed)))
    found = len(listed)
    print(f"\n{found} about nothing: " + ("a row of its own" if found >= 6 else "an oddity" if found <= 2 else "between the bars"))
    return found


def test():
    row = lambda at, topic, body: json.dumps({"t": topic, "at": at, "b": body}) + "\n"

    def line(at, name, open_=True, why="for_me", says=None, words="x", stop=False, named=False, **more):
        text = row(at, "hearing/line", {"line": name, "final": True, "words": words, "sound": {"for_ms": 1_000}, **more})
        text += row(at + 100, "call/verdict", {"line": name, "settled": True, "stop_sound": stop, "name_confirmed": named, "called": {"open": open_, "why": why if open_ else None}})
        return text + (row(at + 3_000, "voice/line", {"by": "lamp", "answers": name, "text": says}) if says else "")
    ask = "Oh. Was that a stop?"
    cases = [
        (line(100_000, "a", stop=True, says=ask), 1),
        (line(94_000, "o", open_=False) + line(100_000, "a", words=None, person_sure=3, says="Did you say something?"), 1),
        (line(100_000, "a", stop=True, says=ask, named=True), 0),  # it was called by name
        (line(95_000, "b", says="Yes.") + line(100_000, "a", stop=True, says=ask), 0),  # they were talking with it
        (line(80_000, "b", says="Yes.") + line(100_000, "a", stop=True, says=ask), 1),
        (line(100_000, "a", words=None, why="touch", says="Did you say something?"), 0),
        (line(100_000, "a", stop=True, says="I'll be quiet."), 0),
        (line(100_000, "a", stop=True, says="Shall I bring up the light?"), 0),  # not about what it heard
        (line(100_000, "a", says=ask), 0),  # no doubt in it: not ours
        (line(100_000, "a", open_=False, stop=True), 0),
        (line(50_000, "z") + row(100_000, "act/request", {"id": "w", "action": {"kind": "talk", "what": next(iter(OWED))}}) + row(101_000, "mind/decision", {"cause_id": "w", "says": ["s"]}) + row(104_000, "voice/line", {"by": "lamp", "ask": "s", "text": "Did you mean me?"}), 1),
    ]
    for n, (text, want) in enumerate(cases):
        with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as file:
            file.write(text)
            file.flush()
            got = count([file.name])
            assert got == want, (n, got, want)
            assert count([file.name], since=200_000) == 0
    # Its first words are taken back by the better reader: it's a line without words, and one end, the first.
    back = line(100_000, "a", words="made up", person_sure=90, says="Did you say something?")
    back += row(101_500, "hearing/line", {"line": "a", "final": True, "again": "none", "person_sure": 90, "sound": {"for_ms": 1_000}})
    with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as file, io.StringIO() as out:
        file.write(back)
        file.flush()
        with contextlib.redirect_stdout(out):
            assert count([file.name]) == 1
        assert "| for_me, its words taken back | 1 |" in out.getvalue() and "for_me, its words taken back | no | a person" in out.getvalue(), out.getvalue()
        assert "| none was open | 1 | 1 | 0 |" in out.getvalue() and "| a talk with it was open | 0 | 0 | 0 |" in out.getvalue(), out.getvalue()
    # Inside a talk, let go with a look, and they say it again. The mind takes its yes back with the words.
    talk = row(98_000, "world/state", {"conversation_open": True}) + line(100_000, "a", words="made up", person_sure=90)
    talk += row(101_500, "hearing/line", {"line": "a", "final": True, "again": "none", "person_sure": 90, "sound": {"for_ms": 1_000}})
    talk += row(101_600, "call/verdict", {"line": "a", "settled": True, "called": {"open": False}}) + line(106_000, "b", says="Half past four.")
    with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as file, io.StringIO() as out:
        file.write(talk)
        file.flush()
        with contextlib.redirect_stdout(out):
            assert count([file.name]) == 0
        assert "| a talk with it was open | 1 | 0 | 1 |" in out.getvalue(), out.getvalue()
        print(out.getvalue())
    print("ok")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--test", action="store_true")
    parser.add_argument("days", nargs="*")
    parser.add_argument("--from", dest="begin")
    parser.add_argument("--to")
    args = parser.parse_args()
    ms = lambda text: datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000
    if args.test:
        test()
    elif not args.days:
        sys.exit("which day?")
    else:
        count(args.days, ms(args.begin) if args.begin else 0, ms(args.to) if args.to else float("inf"))
