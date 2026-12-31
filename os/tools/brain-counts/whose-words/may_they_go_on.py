#!/usr/bin/env python3
"""Somebody calls the lamp over a film or among others, and `pai-mind` is asked which words are theirs and whether they have finished. In 51 of 72 answers it said that they may go on (Builder 4, #13270, 8238028002): how often was that right?

    python3 -B -I may_they_go_on.py RUN...      a list's folder, with cases.jsonl(.gz) and bus.jsonl(.gz); no model, no word printed
    python3 -B -I may_they_go_on.py --test

Topics: hearing/line call/pause. In a list we know what our caller said, so nobody has to judge it: once eight in ten of their question's own words stand behind the name in what the mind was given, the last one among them, they had finished. Asked with less than that, "may go on" is right, whether the caller or the reader was behind.
Counted is each question asked with `since_name`, by the first answer to it that isn't "being asked": a yes; "others follow", which has the caller's words cut out as well; or "may go on". Beside it: whether other words stood behind the caller's, and how long it went from the first question with everything in it to the first yes or "others follow".
Bar, set before any run, of the "may go on"s: one in three and more said to a whole question, and the question to the model costs whoever calls over a film their time: a piece for `pai-mind`. One in five and fewer: it's right to wait, and only the time each answer takes is to be mended. Between them, or under 20 of them: no verdict."""
import base64, collections, gzip, json, os, re, statistics, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "told_as_finished"))
import changed, why_it_took_them

NAME = re.compile(r"\bla(mp|mb|m)s?\b", re.I)
STOP = set("the a an is are to of in on it what how who which do does did with me you i and for hey lamp".split())
SAME = {"17": "seventeen", "4": "four", "25": "twenty"}
listed = lambda text: [SAME.get(word, word) for word in re.findall(r"[a-z0-9]+", (text or "").lower())]
own = lambda text: [word for word in listed(text) if word not in STOP]


def played(run):
    path = next(path for path in (os.path.join(run, name) for name in ("cases.jsonl", "cases.jsonl.gz")) if os.path.exists(path))
    with (gzip.open if path.endswith(".gz") else open)(path, "rt") as file:
        cases = [json.loads(row) for row in file if row.strip()]
    return sorted((said["from"], own(said["words"])) for case in cases for said in case.get("said") or [] if said.get("from") and NAME.search(said["words"]) and own(said["words"]))


def told_by(run):
    """The list's own bus; the lists' form keeps no `call/pause`, the lamp's files beside it do. Then the questions come from there as well: two clocks could put an answer before its question. Without one answer there is nothing to count, and that is no nought."""
    rows = list(changed.rows(run))
    beside = os.path.join(run, "lamp")
    if not any(topic == "call/pause" for _, topic, _ in rows) and os.path.isdir(beside):
        rows = list(why_it_took_them.rows([beside]))
    if {topic for _, topic, _ in rows} != {"hearing/line", "call/pause"}:
        sys.exit(f"{os.path.basename(run)}: no hearing/line and call/pause together, in its bus or in its lamp folder: NOT COUNTED")
    return rows


def asked(bus, calls):
    questions, answered, out = {}, set(), collections.defaultdict(list)
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        key = (body.get("line"), body.get("until_us"))
        if topic == "hearing/line" and body.get("since_name") and key[1] and body.get("words"):
            questions.setdefault(key, (at, body))
        elif topic == "call/pause" and key in questions and body.get("finished") in ("yes", "no"):
            began, line = questions[key]
            call = next((call for call in reversed(calls) if call[0] <= began), None)
            if call is None or began - call[0] > 60_000:
                continue
            words = line["words"].split()
            behind = listed(" ".join(words[(line.get("name_in_line") or {}).get("word", 0):]))
            wanted = call[1]
            whole = wanted[-1] in behind and sum(word in behind for word in wanted) >= 0.8 * len(wanted)
            more = whole and len(behind) - 1 - behind.index(wanted[-1]) >= 2
            said = "yes" if body["finished"] == "yes" else "others follow" if body.get("others_follow") else "may go on"
            # A pause can be answered again while they stay quiet: only the first counts as an answer, a later one can end the waiting.
            out[call[0]].append((began, at, whole, more, said, key not in answered))
            answered.add(key)
    return out


def report(calls, out=print):
    every = [row for rows in calls.values() for row in rows if row[5]]
    out("| what the mind was given | asked | yes | others follow | may go on | the answer took, middle |\n|---|---:|---:|---:|---:|---:|")
    for name, whole, more in (("not all of the question yet", False, False), ("the whole question, nothing behind it", True, False), ("the whole question, others' words behind it", True, True)):
        its = [row for row in every if row[2:4] == (whole, more)]
        said = [sum(row[4] == one for row in its) for one in ("yes", "others follow", "may go on")]
        took = f"{statistics.median(row[1] - row[0] for row in its) / 1000:.1f} s" if its else ""
        out(f"| {name} | {len(its)} | " + " | ".join(map(str, said)) + f" | {took} |")
    lost, never = [], 0
    for rows in calls.values():
        first = next((row[0] for row in rows if row[2]), None)
        if first is None:
            continue
        done = next((row[1] for row in rows if row[0] >= first and row[4] != "may go on"), None)
        never += done is None
        lost += [] if done is None else [(done - first) / 1000]
    if lost:
        out(f"\nfrom the first question with all of it to the first yes or \"others follow\": {len(lost)} calls, middle {statistics.median(lost):.1f} s, longest {max(lost):.1f} s, over 1 s {sum(one > 1 for one in lost)}; never: {never}")
    on = [row for row in every if row[4] == "may go on"]
    wrong = sum(row[2] for row in on)
    verdict = "under 20: no verdict" if len(on) < 20 else "the question costs them time" if 3 * wrong >= len(on) else "right to wait" if 5 * wrong <= len(on) else "between the bars: no verdict"
    out(f"\n**{verdict}: {wrong} of {len(on)} \"may go on\" were said to a whole question**")


def test():
    calls = [(1_000, own("Hey Lamp. How many legs does a spider have?"))]
    ask = lambda at, until, words, word=0: (at, "hearing/line", {"line": "a", "until_us": until, "since_name": True, "words": words, "name_in_line": {"word": word}})
    said = lambda at, until, finished, **more: (at, "call/pause", {"line": "a", "until_us": until, "finished": finished, **more})
    bus = [ask(2_000, 1, "I'm done. Hey Lamp, how many", 2), said(2_100, 1, "asked"), said(2_500, 1, "no"),
           ask(3_000, 2, "I'm done. Hey Lamp, how many legs does a spider have?", 2), said(4_000, 2, "no"),
           ask(5_000, 3, "I'm done. Hey Lamp, how many legs does a spider have? Come over here", 2), said(5_500, 3, "no", others_follow=True),
           (6_000, "hearing/line", {"line": "a", "until_us": 4, "words": "not asked"}), said(6_100, 4, "no")]
    rows, told = asked(bus, calls), []
    assert [row[2:5] for row in rows[1_000]] == [(False, False, "may go on"), (True, False, "may go on"), (True, True, "others follow")], rows
    report(rows, told.append)
    assert "1 calls, middle 2.5 s" in told[-2] and "under 20: no verdict: 1 of 2" in told[-1] and "spider" not in "".join(told), told
    again = asked([*bus[:5], ask(4_100, 2, "I'm done. Hey Lamp, how many legs does a spider have?", 2), said(4_600, 2, "yes")], calls)[1_000]
    assert [row[4:] for row in again] == [("may go on", True), ("may go on", True), ("yes", False)], again
    told.clear()
    report({0: again}, told.append)
    assert "1 calls, middle 1.6 s" in told[-2] and "1 of 2" in told[-1], told
    report({n: rows[1_000] for n in range(12)}, told.append)
    assert "costs them time: 12 of 24" in told[-1]
    report({n: rows[1_000][:1] for n in range(20)}, told.append)
    assert "right to wait: 0 of 20" in told[-1]
    with tempfile.TemporaryDirectory() as run:
        os.mkdir(os.path.join(run, "lamp"))
        changed.WANTED = ("hearing/line", "call/pause")
        write = lambda name, rows: open(os.path.join(run, name), "w").write("".join(json.dumps(row) + "\n" for row in rows))
        write("bus.jsonl", [{"at": at, "t": topic, "b": body} for at, topic, body in bus if topic == "hearing/line"])
        packed = lambda body: base64.b64encode(json.dumps(body).encode()).decode()
        for name in ("hearing/line", "call/pause"):
            write(f"lamp/{name.replace('/', '_')}.jsonl", [{"header": {"topic": topic, "at_unix_ms": at}, "payload_b64": packed(body)} for at, topic, body in bus if topic == name])
        assert asked(told_by(run), calls) == rows
        os.remove(os.path.join(run, "lamp/call_pause.jsonl"))
        try:
            told_by(run)
        except SystemExit as why:
            assert "NOT COUNTED" in str(why)
        else:
            raise AssertionError("a record without answers was counted")
    print("all as it should be")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if not sys.argv[1:]:
        sys.exit(__doc__)
    changed.WANTED, together = ("hearing/line", "call/pause"), {}
    for run in sys.argv[1:]:
        run = os.path.expanduser(run.rstrip("/"))
        rows = asked(told_by(run), played(run))
        print(f"\n## {os.path.basename(run)}")
        report(rows)
        together.update({(run, call): its for call, its in rows.items()})
    if len(sys.argv) > 2:
        print("\n## all together")
        report(together)


if __name__ == "__main__":
    main()
