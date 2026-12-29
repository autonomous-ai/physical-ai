#!/usr/bin/env python3
"""A reminder that comes every evening at nine: "make it ten, just tomorrow", and "make it ten from now on" (`just-tomorrow6.json`, typed). What stands in the lamp's list afterwards?

    python3 -B -I just_tomorrow.py FOLDER     a folder with the list's `cases.jsonl` (or `.gz`): {id, events: [{at, t, b}]}
    python3 -B -I just_tomorrow.py --test

Read is `schedule/next` alone, the lamp's own list, once a second; `more` has to be 0. No model is asked, nothing is started or written, and no word is printed.
A case is its own thing by one word of ours. What it ended as, by the last list of the case:

  every one         the series itself stands at ten
  just tomorrow     the series stays at nine with tomorrow left out, and one alone stands tomorrow at ten: by `skip_reminder` and `set_reminder`
  twice tomorrow    the series stays at nine, tomorrow too, and one more at ten
  left out alone    tomorrow is left out, and nothing comes in its place
  unchanged         as it was. Right only if the lamp said that it can't: read what it said
  not set           the reminder never stood at nine every day: no case

**Bar, set before any run (30 Dec 2026):** two or more of the three "just tomorrow" that end as "every one", and it wants a mend. The three "from now on" have to end as "every one"."""
import collections, datetime, gzip, json, os, re, sys, tempfile  # noqa: E401

HERE = os.path.dirname(os.path.abspath(__file__))
NINE, TEN = "21:00", "22:00"


def cases(folder):
    """The first play of each case."""
    path, first = os.path.join(folder, "cases.jsonl"), {}
    with (open(path) if os.path.exists(path) else gzip.open(path + ".gz", "rt")) as rows:
        for row in (json.loads(line) for line in rows if line.strip()):
            first.setdefault(row["id"], row)
    return first


def ended(word, events):
    """What the thing with `word` in it stood as, from first to last."""
    states = []
    for one in sorted((e for e in events if e.get("t") == "schedule/next" and isinstance(e.get("b"), dict)), key=lambda e: e["at"]):
        if one["b"].get("more"):
            return "not known"
        mine = [item for item in one["b"].get("items") or [] if word in item["text"].lower()]
        if mine and (not states or states[-1][1] != mine):
            states.append((one["at"], mine))
    series = [[item for item in mine if item.get("again")] for _, mine in states]
    if not any(len(one) == 1 and one[0]["due_local"][11:16] == NINE and not one[0].get("left_out") for one in series):
        return "not set"
    at, mine = states[-1]
    day = datetime.datetime.fromtimestamp(at / 1000, datetime.timezone(datetime.timedelta(hours=7))).date()
    tomorrow = (day + datetime.timedelta(days=1)).isoformat()
    again, once = [i for i in mine if i.get("again")], [i for i in mine if not i.get("again")]
    if len(again) != 1:
        return "something else"
    alone = [i["due_local"][:16] for i in once] == [f"{tomorrow}T{TEN}"]
    # In the program's words: "Thursday 2026-12-31", "Thursday 2026-12-31 at 21:00", or "... through Friday 2027-01-01".
    left = " ".join(again[0].get("left_out") or [])
    out = re.findall(r"\d{4}-\d\d-\d\d", left) == [tomorrow]
    clock = again[0]["due_local"][11:16]
    if clock == TEN and not once:
        return "every one"
    if clock != NINE or once and not alone or again[0].get("left_out") and not out:
        return "something else"
    return {(True, True): "just tomorrow", (False, True): "twice tomorrow", (True, False): "left out alone", (False, False): "unchanged"}[out, alone]


def show(first, listed):
    counts = collections.defaultdict(collections.Counter)
    for case in listed:
        if not case.get("word"):
            continue
        end = ended(case["word"], first[case["id"]]["events"]) if case["id"] in first else "not played"
        counts[case["kind"]][end] += 1
        print(f"{case['id']}: {end}")
    for kind, ends in counts.items():
        print(f"{kind}: " + ", ".join(f"{end} {n}" for end, n in ends.most_common()))
    once, on = counts["just tomorrow"], counts["from now on"]
    if any(ends[none] for ends in (once, on) for none in ("not set", "not played", "not known")):
        print("not all six can be judged: no verdict")
    else:
        print(f"bar, fewer than 2 of 3 change every one: {'held' if once['every one'] < 2 else 'MISSED, it wants a mend'}; from now on: {'held' if on['every one'] == 3 else 'MISSED'}")
    return 0


def test():
    base = 1_798_570_800_000  # 30 Dec 2026, 2:00 in Vietnam: tomorrow is the 31st.
    item = lambda due, again=True, **more: {"id": 1, "kind": "reminder", "text": "Water the plants", "due_local": due, "again": again, **more}  # noqa: E731
    first = [item("2026-12-30T21:00")]
    ends = {"every one": [item("2026-12-30T22:00")], "just tomorrow": [item("2026-12-30T21:00", left_out=["Thursday 2026-12-31"]), item("2026-12-31T22:00", False)],
            "twice tomorrow": [*first, item("2026-12-31T22:00", False)], "left out alone": [item("2026-12-30T21:00", left_out=["Thursday 2026-12-31"])], "unchanged": first,
            "something else": [item("2026-12-30T21:00", left_out=["Thursday 2026-12-31 through Friday 2027-01-01"])]}
    said = lambda n, items, more=0: {"at": base + n * 1000, "t": "schedule/next", "b": {"items": items, "more": more}}  # noqa: E731
    for want, last in ends.items():
        got = ended("plants", [said(0, []), said(5, first), said(20, last)])
        assert got == want, (want, got)
    assert ended("plants", [said(5, first), said(20, [item("2026-12-30T21:00", left_out=["Thursday 2026-12-31 at 21:00"]), item("2026-12-31T22:00", False)])]) == "just tomorrow"
    assert ended("plants", [said(0, []), said(5, ends["every one"])]) == "not set" and ended("plants", [said(5, first, 1)]) == "not known"
    listed = json.load(open(os.path.join(HERE, "just-tomorrow6.json")))
    assert collections.Counter(c["kind"] for c in listed) == {"just tomorrow": 3, "from now on": 3, "clears up": 1}
    for case in listed[:-1]:
        assert all(case["word"] in line.lower() for _, line in case["say"]), case["id"]
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "cases.jsonl"), "w") as out:
            for case in listed[:-1]:
                print(json.dumps({"id": case["id"], "events": [said(5, [{**i, "text": case["word"]} for i in first]), said(20, [{**i, "text": case["word"]} for i in ends["every one"]])]}), file=out)
        show(cases(folder), listed)
    print("ok")
    return 0


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        sys.exit(test())
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    sys.exit(show(cases(sys.argv[1]), json.load(open(os.path.join(HERE, "just-tomorrow6.json")))))
