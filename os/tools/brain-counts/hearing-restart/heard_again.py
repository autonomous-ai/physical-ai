#!/usr/bin/env python3
"""`pai-hear` begun anew: is the next call heard, does anything from before come again, does anybody still wait? For hear-again10 (README.md).

    python3 -B -I heard_again.py RUN        a played hear-again10: a folder with cases.jsonl and the bus; no word is printed
    python3 -B -I heard_again.py --test

Topics: hearing/line, call/verdict, act/progress. When it was begun anew: the player's row {"t": "restarted"} in the bus, else where hearing/line's own `boot` changes, else it isn't known and nothing is judged.
  back        from the restart to the beginning of the first line behind it; not by the boot, that is seen first on just that line
  next call   a line behind the restart that holds nine in ten of its words and is settled as the lamp's: yes, or what was missing
  after       from the last word of that call to the verdict that it's the lamp's; no bar on it (hear-m2, 8220400761)
  says        whether the lamp began to say anything from the restart to the next call. In cases 5 to 7 somebody was cut off in the middle of a sentence: keeping still is one way, a word about it another. No bar either
  again       a line that was over before it and is told behind it with other words than its last, or is settled as the lamp's a second time by other words. The same said again is no fault: an event may be lost, so it's repeated
  waits       a line begun before it and neither settled nor over by the end of the next call's words"""
import base64, collections, gzip, json, os, sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "told_as_finished"))
import second_lines

plain = second_lines.plain
TOPICS = ("hearing/line", "call/verdict", "act/progress")


def rows(run):
    """(at, topic, body, boot). As `changed.rows`, with the writer's boot, which that one lets go of."""
    names = [one for one in ("bus.jsonl", "bus.jsonl.gz", "rec.jsonl") if os.path.exists(os.path.join(run, one))][:1] or [one for one in sorted(os.listdir(run)) if one.split(".")[0] in ("hearing_line", "call_verdict", "act_progress", "restarted")]
    for name in names:
        path = os.path.join(run, name)
        with (gzip.open(path, "rt", errors="replace") if name.endswith(".gz") else open(path, errors="replace")) as file:
            for text in file:
                try:
                    one = json.loads(text)
                    if "header" in one:
                        head = one["header"]
                        if head["topic"] in TOPICS:
                            yield head["at_unix_ms"], head["topic"], json.loads(base64.b64decode(one["payload_b64"])), head.get("boot")
                    elif one.get("t") in (*TOPICS, "restarted"):
                        yield one["at"], one["t"], one.get("b") or {}, one.get("boot")
                except (ValueError, KeyError, TypeError):
                    continue


def judged(cases, bus):
    bus = sorted(bus, key=lambda row: row[0])
    begun = [at for at, topic, *_ in bus if topic == "restarted"]
    told = bool(begun)
    if not told:
        last = None
        for at, topic, _, boot in bus:
            if topic == "hearing/line" and boot:
                if last not in (None, boot):
                    begun.append(at)
                last = boot
    first, over, words, settled, opened = {}, {}, {}, collections.defaultdict(list), {}
    said = collections.defaultdict(list)
    spoke = [at for at, topic, body, _ in bus if topic == "act/progress" and body.get("kind") == "speech" and body.get("status") == "started"]
    for at, topic, body, _ in bus:
        name = body.get("line")
        if topic == "hearing/line" and name:
            first.setdefault(name, body.get("start_us", 0) / 1000), opened.setdefault(name, at)
            said[name].append((at, " ".join(plain(body.get("words"))), bool(body.get("final"))))
            if body.get("final"):
                over.setdefault(name, at)
        elif topic == "call/verdict" and name and body.get("settled"):
            settled[name].append((at, bool((body.get("called") or {}).get("open"))))
    out = []
    for n, case in enumerate(cases):
        since, until = case[0]["from"], cases[n + 1][0]["from"] if n + 1 < len(cases) else float("inf")
        at = next((one for one in begun if since <= one < until), None)
        if at is None:
            out.append({"restart": None})
            continue
        its = [name for name in opened if since <= opened[name] < until]
        before, behind = [name for name in its if opened[name] < at], [name for name in its if opened[name] >= at]
        call, ends = plain(case[-1]["words"]), case[-1]["to"]
        heard = [name for name in behind if any(second_lines.stands_in(text.split(), call) >= .9 * len(call) for _, text, _ in said[name])]
        took = [when for name in heard for when, open_ in settled[name] if open_]
        taken = bool(took)
        says = any(at <= when < case[-1]["from"] for when in spoke)
        again = []
        for name in before:
            if name in over and over[name] < at:
                last = next(text for when, text, final in reversed(said[name]) if final and when < at)
                later = [text for when, text, final in said[name] if when >= at and final]
                if any(text and text != last for text in later) and any(open_ for when, open_ in settled[name] if when >= at):
                    again.append(name)
        waits = [name for name in before if name not in over and not any(when <= ends for when, _ in settled[name])]
        out.append({"restart": at, "back": (min(opened[name] for name in behind) - at) / 1000 if behind and told else None, "next": "yes" if taken else "heard, not taken" if heard else "heard in part" if behind else "not heard", "after": (min(took) - ends) / 1000 if took else None, "says": says, "again": len(again), "waits": len(waits)})
    return out


def report(rows, out=print):
    out("| case | first line behind it began after | the next call | settled after | it says something before that | came again | still waiting |\n|---:|---:|---|---:|---|---:|---:|")
    for n, row in enumerate(rows, 1):
        if row["restart"] is None:
            out(f"| {n} | *no restart is told* | not judged | | | | |")
        else:
            out(f"| {n} | {'–' if row['back'] is None else format(row['back'], '.1f') + ' s'} | {row['next']} | {'' if row['after'] is None else format(row['after'], '.1f') + ' s'} | {'yes' if row['says'] else ''} | {row['again'] or ''} | {row['waits'] or ''} |")
    known = [row for row in rows if row["restart"] is not None]
    of = lambda n: f"{n} of {len(known)}"
    out(f"\nnext call heard and taken {of(sum(row['next'] == 'yes' for row in known))} · nothing came again {of(sum(not row['again'] for row in known))} · nobody waits {of(sum(not row['waits'] for row in known))}" + (f" · not judged {len(rows) - len(known)}" if len(known) < len(rows) else ""))


def test():
    def one(at, name, text=None, final=False, boot="a"):
        return (at, "hearing/line", {"line": name, "start_us": at * 1000, "words": text, "final": final}, boot)
    to = lambda at, name, open_=True: (at, "call/verdict", {"line": name, "settled": True, "called": {"open": open_}}, "m")
    case = lambda t: [{"from": t, "to": t + 3_000, "words": "Hey Lamp, what is seven times six?"}, {"from": t + 20_000, "to": t + 23_000, "words": "Hey Lamp, what is the capital of Peru?"}]
    call = "Hey Lamp, what is the capital of Peru?"
    good = [one(1_200, "a1"), one(4_000, "a1", "Hey Lamp, what is seven times six?", True), to(4_100, "a1"), (15_000, "restarted", {}, None), one(16_000, "a1", "Hey Lamp, what is seven times six?", True), one(20_300, "a2"), one(23_900, "a2", call, True, "b"), to(24_000, "a2")]
    assert judged([case(1_000)], good) == [{"restart": 15_000, "back": 5.3, "next": "yes", "after": 0.0, "says": False, "again": 0, "waits": 0}], judged([case(1_000)], good)
    other = [row if row[0] != 16_000 else one(16_000, "a1", "seven times six", True) for row in good] + [to(16_100, "a1")]
    assert judged([case(1_000)], other)[0]["again"] == 1
    assert judged([case(1_000)], [row for row in good if row[0] not in (24_000,)])[0]["next"] == "heard, not taken"
    assert judged([case(1_000)], good + [(16_500, "act/progress", {"kind": "speech", "status": "started"}, "x")])[0]["says"]
    broke = [one(1_200, "a1"), one(2_000, "a1", "Hey Lamp, what"), (3_000, "restarted", {}, None), one(20_300, "a2"), one(23_900, "a2", "the capital", True)]
    assert [judged([case(1_000)], broke)[0][key] for key in ("next", "waits")] == ["heard in part", 1]
    assert judged([case(1_000)], broke + [to(9_000, "a1", False)])[0]["waits"] == 0
    by_boot = [row for row in good if row[1] != "restarted"]
    by_boot = [(*row[:3], "b") if row[2]["line"] == "a2" and row[1] == "hearing/line" else row for row in by_boot]
    assert judged([case(1_000)], by_boot) == [{"restart": 20_300, "back": None, "next": "yes", "after": 0.0, "says": False, "again": 0, "waits": 0}], "the writer's own boot"
    assert judged([case(1_000)], [(*row[:3], None) for row in by_boot]) == [{"restart": None}]
    told = []
    report(judged([case(1_000)], good) + [{"restart": None}], told.append)
    assert "Peru" not in " ".join(told) and "1 of 1 · nothing came again 1 of 1 · nobody waits 1 of 1 · not judged 1" in told[-1], told[-1]
    print("all as it should be")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    path = next((os.path.join(sys.argv[1], one) for one in ("cases.jsonl", "cases.jsonl.gz") if os.path.isfile(os.path.join(sys.argv[1], one))), None)
    if path is None:
        sys.exit("no cases.jsonl in it")
    report(judged(second_lines.cases_of(path), list(rows(sys.argv[1]))))


if __name__ == "__main__":
    main()
