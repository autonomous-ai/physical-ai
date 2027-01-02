#!/usr/bin/env python3
"""How much later does the first word come when the talk looks something up (`recall`) before it answers? (The PM, 8297428536 (5) on #13470, 2 January.) No model is asked and no word printed.

    python3 -B -I how_much_later.py --record FOLDER [FOLDER ...] --bus FILE [FILE ...] [--from "YYYY-MM-DD HH:MM" --to "YYYY-MM-DD HH:MM"]
    python3 -B -I how_much_later.py --test

RECORD: the day's record, `day.*.jsonl`, plain, gzip or xz: each round of an answer, what it called and what came back. BUS: `hearing/line` and `voice/state`, for when they had finished and when the lamp began to sound. Without --bus the second table is left out.

**1. What the look-up adds within an answer,** from the record alone: from the round that called it to the first letter of the round that had the find. Nothing else differs there, so that's the number.
**2. From their last word to the first sound,** answers with a `recall` beside those with no call at all. The questions aren't the same ones, so the difference of the two rows is only a second look at 1.
An answer may say something before it looks ("let me think"): then its first sound comes early and the find later. Those are counted apart.
Left out: an answer that was let go before the find's first letter (told how many), and one whose line or whose sound isn't in the bus. Fewer than TEN with a `recall`: no verdict.

Old records have hardly any: 6 in some 3,700 answers (8297711879). So `look_back30.json` beside this asks a lamp: 20 questions about what was before, ten by a day and ten by a thing, and ten plain ones between them. **Bar, set on 2 January, 10:35, before any play: of the ten by a day it looks something up in 9.** If it doesn't, no design may rest on the talk's asking for it. The ten by a thing are told only: memory lays beside each line what its words bring, so the answer may be there already. The times have no bar."""
import argparse, base64, bisect, collections, gzip, json, lzma, pathlib, re, sys, tempfile, time  # noqa: E401

TEN, LATEST_MS = 10, 30_000
RECALL = "recall"


def lines_of(path):
    with open(path, "rb") as plain:
        head = plain.read(6)
    opened = gzip.open if head[:2] == b"\x1f\x8b" else lzma.open if head == b"\xfd7zXZ\x00" else open
    with opened(path, "rt", errors="replace") as lines:
        try:
            for line in lines:
                try:
                    row = json.loads(line)
                except ValueError:
                    continue
                if isinstance(row, dict):
                    yield row
        except EOFError:
            pass


class Answer:
    def __init__(self):
        self.line, self.asked, self.answered, self.calls, self.clock = None, {}, {}, [], None

    def first(self, n):
        """When round `n` had its first letter or call, by the lamp's wall clock; None where none came."""
        ms = (self.answered.get(n) or {}).get("first_ms")
        return self.asked[n] + ms if n in self.asked and ms is not None else None


def answers_of(folders, since, until):
    """{id: each answer to a line of somebody's}"""
    found = collections.defaultdict(Answer)
    for folder in folders:
        for path in sorted(pathlib.Path(folder).glob("day.*.jsonl*")):
            for row in lines_of(path):
                facts, at = row.get("facts") or {}, row.get("at_ms")
                if facts.get("cause") != "line" or at is None or not since <= at < until:
                    continue
                one, n = found[row["id"]], facts.get("round")
                one.line = facts.get("cause_id")
                if row.get("at_us") is not None:
                    one.clock = at - row["at_us"] / 1000
                if row.get("what") == "asked":
                    one.asked.setdefault(n, at)
                elif row.get("what") == "answered":
                    one.answered.setdefault(n, {**facts, "at": at, "spoke": bool(str((row.get("words") or {}).get("text") or "").strip())})
                elif row.get("what") == "result":
                    one.calls.append((at, facts.get("call")))
    return found


def bus_of(files, since, until):
    """({line: when its last word ended, in the lamp's own microseconds}, [when it began to sound])"""
    ends, sounds, was = {}, [], None
    for path in files:
        for row in lines_of(path):
            head = row.get("header") or {}
            topic = row.get("t") or row.get("topic") or head.get("topic")
            if topic not in ("hearing/line", "voice/state"):
                continue
            try:
                at, body = (row["at"], row["b"]) if "b" in row else (head["at_unix_ms"], row["payload"] if isinstance(row.get("payload"), dict) else json.loads(base64.b64decode(row["payload_b64"])))
            except (KeyError, ValueError, TypeError):
                continue
            if not since - 60_000 <= at < until + 60_000:
                continue
            if topic == "voice/state":
                if body.get("state") == "speaking" and was != "speaking":
                    sounds.append(at)
                was = body.get("state")
            elif body.get("final") and body.get("start_us") and (body.get("sound") or {}).get("for_ms"):
                ends[body.get("line")] = body["start_us"] + 1000 * body["sound"]["for_ms"]
    return ends, sorted(sounds)


def part(numbers, share):
    numbers = sorted(numbers)
    return numbers[min(len(numbers) - 1, int(len(numbers) * share))]


def row(name, numbers):
    if not numbers:
        return f"| {name} | 0 | | | |"
    return f"| {name} | {len(numbers)} | {part(numbers, .5) / 1000:.1f} s | {part(numbers, .9) / 1000:.1f} s | {max(numbers) / 1000:.1f} s |"


HEAD = "| | how many | in the middle | nine in ten | the longest |\n|---|---:|---:|---:|---:|"


def look_up(one):
    """(the round that called it first, the first round behind the last find in a row, how often) of an answer with a `recall`."""
    at = [when for when, call in one.calls if call == RECALL]
    called = max((n for n, told in one.answered.items() if told["at"] <= at[0] + 5), default=None)
    behind = min((n for n, asked in one.asked.items() if asked >= at[-1] - 5 and (called is None or n > called)), default=None)
    return called, behind, len(at)


def table(answers, bus):
    kinds = collections.defaultdict(list)
    for one in answers.values():
        called = {call for _, call in one.calls}
        kinds["recall" if RECALL in called else "another call" if called else "no call"].append(one)
    looked = kinds["recall"]
    print(f"{len(answers)} answers to somebody: {len(kinds['no call'])} with no call, {len(kinds['another call'])} with another, **{len(looked)} that looked something up by `recall`**\n")
    added, memory, again, gone, early, often = [], [], [], 0, 0, 0
    finds = {}
    for one in looked:
        called, behind, many = look_up(one)
        began, found = one.first(called), one.first(behind)
        if began is None or found is None:
            gone += 1
            continue
        finds[id(one)] = found
        often += many > 1
        early += one.answered[called]["spoke"]
        added.append(found - began)
        memory.append(one.asked[behind] - one.answered[called]["at"])
        again.append(found - one.asked[behind])
    print("**1. What the look-up adds within an answer**\n\n" + HEAD)
    print(row("**from the round that called it to the find's first letter**", added))
    print(row("… memory, and all between the two rounds", memory))
    print(row("… the second round, to its first letter", again))
    print(f"\n{often} looked more than once. {early} had said something before they looked. {gone} were let go before the find's first letter, and aren't in here.")
    if bus is None:
        return added
    ends, sounds = bus
    lost = collections.Counter()

    def times(some, aim=None):
        out = []
        for one in some:
            end = ends.get(one.line)
            if end is None or one.clock is None:
                lost["line"] += 1
                continue
            end = end / 1000 + one.clock
            since = aim(one) if aim else end
            n = bisect.bisect_left(sounds, since) if since is not None else len(sounds)
            if n == len(sounds) or sounds[n] - end > LATEST_MS:
                lost["sound"] += 1
                continue
            out.append(sounds[n] - end)
        return out

    quiet = [one for one in looked if id(one) in finds and not one.answered[look_up(one)[0]]["spoke"]]
    spoke = [one for one in looked if id(one) in finds and one.answered[look_up(one)[0]]["spoke"]]
    print("\n**2. From their last word to the first sound**\n\n" + HEAD)
    print(row("no call at all", times(kinds["no call"])))
    print(row("another call", times(kinds["another call"])))
    print(row("**`recall`, silent till the find**", times(quiet)))
    print(row("`recall`, with a word before it: the first sound", times(spoke)))
    print(f"\nNot in this table: {lost['line']} whose line isn't in the bus, {lost['sound']} with no sound within {LATEST_MS // 1000} s.")
    return added


def test():
    T, U = 5_000_000_000, 1_800_000_000_000
    rows, told = [], []

    def put(name, s, what, **facts):
        rows.append({"id": name, "at_ms": U + int(s * 1000), "at_us": T + int(s * 1e6), "what": what, "facts": {"cause": "line", "cause_id": f"l-{name}", **facts}, "words": {"text": facts.pop("text", "")}})

    def bus(topic, s, body):
        told.append({"header": {"topic": topic, "at_unix_ms": U + int(s * 1000)}, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()})

    def heard(name, s):
        bus("hearing/line", s + .4, {"line": f"l-{name}", "final": True, "start_us": T + int((s - 2) * 1e6), "sound": {"for_ms": 2000}})

    def sounds(s):
        bus("voice/state", s, {"state": "speaking"})
        bus("voice/state", s + 2, {"state": "idle"})

    # No call: their last word at 100, the first letter at 101.5, the sound at 102.
    heard("a", 100), put("a", 101, "asked", round=1), put("a", 102.5, "answered", round=1, first_ms=500), sounds(102)
    # It looks: called with the first letter of round 1 at 201.5, the find at 201.9, round 2 from 202 on, its first letter at 202.8, the sound at 203.3.
    heard("b", 200), put("b", 201, "asked", round=1), put("b", 201.6, "answered", round=1, first_ms=500), put("b", 201.9, "result", call="recall")
    put("b", 202, "asked", round=2), put("b", 204, "answered", round=2, first_ms=800), sounds(203.3)
    # It says a word first, looks twice, and the find comes in round 3.
    heard("c", 300), put("c", 301, "asked", round=1), put("c", 302, "answered", round=1, first_ms=400, text="Let me think."), sounds(302), put("c", 302.2, "result", call="recall")
    put("c", 302.3, "asked", round=2), put("c", 303, "answered", round=2, first_ms=600), put("c", 303.2, "result", call="recall"), put("c", 303.3, "asked", round=3), put("c", 305, "answered", round=3, first_ms=700)
    # Let go before the find; another call; and a remark of its own, which is nobody's answer.
    put("d", 401, "asked", round=1), put("d", 401.6, "answered", round=1, first_ms=500), put("d", 401.9, "result", call="recall")
    heard("e", 500), put("e", 501, "asked", round=1), put("e", 501.5, "answered", round=1, first_ms=300), put("e", 501.6, "result", call="set_light"), sounds(502)
    rows.append({"id": "f", "at_ms": U, "at_us": T, "what": "asked", "facts": {"cause": "moment", "round": 1}})
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl.gz").write_bytes(gzip.compress("\n".join(map(json.dumps, rows)).encode()))
        path = pathlib.Path(folder, "bus.jsonl")
        path.write_text("\n".join(map(json.dumps, told)) + "\n{cut")
        answers = answers_of([folder], 0, U * 2)
        assert sorted(answers) == ["a", "b", "c", "d", "e"]
        assert look_up(answers["b"]) == (1, 2, 1) and look_up(answers["c"]) == (1, 3, 2) and look_up(answers["d"]) == (1, None, 1)
        added = table(answers, bus_of([path], 0, U * 2))
        assert sorted(added) == [1300, 2600], added
        ends, sounded = bus_of([path], 0, U * 2)
        assert ends["l-b"] == T + 200_000_000 and [s - U for s in sounded] == [102_000, 203_300, 302_000, 502_000]
    print("OK")


if __name__ == "__main__":
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("--record", nargs="+", default=[])
    a.add_argument("--bus", nargs="+", default=[])
    a.add_argument("--from", dest="since")
    a.add_argument("--to", dest="until")
    a.add_argument("--test", action="store_true")
    o = a.parse_args()
    if o.test:
        sys.exit(test())
    if not o.record:
        a.error("--record, or --test")
    clock = lambda at: int(time.mktime(time.strptime(at, "%Y-%m-%d %H:%M")) * 1000)  # noqa: E731
    since, until = clock(o.since) if o.since else 0, clock(o.until) if o.until else 1 << 53
    answers = answers_of(o.record, since, until)
    if not answers:
        sys.exit("no answer to anybody in that stretch: no count")
    added = table(answers, bus_of(o.bus, since, until) if o.bus else None)
    if len(added) < TEN:
        print(f"\n**no verdict: {len(added)} with a `recall`, and it wants {TEN}**")
