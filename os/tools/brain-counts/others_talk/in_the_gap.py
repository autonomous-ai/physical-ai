#!/usr/bin/env python3
"""Somebody has said their sentence, nobody speaks for half a second, and `pai-hear` tells no pause (18 of 23 calls among others, Builder 4 on #13392, 8263885106). What did its detectors hear there?
On recordings with their sound; no model of ours but the ear's own two, no key. Prints numbers alone, never words. Pieces of sound lie in a folder of its own that is gone at the end.

    cd os && cargo build --release -p pai-hear --example lines_of
    python3 -B in_the_gap.py LINES_OF SILERO.onnx RUN...        RUN: cases.jsonl, bus.jsonl, mic2_audio.jsonl, each may be .gz; SOUND=RUN for sound that lies elsewhere
    python3 -B in_the_gap.py --test

Every sentence of the list with 0.5 s and more of nobody behind it, in a line that was open, the lamp silent. `pai-hear` takes 0.2 s without a break for a pause, and one 10 ms in which both detectors hear speech breaks it.
The sound from 2 s before the line up to the next sentence goes through the same two detectors. Of each gap one of these:
  told             a pause was told within 0.6 s of the sentence's end
  0.2 s was there  the detectors have it here, and yet none was told: the program's, or this sound isn't what the lamp had
  one or two blips the longest quiet was broken by 30 ms of "speech" or less in all: a click, a breath
  a tail           "speech" only within 0.3 s of the end: the room, or the list's time is early
  speech           more than that: something speaks there that is in no list, or a detector is wrong
Bar, set on 1 January before any run: of the gaps with no pause told, whichever makes at least 1 of 3 is where the next piece goes. None does: no piece. Under 30 of them: NOT COUNTED."""
import collections, math, os, statistics, subprocess, sys, tempfile
from array import array

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import json, whose_beside_the_lamp as sound_of

BLOCK, GAP_US, ROWS = 160, 500_000, ("told", "0.2 s was there", "one or two blips", "a tail", "speech")


def gaps_of(run):
    """Of each such gap: where the sound begins that is wanted, where the sentence ended, where the next begins, and whether a pause was told."""
    said, played, lines, ends, pauses, offs = [], [], {}, {}, collections.defaultdict(list), []
    with sound_of.opened(run, "cases.jsonl") as file:
        for text in file:
            said += [(one["from"], one["to"]) for one in json.loads(text).get("said") or [] if one.get("from") and one.get("to")]
    with sound_of.opened(run, "bus.jsonl") as file:
        for text in file:
            if not any(topic in text[:60] for topic in ('"hearing/line"', '"hearing/turn"', '"speaker/played"', '"call/')):
                continue
            row = json.loads(text)
            topic, body = row["t"], row["b"]
            if topic == "speaker/played":
                if (body.get("level") or 0) > sound_of.SOUNDS and body["end_us"] > body["start_us"]:
                    played.append((body["start_us"], body["end_us"]))
            elif topic == "hearing/turn":
                if body.get("state") == "pausing":
                    pauses[body["line"]].append(body["since_us"])
                elif body.get("state") == "ended":
                    ends[body["line"]] = row["at"]
            elif topic == "hearing/line" and body.get("start_us"):
                lines[body["line"]] = body["start_us"]
            if topic.startswith("call/") and body.get("at_us"):
                offs.append(row["at"] * 1_000 - body["at_us"])
    if not offs:
        return
    off = statistics.median_low(offs)
    spans = sound_of.joined([since * 1_000 - off, end * 1_000 - off] for since, end in said)
    for (_, end), (after, _) in zip(spans, spans[1:]):
        if after - end < GAP_US:
            continue
        line = next((name for name, since in lines.items() if since < end and name in ends and ends[name] * 1_000 - off > end + 200_000), None)
        if line is None or any(a < after and b > end - 300_000 for a, b in played):
            continue
        told = any(end - 200_000 <= at <= end + 400_000 for at in pauses[line])
        yield {"since": lines[line] - 2_000_000, "end": min(after, end + 1_500_000), "said": end, "told": told}


def row_of(gap, heard):
    """`heard`: of each 10 ms from the sentence's end on, whether both detectors hear speech."""
    if gap["told"]:
        return ROWS[0]
    longest = quiet = 0
    for speaks in heard:
        quiet = 0 if speaks else quiet + 1
        longest = max(longest, quiet)
    if longest >= 20:
        return ROWS[1]
    return ROWS[2] if sum(heard) <= 3 else ROWS[3] if not any(heard[30:]) else ROWS[4]


def heard_in(program, model, blocks, gap, folder):
    at = sorted(blocks)
    if not at or at[-1] < gap["said"] + 300_000:
        return None
    path = os.path.join(folder, "piece.raw")
    with open(path, "wb") as file:
        file.write(b"".join(blocks[one] for one in at))
    with open(path + ".own", "w") as file:
        file.write("no\n" * (len(at) // 2 + 1))
    rows = subprocess.run([program, path, path + ".own", model, "said"], check=True, capture_output=True, text=True).stdout.split("\n")
    level = lambda sound: 20 * math.log10((sum(x * x for x in array("h", sound)) / BLOCK) ** .5 + 1)
    speaks = [(one, row.split()[2] == "1") for one, row in zip(at, rows) if row]
    quietest = sorted(level(blocks[one]) for one in at)[len(at) // 10]
    behind = [(one, speech) for one, speech in speaks if one >= gap["said"]]
    return [speech for _, speech in behind], [level(blocks[one]) - quietest for one, speech in behind if speech]


def report(rows, out=print):
    count = collections.Counter(row for row, _, _ in rows)
    out("| the gap | how many | \"speech\" in it, ms, middle | how loud that is over the quietest, dB, middle |\n|---|---:|---:|---:|")
    middle = lambda values: f"{statistics.median(values):.0f}" if values else "-"
    for row in ROWS:
        its = [one for one in rows if one[0] == row]
        out(f"| {row} | {count[row]} | {middle([10 * one[1] for one in its])} | {middle([dB for one in its for dB in one[2]])} |")
    none = len(rows) - count[ROWS[0]]
    if none < 30:
        return out(f"\n{none} gaps with no pause told: NOT COUNTED")
    where = [row for row in ROWS[1:] if 3 * count[row] >= none]
    out("\n**" + ("the next piece: " + " · ".join(where) if where else "no piece") + "**")


def main(program, model, names):
    rows, unheard = [], 0
    with tempfile.TemporaryDirectory() as folder:
        for name in names:
            sound, _, run = name.rpartition("=")
            gaps = sorted(gaps_of(run), key=lambda one: one["since"])
            for gap, blocks in zip(gaps, sound_of.sounds(sound or run, gaps)):
                got = heard_in(program, model, blocks, gap, folder)
                if got is None:
                    unheard += 1
                else:
                    rows.append((row_of(gap, got[0]), sum(got[0]), got[1]))
    print(f"{len(rows)} gaps of 0.5 s and more in an open line, {unheard} more with no sound kept")
    report(rows)


def test():
    gap = {"told": False}
    q, s = [False], [True]
    for heard, wanted in ((q * 5 + s + q * 20, ROWS[1]), (q * 15 + s + q * 15 + s + q * 15, ROWS[2]), (s * 25 + q * 15, ROWS[3]), ((q * 10 + s * 5) * 4, ROWS[4])):
        assert row_of(gap, heard) == wanted, (wanted, row_of(gap, heard))
    assert row_of({"told": True}, s * 50) == ROWS[0]
    start = 1_798_430_000_000
    with tempfile.TemporaryDirectory() as run:
        put = lambda name, rows: open(os.path.join(run, name), "w").write("\n".join(map(json.dumps, rows)) + "\n")
        put("cases.jsonl", [{"id": 1, "said": [{"from": start + since, "to": start + end, "voice": "A", "words": "x"} for since, end in ((0, 2_000), (2_800, 4_000), (4_200, 6_000), (7_000, 8_000))]}])
        turn = lambda at, state, since: {"t": "hearing/turn", "at": start + at, "b": {"line": "a", "state": state, "since_us": since * 1_000}}
        put("bus.jsonl", [{"t": "call/pause", "at": start, "b": {"at_us": 1}}, {"t": "hearing/line", "at": start, "b": {"line": "a", "start_us": 10}}, turn(6_300, "pausing", 6_050), turn(9_000, "ended", 8_000)])
        got = list(gaps_of(run))
    assert [(round(one["said"] / 1_000), one["told"]) for one in got] == [(2_000, False), (6_000, True)], got
    for some, wanted in (([(ROWS[2], 3, [9.0])] * 30 + [(ROWS[0], 0, [])] * 50, "**the next piece: one or two blips**"), ([(ROWS[2], 3, [])] * 10 + [(ROWS[0], 0, [])] * 50, "10 gaps with no pause told: NOT COUNTED")):
        told = []
        report(some, told.append)
        assert told[-1].strip() == wanted, told
    print("all as it should be")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) > 3:
        main(sys.argv[1], sys.argv[2], sys.argv[3:])
    else:
        sys.exit(__doc__)
