"""An ungraded, word-free timeline for an independent reading of P4.

    python3 -I hand_read.py CASES.jsonl[.gz] BUS.jsonl[.gz]
    python3 -I hand_read.py --test

Times in ms from each case’s first played part. P = played spans, W = conversation
open at each start (+/-/? and age), V = speaking at each start and age.
H = heard span using the recorder's shortest lag, w for words, - for none.
A ~ end uses the last packet in the absence of a sound duration. D = settled
decision (+ for the lamp, - for others). R = reply, X = other lamp line.
! marks a cut, * marks a line without text. S and E mark observed speaking and leaving speaking.
The number after H/D/R/X links events across cases. Zero means no ID.
The print includes the gaps, even a late answer to an earlier case. No grades.
"""
import gzip
import json
import re
import sys
from collections import Counter


def rows(path):
    with (gzip.open if path.endswith(".gz") else open)(path, "rt") as f:
        for line in f:
            if line.strip():
                yield json.loads(line)


def label(case):
    # Only fixed test codes can leave the reader. Order is kept even for unknown codes.
    match = re.fullmatch(r"whom-(turns-to-a-person|two-people|on-the-phone|about-a-lamp|"
                         r"begins-out-of-silence|begins-behind-others)-([0-9]{2})", case)
    if match:
        return match[1] + "-" + match[2]
    if re.fullmatch(r"(moment|joke|talk)-[1-9][ab]", case):
        return case
    return "?"


def timeline(cases, bus):
    ids, heard, events = {}, {}, []
    states = {"W": [], "V": []}
    counts = Counter()
    lag = None

    def alias(raw):
        return ids.setdefault(raw, len(ids) + 1) if raw else 0

    for row in bus:
        topic, at, b = row["t"], row["at"], row.get("b") or {}
        counts[topic] += 1
        if topic == "hearing/line":
            start = b["start_us"] / 1000
            gap = at - start
            lag = gap if lag is None else min(lag, gap)
            key = alias(b["line"])
            h = heard.setdefault(key, [start, None, False, at])
            h[1] = (b.get("sound") or {}).get("for_ms") or h[1]
            h[2] |= bool(b.get("words"))
            h[3] = at
        elif topic == "call/verdict" and b.get("settled"):
            opened = (b.get("called") or {}).get("open")
            events.append((at, "D%d%s" % (alias(b.get("line")), flag(opened))))
        elif topic == "voice/line":
            kind = "R" if b.get("source") == "reply" else "X"
            flags = ("!" if b.get("cut") else "") + ("" if b.get("text") else "*")
            events.append((at, kind + str(alias(b.get("answers"))) + flags))
        elif topic == "voice/state":
            speaking = b.get("state") == "speaking"
            prev = states["V"]
            if speaking != bool(prev and prev[-1][1]):
                events.append((at, "S" if speaking else "E"))
            prev.append((at, speaking))
        elif topic == "world/state":
            states["W"].append((at, b.get("conversation_open")))

    for samples in states.values():
        if any(a[0] > b[0] for a, b in zip(samples, samples[1:])):
            raise ValueError("unordered state changes")
    for key, (start, duration, words, last) in heard.items():
        start += lag
        end = start + duration if duration else last
        events.append((start, "H%d%s" % (key, "w" if words else "-"), end, bool(duration)))
    events.sort(key=lambda item: item[0])
    starts = [c["said"][0]["from"] for c in cases if c["said"]]
    if starts != sorted(starts) or len(set(starts)) != len(starts):
        raise ValueError("ambiguous case order")

    def sample(which, at):
        for when, state in reversed(states[which]):
            if when <= at:
                return flag(state) + str(round(at - when))
        return "?"

    topics = ("hearing/line", "call/verdict", "voice/state", "voice/line", "world/state")
    yield "Packets H D V R W " + " ".join(str(counts[t]) for t in topics)
    yield "Cases %d, unique %d" % (len(cases), len({case["id"] for case in cases}))
    for i, case in enumerate(cases):
        said = case["said"]
        title = "%02d %s" % (i + 1, label(case["id"]))
        if not said:
            yield title + " no played spans"
            continue
        t = said[0]["from"]
        following = next((c["said"][0]["from"] for c in cases[i + 1:] if c["said"]), None)
        end = following if following is not None else float("inf")
        played = ["%d..%d" % (s["from"] - t, s["to"] - t) for s in said]
        samples = [k + " " + " ".join(sample(k, s["from"]) for s in said) for k in states]
        yield " | ".join([title, "P " + " ".join(played), *samples])
        evidence = []
        for event in events:
            at, kind = event[:2]
            if at >= end:
                break
            if at < t and t != starts[0] and (len(event) == 2 or event[2] <= t):
                continue
            detail = "%s@%g" % (kind, at - t)
            if len(event) > 2:
                detail += (".." if event[3] else "~") + ("%g" % (event[2] - t))
            evidence.append(detail)
        yield "  " + (" ".join(evidence) or "-")


def flag(value):
    return "+" if value is True else "-" if value is False else "?"


def test():
    """Split question, interrupted answer, retry, late reply and an unplayed case."""
    cases = [
        dict(id="whom-turns-to-a-person-03", said=[
            {"from": 1000, "to": 3100}, {"from": 8000, "to": 9600}]),
        dict(id="moment-2b", said=[{"from": 12000, "to": 13100}]),
        dict(id="private", said=[]),
    ]
    bus = []

    def send(t, name, **b):
        bus.append({"at": t, "t": name, "b": b})

    send(500, "voice/line", source="reply", text="private")
    send(710, "world/state", conversation_open=False)
    send(1000, "hearing/line", line="private", start_us=500000, words="private", sound={"for_ms": 1400})
    send(2090, "hearing/line", line="private", start_us=500000)
    send(2410, "call/verdict", settled=False, line="private", called={"open": False})
    send(2500, "hearing/line", line="other", start_us=2000000, words="private", sound={"for_ms": 600})
    send(3200, "call/verdict", settled=True, line="other", called={"open": True})
    send(3500, "voice/state", state="speaking")
    send(4600, "voice/line", source="reply", answers="other", text="private", cut=True)
    send(5000, "voice/line", source="reply", answers="other", text="private")
    send(5150, "voice/state", state="listening")
    send(7800, "world/state", conversation_open=True)
    send(8000, "hearing/line", line="third", start_us=7500000, words="private", sound={"for_ms": 1400})
    send(9800, "call/verdict", line="third", settled=True, called={"open": False})
    send(12100, "voice/line", source="remark", text="private")
    send(12500, "hearing/line", line="fourth", start_us=11500000)
    send(12700, "voice/line", answers="third", source="reply")
    got = list(timeline(cases, bus))
    assert got == [
        "Packets H D V R W 5 3 2 5 2",
        "Cases 3, unique 3",
        "01 turns-to-a-person-03 | P 0..2100 7000..8600 | W -290 +200 | V ? -2850",
        "  R0@-500 H1w@0..1400 H2w@1500..2100 D2+@2200 S@2500 R2!@3600 R2@4000 E@4150 H3w@7000..8400 D3-@8800",
        "02 moment-2b | P 0..1100 | W +4200 | V -6850",
        "  H4-@0~500 X0@100 R3*@700",
        "03 ? no played spans",
    ]
    assert list(timeline(cases[:1], []))[-1] == "  -"


if __name__ == "__main__":
    try:
        if sys.argv[1:] == ["--test"]:
            test()
            print("ok")
        else:
            for line in timeline(list(rows(sys.argv[1])), rows(sys.argv[2])):
                print(line)
    except Exception as exc:
        sys.exit("Unreadable input or failed check (%s), discard this print" % type(exc).__name__)
