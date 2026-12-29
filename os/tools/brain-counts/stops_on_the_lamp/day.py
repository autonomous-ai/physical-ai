#!/usr/bin/env python3
"""How often did something end the lamp's talk in a day among people, and had anybody said "stop"? No model, no lamp.

    python3 -B day.py RECORD [RECORD...]     each a folder with a file a topic, `stop_heard.jsonl` (or `.gz`), as `pai-bus record` writes them
    python3 -B day.py --try

Nobody played these, so nobody knows what was really said: the readers tell. For each `stop/heard` over the lamp's own words:
- **ended, a reader has the word:** somebody most likely asked for it.
- **ended, no reader has it:** nobody's. **Bar: 1 an hour of its talk.** *A reader that writes the lamp's own voice as "stop" hides in the row above*, so that one
  is split by whether the ears had noticed somebody (`hearing/turn`) as the word sounded.
- **went on, though the better reader has the word:** a stop that was perhaps lost. Its own story may have had the word; so it is to be looked at, no miss.
A stop is told on the word's own sound, or on the line that was open there, up to 4 s behind the sound; then the line's words count as a reading too.
Beside them, the talk ended by a line alone, with no stop sound before it. A lamp that began anew
within the record is counted a start at a time, as its clock begins at nothing again. Hours are of sound at the speaker (`speaker/played`), a breath between two sentences in it. Prints numbers and times of day, never a word."""
import base64
import bisect
import collections
import datetime
import gzip
import json
import os
import re
import sys
import tempfile

LOUD, GAP_US, NEAR_US, LATE_US = 0.03, 700_000, 1_500_000, 4_000_000
APART_S = 60  # between two starts of the lamp its clock and the time of day are laid on each other anew, by more than this
ASKS = re.compile(r"(?i)\b(stop|wait|hold on|enough|quiet|silent|shush)")
NEEDS = ("speaker/played", "stop/heard", "hearing/word", "call/verdict", "hearing/turn", "hearing/line")


def told(folder, topic):
    """Each message of a topic: its header and what it says, in the order of the lamp's clock; None if it wasn't recorded."""
    path = f"{folder}/{topic.replace('/', '_')}.jsonl"
    path = path if os.path.exists(path) else path + ".gz"
    if not os.path.exists(path):
        return None
    out = []
    with gzip.open(path, "rt") if path.endswith(".gz") else open(path) as rows:
        for row in rows:
            try:
                one = json.loads(row)
            except ValueError:
                continue  # the last line of a record that was cut off
            if "payload_b64" in one:
                out.append((one["header"], json.loads(base64.b64decode(one["payload_b64"]))))
    return sorted(out, key=lambda one: one[0]["at_us"])


def talk_us(played):
    total, open_ = 0, None
    for _, body in played:
        if body.get("level", 0) <= LOUD or "start_us" not in body:
            continue
        begin, end = body["start_us"], body["end_us"]
        if open_ and 0 <= begin - open_[1] < GAP_US:
            open_[1] = end
        else:
            total += open_[1] - open_[0] if open_ else 0
            open_ = [begin, end]
    return total + (open_[1] - open_[0] if open_ else 0)


def starts(folder):
    """The topics of a record, once for each start of the lamp in it: [{topic: its messages}]."""
    topics = {topic: told(folder, topic) for topic in NEEDS}
    if lacks := [topic for topic, rows in topics.items() if rows is None]:
        sys.exit(f"{folder} has no {', '.join(lacks)}: it can't be counted")
    began = lambda header: header["at_unix_ms"] / 1000 - header["at_us"] / 1e6
    seen = sorted(began(header) for rows in topics.values() for header, _ in rows)
    edges = [after for before, after in zip(seen, seen[1:]) if after - before > APART_S]
    parts = [{topic: [] for topic in NEEDS} for _ in range(len(edges) + 1)]
    for topic, rows in topics.items():
        for header, body in rows:
            parts[bisect.bisect(edges, began(header))][topic].append((header, body))
    return parts


def look(topics):
    """Of one start: seconds of its talk, and each stop sound over its words: (time of day, ended, quick, better, noticed)."""
    reads, words, own, lined = collections.defaultdict(dict), {}, set(), {}
    for header, body in topics["hearing/word"]:
        reads[header["boot"], body["word_us"]]["quick" if body.get("first") else "better"] = body
    for header, body in topics["call/verdict"]:
        if body.get("kind") in ("stop", "pause"):
            if body.get("line"):
                lined.setdefault(body["line"], header["at_us"])
            else:
                own.add(body["ended_us"])
    for _, body in topics["hearing/line"]:
        if body.get("words"):
            words[body.get("line") or body.get("id")] = body["words"]
    turns = [(body["since_us"], body.get("state")) for _, body in topics["hearing/turn"]]
    out, taken = [], set()
    clock = lambda header, at: datetime.datetime.fromtimestamp((header["at_unix_ms"] - (header["at_us"] - at) / 1000) / 1000).strftime("%H:%M:%S")
    for header, body in topics["stop/heard"]:
        if not (body.get("over") or {}).get("words"):
            continue
        at = body["word_us"]
        read = next((one for (_, word), one in reads.items() if word == at), {})
        has = lambda who: None if who not in read or read[who].get("words_unknown") else bool(ASKS.search(read[who].get("words") or ""))
        on = [line for line, told_at in lined.items() if 0 <= told_at - at < LATE_US]
        taken.update(on)
        ended = at in own or bool(on)
        noticed = any(state == "speaking" and at - NEAR_US <= since <= at + 300_000 for since, state in turns)
        line = any(ASKS.search(words.get(one, "")) for one in on)
        out.append((clock(header, at), ended, has("quick"), has("better") or line, noticed))
    sounded = [body["end_us"] for _, body in topics["speaker/played"] if body.get("level", 0) > LOUD and "end_us" in body]
    heads = {body["line"]: header for header, body in reversed(topics["call/verdict"]) if body.get("line") in lined}
    alone = [(clock(heads[line], at), bool(ASKS.search(words.get(line, "")))) for line, at in lined.items()
             if line not in taken and (n := bisect.bisect(sounded, at)) and at - sounded[n - 1] < LATE_US]
    return talk_us(topics["speaker/played"]) / 1e6, out, alone


def main(folders):
    talk, all_, lines = 0.0, [], []
    parts = [part for folder in folders for part in starts(folder)]
    for part in parts:
        seconds, found, alone = look(part)
        talk, all_, lines = talk + seconds, all_ + found, lines + alone
    hours = talk / 3600
    an_hour = lambda n: f"{n / hours:.1f}" if hours else "-"
    has = lambda one: bool(one[2] or one[3])
    rows = (("ended, a reader has the word, somebody noticed", [one for one in all_ if one[1] and has(one) and one[4]]),
            ("ended, a reader has the word, nobody noticed", [one for one in all_ if one[1] and has(one) and not one[4]]),
            ("**ended, no reader has the word** (bar 1 an hour)", [one for one in all_ if one[1] and not has(one)]),
            ("went on, though the better reader has it", [one for one in all_ if not one[1] and one[3]]),
            ("went on, the quick reader alone has it", [one for one in all_ if not one[1] and one[2] and not one[3]]),
            ("went on, no reader has it", [one for one in all_ if not one[1] and not has(one)]))
    if len(parts) > 1:
        print(f"{len(parts)} starts of the lamp, each counted by its own clock.")
    print(f"Its own talk: {talk / 60:.1f} minutes. Stop sounds over it: {len(all_)}, {an_hour(len(all_))} an hour.\n\n| | times | an hour | when |\n|---|---:|---:|---|")
    for name, found in rows:
        when = ", ".join(one[0] for one in found[:40]) if not name.startswith("went on, no") else ""
        print(f"| {name} | {len(found)} | {an_hour(len(found))} | {when} |")
    print(f"\nEnded by a line alone, with no stop sound: {len(lines)}; {sum(one[1] for one in lines)} of these lines have the word"
          + (f" ({', '.join(one[0] for one in lines[:40])})." if lines else "."))
    if unread := sum(one[2] is None and one[3] is None for one in all_):
        print(f"\n{unread} of them were read by nobody (`hearing/word` lacks, or said that it couldn't).")


def tries():
    def row(boot, at, body):
        return json.dumps({"header": {"boot": boot, "at_us": at, "at_unix_ms": began + at // 1000},
                           "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()}) + "\n"
    second, began = 1_000_000, 1_700_000_000_000
    with tempfile.TemporaryDirectory() as folder:
        topics = collections.defaultdict(list)
        topics["speaker/played"] = [("s", n * 20_000, {"level": 0.5 if n < 3000 or n >= 4000 else 0, "start_us": n * 20_000, "end_us": n * 20_000 + 20_000}) for n in range(1, 7000)]
        def hit(at, quick, better, ended, noticed, over=True):
            topics["stop/heard"].append(("p", at, {"word_us": at, "score": 0.8, "over": {"words": True} if over else {"move": True}}))
            for first, words in ((True, quick), (False, better)):
                if words is not None:
                    topics["hearing/word"].append(("h", at + second, {"word_us": at, "words": words, **({"first": True} if first else {})}))
            if ended:
                topics["call/verdict"] += [("m", at + second * n, {"kind": "stop", "ended_us": at}) for n in (1, 2)]
            if noticed:
                topics["hearing/turn"].append(("h", at, {"line": "x", "state": "speaking", "since_us": at - 200_000}))
        hit(5 * second, "stop", "Stop.", True, True)
        hit(15 * second, None, "Stop.", True, False)
        hit(25 * second, "of the sea", "of the sea", True, False)
        hit(35 * second, "wait", "of the way", False, False)
        hit(45 * second, "sea", "Wait!", False, True)
        hit(55 * second, "", "", False, False)
        hit(57 * second, "stop", "stop", True, True, over=False)
        hit(65 * second, "sea", "sea", False, False)
        hit(100 * second, "sea", "sea", False, False)
        topics["call/verdict"] += [("m", 102 * second, {"kind": "stop", "line": "one"}), ("m", 103 * second, {"kind": "stop", "line": "one"}),
                                   ("m", 110 * second, {"kind": "pause", "line": "two"}), ("m", 114 * second, {"line": "three"})]
        topics["hearing/line"] = [("h", 102 * second, {"id": "one", "words": "Please stop."}), ("h", 110 * second, {"id": "two", "words": "Wait."}), ("h", 111 * second, {"id": "two"})]
        topics["hearing/turn"].append(("h", 1, {"state": "ended", "since_us": 25 * second}))
        # The power was cut: an hour later the same all over again, by a clock that began anew.
        kept = {topic: [row(*one) for one in rows] for topic, rows in topics.items()}
        began += 3_600_000
        for topic, rows in topics.items():
            with gzip.open(f"{folder}/{topic.replace('/', '_')}.jsonl.gz", "wt") as out:
                out.writelines([json.dumps({"topic": topic}) + "\n", *kept[topic], *(row(*one) for one in rows), '{"header": {"bo'])
        first, again = (look(part) for part in starts(folder))
    assert [one[1:] for one in first[1]] == [one[1:] for one in again[1]] and first[0] == again[0] and len(first[2]) == len(again[2]), (first, again)
    seconds, found, alone = first
    assert abs(seconds - 119.98) < 0.1, seconds
    assert [one[1:] for one in found] == [(True, True, True, True), (True, None, True, False), (True, False, False, False), (False, True, False, False),
                                          (False, False, True, True), (False, False, False, False), (False, False, False, False),
                                          (True, False, True, False)], found
    assert [one[1] for one in alone] == [True], alone
    print("OK")


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    tries() if sys.argv[1] == "--try" else main(sys.argv[1:])
