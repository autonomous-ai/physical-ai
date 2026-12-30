"""why_the_ear_held.py RUN…: a played call among others whose line stood open: a line there can also be cut by the words, so why wasn't it?

    python3 -B why_the_ear_held.py RUN…      the folder of a list, with hearing/line hearing/turn call/pause call/verdict name/heard
    python3 -B why_the_ear_held.py --test

Where others talk without a pause no silence ends the caller's words. For that `pai-hear` has a second way (`called_beside.rs`): from the name on it tells the mind the words
(`hearing/line` with `since_name`), the mind says whose they are and whether they have finished (`call/pause`), and the caller's are cut out of the open line. So of each call held by "the ear"
(`where_it_stood.py`), the first of these that holds, all within 5 s of its last word:
  no name        nothing like its name was heard (0.6), and nobody was asked whose the words are: the way never began
  not asked      the name was heard, and nobody was asked
  not their words  asked, but never with half of the question's words in what was told: the reader hadn't got there, or another's words covered them
  no answer      asked with them, and no answer came, or only that nobody could be asked (`not_known`)
  not finished   answered, and never that they had finished or that somebody else had spoken on
  answered       it was said that they had finished, or that others follow, and the line stood open all the same: the cut itself
Set before any run: one of these behind more than half of the calls held, at four and more, is the next piece. *One play is few; two plays of one build may be laid together.* Times and counts, no word of anybody's."""
import collections, os, sys, tempfile, json

import where_it_stood as W
from bare_greeting import find
from lines import messages

WHY = ("no name", "not asked", "not their words", "no answer", "not finished", "answered")
ASKS = ("hearing/line", "call/pause")


def held(run):
    asked, said = collections.defaultdict(list), collections.defaultdict(list)
    for at, topic, body in messages(find(run), ASKS):
        if topic == "hearing/line" and body.get("since_name") and body.get("words"):
            asked[body["line"]].append((at, body.get("until_us"), W.own(body["words"])))
        elif topic == "call/pause" and body.get("line") and body["finished"] in ("yes", "no"):
            said[body["line"]].append((at, body.get("until_us"), body))
    questions = {(case, since): words for case, since, _, words in W.played(run)}
    for call in W.stations(run):
        if call["where"] != "the ear":
            continue
        words, last = questions[call["case"], call["from"]], call["to"] + W.WITHIN
        asks = [one for line in call["lines"] for one in asked[line] if call["from"] <= one[0] <= last]
        theirs = [one for one in asks if len(words & one[2]) * 2 >= len(words)]
        untils = {until for _, until, _ in theirs}
        answers = [body for line in call["lines"] for at, until, body in said[line] if until in untils and at <= last]
        done = [body for body in answers if body.get("theirs") or body.get("others_follow")]
        why = ("no name" if call["name"] < 0.6 else "not asked") if not asks else "not their words" if not theirs else "no answer" if not answers else "answered" if done else "not finished"
        yield {**call, "why": why, "asks": len(asks), "theirs": len(theirs), "answers": len(answers)}


def tell(run):
    calls = list(held(run))
    print(f"\n{os.path.basename(run)}: {len(calls)} calls held by the ear")
    print("| call | why it wasn't cut by the words | asked | with half of its words | answers to those | line over, s after its last word | the name |\n|---|---|---:|---:|---:|---:|---:|")
    for one in calls:
        over = "never" if one["over"] == float("inf") else f"{one['over'] / 1000:.1f}"
        print(f"| {one['case'][-4:]} | {one['why']} | {one['asks']} | {one['theirs']} | {one['answers']} | {over} | {one['name']:.2f} |")
    return calls


def verdict(calls):
    many = collections.Counter(one["why"] for one in calls)
    first, most = (many.most_common(1) or [("", 0)])[0]
    says = "FEW, no piece named" if len(calls) < 4 else f"NEXT: {first}" if most * 2 > len(calls) else "NO ONE PIECE"
    print("\n" + ", ".join(f"{why} {many[why]}" for why in WHY) + f" of {len(calls)}. {says}")
    return says


def test():
    clock = 1_798_000_000_000
    with tempfile.TemporaryDirectory() as run:
        said, bus = [], []

        def call(n, name=0.8, asks=(), over=60.0):
            """Each two minutes behind the last; its last word at 3 s, its line open for a minute more. An ask: when, whether with its words, and the answer that came."""
            t, line = n * 120, f"l-{n}"
            tell_ = lambda at, topic, body: bus.append({"at": clock + round((t + at) * 1000), "t": topic, "b": {"line": line, **body} if topic != "name/heard" else body})
            said.append({"id": f"many-{n:02}-1", "said": [{"from": clock + t * 1000, "to": clock + (t + 3) * 1000, "words": "Hey Lamp, how far away is the moon?"}]})
            tell_(-5, "hearing/turn", {"state": "speaking", "since_us": 1})
            tell_(1, "name/heard", {"score": name, "ago_ms": 300})
            for at, its, answer in asks:
                until = round((t + at) * 1e6)
                tell_(at, "hearing/line", {"since_name": True, "until_us": until, "words": "hey lamp how far away is the moon" if its else "we went on Tuesday"})
                tell_(at + 0.1, "call/pause", {"until_us": until, "finished": "asked"})
                if answer is not None:
                    tell_(at + 0.8, "call/pause", {"until_us": until, **answer})
            tell_(3 + over, "hearing/line", {"words": "how far away is the moon we went on Tuesday", "final": True})
        call(1, name=0.3)
        call(2)
        call(3, asks=[(2, False, {"finished": "no"})])
        call(4, asks=[(3.5, True, None), (4.5, True, {"finished": "not_known"})])
        call(5, asks=[(3.5, True, {"finished": "no"}), (5, True, {"finished": "no"})])
        call(6, asks=[(3.5, True, {"finished": "yes", "theirs": [0, 7]})])
        call(7, asks=[(4, True, {"finished": "no", "others_follow": True})])
        call(8, asks=[(30, True, {"finished": "yes", "theirs": [0, 7]})])
        call(9, asks=[(3.5, True, {"finished": "yes", "theirs": [0, 7]})], over=2.0)
        with open(run + "/cases.jsonl", "w") as rows, open(run + "/bus.jsonl", "w") as told:
            rows.writelines(json.dumps(one) + "\n" for one in said)
            told.writelines(json.dumps(one) + "\n" for one in sorted(bus, key=lambda one: one["at"]))
        got = tell(run)
        # The ninth was cut in time; the eighth was asked about only when it was too late.
        assert [one["why"] for one in got] == ["no name", "not asked", "not their words", "no answer", "not finished", "answered", "answered", "not asked"], [one["why"] for one in got]
        assert verdict(got) == "NO ONE PIECE" and verdict(got[:3]).startswith("FEW") and verdict([got[1]] * 3 + got[:2]) == "NEXT: not asked"
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    else:
        together = [one for folder in sys.argv[1:] for one in tell(os.path.expanduser(folder.rstrip("/")))]
        verdict(together)
