#!/usr/bin/env python3
"""Somebody calls the lamp while others talk on, a film say, and is through. What did "whose words are these?" say from then on, and when?

    python3 -B -I through_and_asked.py --cases CASES --bus BUS --journal FILE... [--words]
    python3 -B -I through_and_asked.py --test

CASES, BUS and FILE as second_lines.py; each case is one call with its question, played beside others. No model.
While others talk on in a called line, `pai-hear` tells its words so far again and again (`hearing/line` with `since_name`), and the mind asks which of them are the caller's and whether they
are through (`caller_words` in `for_me.rs`). "They may go on" is right while they speak. Once the *played* question is over it is wrong, and the line stays open for as long as the film talks.
So of each case: every such question, how long before or behind the end of what was played, what was answered, after how long; when the line was over, and whether it was taken.
Then each case under one head, by the questions put behind its end:
  taken before they were through     its line was over by then, or it was taken without any of this
  never asked behind their end       no line of the case was asked about from then on
  only "they may go on"              asked, answered, and each time that
  their words, in time               told which were theirs before the line was over
  their words, too late              told so only behind the line's end
  no answer                          asked, and nothing came at all
`--words` prints the words each question had, for lists we played and nothing else. By the clock of what was played: a word read late counts as behind it, so "behind" begins 1 s after."""
import argparse, collections, datetime, os, re, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import changed, finished, second_lines

TOPICS = ("hearing/line", "call/verdict")
BESIDE = re.compile(r"pai-call: line (\S+), (\d+) words in the line beside others: (.*) \(asked, (\d+) ms\)")
READ_MS = 1_000     # a word is read some moments behind its sound, so a question sooner than that may lack their last one
HEADS = ("taken before they were through", "never asked behind their end", "only \"they may go on\"", "their words, in time", "their words, too late", "no answer")


def lay_out(cases, bus, journal):
    lines, lag = {}, None
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        name = body.get("line")
        if topic == "hearing/line" and name and body.get("start_us"):
            lag = at - body["start_us"] / 1000 if lag is None else min(lag, at - body["start_us"] / 1000)
            one = lines.setdefault(name, {"start": body["start_us"] / 1000, "asks": [], "over": None, "last": at, "taken": None})
            one["last"] = at
            if body.get("final"):
                one["over"] = one["over"] or at
            elif body.get("since_name") and body.get("words"):
                if not one["asks"] or one["asks"][-1]["words"] != body["words"]:
                    one["asks"].append({"at": at, "words": body["words"], "said": None, "took": None})
        elif topic == "call/verdict" and name in lines and body.get("settled") and (body.get("called") or {}).get("open"):
            lines[name]["taken"] = lines[name]["taken"] or at
    for at, text in journal:
        if (found := BESIDE.search(text)) and found[1] in lines:
            # Its question: the newest of as many words that had been told by the time it was put.
            put = at - int(found[4])
            its = [ask for ask in lines[found[1]]["asks"] if len(ask["words"].split()) == int(found[2]) and ask["said"] is None and ask["at"] <= put + 500]
            if its:
                its[-1].update(said=found[3], took=int(found[4]), answered=at)
    out = []
    for parts in cases:
        begins, ends = parts[0]["from"], parts[-1]["to"]
        its = [one for one in lines.values() if one["start"] + lag < ends and (one["over"] or one["last"]) > begins + 200]
        asks = sorted((dict(ask, over=one["over"]) for one in its for ask in one["asks"] if begins <= ask["at"]), key=lambda ask: ask["at"])
        behind = [ask for ask in asks if ask["at"] >= ends + READ_MS]
        theirs = [ask for ask in asks if ask["said"] and ask["said"].endswith("are theirs") and ask["answered"] >= ends]
        taken = min((one["taken"] for one in its if one["taken"]), default=None)
        over = max((one["over"] for one in its if one["over"]), default=None)
        if any(ask["over"] is None or ask["answered"] <= ask["over"] for ask in theirs):
            head = HEADS[3]
        elif theirs:
            head = HEADS[4]
        elif behind:
            head = HEADS[2] if any(ask["said"] == "they may go on" for ask in behind) else HEADS[5]
        else:
            head = HEADS[0] if taken and over and over <= ends + READ_MS else HEADS[1]
        out.append({"from": begins, "ends": ends, "asks": asks, "head": head, "taken": taken, "over": over, "called": bool(asks), "said": " … ".join(part["words"] or "?" for part in parts)})
    return out


def tell(some, words=False):
    middle = lambda values: f"{sorted(values)[len(values) // 2] / 1000:.1f} · {max(values) / 1000:.1f}" if values else "–"
    out = [f"{len(some)} calls beside others, {sum(one['taken'] is not None for one in some)} taken, {sum(one['called'] for one in some)} asked about at all", "", "| behind the end of what was played | calls | taken | its line over behind their end, s: middle · longest |", "|---|---:|---:|---:|"]
    for head in HEADS:
        its = [one for one in some if one["head"] == head]
        if its:
            out.append(f"| {head} | {len(its)} | {sum(one['taken'] is not None for one in its)} | {middle([max(0, one['over'] - one['ends']) for one in its if one['over']])} |")
    every = collections.defaultdict(collections.Counter)
    took = collections.defaultdict(list)
    for one in some:
        for ask in one["asks"]:
            when = "behind their end" if ask["at"] >= one["ends"] + READ_MS else "while they spoke, and 1 s on"
            every[when]["no answer" if ask["said"] is None or ask["said"].startswith("no answer") else "may go on" if ask["said"] == "they may go on" else "theirs"] += 1
            took[when] += [ask["took"]] if ask["took"] is not None else []
    out += ["", "| the question was put | they may go on | which are theirs | no answer | took, s: middle · longest |", "|---|---:|---:|---:|---:|"]
    out += [f"| {when} | {its['may go on']} | {its['theirs']} | {its['no answer']} | {middle(took[when])} |" for when, its in sorted(every.items())]
    for n, one in enumerate(some, 1):
        clock = datetime.datetime.fromtimestamp(one["from"] / 1000, second_lines.ZONE).strftime("%H:%M:%S")
        gone = lambda at: "never" if at is None else f"{(at - one['ends']) / 1000:+.1f} s"
        out += ["", f"{n:02}, {clock}, {one['head']}; its line over {gone(one['over'])}, taken {gone(one['taken'])}" + (f': "{one["said"]}"' if words else "")]
        for ask in one["asks"]:
            out.append(f"  put {gone(ask['at'])}, {len(ask['words'].split())} words: {ask['said'] or 'no answer in the journal'}" + (f", {ask['took'] / 1000:.1f} s" if ask["took"] is not None else "") + (f': "{ask["words"]}"' if words else ""))
    return "\n".join(out)


def test():
    base = 1_798_000_000_000
    case = lambda begins, ends: [{"from": base + begins, "to": base + ends, "words": "Hey Lamp, a question"}]
    line = lambda ms, name, start, said, **more: (base + ms, "hearing/line", {"line": name, "start_us": start * 1000, "words": said, **more})
    asks = lambda ms, name, start, said: line(ms, name, start, said, until_us=ms * 1000, since_name=True)
    opened = lambda ms, name: (base + ms, "call/verdict", {"line": name, "settled": True, "called": {"open": True}})
    says = lambda ms, name, n, what, took: (base + ms, f"x pai-call: line {name}, {n} words in the line beside others: {what} (asked, {took} ms)")
    bus = [line(0, "clock", 0, None), asks(2000, "a", 500, "film one"), asks(5000, "a", 500, "film one two"), line(9000, "a", 500, "film one two three", final=True), opened(9500, "a"),
           asks(24_500, "b", 20_000, "film b two"), line(26_000, "b", 20_000, "film", final=True), asks(44_500, "c", 40_000, "film c two"), line(45_000, "c", 40_000, "film", final=True),
           line(62_500, "d", 60_000, "secret", final=True), opened(62_600, "d"), asks(84_500, "e", 80_000, "film e two"), line(99_000, "e", 80_000, "film", final=True), line(102_000, "f", 100_000, "x"), line(119_000, "f", 100_000, "x", final=True)]
    journal = [says(2600, "a", 2, "they may go on", 590), says(5600, "a", 3, "they may go on", 590), says(25_000, "b", 3, "4 are theirs", 490), says(47_000, "c", 3, "4 are theirs", 2490)]
    some = lay_out([case(1000, 3000), case(20_000, 23_000), case(40_000, 43_000), case(60_000, 63_000), case(80_000, 83_000), case(100_000, 103_000)], bus, journal)
    assert [one["head"] for one in some] == [HEADS[2], HEADS[3], HEADS[4], HEADS[0], HEADS[5], HEADS[1]], [one["head"] for one in some]
    text = tell(some)
    assert "| behind their end | 1 | 2 | 1 | 0.6 · 2.5 |" in text and "| while they spoke, and 1 s on | 1 | 0 | 0 |" in text and "| only \"they may go on\" | 1 | 1 | 6.0 · 6.0 |" in text, text
    assert "film" not in text and "secret" not in text and 'put +2.0 s, 3 words: they may go on, 0.6 s: "film one two"' in tell(some, True), tell(some, True)
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--test", action="store_true")
    asks.add_argument("--cases")
    asks.add_argument("--bus", nargs="+", default=[])
    asks.add_argument("--journal", nargs="+", default=[])
    asks.add_argument("--words", action="store_true")
    args = asks.parse_args()
    if args.test:
        return test()
    if not (args.cases and args.bus and args.journal):
        asks.error("the cases, the bus and the journal of the same list")
    changed.WANTED = TOPICS
    bus = [row for run in args.bus for row in changed.rows(run)]
    seen = collections.Counter(topic for _, topic, _ in bus)
    journal = sorted(finished.rows(args.journal), key=lambda row: row[0])
    there = sum(bool(BESIDE.search(text)) for _, text in journal)
    print("read: " + ", ".join(f"{topic} {seen[topic]}" for topic in TOPICS) + f", answers to \"whose words\" {there}")
    cases = second_lines.cases_of(args.cases)
    some = lay_out(cases, bus, journal) if cases and all(seen[topic] for topic in TOPICS) else []
    matched = sum(ask["said"] is not None for one in some for ask in one["asks"])
    if not some or there and not matched:
        sys.exit("**NO RESULT:** the cases, the bus and the journal don't fit each other")
    print(f"of those answers {matched} lie in a case, each with its question\n")
    print(tell(some, args.words))


if __name__ == "__main__":
    main()
