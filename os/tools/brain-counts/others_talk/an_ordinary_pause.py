#!/usr/bin/env python3
"""52 calls among others were "never asked" at the caller's last word, and 23 of those had a pause to ask at (Builder 4 on #13392, 8263606044). `at_their_last_word.py` knows the question "whose words are these?" alone. But who
calls while nobody else talks is asked the ordinary one at their pause, "have they finished?", and the other only once somebody else has spoken on. So what became of the ordinary one there?

    python3 -B -I an_ordinary_pause.py RUN...        the folders of caller_by_voice.py; no model, never a word
    python3 -B -I an_ordinary_pause.py --test

Of the lines never asked whose words they are, with 0.2 s and more of nobody behind the caller, by what stands within 0.4 s of the caller's last sound:
  asked, "no"           the mind was asked as at any pause and said that they go on: that's the question's
  asked, "yes"          it said that they had finished, and the line went on all the same: that's `pai-hear`'s
  asked, others follow  it said that the last words are somebody else's
  asked, not known      or no answer came in time
  words, not asked      the words were told, and nobody asked: `pai-mind`'s
  a pause, no words     `hearing/turn` told a pause there, and no words came with it: the reader's
  no pause              the ear took it for none: the room went on in the gap, or the detector heard speech
Bar, set on 1 January before any run: whichever makes at least 1 of 3 is where the next piece goes, and it goes to whoever stands beside it. None does: no piece. Under 15 lines: NOT COUNTED."""
import collections, json, os, statistics, sys, tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import at_their_last_word, caller_by_voice

NEAR_US = at_their_last_word.NEAR_MS * 1_000
ROWS = ('asked, "yes"', "asked, others follow", 'asked, "no"', "asked, not known", "words, not asked", "a pause, no words", "no pause")


def told_of(run):
    """Of each line: the pauses told, those told with words, and what the mind said of which."""
    pauses, words, said = (collections.defaultdict(set) for _ in range(3))
    with caller_by_voice.opened(run, "bus.jsonl") as file:
        for text in file:
            if not any(topic in text[:60] for topic in ('"hearing/line"', '"hearing/turn"', '"call/pause"')):
                continue
            row = json.loads(text)
            topic, body = row["t"], row["b"]
            if topic == "hearing/turn" and body.get("state") == "pausing":
                pauses[body["line"]].add(body["since_us"])
            elif topic == "hearing/line" and body.get("until_us") and not body.get("since_name"):
                words[body["line"]].add(body["until_us"])
            elif topic == "call/pause" and body.get("until_us"):
                said[body["line"]].add((body["until_us"], "follow" if body.get("others_follow") else body.get("finished")))
    return pauses, words, said


def row_of(line, told):
    pauses, words, said = (one.get(line["line"], ()) for one in told)
    near = lambda at: abs(at - line["last_us"]) <= NEAR_US
    answers = {what for at, what in said if near(at)}
    for what, row in zip(("yes", "follow", "no"), ROWS):
        if what in answers:
            return row
    return ROWS[3] if answers else ROWS[4] if any(map(near, words)) else ROWS[5] if any(map(near, pauses)) else ROWS[6]


def never(run):
    told = told_of(run)
    for line in caller_by_voice.lines_of(run):
        stayed = line["others"] is not None and line["over"] is not None and line["over"] >= at_their_last_word.OPEN_MS
        if stayed and line["others"] >= at_their_last_word.PAUSE_MS and at_their_last_word.row_of(line) == at_their_last_word.ROWS[3]:
            behind = [end for end in line["ends"] if end > at_their_last_word.NEAR_MS]
            yield row_of(line, told), line["others"] >= 500, line["over"], min(behind) if behind else None


def report(some, out=print):
    middle = lambda values: f"{statistics.median(values) / 1000:.1f}" if values else "-"
    out("| at the caller's last word | lines | of them with 0.5 s and more of nobody | \"whose words\" first asked, s behind it | the line was over, s |\n|---|---:|---:|---:|---:|")
    for row in ROWS:
        its = [one for one in some if one[0] == row]
        out(f"| {row} | {len(its)} | {sum(one[1] for one in its)} | {middle([one[3] for one in its if one[3] is not None])} | {middle([one[2] for one in its])} |")
    if len(some) < 15:
        return out(f"\n{len(some)} lines: NOT COUNTED")
    where = [row for row in ROWS if 3 * sum(one[0] == row for one in some) >= len(some)]
    out("\n**" + ("the next piece: " + " · ".join(where) if where else "no piece") + "**")


def test():
    start = 1_798_430_000_000
    with tempfile.TemporaryDirectory() as run:
        put = lambda name, rows: open(os.path.join(run, name), "w").write("\n".join(map(json.dumps, rows)) + "\n")
        cases, rows = [], []
        for n, what in enumerate(("yes", "follow", "no", "asked", "words", "pause", None)):
            at, line = n * 30_000, f"l{n}"
            row = lambda topic, ms, body: rows.append({"t": topic, "at": start + at + ms, "b": {"line": line, **body}})
            us = (at + 3_050) * 1_000
            cases.append({"id": n, "said": [{"from": start + at, "to": start + at + 3_000, "voice": "A", "words": "Hey Lamp, now"}, {"from": start + at + 3_600, "to": start + at + 9_000, "voice": "B", "words": "well"}]})
            if what:
                row("hearing/turn", 3_250, {"state": "pausing", "since_us": us})
            if what not in (None, "pause"):
                row("hearing/line", 3_500, {"until_us": us, "words": "x"})
            if what not in (None, "pause", "words"):
                row("call/pause", 3_900, {"until_us": us, "at_us": (at + 3_900) * 1_000, "finished": "no" if what == "follow" else what, "others_follow": what == "follow"})
            row("hearing/line", 6_000, {"since_name": True, "until_us": (at + 5_500) * 1_000, "words": "x"})
            row("hearing/turn", 9_500, {"state": "ended", "since_us": us})
        put("cases.jsonl", cases), put("bus.jsonl", rows)
        got = list(never(run))
    assert [one[0] for one in got] == list(ROWS), got
    assert all(one[1] and one[2] == 6_500 and round(one[3]) == 2_500 for one in got), got
    for some, wanted in ((got * 3, "**no piece**"), (got + got[2:3] * 10, 'the next piece: asked, "no"'), (got, "7 lines: NOT COUNTED")):
        told = []
        report(some, told.append)
        assert wanted in told[-1], told
    print("all as it should be")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:]:
        report([one for run in sys.argv[1:] for one in never(run)])
    else:
        sys.exit(__doc__)
