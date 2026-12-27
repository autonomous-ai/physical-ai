"""Which mind asked for a feeling, which one held it, and what became of the ask, by the rules of `held.rs` before 0.466.
usage: python3 -B who_feels.py LIST…   (folders with bus.jsonl[.gz], or such files). Counts alone, no words."""
import collections
import gzip
import json
import pathlib
import statistics
import sys

MIND = {"talk": "the talk", "thought": "the thinking"}
STAYS_MS = 5_000


def rows(path):
    path = pathlib.Path(path)
    if path.is_dir():
        path = next(p for p in (path / "bus.jsonl", path / "bus.jsonl.gz") if p.exists())
    with (gzip.open if path.suffix == ".gz" else open)(path, "rt", errors="replace") as lines:
        for line in lines:
            if any(topic in line[:80] for topic in ('"act/request"', '"world/state"', '"voice/state"')):
                try:
                    row = json.loads(line)
                except ValueError:
                    continue
                if isinstance(row.get("b"), dict):
                    yield row["at"], row["t"], row["b"]


def read(lists, tell=print):
    n, went_on = collections.Counter(), []
    for one in lists:
        seen, felt, began, speaks, waits = set(), None, 0, False, []
        for at, topic, body in rows(one):
            if topic == "voice/state":
                speaks = body.get("state") in ("speaking", "thinking") or bool(body.get("holds"))
            elif topic == "world/state":
                now = (((body.get("self") or {}).get("mood")) or {}).get("felt")
                key = lambda f: f and (f.get("kind"), f.get("step"))
                if key(now) != key(felt):
                    began = at
                    went_on += [(at - since) / 1000 for since in waits]
                    waits = []
                felt = now
            else:
                action = body.get("action") or {}
                asker = MIND.get(body.get("from"))
                if action.get("kind") != "feel" or not asker or body.get("id") in seen:
                    continue
                seen.add(body.get("id"))
                holder = "nobody" if not felt else MIND["talk" if felt.get("by_talk") else "thought"]
                calm = action.get("what") == "calm"
                if calm and holder not in ("nobody", asker):
                    end = "held_by_other"
                    waits.append(at)
                elif asker == MIND["thought"] and felt and at - began < STAYS_MS and (calm or action.get("what") != felt.get("kind")):
                    end = "too_soon"
                else:
                    end = "taken"
                when = "while it answers" if speaks else "else"
                n[end, asker, "calm" if calm else "a feeling", holder, when] += 1
    tell(f"{'what became of it':16} {'asked':13} {'for':10} {'held':13} {'when':17}")
    for (end, asker, what, holder, when), count in sorted(n.items(), key=lambda x: (x[0][0], -x[1])):
        tell(f"{end:16} {asker:13} {what:10} {holder:13} {when:17} {count:5}")
    if went_on:
        tell(f"after a held_by_other the old feeling went on: middle {statistics.median(went_on):.1f} s, most {max(went_on):.1f} s")
    return n


if __name__ == "__main__":
    read(sys.argv[1:])
