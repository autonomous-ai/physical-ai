"""#13165 8202958251 §4. Did the offer itself call the timer or reminder?

python3 -IB early_offers.py PLAN BEFORE AFTER
PLAN is yes-and-behind.json from 01248d2738. Each run is its folder or
bus.jsonl[.gz]. Only typed hearing/line finals and mind/decision are used.
Print no words, arguments, raw identifiers or absolute times.

The hand read identified 06 and 08 before and 08 after. Use the same two
pairs in both runs. Keep 03 (an intervening voice) out. For 10 web_search
returns without adding a MindAct (bdf4432363, mind/src/lib.rs:4025).
A decision records a request, not whether it succeeded. Its time is when
the decision was recorded, not when the call started.
"""
import argparse
import gzip
import json
import re
from collections import defaultdict
from pathlib import Path

TARGETS = {"yes-06": "set_reminder", "yes-08": "set_timer"}


def words(text):
    return re.findall(r"[^\W_]+", text.casefold())


def events(path):
    if path.is_dir():
        path = path / "bus.jsonl"
    if not path.exists() and path.suffix == ".jsonl":
        path = path.with_suffix(".jsonl.gz")
    with (gzip.open if path.suffix == ".gz" else open)(path, "rt") as stream:
        for line in stream:
            if not line.strip():
                continue
            row = json.loads(line)
            if row["t"] in ("hearing/line", "mind/decision"):
                body = row["b"]
                yield row["at"], row["t"], json.loads(body) if isinstance(body, str) else body


def route(decisions, key, verb, start, yes):
    # The first words publish a snapshot. The same decision can be published
    # again with an act added (mind/src/lib.rs:2712,3686). Count it once.
    snapshots = decisions.get(key, [])
    ids = {d.get("id") for _, d in snapshots}
    if len(ids) != 1 or not all(ids):
        return "unknown (missing or multiple decisions)"
    seen = []
    for at, decision in snapshots:
        if decision.get("withheld") or decision.get("also") or decision.get("cause_id") != key:
            return "unknown (withheld or joined)"
        acts = [a for a in decision.get("acts", []) if a["verb"] == verb]
        if len(acts) > 1:
            return "unknown (multiple matching acts)"
        if acts:
            # MindAct omits a false flag on both builds (msgs/src/brain_v3.rs).
            back = acts[0].get("looked_back", False)
            if not isinstance(back, bool) or at < start:
                return "unknown (bad flag or time)"
            seen.append((at, back))
    if not seen:
        return "no matching act recorded"
    if len({back for _, back in seen}) != 1:
        return "unknown (conflicting flags)"
    at, back = min(seen)
    source = "look back" if back else "direct"
    return "%s (%+d ms vs yes)" % (source, at - yes)


def report(plan, rows):
    typed, decisions = {}, defaultdict(list)
    for at, topic, body in rows:
        if topic == "mind/decision" and body.get("cause") == "line":
            for key in {body["cause_id"], *body.get("also", [])}:
                decisions[key].append((at, body))
        if topic != "hearing/line" or not body.get("final") or not body.get("line"):
            continue
        key = body["line"]
        if (body.get("opened") == "typed" or (body.get("called") or {}).get("why") == "typed"
                or key.startswith("typed-")):
            text = words(body.get("words") or "")
            if key in typed and typed[key][1] != text:
                raise ValueError("conflicting typed finals")
            typed.setdefault(key, (at, text))

    ordered = sorted(typed, key=lambda key: typed[key][0])
    for code, verb in TARGETS.items():
        first, second = plan[code]
        pairs = [(a, b) for a, b in zip(ordered, ordered[1:])
                 if typed[a][1] == first and typed[b][1] == second]
        if len(pairs) != 1:
            yield "%s unknown (adjacent matches %d)" % (code, len(pairs))
            continue
        a, b = pairs[0]
        start, yes = typed[a][0], typed[b][0]
        if start == yes:
            yield code + " unknown (tied inputs)"
            continue
        yield "%s %s | offer: %s | yes: %s" % (
            code, verb, route(decisions, a, verb, start, yes),
            route(decisions, b, verb, yes, yes))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("plan", type=Path)
    parser.add_argument("runs", type=Path, nargs=2, metavar="PLAY")
    args = parser.parse_args()
    plan = {case["id"]: [words(text) for _, text in case["say"]]
            for case in json.loads(args.plan.read_text()) if case["id"] in TARGETS}
    for label, path in zip(("before", "after"), args.runs):
        print(label)
        try:
            print(*report(plan, events(path)), sep="\n")
        except (OSError, EOFError, ValueError, KeyError, TypeError, AttributeError):
            raise SystemExit("Unreadable or incomplete input. No count for this play.")


if __name__ == "__main__":
    main()
