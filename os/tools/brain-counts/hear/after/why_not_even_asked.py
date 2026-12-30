"""why_not_even_asked.py: the lamp heard something like its name while others spoke, and nobody was asked whose the words are. Which way out did it take, and what would asking cost?

    python3 -B why_not_even_asked.py RUN…                 of played calls held by the ear and "not asked" (`why_the_ear_held.py`); hearing/line hearing/turn call/pause call/verdict name/heard
    python3 -B why_not_even_asked.py --day RECORD[,HH:MM-HH:MM]…  how often that happens in a day as it is; hearing/line hearing/turn name/heard
    python3 -B why_not_even_asked.py --test

Prints 4490 and 4491 (30 Dec): 10 of 15 calls held were never asked about, though the name was heard at 0.6 and more. By the code (`ear.rs`, `called_beside.rs`), the first that holds:
  asked later     it was asked, more than 5 s after the last word: the better reader was late
  too weak        heard at 0.6 to 0.9: from 0.9 on alone is anybody asked
  a call before it  a sure name was heard in the same open line before: that call has its turn first
  none of these   sure, the first in its line, and never asked: the reading itself failed, or something nobody has thought of
Print 4497 found what nobody had thought of: in 5 of the 10 the line with the call's words begins only 0.8 to 3.7 s *after* the call began, so its name lies before it, and `named()` lets go of a name from before the open line.
So beside it: by how many seconds the name lies before that line's own beginning (`start_us`, laid on the record's clock), and what stood before it: a line that was over in the middle of the call, or none.
By the prints' own column at most five of the ten are "too weak", and four are enough for a piece. **What isn't known, and set before any run: whether asking costs little, on the 29th, among people, at most ten more questions an hour.** Each asks the mind once or more and opens the better reader.
The mind decides then whose the words are, as now: a wrong sound costs a question and cuts nobody. Times and counts, no word of anybody's."""
import collections, datetime, json, os, sys, tempfile

import where_it_stood as W
import why_the_ear_held as H
from bare_greeting import find
from lines import messages

SAID_BEFORE, OPENS, SURE = 500, 0.6, 0.9
WHY = ("asked later", "too weak", "a call before it", "none of these")


def heard(path, within=lambda at: True):
    """Of each hearing of the name: since when it may have been said, and its surest; and of each line since when and until when it stood open, and when it was asked about."""
    names, lines = {}, {}
    for at, topic, body in messages(path, ("hearing/line", "hearing/turn", "name/heard")):
        if not within(at):
            continue
        if topic == "name/heard":
            key = body.get("hearing") or f"at {at}"
            one = names.setdefault(key, [at - body["ago_ms"] - SAID_BEFORE, 0.0])
            one[0], one[1] = min(one[0], at - body["ago_ms"] - SAID_BEFORE), max(one[1], body["score"])
        elif body.get("line"):
            line = lines.setdefault(body["line"], {"from": at, "to": None, "asked": [], "start": None, "lag": None})
            since = body.get("start_us") if topic == "hearing/line" else body.get("since_us") if body["state"] == "speaking" else None
            if since:
                line["start"] = since / 1000 if line["start"] is None else min(line["start"], since / 1000)
                line["lag"] = at - since / 1000 if line["lag"] is None else min(line["lag"], at - since / 1000)
            if topic == "hearing/turn" and body["state"] == "ended" or topic == "hearing/line" and body.get("final"):
                line["to"] = line["to"] or at
            if topic == "hearing/line" and body.get("since_name") and body.get("words"):
                line["asked"].append(at)
    return list(names.values()), lines


def stood_before(call, names, lines):
    """Of the first line with the call's words: by how much the name lies before its beginning, and what was there as it was said."""
    # The ears' clock beside the record's: whatever was told soonest behind its own beginning.
    lag = min((line["lag"] for line in lines.values() if line["lag"] is not None), default=0)
    begins = lambda line: line["from"] if line["start"] is None else line["start"] + lag
    its = min((lines[name] for name in call["lines"] if name in lines), key=begins, default=None)
    name = min((at + SAID_BEFORE for at, score in names if score >= OPENS and call["from"] - SAID_BEFORE <= at + SAID_BEFORE <= call["to"] + 2_000), default=None)
    if its is None or name is None:
        return None, "not known"
    if begins(its) <= name:
        return (begins(its) - name) / 1000, "it lies in it"
    over = [line["to"] for line in lines.values() if line is not its and begins(line) < name and (line["to"] or float("inf")) > name]
    return (begins(its) - name) / 1000, "none" if not over else "one that never ended" if None in over else f"one, over {(max(over) - call['from']) / 1000:.1f} s behind the call's beginning"


def why(call, names, lines):
    its = [lines[name] for name in call["lines"] if name in lines]
    if any(at > call["to"] for line in its for at in line["asked"]):
        return "asked later"
    if call["name"] < SURE:
        return "too weak"
    if any(score >= SURE and line["from"] <= at < call["from"] - 2 * SAID_BEFORE and (line["to"] or float("inf")) > call["from"] for line in its for at, score in names):
        return "a call before it"
    return "none of these"


def tell(run):
    names, lines = heard(find(run))
    calls = [{**call, "why_not": why(call, names, lines)} for call in H.held(run) if call["why"] == "not asked"]
    print(f"\n{os.path.basename(run)}: {len(calls)} calls held and never asked about in time\n| call | why | the name | its line was open before the call, s | first asked, s after the last word | the name lies before that line by, s | another line stood open as it was said |\n|---|---|---:|---:|---:|---:|---|")
    for call in calls:
        its = [lines[name] for name in call["lines"] if name in lines]
        before = max((call["from"] - line["from"] for line in its), default=0) / 1000
        later = min((at - call["to"] for line in its for at in line["asked"] if at > call["to"]), default=None)
        early, other = stood_before(call, names, lines)
        call["early"] = early
        print(f"| {call['case'][-4:]} | {call['why_not']} | {call['name']:.2f} | {before:.1f} | {'never' if later is None else f'{later / 1000:.1f}'} | {'–' if early is None else f'{early:.1f}'} | {other} |")
    return calls


def verdict(calls):
    many = collections.Counter(call["why_not"] for call in calls)
    print("\n" + ", ".join(f"{one} {many[one]}" for one in WHY) + f" of {len(calls)}")
    says = "WORTH A PIECE, if it costs little: too weak" if many["too weak"] >= 4 else "too weak: not enough of them"
    print(says)
    before = sum((call.get("early") or 0) > 0 for call in calls)
    print(f"the name lies before the line with the words in {before} of {len(calls)}: " + ("A PIECE OF ITS OWN" if before >= 4 else "not enough for a piece"))
    return says


def day(path, hours=None):
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, datetime.timezone(datetime.timedelta(hours=7))).strftime("%H:%M")
    within = (lambda at: hours[0] <= clock(at) < hours[1]) if hours else (lambda at: True)
    names, lines = heard(find(path), within)
    stood = sorted(lines.values(), key=lambda line: line["from"])
    # In a line that somebody had begun before it, so that what follows may be others' as well.
    beside = [(at, score) for at, score in names if any(line["from"] < at < (line["to"] or float("inf")) for line in stood)]
    times = [line["from"] for line in stood]
    # Only the time in which anybody spoke at all, by ten minutes: a quiet night would make any number small.
    took = len({at // 600_000 for at in times}) / 6
    sure, weak = sum(score >= SURE for _, score in beside), sum(OPENS <= score < SURE for _, score in beside)
    asks = sum(len(line["asked"]) for line in stood)
    rate = weak / took if took else 0.0
    print(f"\n{os.path.basename(path)}{' ' + '-'.join(hours) if hours else ''}: {took:.1f} hours with somebody speaking, {len(stood)} lines, {asks} questions whose the words are")
    print(f"the name in a line already begun: {sure} times sure, {weak} times at 0.6 to 0.9, so {rate:.1f} more an hour")
    says = "TOO SHORT" if took < 2 else "CHEAP" if rate <= 10 else "TOO DEAR"
    print(says)
    return says


def test():
    clock = 1_798_000_000_000
    with tempfile.TemporaryDirectory() as run:
        said, bus = [], []

        def put(at, topic, body):
            bus.append({"at": clock + round(at * 1000), "t": topic, "b": body})

        def call(n, name, line=None, asked=None):
            """Each two minutes behind the last; its last word at 3 s."""
            t, line = n * 120, line or f"l-{n}"
            said.append({"id": f"many-{n:02}-1", "said": [{"from": clock + t * 1000, "to": clock + (t + 3) * 1000, "words": "Hey Lamp, how far away is the moon?"}]})
            if line == f"l-{n}":
                put(t - 5, "hearing/turn", {"line": line, "state": "speaking", "since_us": 1})
            put(t + 1, "name/heard", {"score": name, "ago_ms": 300, "hearing": n + 1})
            if asked:
                put(t + asked, "hearing/line", {"line": line, "since_name": True, "until_us": n, "words": "hey lamp how far away is the moon"})
            put(t + 100, "hearing/line", {"line": line, "words": "how far away is the moon", **({"final": True} if n != 2 else {})})
        call(0, 0.75)
        call(1, 0.95)
        call(2, 0.95)
        call(3, 0.96, line="l-2")
        call(4, 0.95, asked=20)
        with open(run + "/cases.jsonl", "w") as rows, open(run + "/bus.jsonl", "w") as told:
            rows.writelines(json.dumps(one) + "\n" for one in said)
            told.writelines(json.dumps(one) + "\n" for one in sorted(bus, key=lambda one: one["at"]))
        got = tell(run)
        assert [one["why_not"] for one in got] == ["too weak", "none of these", "none of these", "a call before it", "asked later"], [one["why_not"] for one in got]
        assert verdict(got).startswith("too weak: not enough") and verdict([got[0]] * 4).startswith("WORTH")
        names, lines = heard(find(run))
        at = clock + 1_000_000
        late = {"case": "x", "from": at, "to": at + 3_000, "lines": ["n"]}
        two = {"o": {"from": at - 9_000, "to": at + 1_900, "asked": [], "start": 1_000.0, "lag": at - 10_000.0}, "n": {"from": at + 1_800, "to": at + 60_000, "asked": [], "start": 11_700.0, "lag": at - 9_900.0}}
        assert stood_before(late, [[at + 300 - SAID_BEFORE, 0.95]], two) == (1.4, "one, over 1.9 s behind the call's beginning"), stood_before(late, [[at + 300 - SAID_BEFORE, 0.95]], two)
        assert stood_before({**late, "lines": ["o"]}, [[at + 300 - SAID_BEFORE, 0.95]], two)[1] == "it lies in it"
        assert len(names) == 5 and len(lines) == 4 and day(run) == "TOO SHORT"
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:2] == ["--day"]:
        for one in sys.argv[2:]:
            path, _, hours = one.partition(",")
            day(os.path.expanduser(path.rstrip("/")), hours.split("-") if hours else None)
    else:
        verdict([call for folder in sys.argv[1:] for call in tell(os.path.expanduser(folder.rstrip("/")))])
