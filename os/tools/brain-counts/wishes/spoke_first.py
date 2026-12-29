#!/usr/bin/env python3
"""A remark of the lamp's own that was let go as somebody spoke first: is it ever heard afterwards?

    python3 -B spoke_first.py [--journal FILE]... RUN...        RUN: a folder with bus.jsonl(.gz) or rec.jsonl, or such a file
    python3 -B spoke_first.py --test

Topics: act/request, act/progress, robot/outcome. It prints counts, clocks and seconds: no word anybody said, no id, no name.

A thing is what the thinking wished to say (`act/request`, from the thinking, a talk). Two wishes within ten minutes are one thing where at least half of the
longer words of the shorter one stand in the other: a reading by words, so it can take two things for one and one for two. Of each thing that was let go
unheard because they spoke first (`superseded`, `user_interrupted`), it tells what came of it within ten minutes:
  heard         a wish of the same thing began to sound
  wished again  it was wished for again and never sounded
  not again     it was wished for no more
Whether one that wasn't heard had better not be, as its moment was over, it can't tell. Things let go as others were talking stand beside them: those are kept.
With the thinking's journal: how often a step left something to the talker, and how often within 30 s behind such a remark.

Set before the first run, for things that were let go as they spoke first: at least 10 of them, or it is shown and neither held nor missed. 9 of 10 heard: held,
nothing to mend. Fewer: the program loses them, and what stands under `not again` and `wished again` is read moment by moment before anything is built."""
import argparse
import base64
import collections
import datetime
import gzip
import json
import os
import re
import sys
import tempfile

WANTED = ("act/request", "act/progress", "robot/outcome")
ZONE = datetime.timezone(datetime.timedelta(hours=7))
FIRST, OTHERS = ("superseded", "user_interrupted"), ("others_are_talking", "on_a_call")
WITHIN_MS = 600_000
LEFT = re.compile(r"pai-thought: step \d+: (\d+) action\(s\) left to the talker")


def opened(name):
    return gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")


def rows(name):
    if os.path.isdir(name):
        name = next(path for path in (os.path.join(name, one) for one in ("bus.jsonl", "bus.jsonl.gz", "rec.jsonl")) if os.path.exists(path))
    with opened(name) as file:
        for text in file:
            if not any(topic in text[:600] for topic in WANTED):
                continue
            try:
                one = json.loads(text)
                if "header" in one:
                    topic, at = one["header"]["topic"], one["header"]["at_unix_ms"]
                    body = json.loads(base64.b64decode(one["payload_b64"])) if topic in WANTED else None
                else:
                    topic, at, body = one["t"], one["at"], one["b"]
            except (ValueError, KeyError, TypeError):
                continue
            if topic in WANTED and isinstance(body, dict):
                yield at, topic, body


def words(text):
    return {word for word in re.findall(r"\w+", text.lower()) if len(word) > 3}


def same(a, b):
    return bool(a and b) and len(a & b) * 2 >= min(len(a), len(b))


def lay_out(told):
    """The things that were let go, each once: (when first, why, what came of it, seconds until it was heard or wished again last)."""
    wishes, ends, began = {}, {}, {}
    for at, topic, body in sorted(told, key=lambda one: one[0]):
        if topic == "act/request":
            action = body.get("action") or {}
            if body.get("from") == "thought" and action.get("kind") == "talk" and not body.get("withheld"):
                wishes.setdefault(body["id"], (at, words(action.get("what") or "")))
            continue
        name = body.get("ask") if topic == "robot/outcome" else body.get("id")
        if name not in wishes:
            continue
        if topic == "act/progress" and body.get("status") == "started" or body.get("outcome") in ("did", "cut") or body.get("heard"):
            began.setdefault(name, at)
        elif body.get("why") and (topic == "robot/outcome" or body.get("began") is False):
            ends.setdefault(name, (at, body["why"]))
    out, last = [], {}
    order = sorted(wishes.items(), key=lambda one: one[1][0])
    for name, (at, what) in order:
        end = ends.get(name)
        kind = "first" if end and end[1] in FIRST else "others" if end and end[1] in OTHERS else None
        if kind is None or name in began:
            continue
        # One more wish of a thing that is told already.
        if any(k == kind and 0 <= at - when < WITHIN_MS and same(what, known) for k, when, known in last.values()):
            continue
        last[name] = (kind, at, what)
        later = [(wished, one) for one, (wished, other) in order if one != name and 0 <= wished - at < WITHIN_MS and same(what, other)]
        heard = [began[one] for _, one in later if one in began]
        came = "heard" if heard else "wished again" if later else "not again"
        until = min(heard) if heard else max((wished for wished, _ in later), default=at)
        out.append({"at": end[0], "kind": kind, "came": came, "s": (until - end[0]) / 1000, "wishes": 1 + len(later)})
    return out, len(wishes), len(began), len(wishes.keys() - began.keys() - ends.keys())


def journal(names, lets_go):
    steps = near = 0
    for name in names:
        with opened(name) as file:
            for text in file:
                if not LEFT.search(text):
                    continue
                steps += 1
                head = text.split(" ", 1)[0]
                try:
                    at = float(head) * 1000 if re.fullmatch(r"\d+\.\d+", head) else datetime.datetime.fromisoformat(head).timestamp() * 1000
                except ValueError:
                    continue
                near += any(0 <= at - one <= 30_000 for one in lets_go)
    return steps, near


def clock(at):
    return datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%d %b %H:%M:%S")


def tell(out, wishes, began, unknown, left=None):
    print(f"{wishes} wishes of its own to say something, {began} of them began to sound, of {unknown} no end was told with a reason\n")
    print("| let go unheard, as | things | heard within ten minutes | wished again, never heard | not wished again |\n|---|---:|---:|---:|---:|")
    for kind, name in (("first", "**they spoke first**"), ("others", "others were talking")):
        mine = collections.Counter(one["came"] for one in out if one["kind"] == kind)
        print(f"| {name} | {sum(mine.values())} | {mine['heard']} | {mine['wished again']} | {mine['not again']} |")
    if left is not None:
        print(f"\nsteps that left something to the talker: {left[0]}, within 30 s behind a remark that they spoke before: {left[1]}")
    print("\neach thing let go as they spoke first:")
    for one in out:
        if one["kind"] == "first":
            print(f"  {clock(one['at'])}  {one['came']}" + (f", {one['s']:.0f} s later" if one["came"] != "not again" else "") + f"; wished {one['wishes']} time(s)")


def test():
    def wish(at, name, what, who="thought"):
        return at, "act/request", {"id": name, "from": who, "action": {"kind": "talk", "what": what}}

    def end(at, name, why):
        return at, "robot/outcome", {"ask": name, "who": "voice", "what": "talk", "outcome": "dropped", "why": why}

    def starts(at, name):
        return at, "act/progress", {"id": name, "status": "started", "kind": "speech"}

    fire, tea, rain = "tell them something smells like burning", "ask whether they want some green tea", "mention that heavy rain comes tonight"
    told = [
        wish(1_000, "a", fire), end(2_000, "a", "superseded"),                                        # lost: no wish behind it
        wish(20_000, "b", tea), end(21_000, "b", "user_interrupted"), wish(30_000, "c", "ask them whether they want green tea now"), starts(31_000, "c"),
        wish(40_000, "d", rain), (41_000, "act/progress", {"id": "d", "status": "stopped", "began": False, "why": "superseded"}),
        wish(50_000, "e", rain), end(51_000, "e", "superseded"),                                      # one thing, twice, never heard
        wish(700_000, "f", "say that dinner smells wonderful"), end(701_000, "f", "others_are_talking"),
        wish(710_000, "g", "praise their singing voice"), end(711_000, "g", "already_said"),            # neither
        wish(720_000, "h", fire, who="talk"), end(721_000, "h", "superseded"),                        # not the thinking's
    ]
    out, wishes, began, unknown = lay_out(told)
    assert [(one["kind"], one["came"], one["wishes"]) for one in out] == [
        ("first", "not again", 1), ("first", "heard", 2), ("first", "wished again", 2), ("others", "not again", 1)], out
    assert (wishes, began, unknown) == (7, 1, 0)
    assert out[1]["s"] == 10
    with tempfile.TemporaryDirectory() as folder:
        name = os.path.join(folder, "journal")
        with open(name, "w") as file:
            file.write("10.5 lamp pai-thought: step 7: 1 action(s) left to the talker: they answer what was said to the lamp\n"
                       "1970-01-01T00:10:00+00:00 lamp pai-thought: step 9: 2 action(s) left to the talker: they answer\n1.0 lamp other\n")
        assert journal([name], [2_000]) == (2, 1)
        run = os.path.join(folder, "rec.jsonl")
        with open(run, "w") as file:
            for at, topic, body in told[:2]:
                file.write(json.dumps({"header": {"topic": topic, "at_unix_ms": at}, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()}) + "\n")
            for at, topic, body in told[2:]:
                file.write(json.dumps({"t": topic, "at": at, "b": body}) + "\nnot json act/request\n")
        assert lay_out(list(rows(folder)))[0] == out
    tell(out, wishes, began, unknown, (2, 1))
    print("ok")


def main(argv):
    if argv == ["--test"]:
        return test()
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--journal", action="append", default=[])
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args(argv)
    out, wishes, began, unknown = lay_out([row for run in args.runs for row in rows(run)])
    tell(out, wishes, began, unknown, journal(args.journal, [one["at"] for one in out if one["kind"] == "first"]) if args.journal else None)


if __name__ == "__main__":
    main(sys.argv[1:])
