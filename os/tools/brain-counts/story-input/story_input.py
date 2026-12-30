"""What did the writer see for two new stories after a stop?

python3 -IB story_input.py RUN DAY...   # t1229g-far and its day files or folder
python3 -IB story_input.py --test

Use only on the scripted run. Print 3423 gives two contrasts. Index the
played request from the end and the recorded answer from the start, both
one based. Match model rounds only on the linked hearing line. No dialogue,
timestamps, raw identifiers or model output leave this reader.
"""
from collections import defaultdict
import gzip
import json
from pathlib import Path
import re
import sys


PROBES = {"far-02": (-1, 5), "far-24": (-3, 2)}


def rows(path):
    if not path.exists():
        path = path.with_suffix(path.suffix + ".gz")
    with (gzip.open if path.suffix == ".gz" else open)(path, "rt") as stream:
        for line in stream:
            if line.strip():
                yield json.loads(line)


def tokens(text):
    return re.findall(r"\w+", text.casefold()) if isinstance(text, str) else []


def intended(case):
    for name in ("words", "text", "say", "what"):
        words = tokens(case["said"][0].get(name))
        if words:
            return words
    first = (case.get("say") or [None])[0]
    return tokens(first[-1] if isinstance(first, list) and first else first)


def hidden(data):
    return any(data.get(k) for k in ("withheld", "private_read", "scope"))


def select(bus):
    # Same clock alignment as whom_for/story_turns.py. Preserve every
    # transcript version and keep the reply link distinct from overlap.
    heard, replies = {}, defaultdict(list)
    lag = None
    for event in bus:
        topic = event.get("t", event.get("topic"))
        if topic not in ("hearing/line", "voice/line"):
            continue
        b = event.get("b", event.get("body"))
        if isinstance(b, str):
            b = json.loads(b)
        if not isinstance(b, dict):
            continue
        if topic == "voice/line":
            if b.get("answers"):
                replies[b["answers"]].append(None if hidden(b) or b.get("cut") else tokens(b.get("text")))
            continue
        if not b.get("line") or b.get("start_us") is None:
            continue
        at, start = event["at"], b["start_us"] / 1000
        lag = min(lag, at - start) if lag is not None else at - start
        h = heard.setdefault(b["line"], dict(start=start, duration=0, versions=[]))
        h["last"] = at
        h["duration"] = (b.get("sound") or {}).get("for_ms") or h["duration"]
        if b.get("words") or b.get("final"):
            h["versions"].append((bool(b.get("final")), None if hidden(b) else tokens(b.get("words"))))
    return heard, replies, lag


def match(versions, wanted, written):
    if not versions:
        return "?"
    return {(True, True): "both", (True, False): "request", (False, True): "answer",
            (False, False): "neither"}[wanted in versions, written in versions]


def current(messages, *, latest_line=False):
    # The last user message in the initial ask. Exclude system/history,
    # tool results and later protocol messages.
    if latest_line:
        # Ask::line puts the request last. Never fall back to history.
        messages = messages[-1:]
    for msg in reversed(messages):
        if msg.get("role") == "user":
            content = msg.get("content")
            if isinstance(content, list):
                content = " ".join(p.get("text", "") for p in content if isinstance(p, dict) and p.get("type") == "text")
            if latest_line and isinstance(content, str):
                # all_said puts each earlier unanswered line before a newline.
                before, _, content = content.rstrip().rpartition("\n")
                if before:
                    # whose::now labels the speaker before the current words.
                    content = re.sub(r"^\([^()]*:\) ", "", content)
            return tokens(content)
    return []


def first_users(heard, day, *, latest_line=False, decision_ids=None):
    asks = defaultdict(list)
    for row in day:
        if row.get("by") not in ("mind", "talker") or row.get("what") != "asked":
            continue
        f, w = row.get("facts") or row, row.get("words") or row
        key = f.get("cause_id")
        if f.get("cause") != "line" or key not in heard or f.get("round") != 1:
            continue
        if decision_ids is not None:
            decision_ids[key].append(row.get("id"))
        if hidden(row) or hidden(f) or not isinstance(w, dict) or hidden(w):
            asks[key].append(None)
        else:
            asks[key].append(current(w.get("messages") or [], latest_line=latest_line))
    return asks


def report(cases, bus, day):
    heard, replies, lag = select(bus)
    asks = first_users(heard, day)
    for name, (offset, position) in PROBES.items():
        found = [c for c in cases if c.get("id") == name and c.get("said")]
        if len(found) != 1:
            yield name + " missing or duplicate case"
            continue
        part, words = found[0]["said"][0], intended(found[0])
        candidates = []
        for key, h in heard.items():
            start = h["start"] + lag
            end = start + h["duration"] if h["duration"] else h["last"]
            if start < part["to"] and end > part["from"] and replies.get(key):
                candidates.append(key)
        if len(candidates) != 1 or len(replies[candidates[0]]) != 1:
            yield name + " missing or ambiguous reply"
            continue
        key = candidates[0]
        answer = replies[key][0]
        if not answer or len(words) < -offset or len(answer) < position:
            yield name + " missing, cut or withheld"
            continue
        wanted, written = words[offset], answer[position - 1]
        if wanted in answer or written in words:
            yield name + " contrast not distinct"
            continue
        history = [("final=" if final else "live=") + match(v, wanted, written)
                   for final, v in heard[key]["versions"]]
        rounds = [match(v, wanted, written) for v in asks[key]]
        yield f"{name} {' '.join(history) or '?'} first-user={','.join(rounds) or '?'}"


def test():
    cases = [dict(id="far-02", said=[{"from": 300, "to": 900, "text": "garden boat"}])]
    bus = [
        dict(at=300, t="hearing/line", b=dict(line="one", start_us=1000, words="goat")),
        dict(at=900, t="hearing/line", b=dict(line="one", start_us=1000, words="boat", final=True)),
        dict(at=1100, t="voice/line", b=dict(answers="one", text="Once there was a goat.")),
    ]
    msgs = [dict(role="system", content="goat"), dict(role="user", content="boat")]
    ask = dict(by="mind", what="asked", facts=dict(cause="line", cause_id="one", round=1),
               words=dict(messages=msgs))
    other = dict(ask, facts=dict(cause="line", cause_id="other", round=1))
    def first(events, day):
        return next(report(cases, events, day))
    assert first(bus, [other, ask]) == "far-02 live=answer final=request first-user=request"
    assert first(bus, [dict(ask, facts=dict(ask["facts"], round=2))]).endswith("first-user=?")
    assert first(bus, [other]).endswith("first-user=?")
    assert first(bus, [dict(ask, withheld=True)]).endswith("first-user=?")
    assert first(bus + bus[-1:], [ask]).endswith("ambiguous reply")
    assert first(bus[:-1], [ask]).endswith("ambiguous reply")
    assert first(bus[:-1]+[dict(bus[-1], b=dict(bus[-1]["b"], cut=True))], [ask]).endswith("withheld")
    assert current([dict(role="user", content=[dict(type="text", text="Boat")])]) == ["boat"]
    assert match(["boat", "goat"], "boat", "goat") == "both"
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    else:
        if len(sys.argv) < 3:
            sys.exit("supply the scripted run folder and its day records")
        run = Path(sys.argv[1])
        files = sorted({f for d in map(Path, sys.argv[2:]) for f in
                        (d.glob("day.*.jsonl*") if d.is_dir() else [d])
                        if f.name.endswith((".jsonl", ".jsonl.gz"))})
        print("day files", len(files))
        for result in report(list(rows(run / "cases.jsonl")), rows(run / "bus.jsonl"),
                             (row for file in files for row in rows(file))):
            print(result)
