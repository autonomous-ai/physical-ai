"""Evidence for the 23:32 older-15 play. python3 -IB second_reply.py PLAY [--heard]
With --heard, add heard/total nonspace characters and whether the first
ASCII word finished, using the terminal speech progress for the same ask.

Report public script positions, event counts, offsets and anonymous labels
only. A missing token in the final reading does not establish the cause.
A played reply proves sound, not correctness. Use older.py for the separate
question of whether the first story was picked up again when requested.
"""
from collections import defaultdict
from difflib import SequenceMatcher
import gzip
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import older

TOPICS = ("hearing/line", "call/verdict", "mind/decision", "voice/line",
          "speaker/played", "act/progress", "voice/state")


def files(folder):
    by = {t: [] for t in TOPICS}
    for file in (folder / "bus.jsonl", folder / "bus.jsonl.gz"):
        if not file.exists():
            continue
        with (gzip.open if file.suffix == ".gz" else open)(file, "rt") as rows:
            for line in rows:
                if not line.strip():
                    continue
                row = json.loads(line)
                t = row.get("t") or (row.get("header") or {}).get("topic")
                if t in by:
                    by[t].append(older.plain(row))
        break
    for t, events in by.items():
        if not events:
            events.extend(older.lines_of(str(folder / "lamp" / (t.replace("/", "_") + ".jsonl"))) or [])
        for row in events:
            if "b" in row:
                b = row["b"]
                yield row["at"], t, json.loads(b) if isinstance(b, str) else b


def alignment(script, final):
    # Matched positions of the public script, in order. Never return words.
    def tokens(text):
        return re.findall(r"[a-z0-9']+", text.lower())
    want, got = tokens(script), tokens(final)
    hits = {j for a, _, n in SequenceMatcher(None, want, got, autojunk=False).get_matching_blocks()
            for j in range(a, a+n)}
    missing = [str(j+1) for j in range(len(want)) if j not in hits]
    return ("-" if not got else ",".join(missing) or "ok") + f"/{len(want)}+{len(got)-len(hits)}"


def prefix(b, counts):
    """A cut line may have a written answer nobody heard. Count only what played."""
    if len(counts) != 1:
        return "unknown"
    n = next(iter(counts))
    if not isinstance(n, int) or n < 0:
        return "unknown"
    if not b.get("text"):
        return f"{n}/?:first=?"
    text = b["text"].strip()
    size = len("".join(text.split()))
    if n > size:
        return f"{n}/{size}:conflict"
    audible, _ = older.split(text, n)
    first = re.match(r"[a-zA-Z]+", text)
    point = "?" if not first else ("yes" if audible.startswith(first[0]) else "no")
    return f"{n}/{size}:first={point}"


def report(cases, bus, with_counts=False):
    rows = defaultdict(list)
    for at, topic, body in bus:
        rows[topic].append((at, body))
    yield " ".join(f"{t}={len(rows[t])}" for t in TOPICS)
    hidden, first, final, verdict = set(), {}, {}, defaultdict(list)
    decisions, voices = defaultdict(set), {}
    heard, sounding = defaultdict(int), defaultdict(list)
    counts = defaultdict(set)
    states, offsets = [], []
    for t in TOPICS:
        for at, b in sorted(rows[t], key=lambda r: r[0]):
            if t in ("call/verdict", "act/progress") and b.get("at_us"):
                offsets.append(at - b["at_us"]/1000)
            if any(b.get(k) for k in ("private_read", "withheld", "care", "scope")):
                hidden.update(v for v in (b.get("line"), b.get("id"), b.get("answers"),
                              b.get("cause_id"), b.get("of"), b.get("ask"), *b.get("also", [])) if v)
            key = b.get("line")
            if t == "hearing/line" and key:
                first.setdefault(key, at)
                if b.get("final"):
                    final[key] = b
            elif t == "call/verdict" and key and b.get("settled"):
                verdict[key].append((at, (b.get("called") or {}).get("open")))
            elif t == "mind/decision" and b.get("cause") == "line":
                decisions[b["id"]].update([b["cause_id"], *b.get("also", [])])
            elif t == "voice/line" and b.get("ask") and b.get("by", "lamp") == "lamp":
                voices[b["ask"]] = (at, b)
            elif t == "speaker/played" and b.get("of") and (b.get("level") or 0) > 0 and b["to"] > b["from"]:
                sounding[b["of"]].append((at, b))
            elif t == "act/progress" and b.get("kind") == "speech":
                if b.get("heard") is not None and b.get("status") in ("done", "stopped", "failed"):
                    counts[b["id"]].add(b["heard"])
                heard[b["id"]] = max(heard[b["id"]], b.get("heard") or 0)
            elif t == "voice/state":
                states.append((at, b.get("state") == "speaking"))
    linked = defaultdict(list)
    for ask, (at, b) in voices.items():
        refs = set(older.decided_for(ask, decisions))
        if b.get("answers"):
            refs.add(b["answers"])
        if ask in hidden or refs & hidden:
            hidden.update(refs)
        for key in refs:
            linked[key].append((ask, at, b, len(refs)))
    for refs in decisions.values():
        if refs & hidden:
            hidden.update(refs)
    shift = min(offsets) if offsets else None
    # One run-wide clock estimate for overlap only. Identity governs replies.
    blocks = []
    for ask, samples in sounding.items():
        for at, b in samples:
            if shift is not None and b.get("start_us") and b.get("end_us"):
                blocks.append((b["start_us"]/1000+shift, b["end_us"]/1000+shift, ask))
    spans = [(case["id"], j, s) for case in cases for j, s in enumerate(case["said"], 1)]
    labels = {key: i for i, key in enumerate(first, 1)}
    for i, (name, j, span) in enumerate(spans):
        start, end = span["from"], span["to"]
        until = spans[i+1][2]["from"] if i+1 < len(spans) else float("inf")
        state = next(("+" if active else "-" for at, active in reversed(states) if at <= start), "?")
        # Last and first sounding block relative to the start of the script.
        prev = max((hi for lo, hi, _ in blocks if lo <= start), default=None)
        nxt = min((lo for lo, hi, _ in blocks if lo >= start), default=None)
        delta = lambda x: "?" if x is None else str(round(x-start))
        evidence = []
        for key, when in first.items():
            f = final.get(key, {})
            lo = f.get("start_us", 0)/1000 + shift if shift is not None and f.get("start_us") else None
            duration = (f.get("sound") or {}).get("for_ms")
            overlap = lo is not None and lo < end and (lo >= start or duration and lo+duration > start)
            if not (start <= when < until or overlap):
                continue
            label = f"L{labels[key]}"
            if key in hidden:
                evidence.append(label+" withheld")
                continue
            missing = alignment(span["words"], f.get("words") or "") if f else "?"
            verdicts = ",".join(("yes@" if yes else "no@") + delta(at)
                               for at, yes in verdict[key] if yes is not None)
            answers = []
            for ask, at, b, count in linked[key]:
                proof = "play" if sounding[ask] else "heard" if heard[ask] else "?"
                cut = "cut" if b.get("cut") else "whole"
                before = min((ts for ts, _ in sounding[ask]), default=at)
                answers.append(f"{proof}.{cut}.{'shared' if count>1 else 'own'}@{delta(before)}")
                if with_counts:
                    answers[-1] += ":heard=" + prefix(b, counts[ask])
            evidence.append(f"{label}@{delta(lo)} miss={missing} v={verdicts or '?'} "
                            f"reply={','.join(answers) or '-'}")
        yield (f"{name[-2:]}.{j} ms={end-start} state={state} sound={delta(prev)}/{delta(nxt)} "
               + " | ".join(evidence or ["no-line"]))


if __name__ == "__main__":
    try:
        folder = Path(sys.argv[1])
        cases = older.lines_of(str(folder / "cases.jsonl"))
        plan = json.loads(Path(__file__).with_name("older-15.json").read_text())
        if sorted(c["id"] for c in cases) != sorted(c["id"] for c in plan):
            raise ValueError
        for case in cases:
            if any(not isinstance(s["words"], str) for s in case["said"]):
                raise ValueError
        for line in report(cases, files(folder), "--heard" in sys.argv[2:]):
            print(line)
    except (OSError, ValueError, KeyError, IndexError, TypeError, AttributeError):
        sys.exit("Check the older-15 case layout and recording topics.")
