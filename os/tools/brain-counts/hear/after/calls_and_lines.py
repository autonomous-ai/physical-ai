"""calls_and_lines.py RUN…: every line that was open over a played call among others: where it began and ended against the call, and what became of it.

    python3 -B calls_and_lines.py RUN…      the folder of a list, with hearing/line hearing/turn call/verdict name/heard
    python3 -B calls_and_lines.py --test

Asked for one thing (30 Dec): an ear that ends a line sooner among others (b7896042ca) may end it inside a call, or right before one, so that the next line has
less than its 300 ms of sound in front and the call loses its start. A line's sound begins about 240 ms before its first speech, or where the line before it
ended, whichever is later. `where_it_stood.py` says which station held a call; this one says where the lines were cut.
  cut IN     a line's end lies inside the call, 300 ms or more behind its start and before its last word
  cut FRONT  the first line that had any of the call began under 300 ms before the call or later, and another line had ended under 240 ms before it began
Set before any run: it's the ear's cut if two of the three lost calls (02, 07, 08) or more are cut IN or FRONT and at most two of the other nine are;
it lies behind the ear if at most one of the three is, or the others are cut as often. *Three calls are few: the old ear's play beside it is the control.*
Times in ms from when the call began to be played, counts, no word of anybody's."""
import json, os, sys, tempfile

import where_it_stood as W
from bare_greeting import LAMP, find
from lines import messages

TOPICS = ("hearing/line", "hearing/turn", "call/verdict", "name/heard")
INSIDE, FRONT, PREROLL = 300, 300, 240
LOST = ("02", "07", "08")


def read(run):
    lines, names = {}, []
    for at, topic, body in messages(find(run), TOPICS):
        if topic == "name/heard":
            names.append((at - body["ago_ms"], body["score"]))
            continue
        if not body.get("line"):
            continue
        line = lines.setdefault(body["line"], {"start": None, "first": at, "over": None, "final": None, "words": "", "verdict": None})
        if topic == "hearing/turn":
            if body["state"] == "ended":
                line["over"] = line["over"] or at
        elif topic == "hearing/line":
            if body.get("start_us"):
                line["start"] = line["start"] or body["start_us"] // 1000
            if body.get("words"):
                line["words"] = body["words"]
            if body.get("final"):
                line["final"] = line["final"] or at
        elif body.get("settled"):
            line["verdict"] = "for the lamp" if body["called"].get("open") else "not"
    for line in lines.values():
        line["over"] = min((at for at in (line["over"], line["final"]) if at), default=None)
        # A stamp far from when it was told is of another clock: then only when it was first told is known.
        line["told"] = line["start"] is None or abs(line["start"] - line["first"]) > 120_000
        if line["told"]:
            line["start"] = line["first"]
    return lines, names


def calls(run):
    lines, names = read(run)
    ends = sorted(line["over"] for line in lines.values() if line["over"])
    for case, since, until, words in W.played(run):
        its = sorted((line for line in lines.values() if line["start"] <= until + 2_000 and (line["over"] or float("inf")) >= since - 500), key=lambda line: line["start"])
        rows = []
        for line in its:
            before = [end for end in ends if end <= line["start"] + 20 and end != line["over"]]
            gap = line["start"] - before[-1] if before else None
            rows.append({"start": line["start"] - since, "front": PREROLL if gap is None else max(0, min(PREROLL, gap)), "over": None if line["over"] is None else line["over"] - since,
                         "name": bool(LAMP.search(line["words"])), "words": len(line["words"].split()), "of_it": len(words & W.own(line["words"])), "of": len(words),
                         "verdict": line["verdict"] or "none", "clock": "told" if line["told"] else ""})
        cut_in = any(row["over"] is not None and INSIDE <= row["over"] < until - since for row in rows)
        first = next((row for row in rows if row["over"] is None or row["over"] >= INSIDE), None)
        cut_front = bool(first) and first["start"] > -FRONT and first["front"] < PREROLL
        heard = max((score for at, score in names if since - 500 <= at <= until + 2_000), default=0)
        yield {"case": case, "long": until - since, "rows": rows, "name": heard, "cut": "IN" if cut_in else "FRONT" if cut_front else ""}


def tell(run):
    got = list(calls(run))
    print(f"\n{os.path.basename(run)}: {len(got)} calls")
    print("| call | cut | the name | call, ms long | line began | sound in front | over | name in its words | words | of the call's own | verdict |\n|---|---|---:|---:|---:|---:|---:|---|---:|---:|---|")
    for one in got:
        head = f"| {one['case'][-2:]} | {one['cut']} | {one['name']:.2f} | {one['long']} "
        for row in one["rows"] or [None]:
            if row is None:
                print(head + "| no line | | | | | | |")
                continue
            over = "never" if row["over"] is None else row["over"]
            began = f"{row['start']}{' (first told)' if row['clock'] else ''}"
            print(head + f"| {began} | {row['front']} | {over} | {'yes' if row['name'] else 'no'} | {row['words']} | {row['of_it']}/{row['of']} | {row['verdict']} |")
            head = "| | | | "
    lost = [one for one in got if one["case"][-2:] in LOST]
    others = [one for one in got if one["case"][-2:] not in LOST]
    a, b = sum(bool(one["cut"]) for one in lost), sum(bool(one["cut"]) for one in others)
    says = "THE EAR'S CUT" if len(lost) == 3 and a >= 2 and b <= 2 else "BEHIND THE EAR" if len(lost) == 3 and (a <= 1 or a * len(others) <= b * len(lost)) else "NOT TOLD APART"
    print(f"\ncut among 02, 07, 08: {a} of {len(lost)}; among the others: {b} of {len(others)}. {says}")
    return got, says


def test():
    clock = 1_798_000_000_000
    with tempfile.TemporaryDirectory() as run:
        said, bus = [], []
        tell_ = lambda at, topic, body: bus.append({"at": clock + at, "t": topic, "b": body})

        def line(name, start, over, words):
            tell_(start + 100, "hearing/line", {"line": name, "start_us": (clock + start) * 1000, "words": words})
            tell_(over, "hearing/turn", {"line": name, "state": "ended", "since_us": 1})
            tell_(over + 300, "hearing/line", {"line": name, "start_us": (clock + start) * 1000, "words": words, "final": True})

        def call(n):
            t = n * 60_000
            said.append({"id": f"many-{n:02}", "said": [{"from": clock + t, "to": clock + t + 3_000, "words": "Hey Lamp, how far away is the moon?"}]})
            return t
        t = call(1)
        line("whole", t - 2_000, t + 4_000, "we said hey lamp how far away is the moon")
        tell_(t + 500, "name/heard", {"score": 0.95, "ago_ms": 300})
        t = call(2)
        line("a", t - 1_000, t + 1_100, "and then hey lamp")
        line("b", t + 1_150, t + 4_000, "how far away is the moon")
        t = call(7)
        line("c", t - 3_000, t - 80, "we went on Tuesday")
        line("d", t - 40, t + 4_000, "helen how far away is the moon")
        t = call(8)
        line("e", t - 2_000, t + 200, "we went there")
        line("f", t + 600, t + 4_000, "hey lamp how far away is the moon")
        with open(run + "/cases.jsonl", "w") as rows, open(run + "/bus.jsonl", "w") as told:
            rows.writelines(json.dumps(one) + "\n" for one in said)
            told.writelines(json.dumps(one) + "\n" for one in sorted(bus, key=lambda one: one["at"]))
        got, says = tell(run)
        assert [one["cut"] for one in got] == ["", "IN", "FRONT", ""], [one["cut"] for one in got]
        assert [row["front"] for row in got[2]["rows"]] == [240, 40] and got[0]["name"] == 0.95 and len(got[1]["rows"]) == 2 and says == "THE EAR'S CUT"
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    else:
        for folder in sys.argv[1:]:
            tell(os.path.expanduser(folder.rstrip("/")))
