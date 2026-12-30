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
the words alone (Builder 4, #13122 8178246516). So these stand in a table of their own, by whether a talk with it was open just before, with what became of them; whether it was let go is the mind's own word (`mind/decision`, `no_words`), as one of somebody in need isn't. *No bar:* where they had to say it again inside a talk, somebody looks at each.

**A second lamp in the room** (30 December, hear-m2 #13165 8204799019) says its trouble aloud, and ours answers it. Its lines are nobody's who talks with ours, so they no longer keep a question from counting as about nothing. And what comes within ten
seconds behind one of them stands apart, in no bar: the sound of that lamp may be what was asked about.

**Bar, set before the first run, over the two days together:** six or more about nothing, by the rough words too: a row of its own. Two or fewer: one evening's oddity. Between: whoever leads the rows says."""
import argparse
import bisect
import collections
import contextlib
import datetime
import gzip
import io
import json
import re
import sys
import tempfile

# The sentences of trouble a second lamp says, by hear-m2's measure (`hear/after/their_lines.py` at 8bbb8ad3d8): three in four of a line's words are of them. For counts alone, never for the lamp.
LAMPS = set("sorry i couldn't could you ask me again in a moment my thoughts are slow just now answer that asking the to i'm can't reach internet".split())
LAMPS_OWN = {"sorry", "again", "slow", "answer", "thoughts", "ask"}
WORLD, WHEN = re.compile(r'"(?:t|topic)": ?"world/state"'), re.compile(r'"(?:at|at_unix_ms)": ?(\d+(?:\.\d+)?)')
OWN = re.compile(r'"at_ms": ?(\d+)')
TALKS = re.compile(r'"conversation_open": ?(true|false)')
ZONE = datetime.timezone(datetime.timedelta(hours=7))
BEFORE, AFTER, SURE, FRESH = 10_000, 10_000, 50, 3_000
TOPICS = ("hearing/line", "call/verdict", "voice/line", "act/request", "mind/decision", "world/state")
OWED = {"ask whether they meant you with something they said": "a wish it wasn't sure was one", "ask whether you still should do what a stop came before": "a job a stop came before"}
HEARD = re.compile(r"\b(stop|said|say|saying|hear|heard|catch|caught|mean|meant|(for|to|at|call\w*|need\w*) me)\b", re.I)


def rows_of(paths):
    last = None
    for path in paths:
        with (gzip.open(path, "rt") if str(path).endswith(".gz") else open(path)) as lines:
            for line in lines:
                if not any(topic in line for topic in TOPICS):
                    continue
                # The world is most of the record, some kilobytes at a time: only what's asked of it is read, and it's kept once a second or as it changes.
                if WORLD.search(line) and (when := WHEN.search(line)) and (talks := TALKS.search(line)):
                    at, talks = float(when[1]), talks[1] == "true"
                    at = at / 1000 if at > 1e14 else at
                    if not (last and last[1] == talks and 0 <= at - last[0] < 1_000):
                        last = at, talks
                        own = OWN.search(line)
                        yield at, "world/state", {"conversation_open": talks, "at_ms": int(own[1]) if own else None}
                    continue
                try:
                    one = json.loads(line)
                except ValueError:
                    continue
                topic, at, body = one.get("t", one.get("topic")), one.get("at", one.get("at_unix_ms")), one.get("b", one.get("body"))
                if topic in TOPICS and at is not None and isinstance(body, dict):
                    if topic == "world/state":  # one a second, some kilobytes each: only what's asked of it is kept
                        body = {"conversation_open": body.get("conversation_open"), "at_ms": body.get("at_ms")}
                    yield at / 1000 if at > 1e14 else at, topic, body


def a_lamps(words):
    """Whether a line is another lamp's, by its words."""
    words = re.findall(r"[a-z']+", (words or "").lower())
    return bool(words) and sum(word in LAMPS for word in words) / len(words) >= 0.75 and bool(LAMPS_OWN & set(words))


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
    worded_once, for_me, told, states, let_go = set(), set(), {}, [], set()
    for at, topic, body in sorted(rows_of(paths), key=lambda one: one[0]):
        if topic == "world/state":
            states.append((at, body.get("conversation_open") is True, body.get("at_ms")))
        if topic == "hearing/line":
            told.setdefault(body.get("line"), at)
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
            if body.get("cause") == "line" and body.get("quiet") == "no_words":
                let_go.add(body.get("cause_id"))
            says.update({said: body.get("cause_id") for said in body.get("says") or []})
    if not verdicts:
        raise SystemExit("No settled verdict in this record.")

    def opens(name):
        return bool((verdicts.get(name, {}).get("called") or {}).get("open"))
    spoken = [(at - ((body.get("sound") or {}).get("for_ms") or 0), at, name, opens(name)) for name, (at, body) in lines.items() if body.get("words") and not a_lamps(body["words"])]
    others_lamp = [(at - ((body.get("sound") or {}).get("for_ms") or 0), at, name) for name, (at, body) in lines.items() if a_lamps(body.get("words"))]
    tally, listed, beside = collections.defaultdict(collections.Counter), [], []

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
        # The line itself may be that lamp's.
        if any(over >= begun - BEFORE and start < last for start, over, _ in others_lamp):
            its["beside a second lamp"] += 1
            beside.append(ended)
            return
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
    def before(name):
        """Whether a talk with it was open as the line began, before it was anybody's. The world is told each second: an older word says nothing."""
        at, body = lines[name]
        begun = min(told[name], at - ((body.get("sound") or {}).get("for_ms") or 0))
        # Both were told late: the world has its own time by the clock the ear counts by, and with it the line's first sound has its place.
        near = states[max(0, bisect.bisect_right(states, (at, True, float("inf"))) - 1)] if states else None
        if near and near[2] is not None and body.get("start_us") and abs(by_ear := near[0] - near[2] + body["start_us"] / 1000 - begun) < BEFORE:
            begun += by_ear
        n = bisect.bisect_right(states, (begun, True, float("inf"))) - 1
        return "not known" if n < 0 or begun - states[n][0] >= FRESH else "a talk with it was open" if states[n][1] else "none was open"

    def then(name):
        """Whether they began to say something to it within ten seconds of that line's last sound. By the ear's own clock: a line's words come late, by how long they take to read. A line's id begins with its boot's: another boot's clock is another clock."""
        clock = lambda its: (its.get("start_us") or 0) / 1000
        end = clock(lines[name][1]) + ((lines[name][1].get("sound") or {}).get("for_ms") or 0)
        return any(0 <= clock(body) - end <= AFTER and body.get("start_us") for other, (_, body) in lines.items() if other != name and str(other).split("-line-")[0] == str(name).split("-line-")[0] and (body.get("words") or "").strip() and opens(other))

    gone = collections.Counter()
    for name, (at, body) in lines.items():
        if since <= at < until and name in for_me and name in worded_once and not (body.get("words") or "").strip():
            where, again = before(name), then(name)
            gone[where, "lines"] += 1
            gone[where, "it said something"] += bool(replies[name])
            gone[where, "let go, no words"] += name in let_go
            gone[where, "let go, and they spoke to it within 10 s"] += again and name in let_go
    kinds = ("lines", "it said something", "let go, no words", "let go, and they spoke to it within 10 s")
    print(f"| taken for its own by words that were gone again | {' | '.join(kinds)} |\n|---|---:|---:|---:|---:|")
    for where in ("a talk with it was open", "none was open", "not known"):
        print(f"| {where} | {' | '.join(str(gone[where, kind]) for kind in kinds)} |")
    print()
    print_by(by_why)
    names = ["lines", "said something", "asked", "about nothing", "… by its words about what it heard", "… into others' talk", "… somebody said something to it then", "beside a second lamp"]
    print(f"| what it goes back to | {' | '.join(names)} |\n|---|{'---:|' * len(names)}")
    for kind in sorted(tally):
        print(f"| {kind} | {' | '.join(str(tally[kind][name]) for name in names)} |")
    if listed:
        print("\n| when the line was over | what it goes back to | taken for a call by | turned to it | by the ears | others spoke | somebody said something to it then |\n|---|---|---|---|---|---|---|")
        print("\n".join(row for _, row in sorted(listed)))
    found = len(listed)
    if others_lamp:
        print(f"\na second lamp's lines: {len(others_lamp)}, taken for a call {sum(opens(name) for *_, name in others_lamp)}; {len(beside)} questions within ten seconds of one, in no bar")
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
    # A second lamp: what it says is nobody's talk with ours, and a question right behind it stands apart.
    trouble = "Sorry, my thoughts are slow just now. Ask me again in a moment."
    assert a_lamps(trouble) and not a_lamps("Hey Lamp, what's the time?") and not a_lamps("Could you tell me that?") and not a_lamps(None)
    for text, want, apart in ((line(95_000, "b", words=trouble, says="Yes.") + line(100_000, "a", stop=True, says=ask), 0, 1), (line(80_000, "b", words=trouble, says="Yes.") + line(100_000, "a", stop=True, says=ask), 1, 0),
                              (line(94_000, "c", says="Yes.") + line(95_000, "b", words=trouble) + line(100_000, "a", stop=True, says=ask), 0, 0), (line(100_000, "a", words=trouble, stop=True, says=ask), 0, 1)):
        with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as file, io.StringIO() as out:
            file.write(text)
            file.flush()
            with contextlib.redirect_stdout(out):
                assert count([file.name]) == want, text
            assert f"; {apart} questions within ten seconds of one" in out.getvalue(), out.getvalue()
    # Its first words are taken back by the better reader: it's a line without words, and one end, the first.
    back = line(100_000, "a", words="made up", person_sure=90, says="Did you say something?")
    back += row(101_500, "hearing/line", {"line": "a", "final": True, "again": "none", "person_sure": 90, "sound": {"for_ms": 1_000}})
    with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as file, io.StringIO() as out:
        file.write(back)
        file.flush()
        with contextlib.redirect_stdout(out):
            assert count([file.name]) == 1
        assert "| for_me, its words taken back | 1 |" in out.getvalue() and "for_me, its words taken back | no | a person" in out.getvalue(), out.getvalue()
        assert "| not known | 1 | 1 | 0 | 0 |" in out.getvalue() and "| a talk with it was open | 0 | 0 | 0 | 0 |" in out.getvalue(), out.getvalue()
    # Let go with a look: was a talk open, and did they say it again? The mind takes its yes back with the words.
    def played(begins, late=0, state=99_500, is_open=True, boot=True, quiet="no_words", own=False, ear=100_000):
        """The line's sound is from 100 to 101 s; the next one to it begins at `begins` and takes a second."""
        text = row(state, "world/state", {"conversation_open": is_open, **({"at_ms": state} if own else {})}) + row(100_200, "world/state", {"conversation_open": False, **({"at_ms": 100_200} if own else {})})
        text += line(101_000, "k-line-1", words="made up", person_sure=90, start_us=ear * 1000)
        text += row(102_500, "hearing/line", {"line": "k-line-1", "final": True, "again": "none", "person_sure": 90, "start_us": ear * 1000, "sound": {"for_ms": 1_000}})
        text += row(102_600, "call/verdict", {"line": "k-line-1", "settled": True, "called": {"open": False}})
        text += row(102_700, "mind/decision", {"cause": "line", "cause_id": "k-line-1", **({"quiet": quiet} if quiet else {"said": True})})
        text += line(begins + 1_000 + late, "k-line-2" if boot else "q-line-1", start_us=begins * 1000)
        with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as file, io.StringIO() as out:
            file.write(text)
            file.flush()
            with contextlib.redirect_stdout(out):
                assert count([file.name]) == 0
            return out.getvalue()
    for begins, late, again in ((100_500, 0, 0), (103_000, 0, 1), (110_000, 1_500, 1), (111_000, 0, 1), (111_001, 0, 0)):
        assert f"| a talk with it was open | 1 | 0 | 1 | {again} |" in played(begins, late), (begins, late)
    assert "| none was open | 1 | 0 | 1 | 1 |" in played(103_000, is_open=False)
    assert "| a talk with it was open | 1 | 0 | 1 | 0 |" in played(103_000, boot=False)
    assert "| a talk with it was open | 1 | 0 | 0 | 0 |" in played(103_000, quiet=None)  # somebody in need: answered, not let go
    assert "| none was open | 1 |" in played(103_000, own=True, ear=100_250) and "| a talk with it was open | 1 |" in played(103_000, own=True, ear=100_150)
    assert "| a talk with it was open | 1 |" in played(103_000, state=97_001) and "| not known | 1 |" in played(103_000, state=97_000)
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
