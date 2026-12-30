#!/usr/bin/env python3
"""How often does the lamp take its own voice for somebody's line? From the record alone: no sound is read, and no word is printed.

    python3 -B -I own_words.py [--from HH:MM] [--to HH:MM] RUN...

RUN: a folder with bus.jsonl(.gz), a line {"t": topic, "at": unix ms, "b": body}, or a file of `pai-bus record`. It reads hearing/line,
voice/saying, speaker/played and call/verdict. A line that begins while the loudspeaker sounds, or up to LAG after it, is held against what the
lamp was just saying: how many of the line's words stand in it, in the same order. All of them is most likely the lamp itself; for a line of one
word that can be chance, so those are told apart. It prints counts, times and line ids.

It can't see a scrap that speech to text wrote as another word, so there are at least as many as it finds. And somebody who says the lamp's words
after it, "twenty-eighth?", looks the same."""
import argparse, base64, collections, datetime, gzip, json, os, re, statistics, sys

ZONE = datetime.timezone(datetime.timedelta(hours=7))
WANTED = ("hearing/line", "voice/saying", "speaker/played", "call/verdict")
LAG_US = 500_000        # the room's echo, and a line is dated a moment late
SOUNDS = 0.02           # of speaker/played's level: its own pauses are none of its voice
ONES = "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split()
TENS = "- - twenty thirty forty fifty sixty seventy eighty ninety".split()


def rows(name):
    if os.path.isdir(name):
        name = next(path for path in (os.path.join(name, one) for one in ("bus.jsonl", "bus.jsonl.gz", "rec.jsonl")) if os.path.exists(path))
    with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
        for text in file:
            if not any(topic in text[:600] for topic in WANTED):
                continue
            try:
                one = json.loads(text)
                if "header" in one:
                    topic, at, body = one["header"]["topic"], one["header"]["at_unix_ms"], one["payload_b64"]
                    body = json.loads(base64.b64decode(body)) if topic in WANTED else None
                else:
                    topic, at, body = one["t"], one["at"], one["b"]
                if topic in WANTED and isinstance(body, dict):
                    yield at, topic, body
            except (ValueError, KeyError, TypeError):
                continue


def words(text):
    """Its words as they sound: "The '28th'" is the, twenty, eighth's beginning."""
    out = []
    for word in re.findall(r"[^\W_]+", (text or "").lower().replace("'", "").replace("’", "")):
        number = re.fullmatch(r"(\d{1,2})(st|nd|rd|th)?", word)
        if number:
            of = int(number[1])
            out += [ONES[of]] if of < 20 else [TENS[of // 10]] + ([ONES[of % 10]] if of % 10 else [])
        else:
            out.append(word)
    return out


def stands_in(line, said):
    """How many words of `line` stand in `said`, in their order."""
    best = [0] * (len(said) + 1)
    for word in line:
        before = best[:]
        for n, other in enumerate(said):
            best[n + 1] = before[n] + 1 if word == other else max(before[n + 1], best[n])
    return best[-1]


def middle(values):
    return f"{statistics.median(values):.0f} ({min(values):.0f} to {max(values):.0f}, {len(values)})" if values else "none"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--from", dest="since"), parser.add_argument("--to", dest="until"), parser.add_argument("runs", nargs="+")
    args = parser.parse_args()
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M")
    lines, saying, played, verdicts = {}, collections.defaultdict(dict), [], {}
    seen = collections.Counter()
    for run in args.runs:
        for at, topic, body in rows(run):
            seen[topic] += 1
            if topic == "voice/saying":
                saying[body.get("of")][body.get("from", 0)] = body.get("words") or ""
            elif topic == "speaker/played":
                if (body.get("level") or 0) > SOUNDS and body.get("end_us", 0) > body.get("start_us", 0):
                    played.append((body["start_us"], body["end_us"], body.get("of")))
            elif (args.since and clock(at) < args.since) or (args.until and clock(at) >= args.until):
                continue
            elif topic == "hearing/line" and body.get("final"):
                lines[body["line"]] = (at, body)          # the last reading of it
            elif topic == "call/verdict" and body.get("line"):
                verdicts[body["line"]] = body
    print("read: " + ", ".join(f"{topic} {seen[topic]}" for topic in WANTED))
    if not all(seen[topic] for topic in WANTED[:3]):
        sys.exit("one of the topics isn't in the record: nothing can be told")
    played.sort()
    own, others, over = [], [], 0
    for line, (at, body) in sorted(lines.items(), key=lambda one: one[1][0]):
        its, start = words(body.get("words")), body.get("start_us")
        if not its or not start:
            continue
        # The asks that sounded as it began, and since when each had.
        asks = {of for since, end, of in played if since <= start <= end + LAG_US}
        db = (body.get("sound") or {}).get("over_room_db")
        if not asks:
            others.append(db)
            continue
        over += 1
        of = max(asks, key=lambda one: stands_in(its, words(" ".join(text for _, text in sorted(saying[one].items())))))
        said = words(" ".join(text for _, text in sorted(saying[of].items())))
        if said and stands_in(its, said) == len(its):
            into = (start - min(since for since, _, one in played if one == of)) / 1e6
            verdict = verdicts.get(line) or {}
            called = verdict.get("called") or {}
            own.append((clock(at), line, len(its), into, db, called.get("open"), called.get("why") or verdict.get("said_to"), body.get("person_sure")))
        else:
            others.append(db)
    print(f"lines with words: {len(own) + len(others)}; begun while the lamp sounded, or just after: {over}; "
          f"all their words are the lamp's own: {len(own)}, of them {sum(one[2] == 1 for one in own)} of one word")
    print(f"taken as said to it: {sum(one[5] is True for one in own)} of {len(own)}")
    print(f"dB over the room, middle: its own {middle([one[4] for one in own if one[4] is not None])}, all other lines {middle([one for one in others if one is not None])}")
    for at, line, many, into, db, called, to, sure in own:
        print(f"  {at} {line}: {many} word(s), {into:.1f} s into what it said, {db} dB over the room, a person {sure} of 100, taken as said to it: {called} ({to})")


if __name__ == "__main__":
    main()
