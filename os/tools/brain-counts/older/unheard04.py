"""Older-04 on 95389d7aa7. Compare the interrupted lamp story to the
first writer prompt for its continuation. Offline. No text or IDs printed.

python3 -IB unheard04.py PLAY RECORD... [--journal MIND...]
PLAY is the older-15 folder used by older.py. RECORD is Record/ or a day
file. MIND is plain journal text. Files may be gzipped.
"""
import argparse
import gzip
import json
from pathlib import Path
import re
import runpy

older = runpy.run_path(str(Path(__file__).with_name("older.py")))
CAP = 300  # mind/src/lib.rs OWN_CHARS, lately.rs::quoted
TARGET = (r"\bgoats?\b", r"\bberr(?:y|ies)\b")


def check(condition, why):
    if not condition:
        raise SystemExit("unresolved: " + why)


def read(paths):
    for path in paths:
        with (gzip.open if path.suffix == ".gz" else open)(path, "rt", errors="replace") as f:
            yield from f


def private(item):
    return any(item.get(k) for k in ("withheld", "private_read", "scope"))


def content(messages):
    for message in messages:
        value = message.get("content")
        for part in value if isinstance(value, list) else [value]:
            # The fixed persona is a reference, followed by the actual context.
            if isinstance(part, str):
                yield part
            elif isinstance(part, dict) and isinstance(part.get("text"), str):
                yield part["text"]


def positions(text):
    return [m.start() + 1 if (m := re.search(pattern, text, re.I)) else 0 for pattern in TARGET]


def compare(story, heard, messages, reply):
    before, rest = (s.strip() for s in older["split"](story, heard))
    check(before and rest, "no partial story")
    fragments = list(content(m for m in messages if m.get("role") == "system"))
    check(any(fragments), "no prompt")
    prompt = "\n".join(fragments)
    quotes = re.findall(r'\(cut short, and they did not hear: "([^"]*)"\)', prompt)
    # Attribute the quote to this tail, never to a nearby story or a user's words.
    expected = rest.replace('"', "'").replace("\n", " ").replace("\r", " ")
    matched = [q for q in quotes if q and expected.startswith(q)]
    print("goat/berry 1-based character positions (0 absent)")
    print("heard", positions(before), "unheard", positions(rest), "unheard chars", len(rest))
    print("writer system context", positions(prompt), "unheard fields", len(quotes))
    print("matching field lengths", [len(q) for q in matched],
          "matches quoted(300)", expected[:CAP].strip() in matched)
    print("in matching fields", [positions(q) for q in matched], "reply", positions(reply))
    check(all(positions(rest)) and not any(positions(before)), "check passage against cut")
    if any(all(positions(q)) for q in matched):
        return "both in the linked unheard quote"
    if all(positions(prompt)):
        return "both in system context, cannot attribute both to the linked unheard quote"
    return "at least one absent from recorded system context"


def report(play, records, journal):
    def rows(name):
        return older["lines_of"](str(play / name)) or []

    cases = rows("cases.jsonl")
    bounds = [(c, following) for c, following in zip(cases, cases[1:]) if c["id"] == "older-04"]
    check(len(bounds) == 1, "case bounds")
    case, following = bounds[0]
    start, _, last = [s["from"] for s in case["said"]]
    end = following["said"][0]["from"]
    voice = [r for r in rows("lamp/voice_line.jsonl") if r.get("b", {}).get("by") == "lamp"
             and start <= r["at"] < end and r["b"].get("text")]
    cuts = [r["b"] for r in voice if r["at"] < last and r["b"].get("cut")]
    replies = [r["b"] for r in voice if r["at"] >= last]
    check(len(cuts) == len(replies) == 1 and not replies[0].get("cut"), "ambiguous cut or reply")
    cut, reply = cuts[0], replies[0]
    check(not private(cut) and not private(reply) and cut.get("ask"), "missing or withheld voice")
    heard = [b["heard"] for row in rows("lamp/act_progress.jsonl") if (b := row.get("b", {}))
             and b.get("id") == cut["ask"] and isinstance(b.get("heard"), int)]
    check(heard, "no linked heard count")
    line = reply.get("answers")
    check(line and any(last <= r["at"] < end and r["b"].get("line") == line
                       for r in rows("lamp/hearing_line.jsonl") if "b" in r), "reply line")
    paths = set()
    for path in records:
        if path.is_file():
            paths.add(path)
        else:
            for folder in (path, path / "Record"):
                paths.update(p for p in folder.glob("day.*") if p.name.endswith((".jsonl", ".jsonl.gz")))
    asks, sent = [], []
    for raw in read(sorted(paths)):
        if not raw.strip():
            continue
        r = json.loads(raw)
        f = r.get("facts") or r
        if r.get("by") not in ("mind", "talker") or f.get("cause_id") != line:
            continue
        words = r.get("words") or {}
        check(not any(private(item) for item in (r, f, words)), "withheld")
        if r["what"] == "asked" and f.get("round") == 1:
            asks.append(words.get("messages") or [])
        if r["what"] == "ended":
            sent.append(words.get("sent", ""))
    print("linked first asks", len(asks), "endings", len(sent),
          "journal line matches", sum("pai-mind:" in s and line + ":" in s for s in read(journal)))
    check(len(asks) == 1, "missing or ambiguous writer")
    check(len(sent) == 1 and sent[0].split() == reply["text"].split(), "writer output differs from voice")
    print(compare(cut["text"], heard[-1], asks[0], reply["text"]))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("play", type=Path)
    p.add_argument("records", nargs="+", type=Path)
    p.add_argument("--journal", nargs="+", type=Path, default=[])
    args = p.parse_args()
    report(args.play, args.records, args.journal)
