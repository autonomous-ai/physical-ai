#!/usr/bin/env python3
"""Whether `pai-seen` was looking at all that day, and what came of it: the owner's yes, why its gate was shut, its bursts to the perception service, and what
was seen. Beside it what the lamp's own eyes read of the same people. No model is asked and nothing is written; it prints counts alone.

    python3 -B -I what_it_saw.py [--from HH:MM] [--to HH:MM] [--day YYYY-MM-DD] FILE...
    python3 -B -I what_it_saw.py --test

FILE as in `whose_sitting.py`, with `diagnostics`, `consent/state`, `humans/doing`, `humans/doing_seen`, `humans/doing_now`, `room/activity`.

It judges nobody: nobody wrote down who drank when. It tells apart a day on which nothing was looked for, one on which the service didn't answer, and one on
which it answered and saw nothing. A line only from the first two says nothing about the eyes."""
import argparse, collections, datetime, importlib.util, pathlib, sys  # noqa: E401

spec = importlib.util.spec_from_file_location("whose", pathlib.Path(__file__).resolve().parents[1] / "whose-sitting" / "whose_sitting.py")
ws = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ws)
TOPICS = ("diagnostics", "consent/state", "humans/doing", "humans/doing_seen", "humans/doing_now", "room/activity")
COUNTED = ("bursts", "answered", "busy", "failed", "aborted", "wrong_frame")
LONGEST = 5_000         # one report stands for no longer than this, in ms


def messages(name):
    import base64, gzip, json  # noqa: E401
    with open(name, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    with (gzip.open if packed else open)(name, "rt", errors="replace") as lines:
        try:
            for text in lines:
                found = ws.TOPIC.search(text[:600]) or ws.TOPIC.search(text[-300:])
                if not found or found[1] not in TOPICS:
                    continue
                try:
                    one = json.loads(text)
                except ValueError:
                    continue
                if "payload_b64" in one and "header" in one:
                    yield one["header"]["at_unix_ms"], found[1], json.loads(base64.b64decode(one["payload_b64"]))
                elif "b" in one and "at" in one:
                    yield one["at"], found[1], one["b"]
        except EOFError:
            pass


def number(value):
    try:
        return int(value)
    except (TypeError, ValueError):
        return 0


def count(rows):
    got = {"yes": collections.Counter(), "gate": collections.Counter(), "sends": collections.Counter(), "sums": collections.Counter(), "failures": collections.Counter(),
           "seen": collections.Counter(), "now": collections.Counter(), "said": 0, "desk": collections.Counter(), "topics": collections.Counter()}
    last, before = {}, {}
    for at, topic, body in rows:
        got["topics"][topic] += 1
        if topic == "diagnostics":
            if body.get("name") not in ("seen", "pai-seen"):
                continue
            values = {one["key"]: one["value"] for one in body.get("values") or []}
            held = min(at - last.get("gate", (at,))[0], LONGEST)
            if "gate" in last:
                got["gate"][last["gate"][1]] += held
            last["gate"] = (at, values.get("gate", "not said"))
            got["sends"][values.get("sends", "not said")] += 1
            for name in COUNTED:
                now = number(values.get(name))
                got["sums"][name] += now - before.get(name, 0) if now >= before.get(name, 0) else now       # begun again: from nought
                before[name] = now
            if values.get("last_failure", "none") != "none":
                got["failures"][values["last_failure"]] += 1
        elif topic == "consent/state":
            yes = body.get("seen_activity") or {}
            got["yes"][str({name: yes[name] for name in ("allowed", "by") if name in yes})] += 1
        elif topic == "humans/doing":
            got["said"] += 1
        elif topic == "humans/doing_seen":
            got["seen"][body.get("what")] += 1
        elif topic == "humans/doing_now":
            got["now"][body.get("doing")] += 1
        else:
            got["desk"][str(body.get("state"))] += 1
    return got


def show(got):
    line = lambda counted, by=1, unit="": " · ".join(f"{what} {n / by:.1f}{unit}" if by > 1 else f"{what} {n}" for what, n in counted.most_common()) or "nothing"  # noqa: E731
    print("messages: " + line(got["topics"]))
    print("not in the record: " + (", ".join(topic for topic in TOPICS if topic not in got["topics"]) or "nothing"))
    print("the owner's yes: " + line(got["yes"]))
    print("its gate, by time: " + line(got["gate"], 60_000, " min"))
    print("what it sends: " + line(got["sends"]))
    print("bursts: " + line(got["sums"]) + " · last failures: " + line(got["failures"]))
    print(f"humans/doing said {got['said']} times · newly seen: " + line(got["seen"]))
    print("the lamp's own eyes, reads: " + line(got["now"]))
    print("at the desk, by the eyes: " + line(got["desk"]))


def test():
    health = lambda gate, **more: {"name": "seen", "values": [{"key": k, "value": str(v)} for k, v in {"gate": gate, "sends": "activity", **more}.items()]}  # noqa: E731
    got = count([(0, "diagnostics", health("open", bursts=1)), (1000, "diagnostics", health("open", bursts=3, answered=2)), (2000, "diagnostics", health("nobody", bursts=1)),
                 (90_000, "diagnostics", health("nobody", bursts=1)), (90_001, "diagnostics", {"name": "other", "values": []}),
                 (90_002, "humans/doing_seen", {"what": "drinking"}), (90_003, "consent/state", {"seen_activity": {"allowed": True, "by": "default"}})])
    assert (got["sums"]["bursts"], got["sums"]["answered"]) == (4, 2), "a program begun again counts on"
    assert dict(got["gate"]) == {"open": 2000, "nobody": LONGEST}, "a hole in the record is no time"
    assert got["seen"] == {"drinking": 1} and len(got["yes"]) == 1
    show(got)
    print("test: green")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to")
    ask.add_argument("--day")
    ask.add_argument("files", nargs="*")
    args = ask.parse_args()
    if args.test:
        return test()
    if not args.files:
        sys.exit("a record, please")
    day = args.day or datetime.datetime.now(ws.ZONE).date().isoformat()
    ends = [datetime.datetime.fromisoformat(f"{day}T{at}:00").replace(tzinfo=ws.ZONE).timestamp() * 1000 if at else None for at in (args.since, args.to)]
    rows = [row for name in args.files for row in messages(name)]
    rows = [row for row in rows if (ends[0] is None or row[0] >= ends[0]) and (ends[1] is None or row[0] <= ends[1])]
    show(count(sorted(rows, key=lambda row: row[0])))


if __name__ == "__main__":
    main()
