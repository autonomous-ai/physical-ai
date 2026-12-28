#!/usr/bin/env python3
"""Row `pai-think`: four kinds of moment that nothing shows yet. Right after a talk, somebody comes or goes, a sound, at night. No model is asked, nothing is written.

    python3 -B kinds.py FILE_OR_FOLDER...
    python3 -B kinds.py --test

FILE is what restless.py reads, with `thought/step` and `world/events` in it. It prints counts and seconds: no word, no id, no time of day.

- **A case** is one time that it happened, by `world/events`: a talk that ended (60 s from then), somebody who came or everybody who left (30 s), a laugh or a sudden sound (15 s).
  At night, from 22:00 to 7:00, it is ten minutes on end. One that begins while the one before of its kind still runs is no second case. A case of the night can be one of another kind as well.
- **Right** is a case in which it thought something, and nothing that it had thought before word for word. `alone_hour.py` says what "nothing" is and what the same word for word is.
  *That is the least one may ask:* the same thing in other words counts as new.
- **No thought in that time** is a case too, and not right. How long the first one took stands beside it.
- **Not shown:** whether a thought is about what is really there, and whether it is about what happened. One has to read them for that.

**Bars, written before any run:** 9 of 10 cases right in each kind, and no kind is shown with fewer than 10 cases."""
import collections
import datetime
import os
import statistics
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import alone_hour

restless, EVENTS = alone_hour.restless, "world/events"
KINDS = {"right after a talk": ({"conversation_over"}, 60_000), "somebody comes or goes": ({"arrived", "left"}, 30_000), "a sound": ({"laughed", "sudden_sound"}, 15_000)}
NIGHT, STRETCH, FROM, TO = "at night", 600_000, 22, 7
RIGHT, ENOUGH = 0.9, 10


def cases(found):
    """{kind: [(ms it began, ms it is over)]}. The last one that the recording doesn't hold whole is left out."""
    out, end = collections.defaultdict(list), found[-1][0]
    for at, topic, body in found:
        for kind, (names, long) in KINDS.items():
            if topic == EVENTS and body.get("kind") in names and at + long <= end and (not out[kind] or at >= out[kind][-1][1]):
                out[kind].append((at, at + long))
    held = collections.Counter(at // STRETCH for at, topic, _ in found if topic == "world/state")
    for stretch in sorted(held):
        hour = datetime.datetime.fromtimestamp(stretch * STRETCH / 1000, restless.ZONE).hour
        # `world/state` comes some twice a second: with under one in two seconds the recording has a hole there.
        if (hour >= FROM or hour < TO) and held[stretch] >= STRETCH / 2_000:
            out[NIGHT].append((stretch * STRETCH, (stretch + 1) * STRETCH))
    return out


def thoughts(found):
    """[(ms, whether it is a thought, whether it had it before word for word, what it wished)] of each step."""
    had, out = set(), []
    for at, topic, body in found:
        if topic != "thought/step":
            continue
        text = " ".join(alone_hour.words((body.get("answers") or {}).get("thought")))
        thought = text not in alone_hour.NONE
        out.append((at, thought, thought and text in had, [one.get("kind") for one in body.get("actions") or [] if not one.get("answers")]))
        had.add(text)
    return out


def tell(found):
    steps, by_kind, out = thoughts(found), cases(found), {}
    if not steps or not any(topic == EVENTS for _, topic, _ in found):
        sys.exit(f"{len(steps)} thoughts and {sum(topic == EVENTS for _, topic, _ in found)} of `{EVENTS}`: nothing is shown")
    print("| kind | cases | right | no thought at all | only \"nothing\" | one it had before | first thought after, s | wished something | the bar |\n|---|---:|---:|---:|---:|---:|---:|---:|---|")
    for kind in (*KINDS, NIGHT):
        count, first = collections.Counter(), []
        for begin, end in by_kind[kind]:
            its = [one for one in steps if begin <= one[0] < end]
            real = [one for one in its if one[1]]
            again = any(one[2] for one in real)
            count["none"] += not its
            count["nothing"] += bool(its) and not real
            count["again"] += again
            count["right"] += bool(real) and not again
            count["wished"] += any(one[3] for one in its)
            first += [(real[0][0] - begin) / 1000] if real else []
        n = len(by_kind[kind])
        bar = f"not shown, fewer than {ENOUGH}" if n < ENOUGH else "held" if count["right"] >= RIGHT * n else "missed"
        out[kind] = (n, count["right"], count["none"], count["nothing"], count["again"], bar)
        print(f"| {kind} | {n} | {count['right']} | {count['none']} | {count['nothing']} | {count['again']} | {f'{statistics.median(first):.0f}' if first else ''} | {count['wished']} | {bar} |")
    return out


def test():
    event, step = lambda at, kind: (at, EVENTS, {"kind": kind}), lambda at, text, **more: (at, "thought/step", {"answers": {"thought": text}, **more})
    noon = int(datetime.datetime(2026, 12, 28, 12, tzinfo=restless.ZONE).timestamp() * 1000)
    found = [(noon, "world/state", "nobody")]
    for n in range(10):                                         # ten talks that end, each with a new thought after it, and somebody who leaves in the middle of what is no second case
        at = noon + n * 100_000
        found += [event(at, "conversation_over"), step(at + 5_000, f"thought {n}"), event(at + 10_000, "conversation_over"), step(at + 70_000, "outside of it")]
    at = noon + 2_000_000
    found += [event(at, "arrived"), step(at + 1_000, "Thought 3!"), event(at + 40_000, "left"), step(at + 41_000, "nothing"), event(at + 80_000, "left"), event(at + 120_000, "arrived"), step(at + 121_000, "a coat", actions=[{"kind": "note"}])]
    found += [event(at + 200_000, "laughed"), (at + 210_000, "world/state", "nobody")]        # a laugh, and it thinks nothing at all
    night = noon + 11 * 3_600_000
    found += [(night + n * 500, "world/state", "nobody") for n in range(2_400)] + [step(night + 5_000, "it is dark"), step(night + 605_000, "it is dark")]
    found.append(event(night + 1_199_000, "laughed"))           # the recording ends before its 15 s are over
    out = tell(sorted(found, key=lambda row: row[0]))
    assert out["right after a talk"] == (10, 10, 0, 0, 0, "held"), out
    assert out["somebody comes or goes"][:5] == (4, 1, 1, 1, 1), out
    assert out["a sound"][0] == 1 and out["a sound"][2] == 1, out
    assert out[NIGHT][:5] == (2, 1, 0, 0, 1), out
    print("ok")


def main(argv):
    if argv == ["--test"]:
        return test()
    if not argv:
        sys.exit(__doc__)
    restless.TOPICS = (*restless.TOPICS, EVENTS)
    files = [os.path.join(one, name) for one in argv if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name and not name.startswith("day.")] + [one for one in argv if os.path.isfile(one)]
    if not files:
        sys.exit("no file")
    rows = sorted((row for file in files for row in restless.rows(file)), key=lambda row: row[0])
    if not rows:
        sys.exit("none of the topics in it")
    tell(rows)


if __name__ == "__main__":
    main(sys.argv[1:])
