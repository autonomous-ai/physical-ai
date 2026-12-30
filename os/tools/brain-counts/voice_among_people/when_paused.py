#!/usr/bin/env python3
"""What had the lamp been told when its reply fell silent among other voices?

    python3 -B -I when_paused.py RUN

One among-30 run. Reproduce hear-m2's first_sound.py at eaa6e626f4, including
its case clock and first ask. Then use lamp time for the evidence. Print case
positions, relative intervals and categories only. No words, audio or names.
A gap in loud blocks can be a quiet passage or a hole in the record. Only
voice/now.silent says that the voice held an answer for somebody speaking.
"""
import argparse
import base64
from collections import Counter
import gzip
import json
from pathlib import Path

# The original survey's measurements, not a new decision on the lamp.
LEVEL, GAP = 0.001, 0.7
TURN_US = 500_000  # HearingTurn::LASTS
TOPICS = ("hearing/turn", "call/pause", "call/verdict", "voice/now", "speaker/played")


def answer(case):
    """Same call selection, event order and floating-point comparisons as first_sound."""
    question = next((s for s in case["said"] if "Lamp" in s["words"]), None)
    if question is None:
        return None
    end = question["to"]
    events = [((e["at"] - end) / 1000, e["t"], e["b"]) for e in case["events"]]
    calls = {b["line"] for t, k, b in events if k == "call/verdict"
             and (b.get("called") or {}).get("open") and t > -(end - question["from"]) / 1000}
    settled = next((t for t, k, b in events if k == "call/verdict" and b.get("settled")
                    and b["line"] in calls and (b.get("called") or {}).get("open")), None)
    bits = []
    if settled is not None:
        played = [(t, b) for t, k, b in events if k == "speaker/played" and t >= settled]
        heard = next((t for t, b in played if (b.get("level") or 0) > LEVEL and b.get("of")), None)
        if heard is not None:
            ask = next(b.get("of") for t, b in played if t == heard)
            for t, body in played:
                if ask and body.get("of") == ask and t >= heard and (body.get("level") or 0) > LEVEL:
                    if not bits or t - bits[-1][-1][0] >= GAP:
                        bits.append([])
                    bits[-1].append((t, body))
    return calls, bits


def read_cases(folder):
    path = folder / "cases.jsonl"
    with (gzip.open(str(path) + ".gz", "rt") if Path(str(path) + ".gz").exists() else path.open()) as f:
        return [json.loads(line) for line in f if line.strip()]


def evidence(folder):
    """Read only the five individual lamp topics. No since_us backdating."""
    rows, blocks = [], []
    for k in TOPICS:
        path = folder / "lamp" / (k.replace("/", "_") + ".jsonl")
        count = 0
        if path.exists() or Path(str(path)+".gz").exists():
            with (path.open() if path.exists() else gzip.open(str(path)+".gz", "rt")) as f:
                for text in f:
                    try:
                        msg = json.loads(text)
                        us = msg["header"]["at_us"]
                        body = json.loads(base64.b64decode(msg["payload_b64"]))
                    except (ValueError, TypeError, KeyError):
                        continue
                    if k == "speaker/played":
                        blocks.append(dict(body, _report_us=us))
                    else:
                        rows.append((us, k, body))
                    count += 1
        print(k, count)
    return sorted(rows, key=lambda r: r[0]), blocks


def recipient(b):
    if not b.get("settled"):
        return "pending"
    if (b.get("called") or {}).get("open"):
        return "lamp"
    who = b.get("said_to")
    return who if who in ("person", "phone", "self", "pet", "radio", "own", "nobody") else "no-unspecified"


def holds(rows):
    """A repeated silent heartbeat is not another decision."""
    previous = None
    out = []
    for lo, k, b in rows:
        if k != "voice/now":
            continue
        line = b.get("answers")
        same = previous and previous[1] == line and lo - previous[0] < 3_000_000
        if previous and previous[2]:
            out[-1][1] = min(out[-1][1], lo)
        silent = bool(line and b.get("silent"))
        if silent:
            if same and previous[2]:
                out[-1][1] = lo + 3_000_000
            else:
                out.append([lo, lo + 3_000_000, line, bool(same)])
        previous = lo, line, silent
    return out


def playback(a, b, blocks):
    """Longest break between consecutive sample ranges, including quiet blocks."""
    if "end_us" not in a or "start_us" not in b:
        return None, None, "no-play-clock"
    start, end = a["end_us"], b["start_us"]
    if end <= start:
        return start, end, "no-play-break"
    if "to" not in a or "from" not in b:
        return start, end, "no-samples"
    middle = [p for p in blocks if p.get("of") == a["of"]
              and a["to"] <= p.get("from", -1) < p.get("to", -1) <= b["from"]]
    seq = [a] + sorted({p["from"]: p for p in middle}.values(), key=lambda p: p["from"]) + [b]
    if any(x["to"] != y["from"] for x, y in zip(seq, seq[1:])):
        return start, end, "missing-samples"
    gaps = [(x["end_us"], y["start_us"]) for x, y in zip(seq, seq[1:])]
    left, right = max(gaps, key=lambda g: g[1] - g[0])
    return left, right, "contiguous" if len(seq) == 2 else "quiet-blocks"


def at_stop(rows, when, caller):
    """Only the current line can inherit its own to_others or goes_on.
    Keep the preceding verdict separately. These are publications, not receipts.
    """
    turn = other = None
    called = set()
    verdicts = {}
    ties, leaves = set(), set()
    for lo, k, b in rows:
        if lo > when:
            break
        line = b.get("line")
        if k == "voice/now" or not line:
            continue
        if lo == when:
            ties.add(line)
        if k == "hearing/turn":
            if b["state"] != "ended" or (turn and turn[1]["line"] == line):
                turn = lo, b
        elif k == "call/pause":
            if caller and b.get("leaves") == caller:
                leaves.add(line)
            if b.get("to_others") is True:
                other = line
            elif b.get("to_others") is False and other == line:
                other = None
        elif k == "call/verdict":
            if (b.get("called") or {}).get("open"):
                if other == line:
                    other = None
                if not b.get("again") and b.get("kind") not in ("stop", "pause"):
                    called.add(line)
            if b.get("settled"):
                called.discard(line)
                verdicts[line] = lo, recipient(b)
    if not turn:
        return None, "no-turn", "-", "-"
    lo, b = turn
    line = b["line"]
    prior = max((v for key, v in verdicts.items() if key != line and v[0] < lo), default=(0, "-"))[1]
    verdict = verdicts.get(line, (0, "-"))[1]
    if line in ties:
        state = "order-unclear"
    elif when - lo >= TURN_US and (b["state"] != "ended" or verdict != "-"):
        return None, "no-fresh-turn", "-", prior
    elif line == caller:
        state = "caller-line"
    elif called - {caller}:
        state = "call-pending"
    elif other == line:
        state = "to-others"
    elif line in leaves and b["state"] == "ended":
        state = "leaves-answer"
    elif b["state"] == "goes_on":
        state = "goes-on"
    elif b.get("words") is False:
        state = "wordless"
    elif verdict != "-":
        state = "settled"
    else:
        state = "ended-pending" if b["state"] == "ended" else "open"
    return line, state, verdict, prior


def later(rows, line, when, resume):
    if not line:
        return "-"
    seen = {}
    for lo, k, b in rows:
        if lo <= when or b.get("line") != line:
            continue
        if k == "call/verdict" and b.get("settled"):
            event = recipient(b)
        elif k == "call/pause" and b.get("to_others"):
            event = "to-others"
        elif k == "hearing/turn" and b.get("state") == "goes_on":
            event = "goes-on"
        else:
            continue
        stage = "during" if lo < resume else "after"
        seen.setdefault(event, f"{event}+{round((lo-when)/1000)}ms/{stage}")
    return ",".join(seen.values()) or "-"


def by_header(ask, blocks):
    """Independent cross-check on why_it_stood.py's clock for this ask."""
    bits = []
    for p in sorted((p for p in blocks if p.get("of") == ask and (p.get("level") or 0) > LEVEL),
                    key=lambda p: p["_report_us"]):
        t = p["_report_us"] / 1_000_000
        if not bits or t - bits[-1][-1][0] >= GAP:
            bits.append([])
        bits[-1].append((t, p))
    return bits


def report(case, rows, blocks, pauses):
    selected = answer(case)
    if not selected:
        return None
    calls, bits = selected
    results = []
    if bits and blocks and any("end_us" not in p or "start_us" not in p for bit in bits for _, p in bit):
        lamp = by_header(bits[0][0][1]["of"], blocks)
        if len(lamp) == len(bits):
            bits = lamp
            print("using lamp headers for missing sample times")
        else:
            print("different piece counts on the two clocks", len(bits), len(lamp))
    for left, right in zip(bits, bits[1:]):
        t, a = left[-1]
        u, b = right[0]
        start, end, kind = playback(a, b, blocks)
        detail = f"reports={round((u-t)*1000)}ms {kind}"
        if start is None or end <= start:
            results.append(("unresolved", detail))
            continue
        detail += f" break={round((end-start)/1000)}ms"
        found = [(at, line, edge) for at, until, line, edge in pauses
                 if line in calls and at < end and until > start]
        if not found:
            found = [(start, None, False)]
        # Also show what was available at the first audible break. Neither
        # a hearing heartbeat after the break nor a later hold can backdate it.
        if found[0][0] != start:
            _, state, verdict, _ = at_stop(rows, start, found[0][1])
            detail += f" at-play={state}/{verdict}"
        labels = []
        for at, caller, edge in found:
            line, state, verdict, prior = at_stop(rows, at, caller)
            mark = "edge" if edge else "silent-seen" if caller else "play-only"
            site = f"{mark}({round((at-start)/1000):+}ms)"
            detail += (f" | {site} {state} verdict={verdict} preceding={prior}"
                       f" later={later(rows, line, at, end)}")
            labels.append(f"{mark}/{state}/{verdict}" if kind != "missing-samples" else "missing-samples")
        results.append((labels[0] if len(labels) == 1 else "multiple", detail))
    return len(bits), results


def run(folder):
    cases = read_cases(folder)
    rows, blocks = evidence(folder)
    pauses = holds(rows)
    pieces, first, all_gaps = (Counter() for _ in range(3))
    for n, case in enumerate(cases, 1):
        data = report(case, rows, blocks, pauses)
        if data is None:
            continue
        size, gaps = data
        pieces[min(size, 3)] += 1
        if gaps:
            first[gaps[0][0]] += 1
        for j, (key, detail) in enumerate(gaps, 1):
            all_gaps[key] += 1
            print(f"{n:02}.{j} {detail}")
    print("answers", sum(pieces.values()) - pieces[0], "in 1/2/3+", *(pieces[k] for k in (1, 2, 3)))
    for name, counts in (("first gap per answer", first), ("all gaps", all_gaps)):
        print(name, sum(counts.values()), *[f"{key}={n}" for key, n in sorted(counts.items())])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path)
    run(parser.parse_args().run)
