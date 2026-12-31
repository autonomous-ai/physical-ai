#!/usr/bin/env python3
"""26 of 57 needless acts of the lamp do again what it had done one or two thoughts before; of the fitting ones 1 of 21 (Quiet 2, 8250007438 on #13331, 31 December). Which fact is a thought missing? It's told that it did it and when. **Not why:** none of its records is sent back, and its own reason goes to
the talk (`chose` in `mind/state`) and not to the next thought. Does it do the same again less often once it's told, and does it go on doing what's new?

    KEY=... python3 -B why_it_did_it.py RECORD... --day YYYY-MM-DD --from HH:MM --to HH:MM [--part 1/4]        our Qwen, one call at a time; URL and MODEL as with `with_me.py`
    python3 -B why_it_did_it.py RECORD --day ... --from ... --to ... --check        asks nobody: how many moments and calls
    python3 -B why_it_did_it.py --sum PRINT...      ·      --test

**The moments** are the lamp's own thoughts of that time, each with the act it wished then, and with an act before it that is at most `AGAIN_S` old:
- **again:** the same act as the one before
- **fresh:** another act than the one before
**The ways,** the thought's own text, whole, to the letter: **was** as it stood · **why** with one line behind it, by the program's own words for the talk (`why_it_chose`: what it thought, and why it chose): `Why you did act listening, 8 s ago: "who is that at the door; a kid would listen"`.
**The picture** isn't in the record, by design. What the thought wrote as `seeing:` stands in for it, in both ways alike.

**Bars, set on 31 December, 16:33, before any call.** Each moment is asked `ROUNDS` times in each way.
1. **again:** the same act stands in `why` at most half as often as in `was`. Under 20 in `was`: no verdict, it doesn't do it here
2. **fresh:** any act, look or move of its body stands in `why` at least 9 times for each 10 in `was`, *so it isn't only quieter*
3. it talks no more of its own (at most 2 in 48 more), and no more records come broken"""
import argparse, collections, contextlib, datetime, io, json, re, sys  # noqa: E401

import with_me
from with_me import ZONE, of, rows, told

AGAIN_S, ROUNDS, MOST, FEW = 60, 3, 40, 20
KINDS, WAYS = ("again", "fresh"), ("was", "why")
MOVES = {"act", "look", "body"}


def line(text, label):
    found = re.search(rf"^\W*{label}\W*:[ \t]*(.*)$", text, re.M | re.I)
    return found[1].strip(" *") if found else ""


def the_act(text):
    found = re.search(r"^\s*- *act *: *\W*([a-z_]+)", text or "", re.M)
    return found and found[1]


def reason(text):
    """As `why_it_chose` in `stream.rs`: the thought, and the choice."""
    return "; ".join(said for said in (line(text, "thought"), line(text, "action selection")) if said and said.lower() != "nothing")


def moments(folders, since, until):
    """[{kind, act, ago, why, messages, seeing, model}] in order."""
    out = []
    for folder in folders:
        parts, asked, last = {}, {}, None
        for row in rows(folder):
            what, facts = row.get("what"), row.get("facts") or {}
            if what == "part":
                parts[row["is"]] = row["text"]
            elif row.get("by") != "stream":
                continue
            elif what == "asked" and facts.get("cause") in ("clock", "change") and since <= row["at_ms"] < until:
                messages = [{"role": one.get("role"), "content": told(one.get("content"), parts)} for one in of(row, "words", "messages") or []]
                asked[row["id"]] = (row["at_ms"], messages, facts.get("model"))
            elif what == "answered" and row["id"] in asked:
                at, messages, model = asked.pop(row["id"])
                text = of(row, "words", "text") or ""
                if facts.get("ended") != "whole" or not (act := the_act(text)):
                    continue
                # What it was told of a picture stands in words; whole or not at all.
                if last and at > last[0] and at - last[0] <= AGAIN_S * 1000 and messages and all(isinstance(one["content"], str) for one in messages) and last[2]:
                    out.append({"kind": KINDS[last[1] != act], "act": act, "ago": round((at - last[0]) / 1000), "before": last[1], "why": last[2], "messages": messages, "seeing": line(text, "seeing"), "model": model})
                last = (row["at_ms"], act, reason(text))
    return out


def ask(one, way):
    messages = [dict(message) for message in one["messages"]]
    quoted = lambda words: words.replace('"', "'").replace("\n", " ")  # noqa: E731
    if way == "why":
        messages[-1]["content"] += f"\nWhy you did act {one['before']}, {one['ago']} s ago: \"{quoted(one['why'])}\"."
    messages[-1]["content"] += f"\nThe picture can't be sent with this one. What you see in it now, in your own words: \"{quoted(one['seeing'])}\"."
    return messages


def chosen(found):
    """At most `MOST` of each kind, spread over the time."""
    return [one for kind in KINDS for one in with_me.spread([it for it in found if it["kind"] == kind], MOST)]


def add(sums, one, way, text):
    wishes = with_me.wishes(text)
    key = lambda what: (one["kind"], way, what)  # noqa: E731
    sums[key("of")] += 1
    sums[key("broken")] += wishes is None
    sums[key("same")] += the_act(text) == one["act"]
    sums[key("moves")] += bool(MOVES & set(wishes or []))
    sums[key("talks")] += "talk" in (wishes or [])


def verdict(sums):
    n = lambda kind, way, what: sums[kind, way, what]  # noqa: E731
    both = lambda way, what: sum(n(kind, way, what) for kind in KINDS)  # noqa: E731
    print("| moments | way | asked | that act | any act, look or move | talks | broken |\n|---|---|---:|---:|---:|---:|---:|")
    for kind in KINDS:
        for way in WAYS:
            print(f"| {kind} | `{way}` | " + " | ".join(str(n(kind, way, what)) for what in ("of", "same", "moves", "talks", "broken")) + " |")
    share = lambda kind, way, what: n(kind, way, what) / max(1, n(kind, way, "of"))  # noqa: E731
    held = (None if n("again", "was", "same") < FEW else 2 * share("again", "why", "same") <= share("again", "was", "same") + 1e-9,
            None if n("fresh", "was", "moves") < FEW else 10 * share("fresh", "why", "moves") >= 9 * share("fresh", "was", "moves") - 1e-9,
            both("why", "talks") / max(1, both("why", "of")) - both("was", "talks") / max(1, both("was", "of")) <= 2 / 48 + 1e-9 and both("why", "broken") <= both("was", "broken"))
    print()
    for what, it in zip(("1. the same again at most half as often", "2. what's new goes on", "3. no more talk, no more broken records"), held):
        print(f"- {what}: " + {None: "NO VERDICT, too few", True: "HELD", False: "MISSED"}[it])
    return held


def summed(prints):
    each = [json.loads(row[5:]) for text in prints for row in text.split("\n") if row.startswith("PART ")]
    parts = {one["part"][1] for one in each}
    if len(parts) != 1 or sorted(one["part"][0] for one in each) != list(range(1, max(parts, default=0) + 1)) or not all(one["done"] for one in each):
        sys.exit(f"NO VERDICT: a part is missing, twice there or ended early: {[(one['part'], one['done']) for one in each]}")
    sums = collections.Counter()
    for one in each:
        sums.update({tuple(key): much for key, much in one["sums"]})
    return verdict(sums)


def count(some, part=None, call=with_me.call):
    jobs = [(one, way) for one in some for _ in range(ROUNDS) for way in WAYS]
    if part:
        jobs = [job for at, one in enumerate(some) if at % part[1] == part[0] - 1 for job in [(one, way) for _ in range(ROUNDS) for way in WAYS]]
    print(f"{len(jobs)} calls", flush=True)
    sums, late, whole = collections.Counter(), 0, True
    for at, (one, way) in enumerate(jobs):
        try:
            add(sums, one, way, call(ask(one, way), one["model"]))
            late = 0
        except (OSError, ValueError, KeyError) as why:
            late += 1
            print(f"no answer: {type(why).__name__}", flush=True)
            if late == 3:
                whole = False
                break
        if at % 40 == 39:
            print(f"{at + 1} of {len(jobs)}", flush=True)
    if part:
        return print("PART " + json.dumps({"part": part, "done": whole, "sums": [[key, much] for key, much in sums.items()]}))
    if not whole:
        sys.exit("NO VERDICT: three in a row without an answer")
    return verdict(sums)


def test():
    import pathlib, tempfile  # noqa: E401
    record = lambda act, thought="who is that": f"seeing: a desk\nlistening: nothing\nthe people: one\nthe mood: still\nawareness: quiet\nthought: {thought}\nattending: nothing\nhabits: nothing\naction selection: a kid would listen\nlearning: nothing\nmy notes: nothing\nwaits for: nothing\nactions:" + (f"\n- act: {act}" if act else " none")  # noqa: E731
    day = []
    for n, (at, act) in enumerate([(0, "listening"), (8, "listening"), (20, None), (30, "curious"), (200, "curious"), (210, "nod")]):
        day += [{"by": "stream", "id": f"r-{n}", "what": "asked", "at_ms": at * 1000, "facts": {"cause": "clock", "model": "m"}, "words": {"messages": [{"role": "system", "content": "open"}, {"role": "user", "content": f"moment {n}"}]}},
                {"by": "stream", "id": f"r-{n}", "what": "answered", "at_ms": at * 1000 + 2000, "facts": {"ended": "whole"}, "words": {"text": record(act)}}]
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, day)))
        found = moments([folder], 0, 10**9)
    # One in between without an act takes nothing away; after a minute it's no more told.
    assert [(one["kind"], one["act"], one["before"], one["ago"]) for one in found] == [("again", "listening", "listening", 6), ("fresh", "curious", "listening", 20), ("fresh", "nod", "curious", 8)], found
    was, why = ask(found[0], "was"), ask(found[0], "why")
    assert was[0] == why[0] and why[1]["content"].replace('\nWhy you did act listening, 6 s ago: "who is that; a kid would listen".', "") == was[1]["content"] and found[0]["messages"][1]["content"] == "moment 1"
    assert with_me.wishes(record("lean")) == ["act"], with_me.wishes(record("lean"))
    some = [dict(found[0]) for _ in range(20)] + [dict(found[1]) for _ in range(20)]
    has = lambda messages: "Why you did" in messages[-1]["content"]  # noqa: E731
    asked = lambda messages: "curious" if "moment 3" in messages[-1]["content"] else "listening"  # noqa: E731
    knows = lambda messages, model: record(None if has(messages) and asked(messages) == "listening" else asked(messages))  # noqa: E731
    assert count(some, call=knows) == (True, True, True)
    assert count(some, call=lambda messages, model: record(asked(messages))) == (False, True, True)
    assert count(some, call=lambda messages, model: record(None if has(messages) else asked(messages))) == (True, False, True)
    assert count(some, call=lambda messages, model: record(None)) == (None, None, True)
    assert count(some, call=lambda messages, model: "nothing whole" if has(messages) else record(asked(messages)))[2] is False
    prints = []
    for part in ((1, 2), (2, 2)):
        with contextlib.redirect_stdout(io.StringIO()) as kept:
            count(some, part, knows)
        prints.append(kept.getvalue())
    assert summed(prints) == (True, True, True)


def main():
    given = argparse.ArgumentParser()
    given.add_argument("records", nargs="*")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--part")
    for name in ("--check", "--sum", "--test"):
        given.add_argument(name, action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("test: green")
    if given.sum:
        return summed([open(name, encoding="utf-8").read() for name in given.records])
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)  # noqa: E731
    found = moments(given.records, ms(given.begin), ms(given.to))
    some = chosen(found)
    print("moments: " + " · ".join(f"{kind} {sum(one['kind'] == kind for one in found)}, asked of {sum(one['kind'] == kind for one in some)}" for kind in KINDS) + f"; {len(some) * ROUNDS * len(WAYS)} calls")
    if not given.check:
        if not some:
            sys.exit("NO RESULT: no such moment")
        count(some, tuple(map(int, given.part.split("/"))) if given.part else None)


if __name__ == "__main__":
    main()
