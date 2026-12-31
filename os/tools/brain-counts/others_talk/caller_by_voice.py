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
at least 1 s before the line was over. Then a line may be cut by it, and that is counted next. Under 30 questions of the first kind, or 30 told of the third: NOT COUNTED."""
import collections, contextlib, gzip, json, os, re, statistics, sys, tempfile

LONG_MS, CALL = 1_800, re.compile(r"\blamps?\b", re.I)


@contextlib.contextmanager
def opened(folder, name):
    path = os.path.join(folder, name)
    with (open(path) if os.path.exists(path) else gzip.open(path + ".gz", "rt")) as file:
        yield file


def lines_of(run):
    cases, asks, over, offs = [], collections.defaultdict(list), {}, []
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
            if topic.startswith("call/"):
                if body.get("at_us"):
                    offs.append(at - body["at_us"] / 1_000)
            elif topic == "hearing/turn":
                if body.get("state") == "ended":
                    over.setdefault(body["line"], at)
            elif body.get("since_name") and body.get("until_us"):
                asks[body["line"]].append((at, body["until_us"] / 1_000, (body.get("name_in_line") or {}).get("after_other")))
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
        others = [one for one in said if one["voice"] != call["voice"]]
        kinds = []
        for at, until, another in its:
            until += off
            behind = sum(max(0, min(one["to"], until) - max(one["from"], last)) for one in others)
            since = sum(max(0, min(one["to"], until) - max(one["from"], call["from"])) for one in others)
            kind = "others, long" if behind >= LONG_MS else "others, short" if behind > 200 else "the caller alone" if since <= 200 else "in turns"
            kinds.append((kind, another, at - last))
        yield {"kinds": kinds, "over": over[line] - last if line in over else None}


def report(lines, out=print):
    count = collections.Counter((kind, another) for line in lines for kind, another, _ in line["kinds"])
    out("| who had spoken by then | questions | another | the same | not known |\n|---|---:|---:|---:|---:|")
    total = {}
    for kind in ("others, long", "others, short", "the caller alone", "in turns"):
        total[kind] = sum(n for key, n in count.items() if key[0] == kind)
        out(f"| {kind} | {total[kind]} | {count[(kind, True)]} | {count[(kind, False)]} | {count[(kind, None)]} |")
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
        put("bus.jsonl", [{"t": "call/pause", "at": start + 100, "b": {"at_us": 105_000}}, ask(5_500, 5_000, None), ask(7_500, 7_000, False), ask(9_500, 9_000, True), {"t": "hearing/turn", "at": start + 13_000, "b": {"line": "x", "state": "ended"}}])
        got = list(lines_of(run))
    assert got == [{"kinds": [("the caller alone", None, -500), ("others, short", False, 1_500), ("others, long", True, 3_500)], "over": 7_000}], got
    with tempfile.TemporaryDirectory() as run:
        put("cases.jsonl", [{"said": [say(0, 3_000, "A", "Hey Lamp, one"), say(3_500, 8_000, "B", "well")]}, {"said": [say(12_000, 15_000, "C", "Hey Lamp, two"), say(15_500, 16_500, "B", "so"), say(17_000, 18_000, "C", "yes")]}])
        put("bus.jsonl", [{"t": "call/pause", "at": start, "b": {"at_us": 1}}, ask(14_000, 13_500, False), ask(17_900, 17_500, True)])
        assert [[kind[:2] for kind in line["kinds"]] for line in lines_of(run)] == [[("the caller alone", False), ("in turns", True)]]
    good = {"kinds": [("the caller alone", False, 0), ("others, long", True, 2_000)], "over": 5_000}
    wrong, blind = {"kinds": [("the caller alone", True, 0)], "over": 5_000}, {"kinds": [("others, long", None, 2_000)], "over": 5_000}
    unknown = {"kinds": [("the caller alone", None, 0)], "over": 5_000}
    for some, wanted in (([good] * 40, "**HELD"), ([good] * 40 + [wrong] * 3, "**MISSED"), ([good] * 40 + [wrong] * 3 + [unknown] * 90, "**MISSED"), ([dict(good, kinds=good["kinds"][1:])] * 40 + [unknown] * 90, "under 30"), ([good] * 40 + [blind] * 41, "**MISSED"), ([dict(good, over=2_500)] * 40, "**MISSED"), ([good] * 20, "under 30")):
        told = []
        report(some, told.append)
        assert told[-1].strip().startswith(wanted), told
    print("all as it should be")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:]:
        report([line for run in sys.argv[1:] for line in lines_of(run)])
    else:
        sys.exit(__doc__)
