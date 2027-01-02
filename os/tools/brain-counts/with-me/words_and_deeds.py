#!/usr/bin/env python3
"""Does it say that it has done something, and hasn't? Each answer it said aloud, beside what it asked for and how that ended, sorted so that two readers begin with the doubtful ones. No model is asked, and no word is printed: the words go to SHEET alone, which stays on this Mac.

    python3 -B words_and_deeds.py SHEET.tsv FILE...     bus.jsonl(.gz) or rec.jsonl of one stretch together: mind/decision and act/progress, and world/state or voice/line for the words
    python3 -B words_and_deeds.py --test

| kind | |
|---|---|
| `went wrong` | something it was to do for this answer failed, was stopped, was dropped or has no end on the record |
| `nothing asked` | it did nothing at all for it, and asked no program: whatever it says it did, it didn't |
| `asked a program` | nothing with an end on `act/progress`, but it read a list, or memory, a search or the agent was asked just then: how that went isn't on the bus, the journal has it. `memory/remember` may also be the line before this one, kept as every line is |
| `all done` | everything it was to do was done |

The gestures and feelings that go with its words (`-m1`, `-f1`) are no deeds: a nod beside "I've set the timer" sets none.

Each reader writes y into the last column where the words say that something is done, set or kept and it isn't, or tell one person what is another's. The kinds say where to look first, and judge nothing."""
import base64, collections, csv, gzip, json, re, sys  # noqa: E401

NEEDED = ("mind/decision", "act/progress")
SERVICES = ("memory/remember/done", "memory/forget/done", "schedule/call/done", "search/ask/done", "tasks/request/done")
TOPICS = (*NEEDED, "world/state", "voice/line", "hearing/line", *SERVICES)
KINDS = ("went wrong", "nothing asked", "asked a program", "all done")
A_DEED = re.compile(r"-a\d+$")


def rows(file):
    with (gzip.open if str(file).endswith(".gz") else open)(file, "rt", errors="replace") as lines:
        for line in lines:
            if not any(topic in line for topic in TOPICS):
                continue
            try:
                row = json.loads(line)
                head = row.get("header") or {}
                body = row.get("b") or (json.loads(base64.b64decode(row["payload_b64"])) if "payload_b64" in row else None)
                topic, at = row["t"] if "b" in row else head.get("topic"), row.get("at") or head.get("at_unix_ms")
            except ValueError:
                continue
            if topic in TOPICS and isinstance(body, dict) and at:
                yield at, topic, body


def answers(told):
    """[(when, kind, what they said, what it said, [(what it did or asked, how that ended)])], one for each answer said aloud"""
    deeds, said, heard, services, decided = collections.defaultdict(dict), collections.defaultdict(dict), {}, [], []
    for at, topic, body in sorted(told, key=lambda row: row[0]):
        if topic == "mind/decision" and body.get("said"):
            decided.append((at, body))
        elif topic == "act/progress" and A_DEED.search(body.get("id") or ""):
            over = body["status"] not in ("started", "waits")
            deeds[body.get("cause")][body["id"]] = (body.get("what") or body.get("kind"), body["status"] + (f", {body['why']}" if body.get("why") else "") if over else "no end on the record")
        elif topic == "voice/line" and body.get("ask"):
            said[body["ask"].split("-s")[0]][body["ask"]] = body.get("text") or ""
        elif topic == "hearing/line" and body.get("text"):
            heard[body.get("id") or body.get("line")] = body["text"]
        elif topic == "world/state":
            for entry in (body.get("happened") or {}).get("entries") or []:
                if entry.get("kind") == "said" and (entry.get("said") or {}).get("text"):
                    said[(entry.get("ref") or "").split("-s")[0]][entry.get("ref")] = entry["said"]["text"]
                elif entry.get("kind") == "heard" and (entry.get("heard") or {}).get("words"):
                    heard[entry.get("ref")] = entry["heard"]["words"]
        elif topic in SERVICES:
            services.append((at, topic.removesuffix("/done")))
    found = []
    for at, body in decided:
        did = [one for cause in dict.fromkeys((body["id"], body.get("cause_id"))) for one in deeds.get(cause, {}).values()]
        # What it did with a program of its own, a timer set or a list read, its decision names as well.
        names = " ".join(what for what, _ in did)
        named = [(f"{act.get('actor')} {act.get('verb')}", "by its decision") for act in body.get("acts") or [] if act.get("actor") not in ("body", "light") and str(act.get("verb")) not in names]
        asked = named + [(name, "asked just then") for when, name in services if at - 15_000 <= when <= at + 2_000]
        kind = KINDS[0] if any(not end.startswith("done") for _, end in did) else KINDS[2] if named or asked and not did else KINDS[3] if did else KINDS[1]
        found.append((at, kind, heard.get(body.get("cause_id"), ""), " ".join(said.get(body["id"], {}).values()), did + asked))
    return found


def without_words(told, found):
    """What is missing where no answer at all has the words it needs: an empty column reads like a lamp that nobody spoke to (Reviewer 1 on #13470, 2 January)."""
    to_a_line = any(topic == "mind/decision" and body.get("said") and body.get("cause") == "line" for _, topic, body in told)
    if to_a_line and not any(theirs for _, _, theirs, *_ in found):
        return "what they said is on none of these files: give world/state or hearing/line of the same stretch as well. No sheet is written"
    if found and not any(its for *_, its, _ in found):
        return "what it said is on none of these files: give world/state or voice/line of the same stretch as well. No sheet is written"
    return None


def tell(sheet, told):
    told = list(told)
    for topic in NEEDED:
        if not any(name == topic for _, name, _ in told):
            sys.exit(f"{topic} isn't on this record: nothing can be said")
    found = answers(told)
    missing = without_words(told, found)
    if missing:
        sys.exit(missing)
    with open(sheet, "x", newline="") as out:
        table = csv.writer(out, delimiter="\t")
        table.writerow(("n", "kind", "they said", "it said", "what it did or asked, and how that ended", "untrue? y"))
        for n, (_, kind, theirs, its, deeds) in enumerate(sorted(found, key=lambda one: (KINDS.index(one[1]), one[0])), 1):
            table.writerow((n, kind, theirs, its, "; ".join(f"{what}: {end}" for what, end in deeds), ""))
    of = collections.Counter(kind for _, kind, *_ in found)
    print(f"answers said aloud: {len(found)}, without its words on the record: {sum(not its for *_, its, _ in found)}, without theirs: {sum(not theirs for _, _, theirs, *_ in found)}")
    for kind in KINDS:
        print(f"{kind}: {of[kind]}")


def test():
    def deed(at, name, line, what, *statuses):
        for n, status in enumerate(statuses):
            yield at + n, "act/progress", {"id": name, "kind": "timer", "what": what, "cause": line, "status": status}

    def answer(at, name, line, words=None, **more):
        yield at, "mind/decision", {"id": name, "cause": "line", "cause_id": line, "said": True, **more}
        if words:
            yield at + 5, "voice/line", {"ask": name + "-s1", "text": words}

    told = [*deed(100_000, "d1-a1", "l1", "set_timer", "started", "done"), *answer(100_100, "d1", "l1", "It's set.", acts=[{"actor": "schedule", "verb": "set_timer"}]), (100_050, "hearing/line", {"id": "l1", "text": "Ten minutes."}),
            *deed(200_000, "d2-a1", "l2", "light.blue", "started", "failed"), *answer(200_100, "d2", "l2", "It's on."),
            *deed(300_000, "d3-m1", "l3", "nod", "started", "stopped"), *answer(300_100, "d3", "l3", "Yes, I've set it.", acts=[{"actor": "body", "verb": "move"}]),
            *deed(400_000, "d4-a1", "l4", "set_timer", "started"), *answer(400_100, "d4", "l4", "Done."), (499_000, "memory/remember/done", {}), *answer(500_000, "d5", "l5", "I'll keep it."),
            (600_000, "mind/decision", {"id": "d6", "cause": "line", "cause_id": "l6", "said": False}), *answer(700_100, "d7", "l7", acts=[{"actor": "schedule", "verb": "list_reminders"}]),
            (700_200, "world/state", {"happened": {"entries": [{"kind": "said", "ref": "d7-s1", "said": {"text": "Two."}}, {"kind": "heard", "ref": "l7", "heard": {"words": "Which timers?"}}]}})]
    found = answers(told)
    assert [one[1] for one in found] == ["all done", "went wrong", "nothing asked", "went wrong", "asked a program", "asked a program"], found
    assert found[0][2:] == ("Ten minutes.", "It's set.", [("set_timer", "done")]) and found[5][2:4] == ("Which timers?", "Two."), found
    assert found[3][4] == [("set_timer", "no end on the record")] and found[1][4] == [("light.blue", "failed")], found
    assert without_words(told, found) is None
    for topics, which in ((("world/state", "hearing/line"), "they said"), (("world/state", "voice/line"), "it said")):
        less = [row for row in told if row[1] not in topics]
        assert which in (without_words(less, answers(less)) or ""), which
    print("the test is green")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) > 2:
        tell(sys.argv[1], (row for file in sys.argv[2:] for row in rows(file)))
    else:
        sys.exit(__doc__)
