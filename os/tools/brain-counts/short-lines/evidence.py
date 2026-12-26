"""python3 evidence.py RUNDIR [RUNDIR ...]   Read local bus.jsonl, at in ms.

Show the first four lines after each name call with at least four ordinary
lines in a row and gaps no longer than 30 s. Intent isn't known. The latest
recorded world at the pause and final approximates what the judge could see.
Print only positions and flags, never words, voice numbers or line ids.
"""
import json
import sys
from pathlib import Path


def evidence(folder):
    history = None
    pauses, finals, settled, better = {}, {}, {}, {}
    with (Path(folder) / "bus.jsonl").open(encoding="utf8") as rows:
        for raw in rows:
            try:
                row = json.loads(raw)
            except ValueError:
                continue
            topic, body = row.get("t"), row.get("b")
            if not isinstance(body, dict):
                continue
            if topic == "world/state":
                entries = (body.get("happened") or {}).get("entries", [])
                heard = {e.get("ref") for e in entries if (e.get("heard") or {}).get("words")}
                replies = [e["said"] for e in entries if (e.get("said") or {}).get("by") == "lamp"]
                history = (heard, replies[-1].get("answers") if replies else None)
                continue
            key = body.get("line")
            if not key:
                continue
            if topic == "call/verdict" and body.get("settled"):
                called = body.get("called") or {}
                settled.setdefault(key, (called.get("why") or "open") if called.get("open") else "no")
            if topic != "hearing/line" or row.get("at") is None:
                continue
            words = " ".join((body.get("words") or "").lower().split())
            voice = (body.get("sound") or {}).get("voice")
            sample = words, voice, history
            if body.get("final"):
                finals.setdefault(key, (row["at"], sample))
                if body.get("again") == "better":
                    better[key] = words
            elif body.get("until_us") and words and key not in finals:
                pauses[key] = sample

    groups, group = [], []
    previous_at = None
    for number, (key, (at, sample)) in enumerate(sorted(finals.items(), key=lambda p: p[1][0]), 1):
        why = settled.get(key, "unknown")
        if why == "name":
            group = []
            groups.append(group)
        elif not group or at - previous_at > 30_000 or why not in ("for_me", "no", "unknown"):
            group = []
            continue
        group.append((number, key, sample, why))
        previous_at = at

    print("turn line short pause final same_words changed_on_reread verdict")
    for group in groups:
        if len(group) < 5:
            continue
        opening, _, (_, caller, _), _ = group[0]
        for turn in range(1, 5):
            previous = group[turn - 1][1]
            number, key, sample, why = group[turn]
            pause = pauses.get(key)
            words = sample[0]
            short = 1 <= len(words.split()) <= 3
            same = "-" if pause is None else int(pause[0] == words)
            changed = "-" if key not in better else int(better[key] != words)
            verdict = why if why in ("for_me", "no") else "unknown"
            print(f"{opening}.{turn}", number, int(short), flags(pause, previous, caller),
                  flags(sample, previous, caller), same, changed, verdict)


def flags(sample, previous, caller):
    if sample is None:
        return "---"
    _, voice, world = sample
    speaker = "?" if voice is None else ("v" if caller is None else ("=" if voice == caller else "!"))
    if world is None:
        return speaker + "??"
    heard, answered = world
    return speaker + str(int(previous in heard)) + str(int(previous == answered))


if __name__ == "__main__":
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    print("flags: voice (? absent, v unknown caller, = matched, ! different), previous words, reply to previous")
    for i, folder in enumerate(sys.argv[1:], 1):
        print("recording", i)
        evidence(folder)
