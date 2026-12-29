#!/usr/bin/env python3
"""until_the_find.py [--by-id] [--from HH:MM] [--to HH:MM] RUN... : it said "let me look" and looked on the web. How long was it silent until it told what it found?

RUN as voice_among_people.py reads it, with act/progress, hearing/line, hearing/turn, mind/decision, speaker/played, talk/state. What it finds is told under an ask of its own, so `by_kind.py` has the words before and never this
silence. That it looks is told on talk/state (`looking`): for which line, since when, and with which ask it tells what came. Only for the web: a picture, or its memory, isn't told there.

Of each look, by the sound itself (`speaker/played`), in seconds:
  first     from the question's end to its first sound
  hole      the longest silence from that first sound until the find sounds
  before    the last silence alone: from the last it said before the find to the find
  find      from the question's end to the find's first sound
Where it said nothing before the find, the silence runs from the question's end. Its other sounds are sounds too, a timer's as well: whoever waits hears that it's there.
That ask is a talk's, `found-…`, and its words sound under the decision's ids: mind/decision has both, `cause_id` and `says` (Sounds on #13165, 30 December, 5:48, behind a print of this script that found none).
talk/state comes about once a second, so the ask of a quick find may never have been told. Then the find is the first that sounds under an id of a find (`found-…`, `looked.rs`) and isn't told as another look's;
how often that was needed is printed.
With --by-id it needs no talk/state, but call/verdict: a look is then every find that sounded, and its question the last line called for the lamp that was over before it. So a look whose find was never heard isn't
seen at all. To hold two builds against each other both want it, if one has no talk/state.
A look in whose longest silence somebody spoke with words stands apart: it kept still for them.

The bar is the PM's of 30 December: up to 3 s behind "let me look" is what a person does, over 3 s is wrong. So "right" is a longest silence of at most 3 s, with something said before it. And for the same list on
the next build, set by Look-up before it played: over 3 s in at most 5 of 48, and the find heard after 6.0 s in the middle. No model, no journal; prints clocks and seconds, no word."""
import argparse, collections, datetime, importlib.util, os

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("voice", os.path.join(HERE, "voice_among_people.py"))
V = importlib.util.module_from_spec(spec)
spec.loader.exec_module(V)
V.TOPICS = (*V.TOPICS, "talk/state")
S = V.S
MOST = 3.0


def looks(told, by_id=False):
    told = sorted(told, key=lambda row: row[0])
    of = collections.defaultdict(list)
    for at, topic, body in told:
        of[topic].append((at, body))
    wall = min((at * 1000 - body["at_us"] for at, body in of["act/progress"] if body.get("at_us")), default=0)
    talk_of = {say: body["cause_id"] for _, body in of["mind/decision"] if body["cause_id"].startswith("found-") for say in body.get("says") or []}
    sounds = sorted((body["start_us"], body["end_us"], talk_of.get(body["of"], body["of"])) for _, body in of["speaker/played"] if body.get("of") and body.get("level", 0) >= V.SOUNDS)
    since, asks = {}, collections.defaultdict(set)
    for _, body in of["talk/state"]:
        for one in body.get("looking") or []:
            since[one["line"]] = min(since.get(one["line"], one["since_us"]), one["since_us"])
            if one.get("ask"):
                asks[one["line"]].add(one["ask"])
    if by_id:
        since, asks, over = {}, collections.defaultdict(set), {}
        called = {body["line"] for _, body in of["call/verdict"] if body.get("line") and body["called"]["open"]}
        for _, body in of["hearing/turn"]:
            if body["state"] == "ended" and body["line"] in called:
                over.setdefault(body["line"], body["since_us"])
        heard = set()
        for start, _, ask in sounds:
            # Only the first sound can place a find. A new question may end during the rest of it.
            if not ask.startswith("found-") or ask in heard:
                continue
            heard.add(ask)
            line = max((line for line, at in over.items() if at <= start), key=over.get, default=None)
            if line and line not in since:
                since[line] = over[line]
                asks[line].add(ask)
    worded = {body["line"]: bool(body.get("words")) for _, body in of["hearing/line"] if body.get("final")}
    ended, begun = {}, {}
    for _, body in of["hearing/turn"]:
        begun.setdefault(body["line"], body["since_us"])
        # Their last word is where the last pause began. "Ended" has since when the line was over, up to a second later (`line.rs`: `spoke_us` beside `since_us`).
        if body["state"] == "pausing":
            ended[body["line"]] = body["since_us"]
        elif body["state"] == "ended":
            ended.setdefault(body["line"], body["since_us"])
    for _, body in of["hearing/line"]:
        # The line says it itself, as Look-up's `seconds.py` takes it.
        if body.get("final") and body.get("start_us") and (body.get("sound") or {}).get("for_ms"):
            ended[body["line"]] = body["start_us"] + body["sound"]["for_ms"] * 1_000
    found = []
    for line, at in sorted(since.items(), key=lambda one: one[1]):
        end = ended.get(line)
        if end is None:
            continue
        under = lambda ask, one: ask == one or ask.startswith(f"{one}-")
        others = [one for other, some in asks.items() if other != line for one in some]
        tells = (lambda ask: any(under(ask, one) for one in asks[line])) if asks[line] else lambda ask: ask.startswith("found-") and not any(under(ask, one) for one in others)
        # The clock and what it is, whatever becomes of it.
        out = {"clock": datetime.datetime.fromtimestamp((end + wall) / S, V.ZONE).strftime("%H:%M:%S"), "first": None, "hole": None, "before": None, "find": None, "spoke": False, "by id": not asks[line]}
        find = next((start for start, _, ask in sounds if start >= end and tells(ask)), None)
        if find is not None:
            silent, last, first = [], end, None
            for start, stop, _ in sounds:
                if stop <= end or start > find:
                    continue
                if first is None and start < find:
                    first = start
                    last = max(last, start)
                silent.append((max(0, start - last), last, start))
                last = max(last, stop)
            hole = max(silent)
            out |= {"first": (first - end) / S if first is not None else None, "hole": hole[0] / S, "before": next(gap for gap, _, start in reversed(silent) if start == find) / S, "find": (find - end) / S,
                    "spoke": any(worded.get(other) and hole[1] < at < hole[2] for other, at in begun.items() if other != line)}
        found.append(out)
    return found


def kind(one):
    if one["find"] is None:
        return "never heard"
    if one["spoke"]:
        return "somebody spoke in it"
    if one["first"] is None:
        return "said nothing before"
    return "right" if one["hole"] <= MOST else "over 3 s"


def middle(values, part=0.5):
    values = sorted(values)
    return f"{values[min(len(values) - 1, int(len(values) * part))]:.1f}" if values else "–"


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("--by-id", action="store_true")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime("%H:%M")
    found = []
    for run in args.runs:
        told = [row for row in V.rows(run) if args.begins <= clock(row[0]) < args.ends]
        wants = "call/verdict" if args.by_id else "talk/state"
        if not any(topic == wants for _, topic, _ in told):
            raise SystemExit(f"{run}: no {wants} in it, so it can't be told what it looked for")
        # A find that was said and has no sound here is a fault of this script or a hole in the record, and no lamp that found nothing.
        said = {body["cause_id"] for _, topic, body in told if topic == "mind/decision" and body["cause_id"].startswith("found-") and body.get("said")}
        begun = {body["id"] for _, topic, body in told if topic == "act/progress" and body["id"].startswith("found-") and body.get("status") == "started"}
        here = looks(told, args.by_id)
        heard = sum(one["find"] is not None for one in here)
        if 2 * heard < max(len(said), len(begun)):
            raise SystemExit(f"{run}: {len(said)} finds were said by mind/decision and {len(begun)} begun by act/progress, and the sound of only {heard} is found. Nothing is counted")
        found += [(os.path.basename(run.rstrip("/"))[:28], one) for one in here]
    many = collections.Counter(kind(one) for _, one in found)
    print(f"{'finds that were heard' if args.by_id else 'looks on the web'}: {len(found)}; " + ", ".join(f"{name} {n}" for name, n in many.most_common()))
    print(f"the find known by its kind of id alone: {sum(one['by id'] and one['find'] is not None for _, one in found)}")
    print("\n| of those heard, seconds | middle | nine in ten | longest |\n|---|---:|---:|---:|")
    for name, what in (("first", "the question's end to its first sound"), ("hole", "the longest silence until the find"), ("before", "the last silence before the find"), ("find", "the question's end to the find")):
        some = [one[name] for _, one in found if one["find"] is not None and one[name] is not None]
        print(f"| {what} | {middle(some)} | {middle(some, 0.9)} | {middle(some, 1)} |")
    print("\n| list | when | first | longest silence | the last before the find | find | |\n|---|---|---:|---:|---:|---:|---|")
    for run, one in found:
        print(f"| {run} | {one['clock']} | " + " | ".join("–" if one[name] is None else f"{one[name]:.2f}" for name in ("first", "hole", "before", "find")) + f" | {kind(one)} |")


if __name__ == "__main__":
    main()
