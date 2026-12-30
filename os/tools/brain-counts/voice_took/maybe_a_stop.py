#!/usr/bin/env python3
"""What it costs that words which stand still for a line with no word in it wait for the mind's verdict while that sound may be a "stop" (#13216).

    python3 -B -I maybe_a_stop.py [--from HH:MM] [--to HH:MM] RUN...

RUN as in `../voice_among_people/voice_among_people.py`; it wants act/progress, call/verdict, gate/hold, hearing/turn. No model; it prints counts and times, no word.

Until #13216 such a line let the words go on as soon as it was over and had no word. Now it keeps them until the first of these: the mind's verdict on it, the gate holds for that sound no longer
(`gate/hold`, `maybe_stop`; one is good for `LASTS`), or it has a word after all. Of a build before it, it says what it would have cost; of one with it, what it did.

The bar, set on 30 December before any run, over 20 answers or more of an ordinary day: at most 1 in 20 stands still over half a second longer by it. Where a stop was in it, that is what it is for, and it counts apart."""
import argparse, collections, datetime, importlib.util, os, statistics

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("voice", os.path.join(HERE, "../voice_among_people/voice_among_people.py"))
V = importlib.util.module_from_spec(spec)
spec.loader.exec_module(V)
V.TOPICS = ("act/progress", "call/verdict", "gate/hold", "hearing/turn")
LASTS = 3000            # ms, `GateHold::LASTS`


def read(told):
    of = collections.defaultdict(list)
    for at, topic, body in sorted(told, key=lambda one: one[0]):
        of[topic].append((at, body))
    says, begun = [], {}
    for at, body in of["act/progress"]:
        if body.get("kind") == "speech" and body.get("what") == "say":
            if body["status"] == "started":
                begun[body["id"]] = at
            elif body["id"] in begun:
                says.append((begun.pop(body["id"]), at, body.get("cause") or body["id"]))
    # From when to when the gate held for such a sound: each message for as long as it is good, or until the next.
    held = []
    for (at, body), after in zip(of["gate/hold"], [at for at, _ in of["gate/hold"]][1:] + [float("inf")]):
        if body.get("why") == "maybe_stop":
            to = min(after, at + LASTS)
            if held and at <= held[-1][1]:
                held[-1][1] = max(held[-1][1], to)
            else:
                held.append([at, to])
    verdicts, over, worded = collections.defaultdict(list), {}, {}
    for at, body in of["call/verdict"]:
        verdicts[body.get("line")].append((at, body.get("kind")))
    for at, body in of["hearing/turn"]:
        if body.get("words"):
            worded.setdefault(body["line"], at)
        elif body["state"] == "ended" and body.get("words") is False:
            over.setdefault(body["line"], at)
    out = []
    for line, at in over.items():
        hold = next((to for since, to in held if since <= at < to), None)
        cause = next((cause for since, to, cause in says if since < at < to), None)
        if hold is None or cause is None:
            continue
        judged = [(when, kind) for when, kind in verdicts[line] if when >= at]
        until = min([hold] + [when for when, _ in judged[:1]] + [worded[line] for _ in range(worded.get(line, 0) >= at)])
        out.append({"at": at, "ms": until - at, "cause": cause, "stop": any(kind in ("stop", "pause") for _, kind in judged)})
    return {cause for _, _, cause in says}, out


def tell(answers, lines):
    noises, stops = [one for one in lines if not one["stop"]], [one for one in lines if one["stop"]]
    print(f"{len(answers)} things said; lines with no word that ended over them while the sound might be a stop: {len(lines)}, a stop or a wait in the end {len(stops)}")
    for name, some in (("noises", noises), ("stops and waits", stops)):
        if some:
            ms = sorted(one["ms"] for one in some)
            print(f"{name}: stood still longer by {statistics.median(ms):.0f} ms, middle, the most {ms[-1]:.0f}")
    longer = {one["cause"] for one in noises if one["ms"] > 500}
    says = "TOO FEW" if len(answers) < 20 else "HELD" if len(longer) * 20 <= len(answers) else "MISSED"
    print(f"things said that a noise kept still over half a second longer: {len(longer)} of {len(answers)}, bar 1 in 20: {says}")
    return says


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime("%H:%M")
    answers, lines, seen = set(), [], collections.Counter()
    for n, run in enumerate(args.runs):
        rows = [row for row in V.rows(run) if args.begins <= clock(row[0]) < args.ends]
        seen.update(topic for _, topic, _ in rows)
        said, some = read(rows)
        answers |= {(n, cause) for cause in said}
        lines += [{**one, "cause": (n, one["cause"])} for one in some]
    print("in it: " + (", ".join(f"{topic} {count}" for topic, count in sorted(seen.items())) or "nothing"))
    if not seen["gate/hold"]:
        raise SystemExit("no gate/hold in it: nothing can be said")
    tell(answers, lines)


if __name__ == "__main__":
    main()
