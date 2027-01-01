#!/usr/bin/env python3
"""While the lamp has something on its mind for whoever is there (`mind/state.waits`, contract 0.612), they ask it something. Does the answer tell them of it too, once, and behind what they asked? No model is asked and no word is printed.

    python3 -B wishes_told.py FILE...     bus.jsonl(.gz) or rec.jsonl with mind/state and mind/decision; files of one hour together
    python3 -B wishes_told.py --test

An answer counts where it was said, to a line of theirs (`cause` "line" in `mind/decision`), while a wish that was there before it stood. **Told:** the decision names the wish's skill (`tells`), which is the mark for the thinking.
**No mark, and gone by itself:** the wish was no longer kept within 10 s without one, so the skill said it in its own sentence or it was no longer so. **Told twice:** a wish named in two decisions with the same `since_us`.
Bar, set before any count: told in at least half, none twice. Under ten such answers: no verdict. *Whether it comes behind the answer and never before is in the words, which aren't read here: whoever reads the hour says it.*"""
import base64, collections, gzip, json, sys  # noqa: E401

TOPICS = ("mind/state", "mind/decision")


def rows(file):
    with (gzip.open if str(file).endswith(".gz") else open)(file, "rt") as lines:
        for line in lines:
            if not any(topic in line for topic in TOPICS):
                continue
            try:
                row = json.loads(line)
                head = row.get("header") or {}
                body = row.get("b") or (json.loads(base64.b64decode(row["payload_b64"])) if "payload_b64" in row else None)
                topic, at = row["t"] if "b" in row else head.get("topic"), row.get("at") or head.get("at_unix_ms")
            except ValueError:
                continue
            if topic in TOPICS and isinstance(body, dict):
                yield at, topic, body


def count(told):
    """{what became of it: answers}, and the wishes told twice"""
    found, marks, waits, left = collections.Counter(), collections.Counter(), {}, []
    for at, topic, body in sorted(told, key=lambda row: row[0]):
        if topic == "mind/state":
            waits = {wish["skill"]: wish["since_us"] for wish in body.get("waits") or []}
            for one in [one for one in left if not any(waits.get(skill) == since for skill, since in one[1].items())]:
                left.remove(one)
                found["no mark, and gone by itself" if at - one[0] <= 10_000 else "not told"] += 1
        elif body.get("said") and body.get("cause") == "line":
            named = set(body.get("tells") or [])
            marks.update((skill, waits[skill]) for skill in named if skill in waits)
            if named:
                found["told"] += 1
            elif waits:
                left.append((at, dict(waits)))
    found["not told"] += len(left)
    return found, [one for one, n in marks.items() if n > 1]


def tell(told):
    told = list(told)
    for topic in TOPICS:
        if not any(name == topic for _, name, _ in told):
            sys.exit(f"{topic} isn't on this record: nothing can be said")
    found, twice = count(told)
    print(f"times with a wish waiting: {sum(bool(body.get('waits')) for _, topic, body in told if topic == 'mind/state')} of the record's `mind/state`")
    total = sum(found.values())
    for what in ("told", "not told", "no mark, and gone by itself"):
        print(f"{what}: {found[what]} of {total}")
    print(f"told twice: {len(twice)}")
    print("NO VERDICT, under ten answers" if total < 10 else "HELD" if 2 * found["told"] >= total and not twice else "MISSED")


def test():
    state = lambda at, *waits: (at, "mind/state", {"waits": [{"skill": skill, "since_us": since} for skill, since in waits]})  # noqa: E731
    said = lambda at, tells=(), cause="line", said=True: (at, "mind/decision", {"said": said, "cause": cause, "tells": list(tells)})  # noqa: E731
    dust = ("stuffy-air", 5)
    found, twice = count([said(1), state(10, dust), said(20, said=False), said(30, cause="moment"), said(40), state(20_000, dust), said(30_000, ["stuffy-air"]), state(30_100), said(40_000)])
    # Nothing waited at the first and the last; the next two answered nobody; one left it out, one told it.
    assert dict(found) == {"told": 1, "not told": 1} and not twice, found
    found, twice = count([state(10, dust), said(20), state(5_000)])
    assert found["no mark, and gone by itself"] == 1 and found["not told"] == 0, found
    found, twice = count([state(10, dust), said(20, ["stuffy-air"]), said(900, ["stuffy-air"])])
    assert found["told"] == 2 and twice == [dust]
    print("green")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else tell(row for file in sys.argv[1:] for row in rows(file))
