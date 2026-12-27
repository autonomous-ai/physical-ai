"""A timer or a reminder that somebody heard more than once: was one thing told twice, or was it set twice?

    python3 told_twice.py FILE …      bus.jsonl[.gz] ({at, t, b} a line), or a list's cases as JSON (`events`: [s, topic, body])

It prints numbers, ids and seconds, and no word of anybody's. For each thing that fell due (`schedule/due`: number and delivery):
- **told twice:** two asks of the mind's for the same number and delivery, both heard (`due-…` on `act/progress`)
- **set twice:** two numbers whose words were alike and that were told within two minutes of each other. Each is told rightly then: the
  fault is where the second was set. Who set it stands behind it, where the recording has it: the talk, its look back, or the thinking
- **told beside:** an answer or a remark with most of the same words, heard from when it fell due until a minute after it was told"""
import collections, gzip, json, re, sys

HEARD = lambda b: b.get("status") == "done" or b.get("status") == "stopped" and (b.get("heard") or 0) > 0
DUE = re.compile(r"^due-([0-9a-f]+)-(\d+)-(\d+)-\d+$")
bare = lambda text: [word.lower() for word in re.findall(r"\w+", text)]


def runs(path):
    """Each case, or the whole recording as one: (name, [(seconds, topic, body)])."""
    with (gzip.open if path.endswith(".gz") else open)(path, "rt", encoding="utf-8") as rows:
        head = rows.read(1)
        rows.seek(0)
        if head == "[":
            for case in json.load(rows):
                yield case["id"], [tuple(event) for event in case["events"]]
            return
        told = []
        for row in rows:
            row = json.loads(row)
            if isinstance(row.get("b"), dict) and row.get("at"):
                told.append((row["at"] / 1000, row["t"], row["b"]))
        yield path.rsplit("/", 1)[-1], sorted(told, key=lambda one: one[0])


def alike(one, other):
    """Most of the words are the same, and neither has one in place of another's: "twenty seconds" isn't "forty seconds"."""
    one, other = set(one), set(other)
    same = one and other and len(one & other) / len(one | other) >= 0.6
    return bool(same) and not (one - other and other - one)


def has(spoke, said):
    """Most of the words of `said` stand close together in `spoke`, and not here and there in a long story."""
    said, near = set(said), 2 * len(said)
    return bool(said) and any(len(said & set(spoke[at:at + near])) >= 0.7 * len(said) for at in range(max(1, len(spoke) - len(said) + 1)))


def main(paths):
    if not paths:
        sys.exit(__doc__)
    total = collections.Counter()
    for path in paths:
        for name, events in runs(path):
            fell, tellings, lines, sets, start = {}, {}, [], [], events[0][0] if events else 0
            for at, topic, body in events:
                oldest = body.get("oldest") if topic == "schedule/due" else None
                if oldest:
                    fell.setdefault((oldest["id"], oldest["delivery"]), at)
                due = DUE.match(str(body.get("id"))) if topic == "act/progress" else None
                if due and HEARD(body):
                    # The same end can be told again: one ask counts once.
                    tellings.setdefault((int(due[2]), int(due[3])), {}).setdefault(body["id"], at)
                if topic == "voice/line" and body.get("text"):
                    lines.append((at, bare(body["text"]), body))
                if topic == "mind/decision":
                    sets += [(at, body.get("id"), "its look back" if act.get("looked_back") else "the talk") for act in body.get("acts") or []
                             if act.get("verb") in ("set_timer", "set_reminder")]
                if topic == "act/request" and body.get("from") == "thought" and (body.get("action") or {}).get("what") in ("set_timer", "set_reminder"):
                    sets.append((at, body.get("id"), "the thinking"))
            sets = list({(by, id): (at, id, by) for at, id, by in reversed(sets)}.values())
            # Each telling's words: the reminder's own line that ended with it.
            words = {}
            for key, asks in tellings.items():
                at = min(asks.values())
                near = [line for line in lines if line[2].get("own") == "reminder" and abs(line[0] - at) < 1]
                words[key] = (at, near[0][1] if near else [])
            total["fell due"] += len(fell.keys() | tellings.keys())
            total["told"] += len(tellings)
            for key, asks in tellings.items():
                if len(asks) > 1:
                    total["told twice"] += 1
                    print(f"{name}: TOLD TWICE number {key[0]}, delivery {key[1]}: at " + ", ".join(f"{at - start:.1f}" for at in sorted(asks.values())) + " s")
            seen = []
            for key, (at, said) in sorted(words.items(), key=lambda one: one[1][0]):
                before = [other for other, then, spoke in seen if other[0] != key[0] and at - then < 120 and alike(said, spoke)]
                if before:
                    total["set twice"] += 1
                    print(f"{name}: SET TWICE number {key[0]} like {before[0][0]}, told at {at - start:.1f} s; set in this recording by: "
                          + (", ".join(f"{by} at {when - start:.1f} s" for when, _, by in sorted(sets)) or "not in it"))
                seen.append((key, at, said))
                for when, spoke, line in lines:
                    if line.get("own") != "reminder" and fell.get(key, at) <= when <= at + 60 and has(spoke, said):
                        total["told beside"] += 1
                        print(f"{name}: TOLD BESIDE number {key[0]} at {when - start:.1f} s, told itself at {at - start:.1f} s, by {'an answer' if line.get('answers') else 'a remark'} {line.get('ask')}")
    print(" · ".join(f"{what} {total[what]}" for what in ("fell due", "told", "told twice", "set twice", "told beside")))


if __name__ == "__main__":
    main(sys.argv[1:])
