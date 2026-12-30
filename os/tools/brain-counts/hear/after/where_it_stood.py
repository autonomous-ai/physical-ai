"""where_it_stood.py RUN…: a played call among others that wasn't settled as called within 5 s of its last word: which station held it, the ear, the reader or the judge?

    python3 -B where_it_stood.py RUN…      the folder of a list, with hearing/line hearing/turn call/verdict name/heard
    python3 -B where_it_stood.py --test

The calls, their own words and "settled within 5 s" are those of `settled_when.py` beside it, by its own rule: a line with half of the question's words at least. Each call that missed is laid to the first of these that holds:
  not read      no line had half of its words, as long as it was looked for: the reader, or the line is another's
  the ear       every line that had them was still open 5 s after its last word
  the reader    one was over by then, and its last words came later than that
  the judge     its words were there by then: settled later, or never as called
For whoever looks at the ear alone: in how many of all calls the line was over within 5 s, and in how many something like the name was heard (0.6, what switches both detectors on), surely heard (0.9), from its first word to 2 s behind its last.
Set before any run: the station with more than half of the missed calls is where to look, at four missed and more; else it's no one station. Times and counts, no word of anybody's."""
import collections, gzip, json, os, re, sys, tempfile

from bare_greeting import LAMP, find
from lines import messages

STOP = set("the a an is are to of in on it what how who which do does did with me you i and for hey lamp".split())
SAME = {"17": "seventeen", "4": "four", "25": "twenty"}
WITHIN = 5_000
WHERE = ("not read", "the ear", "the reader", "the judge")


def own(words):
    return {SAME.get(word, word) for word in re.findall(r"[a-z0-9]+", words.lower())} - STOP


def played(run):
    path = next(run + name for name in ("/cases.jsonl", "/cases.jsonl.gz") if os.path.exists(run + name))
    with (gzip.open if path.endswith(".gz") else open)(path, "rt") as rows:
        for case in map(json.loads, filter(str.strip, rows)):
            for said in case.get("said") or []:
                # What tells the Mac's voice how to say it is no word (`child20.json`).
                said["words"] = re.sub(r"\[\[.*?\]\]", "", said["words"])
                if said.get("from") and LAMP.search(said["words"]) and len(said["words"].split()) > 3 and own(said["words"]):
                    yield case["id"], said["from"], said["to"], own(said["words"])


def read(run):
    lines, names = {}, []
    for at, topic, body in messages(find(run), ("hearing/line", "hearing/turn", "call/verdict", "name/heard")):
        if topic == "name/heard":
            names.append((at - body["ago_ms"], body["score"]))
            continue
        if not body.get("line"):
            continue
        line = lines.setdefault(body["line"], {"at": at, "words": set(), "over": None, "final": None, "settled": None})
        if topic == "hearing/turn":
            if body["state"] == "ended":
                line["over"] = line["over"] or at
        elif topic == "hearing/line":
            line["words"] |= own(body.get("words") or "")
            if body.get("final"):
                line["final"] = line["final"] or at
        elif body["called"].get("open") and body.get("settled"):
            line["settled"] = line["settled"] or at
    # A line whose end nobody told is over at the latest as its last words come.
    for line in lines.values():
        line["over"] = min((at for at in (line["over"], line["final"]) if at), default=None)
    return lines, names


def stations(run):
    lines, names = read(run)
    for case, since, until, words in played(run):
        its = [{**line, "id": name} for name, line in lines.items() if (line["final"] or float("inf")) >= since + 300 and line["at"] <= until + 12_000 and len(words & line["words"]) * 2 >= len(words)]
        by = lambda what: min((line[what] for line in its if line[what]), default=float("inf")) - until
        in_time = [line for line in its if line["over"] and line["over"] - until <= WITHIN]
        if by("settled") <= WITHIN:
            where = "in time"
        elif not its:
            where = "not read"
        elif not in_time:
            where = "the ear"
        elif all((line["final"] or float("inf")) - until > WITHIN for line in in_time):
            where = "the reader"
        else:
            where = "the judge"
        name = max((score for at, score in names if since - 500 <= at <= until + 2_000), default=0)
        yield {"case": case, "where": where, "over": by("over"), "final": by("final"), "settled": by("settled"), "name": name, "from": since, "to": until, "lines": [line["id"] for line in its]}


def tell(run):
    calls = list(stations(run))
    seconds = lambda ms: "never" if ms == float("inf") else f"{ms / 1000:.1f}"
    print(f"\n{os.path.basename(run)}: {len(calls)} calls, settled within 5 s {sum(one['where'] == 'in time' for one in calls)}")
    print(f"the ear alone: its line over within 5 s in {sum(one['over'] <= WITHIN for one in calls)}; the name heard at 0.6 and more in {sum(one['name'] >= 0.6 for one in calls)}, at 0.9 in {sum(one['name'] >= 0.9 for one in calls)}")
    print("| call | held by | line over, s after its last word | last words | settled as called | the name |\n|---|---|---:|---:|---:|---:|")
    for one in calls:
        print(f"| {one['case'][-4:]} | {one['where']} | {seconds(one['over'])} | {seconds(one['final'])} | {seconds(one['settled'])} | {one['name']:.2f} |")
    return verdict(calls)


def verdict(calls):
    missed = collections.Counter(one["where"] for one in calls if one["where"] != "in time")
    many = sum(missed.values())
    first, most = (missed.most_common(1) or [("", 0)])[0]
    says = "FEW MISSED, no station named" if many < 4 else f"LOOK AT: {first}" if most * 2 > many else "NO ONE STATION"
    print(", ".join(f"{where} {missed[where]}" for where in WHERE) + f" of {many} missed. {says}")
    return says


def test():
    clock = 1_798_000_000_000
    with tempfile.TemporaryDirectory() as run:
        said, bus = [], []
        tell_ = lambda at, topic, body: bus.append({"at": clock + round(at * 1000), "t": topic, "b": body})

        def call(n, over, final, settled, words="how far away is the moon", open_=True, name=0.7):
            """Each a minute behind the one before; its last word at 3 s."""
            t, line = n * 60, f"l-{n}"
            said.append({"id": f"many-{n:02}-1", "said": [{"from": clock + t * 1000, "to": clock + (t + 3) * 1000, "words": "Hey Lamp, how far away is the moon?"}]})
            tell_(t - 5, "hearing/turn", {"line": line, "state": "speaking", "since_us": 1})
            tell_(t + 1, "name/heard", {"score": name, "ago_ms": 300})
            tell_(t + 2.5, "hearing/line", {"line": line, "words": words})
            for at, topic, body in ((over, "hearing/turn", {"line": line, "state": "ended", "since_us": 1}), (final, "hearing/line", {"line": line, "words": words, "final": True}),
                                    (settled, "call/verdict", {"line": line, "settled": True, "called": {"open": open_}})):
                if at is not None:
                    tell_(t + 3 + at, topic, body)
        call(1, 1, 1.5, 2)
        call(2, 40, 41, 42)
        call(3, 1, 9, 10)
        call(4, 1, 1.5, 12, name=0.95)
        call(5, 1, 1.5, 2, open_=False)
        call(6, 1, 1.5, 2, words="we had to go there on Tuesday", name=0.2)
        call(7, None, None, None)
        with open(run + "/cases.jsonl", "w") as rows, open(run + "/bus.jsonl", "w") as told:
            rows.writelines(json.dumps(one) + "\n" for one in said)
            told.writelines(json.dumps(one) + "\n" for one in sorted(bus, key=lambda one: one["at"]))
        got = list(stations(run))
        assert [one["where"] for one in got] == ["in time", "the ear", "the reader", "the judge", "the judge", "not read", "the ear"], got
        assert [round(one["over"] / 1000) for one in got[:4]] == [1, 40, 1, 1] and [one["name"] for one in got[3:6:2]] == [0.95, 0.2]
        assert tell(run) == "NO ONE STATION"
    held = lambda **many: verdict([{"where": where.replace("_", " ")} for where, count in many.items() for _ in range(count)])
    assert held(the_ear=3, in_time=9) == "FEW MISSED, no station named" and held(the_ear=3, the_judge=2) == "LOOK AT: the ear" and held(the_ear=2, the_judge=2) == "NO ONE STATION"
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    else:
        for folder in sys.argv[1:]:
            tell(os.path.expanduser(folder.rstrip("/")))
