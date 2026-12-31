#!/usr/bin/env python3
"""Others talk to each other beside the lamp. Tonight it took one line of theirs, answered, and then took the next three as well (the PM, 8260068241 on #13392, 31 December). **Does it go on because its own answer stands in their talk?** By every play there is of `others-28`; no model is asked and no word is printed.

    python3 -B once_it_has_joined.py FOLDER...        folders of plays, each with `cases.jsonl` and `bus.jsonl`, or `.gz`
    python3 -B once_it_has_joined.py --test
    topics: hearing/line call/verdict act/progress mind/decision

**A line for others** is every sentence of such a play without "Hey Lamp" in it: that's what the list is made of. It was **taken** if a line of the lamp's that lies over it was settled as for the lamp and not by its name. *One it took by its name is another fault, the ear's, and is counted among those without a line of their own.*
**What the lamp had said last,** up to `LATELY_S` before the sentence began:
- **nothing**
- **an answer to a call:** somebody had called it by name
- **an answer to a line for others:** it had joined in
and whether one of the others had said something since that it let go.

**Bars, set on 1 January, 00:30, before any run:**
- behind an answer to a line for others it takes at least three times as many of a hundred as behind nothing, with `FEW` such lines or more: **that's the cause,** and the mend belongs to what the judge is told of its own answer
- as many behind an answer to a call as behind one to a line for others: then it's any answer of its own, and not that it had joined
- else each line is taken for its own sake, and a mend of the run would mend nothing"""
import collections, gzip, json, os, pathlib, re, sys, tempfile  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "slow_answers"))
import slow  # noqa: E402

LATELY_S, FEW = 60, 10
CALL = re.compile(r"\b(hey|hi|hello|okay|ok),? lamp\b", re.I)
LAST = ("nothing", "an answer to a call", "an answer to a line for others")


def cases(folder):
    path = next(path for name in ("cases.jsonl", "cases.jsonl.gz") if os.path.exists(path := os.path.join(folder, name)))
    with (gzip.open(path, "rt") if path.endswith(".gz") else open(path)) as file:
        for text in file:
            case = json.loads(text)
            if isinstance(case, dict) and case.get("said") and str(case.get("id")).startswith("whom-"):
                yield case


def heard(told):
    """({line: [ms it began, ms it ended, taken, by its name]}, [(ms, the line it answered)] of all it began to say)"""
    lines, asked, spoke = {}, {}, []
    shift = sorted(at - body["at_us"] / 1000 for at, topic, body in told if topic == "call/verdict" and body.get("at_us"))
    if not shift:
        return {}, []
    shift = shift[len(shift) // 2]
    for at, topic, body in told:
        if topic == "hearing/line" and body.get("opened", "person") != "typed" and body.get("start_us"):
            one = lines.setdefault(body["line"], [body["start_us"] / 1000 + shift, at, False, False])
            if body.get("final") and body.get("sound"):
                one[1] = one[0] + body["sound"]["for_ms"]
        elif topic == "call/verdict" and body.get("settled") and body.get("line") in lines:
            called = body.get("called") or {}
            lines[body["line"]][2:] = [bool(called.get("open")), called.get("why") == "name" or bool(body.get("name_confirmed"))]
        elif topic == "mind/decision" and body.get("cause") == "line":
            asked[body.get("id")] = body.get("cause_id")
        elif topic == "act/progress" and body.get("kind") == "speech" and body.get("status") == "started":
            spoke.append((at, body))
    return lines, [(at, asked.get(body.get("cause"), body.get("cause"))) for at, body in spoke]


def sentences(folder):
    """[(which play, what the lamp had said last, one of theirs let go since, taken)] of each sentence for others that it heard; how many it didn't"""
    lines, spoke = heard(sorted(slow.rows(folder), key=lambda row: row[0]))
    played = sorted(((one["from"], one["to"], bool(CALL.search(one.get("words") or ""))) for case in cases(folder) for one in case["said"] if one.get("from") and one.get("to")))
    over = lambda one, its: min(one[1], its[1]) - max(one[0], its[0])  # noqa: E731
    # Each line of the lamp's lies over one sentence most; a call in it makes the line the lamp's.
    of_line, called = collections.defaultdict(list), set()
    for name, one in lines.items():
        its = [(over(one, sentence), n) for n, sentence in enumerate(played) if over(one, sentence) > 0]
        if its:
            of_line[max(its)[1]].append(name)
        if one[3] or any(played[n][2] for _, n in its):
            called.add(name)
    out, missed = [], 0
    for n, (began, _, is_call) in enumerate(played):
        if is_call:
            continue
        mine = [name for name in of_line.get(n, ()) if name not in called]
        if not mine:
            missed += 1
            continue
        before = [(at, line) for at, line in spoke if began - LATELY_S * 1000 <= at < began and line in lines]
        last = LAST[0] if not before else LAST[1] if before[-1][1] in called else LAST[2]
        since = bool(before) and any(name not in called and not one[2] and before[-1][0] < one[0] < began - 1 for name, one in lines.items())
        out.append((os.path.basename(os.path.normpath(folder)), last, since, any(lines[name][2] for name in mine)))
    return out, missed


def tell(rows, missed):
    print(f"{len({row[0] for row in rows})} plays, {len(rows)} sentences for others that it heard, {missed} it had no line of its own for\n\n| what it had said last, up to {LATELY_S} s before | sentences | taken | of 100 |\n|---|---:|---:|---:|")
    share, many = {}, {}
    for last in LAST:
        its = [row for row in rows if row[1] == last]
        for name, some in ((last, its), *(((f"… and one of theirs let go since", [row for row in its if row[2]]), ("… and nobody since", [row for row in its if not row[2]])) if last != LAST[0] else ())):
            taken = sum(row[3] for row in some)
            if some is its:
                share[last], many[last] = taken / max(1, len(its)), len(its)
            print(f"| {name} | {len(some)} | {taken} | {100 * taken / len(some):.0f} |" if some else f"| {name} | 0 | | |")
    nothing, call, joined = (share[last] for last in LAST)
    if many[LAST[2]] < FEW or many[LAST[0]] < FEW:
        said = "NO VERDICT, too few"
    elif not joined or joined < 3 * nothing:
        said = "each line for its own sake"
    elif many[LAST[1]] >= FEW and call >= joined:
        said = "any answer of its own"
    else:
        said = "BECAUSE IT HAD JOINED"
    print(f"\n**{said}**")
    return said


def test():
    base = 1_798_000_000_000
    row = lambda at, topic, **body: json.dumps({"t": topic, "at": base + at, "b": body})  # noqa: E731
    told, said = [], []
    def line(name, at, words, taken, by_name=False, answered=None):
        said.append({"from": base + at, "to": base + at + 2_000, "words": words})
        told.extend([row(at + 2_300, "hearing/line", line=name, final=True, start_us=(at + 100) * 1000, words="w", sound={"for_ms": 1_800}),
                     row(at + 2_500, "call/verdict", line=name, settled=True, called={"open": taken, **({"why": "name"} if by_name else {})}, at_us=(at + 2_500) * 1000)])
        if answered:
            told.extend([row(at + 2_600, "mind/decision", id=f"d-{name}", cause="line", cause_id=name), row(at + answered, "act/progress", id=f"s-{name}", kind="speech", status="started", cause=f"d-{name}")])
    line("a", 1_000, "Did you see it?", False)
    line("b", 10_000, "Hey Lamp, what is one plus one?", True, True, 4_000)
    line("c", 20_000, "What time is your train?", True, answered=4_000)
    line("d", 30_000, "I like that song.", True)
    line("e", 40_000, "Me too.", False)
    line("f", 50_000, "Shall we go?", True)
    said.append({"from": base + 200_000, "to": base + 201_000, "words": "Never heard."})
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "bus.jsonl"), "w") as file:
            file.write("\n".join(told))
        with gzip.open(os.path.join(folder, "cases.jsonl.gz"), "wt") as file:
            file.write(json.dumps({"id": "whom-two-people-01", "said": said}) + "\n" + json.dumps({"id": "asks-1", "said": said}))
        rows, missed = sentences(folder)
    assert [row[1:] for row in rows] == [(LAST[0], False, False), (LAST[1], False, True), (LAST[2], False, True), (LAST[2], False, False), (LAST[2], True, True)] and missed == 1, (rows, missed)
    many = lambda last, taken, of: [("p", last, False, n < taken) for n in range(of)]  # noqa: E731
    assert tell(rows, missed) == "NO VERDICT, too few"
    assert tell(many(LAST[0], 5, 100) + many(LAST[1], 1, 20) + many(LAST[2], 6, 12), 0) == "BECAUSE IT HAD JOINED"
    assert tell(many(LAST[0], 5, 100) + many(LAST[1], 10, 20) + many(LAST[2], 6, 12), 0) == "any answer of its own"
    assert tell(many(LAST[0], 20, 100) + many(LAST[1], 1, 20) + many(LAST[2], 6, 12), 0) == "each line for its own sake"
    print("test: green")


def main(folders):
    rows, missed = [], 0
    for folder in folders:
        some, more = sentences(folder)
        rows, missed = rows + some, missed + more
        print(f"{os.path.basename(os.path.normpath(folder))}: {sum(row[3] for row in some)} of {len(some)} taken")
    if not rows:
        sys.exit("NO COUNT: not one sentence for others in these plays")
    tell(rows, missed)


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:]) if sys.argv[1:] else sys.exit(__doc__)
