"""Read each piece of a played follow-up beside the judge's evidence. No words or raw IDs.

    story_turns.py CASES BUS [MIND_JOURNAL]
    story_turns.py --test

Cases in playback order. Times are ms from first playback of each case. For each
played part, including the opening, show all overlapping hearing lines, including
partials. The overlap and recorder offset follow whom_for/score.py. Check parts
by their shared L number, never by proximity alone. W = conversation_open at
playback, first words, settlement (+ open, - closed, ? absent or stale).
P = pause replies, D = settled verdicts, J = journal evidence if supplied.
A missing recipient or a missing journal entry alone never means timeout.
"""
import bisect
import gzip
import json
import re
import sys
from collections import defaultdict


def text_rows(path):
    with (gzip.open if path.endswith(".gz") else open)(path, "rt", errors="replace") as source:
        yield from source


def records(path):
    for line in text_rows(path):
        if line.strip():
            yield json.loads(line)


def journal(rows):
    notes = defaultdict(list)
    for line in rows:
        found = re.search(r"pai-call: line (\S+?)(: .*| .*)$", line)
        if not found:
            continue
        key, tail = found.groups()
        if tail.startswith(": no answer ("):
            code = "timeout" if re.search(r"timeout|timed out|deadline", tail, re.I) else "no-answer"
        elif tail.startswith(": nobody could be asked"):
            code = "unasked"
        elif tail.startswith(": a stop or a mute"):
            code = "cancel"
        elif tail.startswith(" was said to:"):
            code = "answered"
        elif " is asked no longer (" in tail:
            code = "withdrawn"
        else:
            continue
        took = re.search(r"(\d+) ms", tail)
        notes[key].append(code + (took[1] if took else ""))
    return notes


def recipient(b):
    if (b.get("called") or {}).get("open"):
        return "lamp"
    dest = b.get("said_to")
    if dest in ("person", "phone", "self", "pet", "radio", "own", "nobody", "not_known"):
        return dest
    return "unspecified"


def words(text):
    return re.findall(r"\w+", text.lower()) if isinstance(text, str) else []


def intended(case, i):
    part = case["said"][i]
    for field in ("words", "text", "say", "what"):
        if words(part.get(field)):
            return words(part[field])
    say = case.get("say")
    if isinstance(say, list) and len(say) == len(case["said"]):
        item = say[i]
        return words(item[-1] if isinstance(item, list) and item else item)
    return []


def report(cases, bus, log=()):
    heard, room = {}, {}
    verdicts, pauses = defaultdict(list), defaultdict(list)
    notes = journal(log)
    lag = None
    for row in bus:
        at, topic, b = row["at"], row["t"], row.get("b") or {}
        key = b.get("line")
        if topic == "world/state":
            room[at] = b.get("conversation_open")
        elif topic == "call/verdict" and key and b.get("settled"):
            verdicts[key].append((at, recipient(b)))
        elif topic == "call/pause" and key:
            pauses[key].append((at, {True: "+", False: "-"}.get(b.get("to_others"), ".")))
        elif topic == "hearing/line" and key:
            start = b["start_us"] / 1000
            lag = at - start if lag is None else min(lag, at - start)
            h = heard.setdefault(key, dict(n=len(heard)+1, start=start, duration=0, first=None, raw=[], final=False))
            h["last"] = at
            h["duration"] = (b.get("sound") or {}).get("for_ms") or h["duration"]
            if b.get("words") and h["first"] is None:
                h["first"] = at
            if b.get("words") or b.get("final"):
                h["raw"] = words(b.get("words"))
            h["final"] |= bool(b.get("final"))

    times = sorted(room)

    def state(t):
        if t is None:
            return "?"
        pos = bisect.bisect_right(times, t) - 1
        if pos < 0 or t - times[pos] > 3000:  # WorldState::LASTS
            return "?"
        return {True: "+", False: "-"}.get(room[times[pos]], "?")

    yield f"cases {len(cases)} lines {len(heard)} world {len(room)} settled {len(verdicts)} journal-lines {len(notes)}"
    for no, case in enumerate(cases, 1):
        parts = case.get("said") or []
        if not parts:
            yield f"{no:02} no playback"
            continue
        base = parts[0]["from"]

        def marks(events):
            return ",".join(f"{code}@{round(t-base)}" for t, code in events) or "-"

        for i, part in enumerate(parts):
            lo, hi = part["from"], part["to"]
            expected = intended(case, i)
            detail = []
            for key, h in heard.items():
                start = h["start"] + lag
                end = start + h["duration"] if h["duration"] else h["last"]
                if start >= hi - 200 or end <= lo + 200:
                    continue
                dec = verdicts[key]
                at = dec[-1][0] if dec else None
                read = h["raw"]
                match = "?" if not expected else "=" if read == expected else "part" if read and any(
                    read[j:j+len(expected)] == expected for j in range(len(read))) else "diff"
                label = "F" if h["final"] else "p"
                span = ".." if h["duration"] else "~"
                detail.append(f"L{h['n']}@{round(start-base)}{span}{round(end-base)} {label}{len(read)}/{len(expected)}{match} "
                              f"W{state(h['first'])}{state(at)} P{marks(pauses[key])} D{marks(dec)} "
                              f"J{','.join(notes[key]) or '-'}")
            yield f"{no:02}.{i+1} {lo-base}..{hi-base} W{state(lo)} " + (" | ".join(detail) or "no line")


def test():
    case = {"said": [{"from": t, "to": t+1200, "words": "private"} for t in (5000, 8000, 11000)]}
    bus = []

    def add(t, name, **b):
        bus.append(dict(at=t, t=name, b=b))

    add(5000, "world/state", conversation_open=True)
    add(8000, "hearing/line", line="secret", start_us=7000000, words="private", final=True, sound={"for_ms": 4100})
    add(8100, "call/pause", line="secret", to_others=True)
    add(8700, "call/verdict", line="secret", called={"open": True}, settled=False)
    add(11010, "world/state", conversation_open=False)
    add(11900, "call/verdict", line="secret", called={"open": False}, settled=True, said_to="person")
    add(12000, "hearing/line", line="next", start_us=10700000, words="different", final=True, sound={"for_ms": 400})
    add(12500, "call/verdict", line="next", called={"open": False}, settled=True, said_to="not_known")
    log = ["pai-call: line secret was said to: Person (asked, 210 ms)", "pai-call: line next: no answer (timeout) after 780 ms"]
    rows = list(report([case], bus, log))
    assert rows[1] == "01.1 0..1200 W+ no line"
    assert rows[2] == "01.2 3000..4200 W+ L1@3000..7100 F1/1= W+- P+@3100 Dperson@6900 Janswered210"
    assert rows[3].startswith("01.3 6000..7200 W? L1@") and "L2@" in rows[3]
    assert "Dnot_known@7500 Jtimeout780" in rows[3]
    assert all(v not in str(rows) for v in ("secret", "private", "different"))
    assert "timeout" not in str(list(report([case], bus)))
    assert journal(["pai-call: line x:3: nobody could be asked whom it was said to"])["x:3"] == ["unasked"]
    assert recipient({"called": {"open": True}}) == "lamp"
    assert recipient({}) == "unspecified"
    print("ok")


if __name__ == "__main__":
    try:
        if sys.argv[1:] == ["--test"]:
            test()
        else:
            log = text_rows(sys.argv[3]) if len(sys.argv) > 3 else ()
            for line in report(list(records(sys.argv[1])), records(sys.argv[2]), log):
                print(line)
    except Exception as exc:
        sys.exit(f"Discard this print ({type(exc).__name__})")
