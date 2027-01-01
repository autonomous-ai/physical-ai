#!/usr/bin/env python3
"""Whose voice a line is said in, asked only of those stretches of it in which the lamp was silent: is the number right? (#13392, 8261035926, 8261315622)
Today a line the lamp sounded in is never asked about. Our own played lists, their sound and the product's own model and grouping; no Qwen, no key.
Prints numbers alone, never words. The pieces lie in a folder of its own that is gone at the end.

    cd os && cargo build --release -p pai-same-voice --example numbers
    python3 -B whose_beside_the_lamp.py NUMBERS MODEL.onnx RUN...
    python3 -B whose_beside_the_lamp.py --test

RUN is a folder with cases.jsonl, bus.jsonl and mic2_audio.jsonl (each may be .gz); SOUND=RUN names another folder for its sound.

Every line in which one played voice alone spoke is taken, in the order heard. Of it goes what `pai-hear` asks with: 1.8 s of
speech at most, from the longest stretch in which no sound of the lamp lay (`speaker/played`), never two stretches laid together (nine, 8266427493). Speech is told by loudness, 30 dB under the line's
loudest, and what lies between two syllables, 0.2 s, goes with it. Under 0.5 s nothing is asked.
Told is, of each line behind a call in the same case: the caller's number, another one, or none. The caller's is that of the newest line of theirs.

Bars, set on 1 January before any run, all four, of the lines the lamp sounded in:
  1. somebody else is told as the caller in no more of 100 than in the lines it was silent in
  2. the caller is told as somebody else in no more of 100 than there
  3. of somebody else's lines at least half have a number that isn't the caller's
  4. the lines it was silent in come out no worse than without the others: one more wrong at most
And for the likeness to whoever called (`sound.as_answered`, contract 0.619), set at 1:37 (8262445960), each line behind the caller's held against the caller's newest: under 5 of 100 is "not the caller".
  A. the caller is told so in at most 1 of 20 · B. somebody else in at least half. Each in lines the lamp sounded in and in those it didn't; fewer than 20 told of either kind: NOT COUNTED.
Beside them, told and not judged (nine, 8263605106): in how many lines the lamp sounded in two voices would be laid into one piece, as two people spoke in it outside of its sound; and how loud it is just
behind each end of the lamp's sound, where nobody in the list speaks: is `speaker/played` right about when it ends?
Under 30 lines of somebody else in which it sounded: NOT COUNTED. A row in which a rate rests on fewer than 10 lines says so."""
import base64, collections, contextlib, gzip, json, math, os, re, statistics, subprocess, sys, tempfile, wave
from array import array

RATE, BLOCK, SOUNDS, ASKED, LIKE, BETWEEN = 16_000, 160, .02, 28_800, 8_000, 20
BEHIND = ((0, 100_000), (100_000, 300_000), (300_000, 600_000))
CALL = re.compile(r"\blamps?\b", re.I)


@contextlib.contextmanager
def opened(folder, name):
    path = os.path.join(folder, name)
    with (open(path) if os.path.exists(path) else gzip.open(path + ".gz", "rt")) as file:
        yield file


def outside(span, played):
    """What of `span` lies outside of the lamp's sound, in us."""
    since, end = span
    left = max(0, end - since)
    for a, b in joined(played):
        left -= max(0, min(end, b) - max(since, a))
    return left


def two_sides(speech, played):
    """Whether somebody speaks both before the lamp and behind it, 60 ms and more each: then `pai-hear` tells no likeness (ten, 8271557807)."""
    lamp = joined(played)
    edges = [float("-inf"), *(edge for span in lamp for edge in span), float("inf")]
    sides = zip(edges[::2], edges[1::2])
    return sum(sum(max(0, min(end, b) - max(since, a)) for a, b in speech) >= 60_000 for since, end in sides) > 1


def joined(spans):
    out = []
    for since, end in sorted(spans):
        if out and since <= out[-1][1]:
            out[-1][1] = max(out[-1][1], end)
        else:
            out.append([since, end])
    return out


def lines_of(folder, two=None):
    """The lines one voice alone spoke in: when, whose, which case, whether a call is in it, and the lamp's sound beside it."""
    said, played, lines, ends, offs = [], [], {}, {}, []
    with opened(folder, "cases.jsonl") as file:
        for text in file:
            case = json.loads(text)
            said += [dict(one, case=case["id"]) for one in case.get("said") or [] if one.get("from") and one.get("voice")]
    with opened(folder, "bus.jsonl") as file:
        for text in file:
            if not any(topic in text[:60] for topic in ('"hearing/line"', '"speaker/played"', '"call/verdict"')):
                continue
            row = json.loads(text)
            topic, body = row["t"], row["b"]
            if topic == "speaker/played":
                if (body.get("level") or 0) > SOUNDS and body["end_us"] > body["start_us"]:
                    played.append((body["start_us"], body["end_us"]))
            elif topic == "call/verdict":
                if body.get("line") and body.get("ended_us"):
                    ends[body["line"]] = max(ends.get(body["line"], 0), body["ended_us"])
                if body.get("at_us"):
                    offs.append(row["at"] * 1_000 - body["at_us"])
            elif body.get("start_us"):
                lines[body["line"]] = body["start_us"]
    if not offs or not played:
        sys.exit("a run with no call/verdict or no speaker/played in it: nothing can be told")
    off, out = statistics.median_low(offs), []
    for line, since in lines.items():
        end = ends.get(line, 0)
        there = [one for one in said if min(end, one["to"] * 1_000 - off) - max(since, one["from"] * 1_000 - off) > 200_000]
        within = [span for span in played if span[1] > since and span[0] < end]
        if two is not None and within:
            clear = collections.Counter()
            for one in there:
                clear[one["voice"]] += outside((max(since, one["from"] * 1_000 - off), min(end, one["to"] * 1_000 - off)), within)
            two.append(sum(us >= 300_000 for us in clear.values()) > 1)
        if len({one["voice"] for one in there}) != 1 or len({one["case"] for one in there}) != 1:
            continue
        speech = [(one["from"] * 1_000 - off, one["to"] * 1_000 - off) for one in said if one["to"] * 1_000 - off > since and one["from"] * 1_000 - off < end]
        out.append({"line": line, "since": since, "end": end, "voice": there[0]["voice"], "case": there[0]["case"],
                    "called": any(CALL.search(one["words"]) for one in there), "played": within, "speech": speech,
                    "two": two_sides([(max(since, a), min(end, b)) for a, b in speech], within)})
    return sorted(out, key=lambda one: one["since"])


def sounds(folder, lines):
    """The 10 ms blocks of `mic2/audio` of each line, by when they began."""
    blocks, spans = [{} for _ in lines], [(one["since"], one["end"]) for one in lines]
    at_first = 0
    with opened(folder, "mic2_audio.jsonl") as file:
        for text in file:
            if "payload_b64" not in text:
                continue
            row = json.loads(text)
            until = row["header"]["at_us"]
            while at_first < len(spans) and spans[at_first][1] + 1_000_000 < until:
                at_first += 1
            mine = [n for n in range(at_first, len(spans)) if spans[n][0] - 100_000 < until and until < spans[n][1] + 100_000] if at_first < len(spans) and spans[at_first][0] - 100_000 < until else []
            if not mine:
                continue
            payload = base64.b64decode(row["payload_b64"])
            sound = payload[payload.index(b"\n") + 1:]
            many = len(sound) // (2 * BLOCK)
            for k in range(many):
                began = until - (many - k) * 10_000
                for n in mine:
                    if spans[n][0] <= began + 5_000 < spans[n][1]:
                        blocks[n][began] = sound[2 * BLOCK * k:2 * BLOCK * (k + 1)]
    return blocks


def piece(blocks, played):
    """What would be asked with: the first 1.8 s of speech in the blocks without the lamp."""
    if not blocks:
        return b""
    at = sorted(blocks)
    loud = [(sum(x * x for x in array("h", blocks[one])) / BLOCK) ** .5 for one in at]
    least = max(100, sorted(loud)[int(.95 * (len(loud) - 1))] / 31.6)
    longest, out, between = [], [], []
    for when, how in zip(at, loud):
        if any(since < when + 10_000 and when < end for since, end in played):
            longest, out, between = max(longest, out, key=len), [], []
            continue
        between.append(blocks[when])
        if how >= least:
            out += between if out and len(between) <= BETWEEN else [blocks[when]]
            between = []
    return b"".join(max(longest, out, key=len))[:2 * ASKED]


def behind(blocks, one):
    """dB over the line's quietest tenth, of each 10 ms that begins 0 to 0.1, 0.1 to 0.3 and 0.3 to 0.6 s behind an end of the lamp's sound, with nobody speaking by the list."""
    dB = lambda sound: 20 * math.log10((sum(x * x for x in array("h", sound)) / BLOCK) ** .5 + 1)
    out, ends = {at: [] for at in BEHIND}, joined(one["played"])
    if not blocks or not ends:
        return out
    quiet = sorted(map(dB, blocks.values()))[len(blocks) // 10]
    for when, sound in blocks.items():
        if any(since - 100_000 < when < end + 100_000 for since, end in one["speech"]) or any(since < when + 10_000 and when < end for since, end in ends):
            continue
        after = min((when - end for _, end in ends if end <= when), default=None)
        for since, until in BEHIND:
            if after is not None and since <= after < until:
                out[since, until].append(dB(sound) - quiet)
    return out


def told(runs, numbers):
    """Of each line behind a call in its case: did the lamp sound in it, is it the caller's, and what its number says."""
    rows = []
    for lines in runs:
        caller = {}
        for one in lines:
            known, case = numbers.get(one["line"], {}), one["case"]
            number = known.get(one["line"])
            if one["called"] or caller.get(case, (None,))[0] == one["voice"]:
                if case in caller and not one["called"]:
                    rows.append((bool(one["played"]), True, says(number, known.get(caller[case][1]))))
                if number or case not in caller:
                    caller[case] = (one["voice"], one["line"])
            elif case in caller:
                rows.append((bool(one["played"]), False, says(number, known.get(caller[case][1]))))
    return rows


def says(number, callers):
    return "none" if not number else "the caller has none" if not callers else "the caller" if number == callers else "another"


def report(rows, before, out=print):
    count = collections.Counter(rows)
    part = lambda lamp, own, what, of=count: of[(lamp, own, what)]
    for lamp in (False, True):
        for own in (False, True):
            all_ = sum(n for key, n in count.items() if key[:2] == (lamp, own))
            out(f"the lamp {'sounded in it' if lamp else 'silent'}, {'the caller' if own else 'somebody else'}: {all_} lines; told as the caller {part(lamp, own, 'the caller')}, "
                f"another {part(lamp, own, 'another')}, no number {part(lamp, own, 'none')}, the caller had none {part(lamp, own, 'the caller has none')}")
    others = sum(n for key, n in count.items() if key[:2] == (True, False))
    if others < 30:
        return out(f"{others} lines of somebody else in which the lamp sounded: NOT COUNTED")

    def rate(lamp, own):
        wrong, right = part(lamp, own, "another" if own else "the caller"), part(lamp, own, "the caller" if own else "another")
        return wrong / max(1, wrong + right), wrong + right
    wrong = lambda of: of[(False, False, "the caller")] + of[(False, True, "another")]
    held = [rate(True, own)[0] <= rate(False, own)[0] for own in (False, True)] + [part(True, False, "another") * 2 >= others, wrong(count) <= wrong(collections.Counter(before)) + 1]
    for n, own in enumerate((False, True)):
        (sounded, many), (silent, some) = rate(True, own), rate(False, own)
        out(f"{n + 1}. {'the caller told as somebody else' if own else 'somebody else told as the caller'}: {100 * sounded:.0f} of 100 ({many}) with the lamp in it, {100 * silent:.0f} ({some}) without"
            + (", fewer than 10 lines behind one of them" if min(many, some) < 10 else "") + f": {'held' if held[n] else 'missed'}")
    out(f"3. somebody else's, told as another: {part(True, False, 'another')} of {others}: {'held' if held[2] else 'missed'}")
    out(f"4. wrong where the lamp was silent: {wrong(count)}, without the new ones {wrong(collections.Counter(before))}: {'held' if held[3] else 'missed'}")
    out("**HELD**" if all(held) else "**MISSED**")


def numbered(program, model, runs, folder, new):
    """What the product's own grouping says in the end, all lines in order; with those the lamp sounded in or, as today, without."""
    listed = os.path.join(folder, f"list-{new}.tsv")
    with open(listed, "w") as file:
        for run in runs:
            file.write("forget\n")
            caller = {}
            for one in run:
                before = caller.get(one["case"])
                if one.get("path") and (new or not one["played"]):
                    file.write("\t".join([one["line"], str(one["since"]), one["path"], *([before[1]] if before else [])]) + "\n")
                if one["called"] or before and before[0] == one["voice"]:
                    caller[one["case"]] = (one["voice"], one["line"])
    # What was told as the line came is what the judge had, and what is told anew of a line before is known from then on, as on the lamp.
    known, out, same = {}, {}, {}
    for row in subprocess.run([program, model, listed], check=True, capture_output=True, text=True).stdout.splitlines():
        line, number, sure = row.split("\t")
        if sure == "same":
            same[line] = None if number == "-" else int(number)
            continue
        known[line] = None if number == "-" else number
        if sure != "anew":
            newest = line
        out[newest] = dict(known)
    return out, same


def likeness(runs, same, out=print):
    """Bars A and B: `same` under 5 is "not the caller"."""
    count, held = collections.Counter(), []
    for run in runs:
        caller = {}
        for one in run:
            if one["line"] in same and one["case"] in caller and one.get("two"):
                count["two sides"] += 1
            elif one["line"] in same and one["case"] in caller:
                value = same[one["line"]]
                count[bool(one["played"]), caller[one["case"]] == one["voice"], None if value is None else "no" if value < 5 else "may be"] += 1
            if one["called"]:
                caller[one["case"]] = one["voice"]
    out(f"lines with somebody on both sides of the lamp's voice, where no likeness is told: {count['two sides']}")
    for lamp in (False, True):
        no, told = ([count[lamp, own, "no"] for own in (True, False)], [count[lamp, own, "no"] + count[lamp, own, "may be"] for own in (True, False)])
        what = "no verdict, under 20 told of one kind" if min(told) < 20 else "held" if no[0] * 20 <= told[0] and no[1] * 2 >= told[1] else "missed"
        held.append(what)
        out(f"\"not the caller\", the lamp {'sounded in it' if lamp else 'silent'}: said of the caller {no[0]} of {told[0]} (1 of 20), of somebody else {no[1]} of {told[1]} (half), "
            f"can't tell {count[lamp, True, None] + count[lamp, False, None]}: {what}")
    return held


def main(program, model, names):
    with tempfile.TemporaryDirectory() as folder:
        runs, two, loud = [], [], collections.defaultdict(list)
        for name in names:
            sound, _, run = name.rpartition("=")
            lines = lines_of(run, two)
            for one, blocks in zip(lines, sounds(sound or run, lines)):
                cut = piece(blocks, one["played"])
                for at, its in behind(blocks, one).items():
                    loud[at] += its
                one["heard"] = bool(blocks)
                if len(cut) >= 2 * LIKE:
                    one["path"] = os.path.join(folder, f"{len(runs)}-{one['line']}.wav")
                    with wave.open(one["path"], "wb") as file:
                        file.setnchannels(1), file.setsampwidth(2), file.setframerate(RATE), file.writeframes(cut)
            print(f"{len(lines)} lines of one voice, {sum(not one['heard'] for one in lines)} with no sound kept")
            runs.append([one for one in lines if one["heard"]])
        print(f"two voices with 0.3 s and more each outside of the lamp's sound: {sum(two)} of {len(two)} lines it sounded in")
        print("behind an end of its sound, dB over the line's quiet, middle: " + ", ".join(f"{since / 1e6:.1f} to {until / 1e6:.1f} s {statistics.median(loud[since, until]):.0f}" if loud[since, until] else f"{since / 1e6:.1f} to {until / 1e6:.1f} s -" for since, until in BEHIND))
        (numbers, same), (before, _) = (numbered(program, model, runs, folder, new) for new in (True, False))
        with_all, today = told(runs, numbers), told(runs, before)
        likeness(runs, same)
        report(with_all, [row for row in today if not row[0]])


def test():
    tone = lambda level: array("h", [level if n % 2 else -level for n in range(BLOCK)]).tobytes()
    blocks = {n * 10_000: tone(8_000 if 10 <= n < 60 or 70 <= n < 150 else 5) for n in range(200)}
    assert len(piece(blocks, [])) == 2 * BLOCK * 140                               # the gap of 0.1 s goes with it
    assert len(piece(blocks, [(0, 1_000_000)])) == 2 * BLOCK * 50                  # the lamp till 1.0 s
    assert len(piece({n * 10_000: tone(9_000) for n in range(400)}, [])) == 2 * ASKED and piece({}, []) == b""
    assert len(piece(blocks, [(650_000, 680_000)])) == 2 * BLOCK * 80              # the longer side alone
    assert two_sides([(0, 1_000_000)], [(400_000, 500_000)]) and not two_sides([(0, 1_000_000)], [(950_000, 2_000_000)]) and not two_sides([(0, 1_000_000)], [])
    row = lambda name, voice, played=(): {"line": name, "case": 1, "voice": voice, "called": name == "c", "played": played}
    some = [row("c", "A")] + [row(f"a{n}", "A") for n in range(20)] + [row(f"b{n}", "B") for n in range(20)]
    likes = {one["line"]: 3 if one["voice"] == "B" else 90 for one in some}
    assert likeness([some], likes, lambda _: None) == ["held", "no verdict, under 20 told of one kind"]
    assert likeness([some], {**likes, "a1": 0, "a2": 4}, lambda _: None)[0] == "missed"
    assert outside((0, 1_000), [(200, 400), (300, 500), (900, 2_000)]) == 600
    dying = {n * 10_000: tone(1_000 if 50 <= n < 60 else 100) for n in range(200)}
    after = behind(dying, {"played": [(0, 500_000)], "speech": [(1_500_000, 2_000_000)]})
    assert [round(statistics.median(after[at])) for at in BEHIND] == [20, 0, 0] and len(after[BEHIND[2]]) == 30, after
    with tempfile.TemporaryDirectory() as run:
        start = 1_798_430_000_000
        put = lambda name, rows: open(os.path.join(run, name), "w").write("\n".join(map(json.dumps, rows)) + "\n")
        put("cases.jsonl", [{"id": 1, "said": [{"from": start, "to": start + 2_000, "voice": "A", "words": "Hey Lamp"}, {"from": start + 3_000, "to": start + 5_000, "voice": "B", "words": "no"}]}])
        put("bus.jsonl", [{"t": "speaker/played", "at": start, "b": {"level": .3, "start_us": 3_500_000, "end_us": 4_000_000}}]
            + [row for name, at in (("a", 0), ("b", 3_000)) for row in ({"t": "hearing/line", "at": start + at, "b": {"line": name, "start_us": at * 1_000 + 1}}, {"t": "call/verdict", "at": start + at + 2_000, "b": {"line": name, "at_us": (at + 2_000) * 1_000, "ended_us": (at + 2_000) * 1_000}})])
        put("mic2_audio.jsonl", [{"header": {"at_us": n * 20_000}, "payload_b64": base64.b64encode(b"{}\n" + tone(8_000) * 2).decode()} for n in range(1, 300)])
        lines = lines_of(run)
        assert [(one["voice"], one["called"], len(one["played"])) for one in lines] == [("A", True, 0), ("B", False, 1)], lines
        cuts = [len(piece(have, one["played"])) / 2 / RATE for one, have in zip(lines, sounds(run, lines))]
        assert abs(cuts[0] - 1.8) < .02 and abs(cuts[1] - 1.0) < .03, cuts
        lines[1]["line"] = "b"
        put("cases.jsonl", [{"id": 1, "said": [{"from": start + 3_000, "to": start + 3_450, "voice": "A", "words": "Hey Lamp"}, {"from": start + 4_100, "to": start + 5_000, "voice": "B", "words": "no"}]}])
        two = []
        lines_of(run, two)
        assert two == [True], two
        assert told([lines], {"a": {"a": "2"}, "b": {"a": "1", "b": "2"}}) == [(True, False, "another")] and told([lines], {"b": {"a": "1", "b": "1"}}) == [(True, False, "the caller")]
    good = [(False, False, "another")] * 40 + [(False, True, "the caller")] * 20 + [(True, False, "another")] * 30 + [(True, True, "the caller")] * 12
    for rows, before, wanted in ((good, good, "**HELD**"), (good + [(True, False, "the caller")] * 3, good, "**MISSED**"), (good + [(True, True, "another")], good, "**MISSED**"), (good + [(True, False, "none")] * 31, good, "**MISSED**"),
                                 (good + [(False, True, "another")] * 2, good, "**MISSED**"), (good[:60], good, "0 lines")):
        out = []
        report(rows, before, out.append)
        assert out[-1].startswith(wanted), out
    print("all as it should be")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) > 3:
        main(sys.argv[1], sys.argv[2], sys.argv[3:])
    else:
        sys.exit(__doc__)
