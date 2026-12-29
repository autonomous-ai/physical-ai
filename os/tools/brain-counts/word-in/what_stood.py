#!/usr/bin/env python3
"""The lamp said that it had done a thing, and it hadn't. What did its page say of that thing as the talk was asked?

    what_stood.py --test
    what_stood.py BUS.jsonl[.gz] [MORE …] --what morning-agenda --at "2026-12-29 11:25:53" [--before 120]     # no model, seconds; codes and times, no word

29 December, 11:25:53: it said that it had just read out the calendar. The skill had ended 25 s before with `not_read`, as no calendar is linked (#13122 8182421869). `pai-mind` has the words for such an end, "your … didn't work (not_read)" (`lately.rs`,
`act_in_words`), and gives the talk the world's picture as it is. So either the end wasn't in the world's picture by then, or it was told and the talk said otherwise. This says which.

- every word of an actor on it (`act/progress`, `skills/events`, `act/request`): kind, status, why, whether it began
- in the world's picture (`world/state`), each time it changes: what stands of it under `self.doing` (going on), `self.last` and `self.passed` (ended, never begun) and in `happened` (the list the talk reads), with its outcome and why
- when the answer was asked for and decided (`call/verdict` settled, `mind/decision`), so that one sees what stood then
Codes alone: an entry's words are never read out. No bar: it's one case, looked at."""
import argparse
import datetime
import gzip
import json
import re
import sys
import tempfile

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("act/request", "act/progress", "skills/events", "world/state", "call/verdict", "mind/decision", "voice/line")
CODE = re.compile(r"^[\w.:/-]{1,80}$")
SHOWN = ("who", "what", "kind", "status", "outcome", "why", "effect", "began", "stage", "skill", "from", "asked_by")


def rows_of(paths, since, until):
    for path in paths:
        with (gzip.open(path, "rt") if str(path).endswith(".gz") else open(path)) as lines:
            for line in lines:
                when = re.search(r'"(?:at|at_unix_ms)": ?(\d+(?:\.\d+)?)', line[:200]) or re.search(r'"(?:at|at_unix_ms)": ?(\d+(?:\.\d+)?)[^"]*$', line)
                if when and not since <= (float(when[1]) / 1000 if float(when[1]) > 1e14 else float(when[1])) <= until:
                    continue
                if not any(topic in line for topic in TOPICS):
                    continue
                try:
                    one = json.loads(line)
                except ValueError:
                    continue
                topic, at, body = one.get("t", one.get("topic")), one.get("at", one.get("at_unix_ms")), one.get("b", one.get("body"))
                at = at / 1000 if at and at > 1e14 else at
                if topic in TOPICS and at is not None and since <= at <= until and isinstance(body, dict):
                    yield at, topic, body


def codes(body):
    """What of it is a code, and nothing that could be words."""
    return " ".join(f"{name}={body[name]}" for name in SHOWN if isinstance(body.get(name), bool) or isinstance(body.get(name), str) and CODE.match(body[name]))


def about(value, what):
    return what in json.dumps(value)


def stands(world, what):
    """[(where, codes)] of all that the world's picture has of it."""
    own, out = world.get("self") or {}, []
    for where in ("doing", "last", "passed"):
        out += [(f"self.{where}", codes(one)) for one in own.get(where) or [] if isinstance(one, dict) and about({name: one.get(name) for name in SHOWN}, what)]
    listed = world.get("happened")
    for one in (listed.get("entries") if isinstance(listed, dict) else listed) or []:
        if isinstance(one, dict) and isinstance(one.get("went"), dict) and about(one["went"].get("what"), what):
            out.append(("happened", codes(one["went"])))
    return sorted(set(out))


def look(paths, what, at, before):
    clock = lambda ms: datetime.datetime.fromtimestamp(ms / 1000, ZONE).strftime("%H:%M:%S.%f")[:-5]
    asks, was, found = set(), None, []
    for ms, topic, body in sorted(rows_of(paths, at - before * 1000, at + 5_000), key=lambda one: one[0]):
        if topic == "world/state":
            now = stands(body, what)
            if now != was:
                found.append((ms, "the page's picture", " · ".join(f"{where}: {told}" for where, told in now) or "nothing of it"))
            was = now
        elif topic == "call/verdict":
            if body.get("settled") and (body.get("called") or {}).get("open"):
                found.append((ms, "a line is the lamp's", ""))
        elif topic == "mind/decision":
            found.append((ms, "decided", f"cause={body.get('cause')} said={body.get('said')}" + (f" quiet={body['quiet']}" if body.get("quiet") else "")))
        elif topic == "voice/line":
            if body.get("by") != "person":
                found.append((ms, "it has said it", f"source={body.get('source')}"))
        else:
            action = body.get("action") if isinstance(body.get("action"), dict) else {}
            if body.get("id") in asks or about({name: body.get(name) for name in SHOWN} | {"action": action.get("what"), "name": action.get("name")}, what):
                asks.add(body.get("id"))
                found.append((ms, topic, codes({**action, **body})))
    for ms, who, told in found:
        print(f"{clock(ms)}  {who:20} {told}")
    print("\nAs the last line was taken: " + next((told for (_, who, told) in reversed([one for one in found if one[0] <= max([ms for ms, who, _ in found if who == "a line is the lamp's"], default=0)]) if who == "the page's picture"), "not in this time"))
    return found


def test():
    row = lambda at, topic, body: json.dumps({"t": topic, "at": at, "b": body}) + "\n"
    went = {"who": "skills", "what": "run.morning-agenda", "outcome": "failed", "why": "not_read"}
    text = row(1_000, "act/request", {"id": "r-1", "from": "thought", "action": {"kind": "skill", "what": "morning-agenda"}})
    text += row(2_000, "world/state", {"self": {"doing": [{"who": "skills", "what": "run.morning-agenda"}]}, "happened": {"entries": []}})
    text += row(9_000, "act/progress", {"id": "r-1", "status": "failed", "why": "not_read", "note": "a secret word"})
    text += row(10_000, "world/state", {"self": {"last": [went]}, "happened": {"entries": [{"went": went}, {"heard": {"words": "a secret word about morning-agenda"}}]}})
    text += row(30_000, "call/verdict", {"settled": True, "called": {"open": True}}) + row(34_000, "voice/line", {"by": "lamp", "text": "a secret word", "source": "reply"})
    with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as file:
        file.write(text)
        file.flush()
        found = look([file.name], "morning-agenda", 34_000, 120)
    assert [who for _, who, _ in found] == ["act/request", "the page's picture", "act/progress", "the page's picture", "a line is the lamp's", "it has said it"], found
    assert "happened: who=skills what=run.morning-agenda outcome=failed why=not_read" in found[3][2] and "secret" not in str(found)
    print("ok")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--test", action="store_true")
    parser.add_argument("days", nargs="*")
    parser.add_argument("--what")
    parser.add_argument("--at")
    parser.add_argument("--before", type=int, default=120)
    args = parser.parse_args()
    if args.test:
        test()
    elif not (args.days and args.what and args.at):
        sys.exit("which day, what and when?")
    else:
        look(args.days, args.what, datetime.datetime.strptime(args.at, "%Y-%m-%d %H:%M:%S").replace(tzinfo=ZONE).timestamp() * 1000, args.before)
