#!/usr/bin/env python3
"""The lamp let a remark of its own go because others were talking: were they? And when it did say one, did it fall into somebody's talk?

    python3 -IB is_it_true.py [--from HH:MM] [--to HH:MM] [--clocks] BUS [...]
    python3 -IB is_it_true.py --test

BUS is a day's bus.jsonl or a folder with it: a line {"t": topic, "at": unix ms, "b": body}, or "MS HEADER BODY" as `pai watch` writes it. Read are act/request,
act/progress, mind/decision, voice/saying, hearing/line and call/verdict. No model, no words, no ids; it prints counts, and with --clocks the clock of each.

A remark: a `talk` the thinking asked for by itself (`act/request`, from thought, nothing somebody asked to be told). What became of it:
  let go by the mind    `mind/decision` with `quiet: others_are_talking`, before a word was voiced
  let go by the voice   `act/progress` stopped for the same: its words were ready, and it found no gap
  heard                 the voice began it (`act/progress` of speech, started)
What is held against it is what the ears had of people: every line with a word in it, from its first sound to its last, but the lamp's own voice, a
sound nobody made, and whoever spoke to the lamp. Of a line, `sound.for_ms` says how long it lasted; without it, until its final message came.

The moment is when the decision fell, or its first sound. In it somebody else was speaking, or the last had ended so long ago and the next came so much later.
Nothing here says what is right: a pause of five seconds can lie in the middle of a talk. So the times are printed as they are, and only the plain ends are called
wrong: let go though nobody had said a word for ten seconds and none came for ten more; said while somebody was speaking or within a second of them.

The second end is only a hint: the lamp's own voice can keep a line open that was at a pause, and only `hearing/turn` knows pauses, which the record of 28 December
lacks."""
import collections
import datetime
import gzip
import json
import os
import statistics
import sys

TOPICS = {"act/request", "act/progress", "mind/decision", "hearing/line", "call/verdict"}
ZONE = datetime.timezone(datetime.timedelta(hours=7))
OTHERS = "others_are_talking"
KINDS = ("let go by the mind", "let go by the voice", "heard")
READ = json.JSONDecoder()


def rows(path):
    if os.path.isdir(path):
        path = next(os.path.join(path, name) for name in ("bus.jsonl", "bus.jsonl.gz") if os.path.exists(os.path.join(path, name)))
    with (gzip.open if path.endswith(".gz") else open)(path, "rt", encoding="utf-8", errors="replace") as lines:
        for line in lines:
            if not any(topic in line[:300] for topic in TOPICS):
                continue
            try:
                if line.startswith("{"):
                    one = json.loads(line)
                    topic, at, body = one["t"], one["at"], one["b"]
                    body = json.loads(body) if isinstance(body, str) else body
                else:
                    at, _, rest = line.partition(" ")
                    head, end = READ.raw_decode(rest)
                    topic, at, body = head["topic"], float(at), json.loads(rest[end:].strip())
            except (ValueError, KeyError, TypeError):
                continue
            if topic in TOPICS and isinstance(body, dict):
                yield at / 1000, topic, body


def clock(at):
    return f"{datetime.datetime.fromtimestamp(at, ZONE):%H:%M:%S}"


def looked(path, since, until):
    """(what became of it, seconds since the last word of others, seconds to their next, clock) of each remark. 0 and 0: into the middle of a line."""
    told = [row for row in rows(path) if since <= clock(row[0])[:5] < until]
    told.sort(key=lambda row: row[0])
    apart = [at - body["at_us"] / 1e6 for at, topic, body in told if topic in ("act/request", "act/progress", "call/verdict") and body.get("at_us")]
    if not apart:
        return []
    apart = statistics.median(apart)
    wished, became, speech, lines, whose = set(), {}, {}, {}, {}
    for at, topic, body in told:
        now = body["at_us"] / 1e6 + apart if body.get("at_us") else at
        if topic == "act/request" and body.get("from") == "thought" and (body.get("action") or {}).get("kind") == "talk":
            if not (body["action"].get("args") or {}).get("asked"):
                wished.add(body["id"])
        elif topic == "mind/decision" and body.get("cause_id") in wished:
            if body.get("quiet") == OTHERS:
                became[body["cause_id"]] = (KINDS[0], now)
            for ask in body.get("says") or []:
                speech[ask] = body["cause_id"]
        elif topic == "act/progress" and body.get("kind") == "speech":
            of = speech.get(body.get("id")) or (body.get("cause") if body.get("cause") in wished else None)
            if of and body.get("status") == "started":
                became[of] = (KINDS[2], now)
            elif of and body.get("why") == OTHERS and became.get(of, KINDS)[0] != KINDS[2]:
                became[of] = (KINDS[1], now)
        elif topic == "hearing/line":
            began = body["start_us"] / 1e6 + apart
            words = body.get("words") or body.get("text")
            old = lines.get(body["line"])
            if body.get("final"):
                lasted = (body.get("sound") or {}).get("for_ms")
                over = began + lasted / 1000 if lasted else at
                if old is None or old[2] is None:
                    lines[body["line"]] = (began, over, words)
            elif old is None:
                lines[body["line"]] = (began, at, None)
        elif topic == "call/verdict" and body.get("settled"):
            whose[body["line"]] = "lamp" if (body.get("called") or {}).get("open") else body.get("said_to")
    theirs = sorted((began, over) for line, (began, over, words) in lines.items() if words and whose.get(line) not in ("lamp", "own", "nobody", "stop", "wait"))
    out = []
    for kind, at in sorted(became.values(), key=lambda one: one[1]):
        if any(began <= at <= over for began, over in theirs):
            out.append((kind, 0.0, 0.0, clock(at)))
            continue
        before = [at - over for _, over in theirs if over < at]
        after = [began - at for began, _ in theirs if began > at]
        out.append((kind, min(before, default=float("inf")), min(after, default=float("inf")), clock(at)))
    return out


SPANS = ((1, "under 1 s"), (3, "1 to 3 s"), (10, "3 to 10 s"), (30, "10 to 30 s"), (float("inf"), "over 30 s"))


def span(seconds):
    return next((name for most, name in SPANS if seconds < most), SPANS[-1][1])


def main(argv):
    clocks, argv = "--clocks" in argv, [one for one in argv if one != "--clocks"]
    bounds = {"--from": "00:00", "--to": "99:99"}
    while argv and argv[0] in bounds:
        bounds[argv[0]], argv = argv[1], argv[2:]
    seen = [one for path in argv for one in looked(path, bounds["--from"], bounds["--to"])]
    if not seen:
        sys.exit("no remark of its own was let go for others' talk, nor heard: nothing can be told")
    for kind in KINDS:
        some = [one for one in seen if one[0] == kind]
        inside = sum(one[1] == one[2] == 0 for one in some)
        print(f"\n{kind}: {len(some)}, of them {inside} while somebody was speaking")
        table = collections.Counter((span(before), span(after)) for _, before, after, _ in some if (before, after) != (0, 0))
        print("| their last word / their next | " + " | ".join(name for _, name in SPANS) + " |\n|---|" + "---:|" * len(SPANS))
        for _, before in SPANS:
            print(f"| {before} | " + " | ".join(str(table[before, after]) for _, after in SPANS) + " |")
        if clocks:
            print(", ".join(f"{at} {before:.0f}/{after:.0f}" for _, before, after, at in some))
    gone = [one for one in seen if one[0] != KINDS[2]]
    heard = [one for one in seen if one[0] == KINDS[2]]
    empty = sum(before >= 10 and after >= 10 for _, before, after, _ in gone)
    into = sum(before < 1 or after < 1 for _, before, after, _ in heard)
    print(f"\nlet go in a silence, ten seconds before and after: {empty} of {len(gone)}\nsaid into somebody's talk: {into} of {len(heard)}")


def test():
    import tempfile
    S, out = 1_000_000, []
    def say(at, topic, **body):
        out.append(json.dumps({"t": topic, "at": 1_798_400_000_000 + round(at * 1000), "b": body}) + "\n")
    def line(name, began, seconds, to="person", words="-", open_=False):
        say(began, "hearing/line", line=name, final=False, start_us=round(began * S))
        say(began + seconds + 1, "hearing/line", line=name, final=True, start_us=round(began * S), words=words, sound={"for_ms": seconds * 1000})
        say(began + seconds + 2, "call/verdict", line=name, settled=True, said_to=to, called={"open": open_}, at_us=round((began + seconds + 2) * S))
    def remark(n, at, how, **args):
        say(at - 3, "act/request", id=f"t-{n}", at_us=round((at - 3) * S), action={"kind": "talk", "args": args}, **{"from": "thought"})
        if how == 0:
            say(at, "mind/decision", id=f"d-{n}", cause_id=f"t-{n}", said=False, quiet=OTHERS)
            return
        say(at - 1, "mind/decision", id=f"d-{n}", cause_id=f"t-{n}", said=True, says=[f"d-{n}-s"])
        status = {"status": "stopped", "why": OTHERS} if how == 1 else {"status": "started"}
        say(at, "act/progress", id=f"d-{n}-s", kind="speech", at_us=round(at * S), **status)
    line("a", 100, 10)
    line("own", 200, 10, to="own")
    line("lamp", 220, 10, to=None, open_=True)
    line("noise", 240, 10, words=None)
    line("b", 300, 5)
    remark(1, 105, 0)       # into a line
    remark(2, 112, 1)       # two seconds behind it
    remark(3, 205, 0)       # its own voice isn't others'
    remark(4, 295, 2)       # five seconds before the next
    remark(5, 299.5, 2)     # just before it
    remark(6, 400, 0)       # long after the last
    remark(7, 245, 0, asked="x")
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "bus.jsonl"), "w") as bus:
            bus.writelines(out)
        got = [(KINDS.index(kind), round(before), after if after == float("inf") else round(after)) for kind, before, after, _ in looked(folder, "00:00", "99:99")]
    want = [(0, 0, 0), (1, 2, 188), (0, 95, 95), (2, 185, 5), (2, 190, 0), (0, 95, float("inf"))]
    assert got == want, got
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
