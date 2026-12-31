#!/usr/bin/env python3
"""Somebody calls the lamp among others, has said all of it, and the others talk on in the same line. No wording parts the two (Builder 4 on #13392, 8261623049); would their voices? `pai-hear` asks
that already and tells the mind beside the words (`name_in_line.after_other`). How often is it known, is it right, and how soon behind the caller's last sound? No model; numbers alone, never a word.

    python3 -B -I caller_by_voice.py RUN...        folders with cases.jsonl(.gz) and bus.jsonl(.gz), our own played lists of calls among others
    python3 -B -I caller_by_voice.py --test

The caller is the voice that says the lamp's name in the case; their last sound is the end of their last sentence, by the list. Each question "whose are the words since the name?" (`hearing/line`, since_name)
stands in one of these, by who had spoken up to its last word:
  others, long      somebody else has spoken behind the caller for 1.8 s and longer: the voice can be known, `another` is right
  others, short     for less: it can't be known yet
  the caller alone  nobody else has spoken since the name: `another` is wrong
  in turns          others spoke, and the caller again behind them or beside them: either may be right, so it's shown and not judged
Then each line in which others came: when `another` was first told, and when the line was over, both from the caller's last sound.
Bars, set on 1 January before any run, all three: `another` told in at least half of the questions of the first kind · in at most 1 of 20 of the third where the voice was told at all: the first 3.6 s it never can be, and those would hide the wrong ones · and in the lines it was told in, the middle
at least 1 s before the line was over. Then a line may be cut by it, and that is counted next. Then the questions of the first kind once more, by what lies in the piece the caller is known by: the 1.8 s from the call on (`asks_who_speaks`). "clean": the caller for 1.4 s of it and more, others for 0.2 s at most.
Bar for that, set before its first run: of those told, "another" in at least 4 of 5 where it's clean, and in fewer where others are in it: then it's the caller's piece that has to be better. Under 30 told in either: no verdict.
Last: does "the same", told where it's wrong, keep a line open? Of the questions of the first kind, whose caller is done by the list, how often did the mind say "they may go on" (`call/pause`, `no`), by what it was told of the voice.
Bar for that, set before its first run, where others are in the caller's piece: told "the same", at least 10 of 100 oftener than told nothing: it does harm. Else it does none that shows. Under 20 answered in either: no verdict.
Under 30 questions of the first kind, or 30 told of the third: NOT COUNTED."""
import collections, contextlib, gzip, io, json, os, re, statistics, sys, tempfile

LONG_MS, CALL = 1_800, re.compile(r"\blamps?\b", re.I)


@contextlib.contextmanager
def opened(folder, name):
    path = os.path.join(folder, name)
    with (open(path) if os.path.exists(path) else gzip.open(path + ".gz", "rt")) as file:
        yield file


def lines_of(run):
    cases, asks, over, offs, answered, pauses, began = [], collections.defaultdict(list), {}, [], {}, collections.defaultdict(set), {}
    with opened(run, "cases.jsonl") as file:
        for text in file:
            said = [one for one in json.loads(text).get("said") or [] if one.get("from") and one.get("to") and one.get("voice")]
            call = next((one for one in said if CALL.search(one.get("words") or "")), None)
            if call:
                cases.append((call, said, max(one["to"] for one in said if one["voice"] == call["voice"])))
    with opened(run, "bus.jsonl") as file:
        for text in file:
            if not any(topic in text[:60] for topic in ('"hearing/line"', '"hearing/turn"', '"call/pause"', '"call/verdict"')):
                continue
            row = json.loads(text)
            topic, at, body = row["t"], row["at"], row["b"]
            if topic == "hearing/line" and body.get("start_us"):
                began.setdefault(body["line"], body["start_us"] / 1_000)
            if topic.startswith("call/"):
                if body.get("at_us"):
                    offs.append(at - body["at_us"] / 1_000)
                if topic == "call/pause" and body.get("finished") in ("yes", "no"):
                    answered[body["line"], body["until_us"] / 1_000] = body["finished"]
            elif topic == "hearing/turn":
                if body.get("state") == "ended":
                    over.setdefault(body["line"], at)
            elif body.get("since_name") and body.get("until_us"):
                asks[body["line"]].append((at, body["until_us"] / 1_000, (body.get("name_in_line") or {}).get("after_other")))
            elif body.get("until_us") and body.get("line"):
                pauses[body["line"]].add(body["until_us"] / 1_000)
    if not offs:
        return
    off = statistics.median(offs)
    for line, its in asks.items():
        until = its[0][1] + off
        # The newest call that had begun: the one before it is over, however short the time between them.
        case = max((case for case in cases if case[0]["from"] - 500 <= until and its[0][0] <= max(one["to"] for one in case[1]) + 15_000), key=lambda case: case[0]["from"], default=None)
        if not case:
            continue
        call, said, last = case
        # A call that went well is over by the time the next one speaks: a line begun only after the caller's last sound is somebody
        # else's (hear-m2 on #13392, 8264261127: 15 of 18 lines "with no pause" were such ones).
        if began.get(line, 0) + off > last:
            print("left out: a line begun only after the caller had finished", file=sys.stderr)
            continue
        others = [one for one in said if one["voice"] != call["voice"]]
        within = lambda some: sum(max(0, min(one["to"], call["from"] + LONG_MS) - max(one["from"], call["from"])) for one in some)
        theirs = within(others)
        first = "others are in it" if theirs > 200 else "clean" if within([one for one in said if one["voice"] == call["voice"]]) >= 1_400 else "the caller too short"
        kinds, went, ends = [], [], []
        for at, until, another in its:
            went.append(answered.get((line, until)))
            until += off
            ends.append(until - last)
            behind = sum(max(0, min(one["to"], until) - max(one["from"], last)) for one in others)
            since = sum(max(0, min(one["to"], until) - max(one["from"], call["from"])) for one in others)
            kind = "others, long" if behind >= LONG_MS else "others, short" if behind > 200 else "the caller alone" if since <= 200 else "in turns"
            kinds.append((kind, another, at - last))
        yield {"first": first, "kinds": kinds, "went": went, "ends": ends, "pauses": [(until + off - last, answered.get((line, until))) for until in sorted(pauses[line])], "others": min((one["from"] - last for one in others if one["to"] > last), default=None), "over": over[line] - last if line in over else None}


def report(lines, out=print):
    count = collections.Counter((kind, another) for line in lines for kind, another, _ in line["kinds"])
    out("| who had spoken by then | questions | another | the same | not known |\n|---|---:|---:|---:|---:|")
    total = {}
    for kind in ("others, long", "others, short", "the caller alone", "in turns"):
        total[kind] = sum(n for key, n in count.items() if key[0] == kind)
        out(f"| {kind} | {total[kind]} | {count[(kind, True)]} | {count[(kind, False)]} | {count[(kind, None)]} |")
    pieces = collections.Counter((line["first"], another) for line in lines for kind, another, _ in line["kinds"] if kind == "others, long")
    out("\n| others, long, by the caller's piece | another | the same | not known |\n|---|---:|---:|---:|")
    share = {}
    for first in ("clean", "others are in it", "the caller too short"):
        yes, no = pieces[(first, True)], pieces[(first, False)]
        share[first] = yes / (yes + no) if yes + no >= 30 else None
        out(f"| {first} | {yes} | {no} | {pieces[(first, None)]} |")
    clean, mixed = share["clean"], share["others are in it"]
    out("\nthe caller's piece: " + ("no verdict, under 30 told" if None in (clean, mixed) else "that's where it goes wrong" if clean >= 0.8 and mixed < clean else "it isn't that"))
    goes = collections.Counter((line["first"], another, said) for line in lines for (kind, another, _), said in zip(line["kinds"], line.get("went", ())) if kind == "others, long")
    out("\n| the caller is done, by the caller's piece | the voice was told as | \"they may go on\" | done | no answer | may go on, of 100 answered |\n|---|---|---:|---:|---:|---:|")
    shares = {}
    for first in ("clean", "others are in it", "the caller too short"):
        for another, name in ((True, "another"), (False, "the same"), (None, "not known")):
            on, done = goes[(first, another, "no")], goes[(first, another, "yes")]
            shares[first, another] = 100 * on / (on + done) if on + done >= 20 else None
            out(f"| {first} | {name} | {on} | {done} | {goes[(first, another, None)]} | {f'{100 * on / (on + done):.0f}' if on + done else '-'} |")
    same, nothing = shares["others are in it", False], shares["others are in it", None]
    out("\n\"the same\", told wrongly: " + ("no verdict, under 20 answered" if None in (same, nothing) else "it keeps lines open" if same - nothing >= 10 else "no harm that shows"))
    with_others = [line for line in lines if any(kind.startswith("others") for kind, _, _ in line["kinds"]) and line["over"] is not None]
    told = [(next(after for kind, another, after in line["kinds"] if another and kind.startswith("others")), line["over"]) for line in with_others if any(another and kind.startswith("others") for kind, another, _ in line["kinds"])]
    if told:
        s = lambda values: f"{statistics.median(values) / 1000:.1f}"
        out(f"\nlines in which others came: {len(with_others)}, `another` told in {len(told)}: first {s([a for a, _ in told])} s behind the caller's last sound in the middle, the line over {s([b for _, b in told])} s behind it")
    told_alone = total["the caller alone"] - count[("the caller alone", None)]
    if min(total["others, long"], told_alone) < 30:
        return out(f"\nunder 30 questions of the first kind ({total['others, long']}), or told of the third ({told_alone}): NOT COUNTED")
    long, alone = count[("others, long", True)], count[("the caller alone", True)]
    held = [long * 2 >= total["others, long"], alone * 20 <= told_alone, bool(told) and statistics.median(b - a for a, b in told) >= 1_000]
    out(f"\n**{'HELD' if all(held) else 'MISSED'}:** known {long} of {total['others, long']} (half) · wrong {alone} of {told_alone} told (1 of 20) · sooner by "
        + (f"{statistics.median(b - a for a, b in told) / 1000:.1f} s" if told else "nothing") + " (1 s)")


def test():
    start = 1_798_430_000_000
    with tempfile.TemporaryDirectory() as run:
        put = lambda name, rows: open(os.path.join(run, name), "w").write("\n".join(map(json.dumps, rows)) + "\n")
        say = lambda since, end, voice, words: {"from": start + since, "to": start + end, "voice": voice, "words": words}
        put("cases.jsonl", [{"id": 1, "said": [say(0, 2_000, "B", "well"), say(3_000, 6_000, "A", "Hey Lamp, now"), say(6_500, 12_000, "B", "and then")]}])
        ask = lambda at, until, another: {"t": "hearing/line", "at": start + at, "b": {"line": "x", "since_name": True, "until_us": until * 1_000 + 5_000, "name_in_line": {"word": 1, **({} if another is None else {"after_other": another})}}}
        put("bus.jsonl", [{"t": "call/pause", "at": start + 100, "b": {"at_us": 105_000}}, ask(5_500, 5_000, None), {"t": "hearing/line", "at": start + 6_200, "b": {"line": "x", "until_us": 5_905_000}}, ask(7_500, 7_000, False), ask(9_500, 9_000, True), {"t": "call/pause", "at": start + 9_900, "b": {"line": "x", "until_us": 9_005_000, "finished": "no", "at_us": 9_905_000}}, {"t": "hearing/turn", "at": start + 13_000, "b": {"line": "x", "state": "ended"}}])
        got = list(lines_of(run))
    assert [(one.pop("ends"), one.pop("pauses"), one.pop("others")) for one in got] == [([-1_000, 1_000, 3_000], [(-100, None)], 500)]
    assert got == [{"first": "clean", "kinds": [("the caller alone", None, -500), ("others, short", False, 1_500), ("others, long", True, 3_500)], "went": [None, None, "no"], "over": 7_000}], got
    with tempfile.TemporaryDirectory() as run:
        put("cases.jsonl", [{"said": [say(0, 3_000, "A", "Hey Lamp, one"), say(3_500, 8_000, "B", "well")]}, {"said": [say(12_000, 15_000, "C", "Hey Lamp, two"), say(15_500, 16_500, "B", "so"), say(17_000, 18_000, "C", "yes")]}])
        put("bus.jsonl", [{"t": "call/pause", "at": start, "b": {"at_us": 1}}, ask(14_000, 13_500, False), ask(17_900, 17_500, True)])
        assert [[kind[:2] for kind in line["kinds"]] for line in lines_of(run)] == [[("the caller alone", False), ("in turns", True)]]
    with tempfile.TemporaryDirectory() as run:
        put("cases.jsonl", [{"said": [say(0, 3_000, "A", "Hey Lamp, one"), say(1_000, 8_000, "B", "well")]}, {"said": [say(30_000, 31_000, "A", "Hey Lamp"), say(32_000, 38_000, "B", "well")]}])
        put("bus.jsonl", [{"t": "call/pause", "at": start, "b": {"at_us": 1}}, ask(7_000, 6_500, False), {**ask(37_000, 36_000, True), "b": {**ask(37_000, 36_000, True)["b"], "line": "y"}}])
        assert [line["first"] for line in lines_of(run)] == ["others are in it", "the caller too short"]
    with tempfile.TemporaryDirectory() as run:
        put("cases.jsonl", [{"said": [say(0, 3_000, "A", "Hey Lamp, one"), say(5_000, 9_000, "B", "well")]}])
        begun = lambda name, at, row: {**row, "b": {**row["b"], "line": name, "start_us": at * 1_000}}
        put("bus.jsonl", [{"t": "call/pause", "at": start, "b": {"at_us": 1}}, begun("own", 100, ask(3_300, 2_900, None)), begun("next", 5_100, ask(8_000, 7_500, None))])
        with contextlib.redirect_stderr(io.StringIO()):
            assert len(list(lines_of(run))) == 1
    good = {"first": "clean", "kinds": [("the caller alone", False, 0), ("others, long", True, 2_000)], "over": 5_000}
    wrong, blind = {"first": "clean", "kinds": [("the caller alone", True, 0)], "over": 5_000}, {"first": "clean", "kinds": [("others, long", None, 2_000)], "over": 5_000}
    unknown = {"first": "clean", "kinds": [("the caller alone", None, 0)], "over": 5_000}
    for some, wanted in (([good] * 40, "**HELD"), ([good] * 40 + [wrong] * 3, "**MISSED"), ([good] * 40 + [wrong] * 3 + [unknown] * 90, "**MISSED"), ([dict(good, kinds=good["kinds"][1:])] * 40 + [unknown] * 90, "under 30"), ([good] * 40 + [blind] * 41, "**MISSED"), ([dict(good, over=2_500)] * 40, "**MISSED"), ([good] * 20, "under 30")):
        told = []
        report(some, told.append)
        assert told[-1].strip().startswith(wanted), told
    mixed = {"first": "others are in it", "kinds": [("others, long", False, 2_000)], "over": 5_000}
    for some, wanted in (([good] * 40 + [mixed] * 40, "where it goes wrong"), ([good] * 40 + [mixed] * 20, "no verdict"), ([good] * 40 + [dict(mixed, first="clean")] * 40 + [mixed] * 40, "it isn't that")):
        told = []
        report(some, told.append)
        assert any(row.startswith("\nthe caller's piece: ") and wanted in row for row in told), told
    asked = lambda another, went: {"first": "others are in it", "kinds": [("others, long", another, 2_000)], "went": [went], "over": 5_000}
    for some, wanted in (([asked(False, "no")] * 15 + [asked(False, "yes")] * 10 + [asked(None, "no")] * 10 + [asked(None, "yes")] * 15, "it keeps lines open"), ([asked(False, "no")] * 25 + [asked(None, "no")] * 24, "no harm that shows"), ([asked(False, "no")] * 25 + [asked(None, None)] * 40, "no verdict")):
        told = []
        report(some, told.append)
        assert any(row.startswith('\n"the same", told wrongly: ') and wanted in row for row in told), told
    print("all as it should be")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:]:
        report([line for run in sys.argv[1:] for line in lines_of(run)])
    else:
        sys.exit(__doc__)
