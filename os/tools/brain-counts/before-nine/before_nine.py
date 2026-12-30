"""For known lines only, what finished before their onset? No transcript or model.

before_nine.py BUS... --lines ID...    Flat bus or pai-bus per-topic recordings.
Use only the Dec 30 build interval(s) where the IDs were observed.
"""
import argparse
import base64
import gzip
import json
from pathlib import Path


def messages(paths):
    topics = ("world/state", "hearing/line", "call/verdict")
    for path in paths:
        files = [path] if path.is_file() else sorted(path.rglob("*.jsonl*"))
        for file in files:
            with file.open("rb") as raw:
                stream = gzip.GzipFile(fileobj=raw) if raw.peek(2)[:2] == b"\x1f\x8b" else raw
                for line in stream:
                    if not any(t.encode() in line for t in topics):
                        continue
                    obj = json.loads(line)
                    if "header" in obj:
                        t = obj["header"]["topic"]
                        if t in topics:
                            yield t, json.loads(base64.b64decode(obj["payload_b64"]))
                    elif obj.get("t") in topics:
                        b = obj["b"]
                        yield obj["t"], json.loads(b) if isinstance(b, str) else b


def describe(said):
    if said.get("cut") or said.get("ended"):
        return "cut"
    if said.get("care") or said.get("withheld") or not said.get("text"):
        return "unknown"
    kind = "reply" if said.get("answers") else "own"
    # The three question marks are the definition in for_me.rs::waits.
    return kind + ("-question" if said["text"].rstrip().endswith(("?", "？", "؟")) else "-statement")


def trace(rows, ids):
    heard, speech, target, facts, to = {}, {}, {}, {}, {}
    voices = {}
    for topic, b in rows:
        key = b.get("line")
        if topic == "call/verdict" and b.get("settled"):
            to[key] = b.get("said_to") or "settled"
        if topic == "hearing/line":
            if key in ids and b.get("start_us") is not None:
                target.setdefault(key, set()).add(b["start_us"])
            if b.get("words") and key and b.get("start_us") is not None:
                heard[key] = b["start_us"]
                voice = (b.get("sound") or {}).get("voice")
                if voice is not None:
                    voices[key] = voice
        if topic != "world/state":
            continue
        for e in (b.get("happened") or {}).get("entries", []):
            ref = e.get("ref")
            if ref and e.get("said_to"):
                facts[ref] = e["said_to"]
            if ref and (e.get("heard") or {}).get("words"):
                heard.setdefault(ref, e["since_us"])
                voice = (e["heard"].get("sound") or {}).get("voice")
                if voice is not None:
                    voices.setdefault(ref, voice)
            if "said" in e and e["said"]:
                speech[e["n"], e["at_us"]] = describe(e["said"])
    for key in ids:
        times = target.get(key) or ({heard[key]} if key in heard else set())
        if len(times) != 1:
            yield key, "unknown-onset"
            continue
        onset, = times
        prior = [(at, n, kind) for (n, at), kind in speech.items() if at <= onset]
        if not prior:
            yield key, "unknown-prior"
            continue
        end, _, kind = max(prior)
        others = []
        unsure = 0
        for k, at in heard.items():
            if k == key or not end <= at < onset:
                continue
            who = to.get(k, facts.get(k))
            if who in (None, "not_known"):
                unsure += 1
            elif who not in ("own", "nobody"):
                others.append(k)
        different = sum(k in voices and key in voices and voices[k] != voices[key] for k in others)
        unknown = sum(k not in voices or key not in voices for k in others)
        yield key, kind, f"{(onset - end) / 1e6:.3f}", len(others), unsure, different, unknown


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bus", type=Path, nargs="+")
    parser.add_argument("--lines", nargs="+", required=True)
    args = parser.parse_args()
    print("line prior-kind gap-s intervening-lines uncertain-lines different-voice unknown-voice")
    for row in trace(messages(args.bus), args.lines):
        print(*row)
