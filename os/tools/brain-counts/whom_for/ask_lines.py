"""Four line gaps in the Dec 30 asks. python3 -IB ask_lines.py RUN12 RUN21

Select lines by recorder arrival OR estimated sound overlap. The clock
offset uses the quickest observed verdict/progress delivery, only for
positioning. Link evidence by identity throughout a run, never by timing.
No transcript, raw identifier, absolute clock, device or person details.
"""
import base64
from collections import Counter, defaultdict
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ask_evidence import read

# Public scripted words, in order. Only report which positions survived
# the final reading, so that a wake on its own is distinct from the ask.
SCRIPT = {"asks-06": "hey lamp make your light dimmer",
          "asks-07": "hey lamp shake your head",
          "asks-09": "hey lamp look down at the desk",
          "asks-24": "hey lamp nod for me and tell me what seven times eight is"}
TOPICS = ("hearing/turn", "hearing/line", "call/verdict", "mind/decision",
          "voice/line", "speaker/played", "act/progress")


def positions(script, words):
    tokens = Counter(re.findall(r"[a-z0-9]+", (words or "").lower()))
    indices = []
    for index, token in enumerate(script.split(), 1):
        if tokens[token]:
            indices.append(str(index))
            tokens[token] -= 1
    return ",".join(indices) or "-"


def trace(cases, bus):
    seen, finals, turns = defaultdict(list), defaultdict(list), defaultdict(list)
    verdict, minds, voices = defaultdict(list), defaultdict(dict), defaultdict(list)
    actions, sounds, hidden, blocked = defaultdict(set), set(), set(), set()
    counts, offsets = Counter(), []
    for row in bus:
        h = row.get("header") or {}
        t = h.get("topic") or row.get("t")
        if t not in TOPICS:
            continue
        counts[t] += 1
        if h:
            at, b = h["at_unix_ms"], json.loads(base64.b64decode(row["payload_b64"]))
        else:
            at, b = row["at"], row["b"]
        if isinstance(b, str):
            b = json.loads(b)
        key = b.get("line")
        private = b.get("private_read") or b.get("withheld") or b.get("scope")
        if t in ("call/verdict", "act/progress") and b.get("at_us", 0) > 0:
            offsets.append(at - b["at_us"] / 1000)
        if key and t in ("hearing/line", "hearing/turn", "call/verdict"):
            seen[key].append(at)
            if private:
                hidden.add(key)
            if t == "hearing/line" and b.get("final"):
                finals[key].append((at, b))
            if t == "hearing/turn":
                turns[key].append((at, b))
            if t == "call/verdict" and b.get("settled"):
                verdict[key].append((b.get("at_us", 0), (b.get("called") or {}).get("open")))
        elif t == "mind/decision" and b.get("cause") == "line":
            for ref in [b["cause_id"], *b.get("also", [])]:
                seen[ref].append(at)
                if private:
                    hidden.add(ref)
                minds[ref][b["id"]] = (b["cause_id"], ref != b["cause_id"], b)
        elif t == "voice/line" and b.get("answers"):
            ref = b["answers"]
            seen[ref].append(at)
            voices[ref].append(b)
            if private:
                hidden.add(ref)
                blocked.add(b.get("ask"))
        elif t == "speaker/played" and b.get("of"):
            if private:
                blocked.add(b["of"])
            if b.get("level") and b["level"] > 0 and b["to"] > b["from"]:
                sounds.add(b["of"])
        elif t == "act/progress" and b["kind"] in ("move", "light", "skill"):
            if b.get("began", True) and b["status"] in ("started", "done"):
                for ref in (b.get("asked_by"), b.get("cause")):
                    if ref:
                        actions[ref].add(b["id"])

    yield " ".join(f"{t}={counts[t]}" for t in TOPICS)
    offset = min(offsets) if offsets else None
    starts = [c["said"][0]["from"] for c in cases]
    if starts != sorted(set(starts)):
        raise ValueError
    for i, c in enumerate(cases):
        if c["id"] not in SCRIPT:
            continue
        start, end = starts[i], c["said"][0]["to"]
        until = starts[i+1] if i+1 < len(cases) else float("inf")
        yield f"{c['id']} played_ms={end-start}"
        for n, (key, stamps) in enumerate(seen.items(), 1):
            final = max(finals[key], default=(0, {}), key=lambda x: x[0])[1]
            duration = (final.get("sound") or {}).get("for_ms")
            onset = final.get("start_us")
            relative = round(onset/1000 + offset - start) if onset and offset is not None else None
            overlap = (relative is not None and relative < end-start and
                       (relative >= 0 or (duration and relative+duration > 0)))
            if not (start <= min(stamps) < until or overlap):
                continue
            roots = {key, *(r for r, _, _ in minds[key].values())}
            replies = [v for r in roots for v in voices[r]]
            if roots & hidden or any(v.get("ask") in blocked for v in replies):
                yield f"  L{n} withheld"
                continue
            last = max(turns[key], default=(0, {}), key=lambda x: x[0])[1]
            ended = last.get("state") == "ended"
            flag = lambda v: "+" if v is True else "-" if v is False else "?"
            heard = ("unknown" if final.get("words_unknown") else
                     "words" if (final.get("words") or "").strip() else "empty" if final else "?")
            matched = positions(SCRIPT[c["id"]], final.get("words"))
            called = "".join(flag(v) for _, v in sorted(verdict[key], key=lambda x: x[0]))
            chosen = ["also" if also else "direct" for _, also, _ in minds[key].values()]
            said = "".join(flag(b.get("said")) for _, _, b in minds[key].values())
            moved = set().union(*(actions[r] for r in roots | set(minds[key])))
            played = sum(v.get("ask") in sounds for v in replies)
            yield (f"  L{n} first={min(stamps)-start} sound={relative}/{duration} "
                   f"turn_end={flag(last.get('words')) if ended else '?'} "
                   f"final={heard} positions={matched} settled={called or '?'} "
                   f"mind={','.join(chosen) or '-'} said={said or '?'} "
                   f"actions={len(moved)} replies={len(replies)} played={played} "
                   f"cut={sum(bool(v.get('cut')) for v in replies)}")


if __name__ == "__main__":
    try:
        if len(sys.argv) != 3:
            raise ValueError
        for folder, numbers in zip(sys.argv[1:], (range(1, 13), range(13, 34))):
            cases = list(read(Path(folder), "cases"))
            if sorted(c["id"] for c in cases) != [f"asks-{n:02}" for n in numbers]:
                raise ValueError
            for line in trace(cases, read(Path(folder), "bus")):
                print(line)
    except (OSError, ValueError, KeyError, TypeError, IndexError, AttributeError):
        sys.exit("Expected saved asks-12 and asks-21 folders, in that order.")
