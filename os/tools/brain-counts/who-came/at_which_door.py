#!/usr/bin/env python3
"""Somebody comes to the lamp: how soon does it say hello, and if it doesn't, at which door did the hello end? (row 4, #13331, 31 December)

    python3 -B at_which_door.py --came 11:17:58=walk-1 --came 11:20:02=walk-2 DAY.jsonl... [--saying VOICE_SAYING.jsonl]
    python3 -B at_which_door.py --sheet CAME.csv DAY.jsonl...      # rows `HH:MM:SS[.m],name`; a name that begins with "nobody" wants no hello
    python3 -B at_which_door.py --test

No model, no word printed. `DAY` is the lamp's day record (`stream`, `talker`, `act`), plain, `.gz` or `.xz`; `--saying` is `voice/saying` from the bus, for the moment the voice begins. When each came is told by whoever
played the film or sat down, never by the lamp: whom it missed is the point. Each is followed for a minute (`--within`), or till the next comes.

| door | how it's read |
|---|---|
| not seen | no look says `who: came`, and no face has a visit that began then |
| seen, no thought | no thought of its own was asked behind that |
| no hello wished | thoughts, and no talk wished by them that greets |
| held: WHY | the mind let the wish go, by its own word (`others_are_talking`, `nobody_it_is_for`, …), the first one: that's the one that cost the time |
| lost at the voice | the mind said it, and the voice never began (only with `--saying`) |
| hello | said: seconds from their coming till the voice begins, else till it was over, marked `~` |

What it said of its own without a greeting in the wish stands as "to read": a script doesn't judge it. A hello is known by a word of greeting in the wish, English and Vietnamese; in another language it's "to read".
**Bar, row 4:** 9 of 10 within 5 s, none twice, none to nobody. *It can't show* whether somebody seen was the one who came, or somebody else in the room."""
import argparse
import base64
import collections
import gzip
import json
import lzma
import re
import sys
import tempfile
import pathlib
import time

GREETS = re.compile(r"\b(hello|hi|hey|greet\w*|welcome|good (?:morning|afternoon|evening)|chào)\b", re.I)
CAME = re.compile(r"^who:\s*came\b", re.M | re.I)
OWN, SOON_S = ("clock", "face", "change"), 5


def lines(path):
    """By how the file begins and not by its name: the lamp's day record is packed though it's called `.jsonl`."""
    with open(path, "rb") as file:
        head = file.read(6)
    opened = gzip.open if head[:2] == b"\x1f\x8b" else lzma.open if head == b"\xfd7zXZ\x00" else open
    with opened(path, "rt", encoding="utf-8", errors="replace") as file:
        for line in file:
            try:
                yield json.loads(line)
            except ValueError:
                continue


def clock(ms):
    return time.strftime("%H:%M:%S", time.localtime(ms / 1000))


def read(days, saying):
    got = collections.defaultdict(list)
    for path in days:
        for row in lines(path):
            at, facts, words, id = row.get("at_ms"), row.get("facts") or {}, row.get("words") or {}, str(row.get("id"))
            if at is None:
                continue
            got["rows"].append(at)
            what = (row.get("by"), row.get("what"))
            if what == ("stream", "answered"):
                text = str(words.get("text") or "")
                if CAME.search(text):
                    got["seen"].append(at)
                got["wishes"].append((id, any(GREETS.search(line) for line in text.split("\n") if line.startswith("- "))))
            elif what == ("stream", "asked") and facts.get("cause") in OWN:
                got["thoughts"].append(at)
            elif what == ("act", "turn") and facts.get("kind") == "talk" and facts.get("from") == "thought":
                got["talks"].append((at, str(facts.get("cause"))))
            elif what == ("talker", "ended") and facts.get("cause") == "moment":
                got["ends"].append((at, id, str(facts.get("cause_id")), facts.get("said") is True, facts.get("quiet")))
            world = words.get("world")
            if isinstance(world, str):
                try:
                    world = json.loads(world)
                except ValueError:
                    world = None
            for one in (world or {}).get("people") or [] if isinstance(world, dict) else []:
                if isinstance(one.get("here_s"), (int, float)) and (one.get("visit") or {}).get("id"):
                    got["faces"].append((at - one["here_s"] * 1000, at))
    began = {}
    for row in lines(saying) if saying else []:
        head, body = row.get("header") or {}, row.get("payload_b64")
        if isinstance(head, str):
            head = json.loads(head)
        body = json.loads(base64.b64decode(body)) if body else row.get("body") or row
        at = head.get("at_unix_ms") or row.get("at_ms")
        if at and body.get("of"):
            began[body["of"]] = min(at, began.get(body["of"], at))
    return got, began


def one(got, began, came, till, voice):
    inside = lambda at: came <= at < till
    # A face's stay is told in whole seconds.
    seen = [at for at in got["seen"] if inside(at)] + [told for since, told in got["faces"] if came - 1500 <= since < till and inside(told)]
    greets = {id: greets for id, greets in got["wishes"]}
    ends = sorted(end for end in got["ends"] if inside(end[0]))
    step = lambda ask: next((id for id in (re.sub(r"(-again-\d+)+$", "", ask).rsplit("-", 1)[0], ask) if id in greets), None)
    hellos, others, held, lost = [], 0, [], 0
    for at, id, ask, said, quiet in ends:
        hello = greets.get(step(ask), False)
        if said and voice:
            starts = [when for of, when in began.items() if of.startswith(id + "-s")]
            if not starts:
                lost += hello
                continue
            at = min(starts)
        if said and hello:
            hellos.append((at - came) / 1000)
        elif said:
            others += 1
        elif hello:
            held.append(quiet or "no word why")
    wished = [at for at, cause in got["talks"] if inside(at) and greets.get(cause)]
    first = min(seen, default=None)
    if hellos:
        door = "hello"
    elif held:
        door = "held: " + held[0]
    elif lost:
        door = "lost at the voice"
    elif wished:
        door = "wished, and no end in the record"
    elif first is None:
        door = "not seen"
    elif not any(first <= at < till for at in got["thoughts"]):
        door = "seen, no thought"
    else:
        door = "no hello wished"
    after = lambda at: None if at is None else round((at - came) / 1000, 1)
    return {"door": door, "seen_s": after(first), "wished_s": after(min(wished, default=None)), "hello_s": round(min(hellos), 1) if hellos else None, "hellos": len(hellos), "held": len(held), "to_read": others}


def run(days, saying, comings, within_s):
    got, began = read(days, saying)
    if not got["thoughts"]:
        sys.exit("no thought in the record: the wrong file, or one that can't be read")
    day = time.strftime("%Y-%m-%d ", time.localtime(got["thoughts"][0] / 1000))
    at = lambda text: time.mktime(time.strptime(day + text.split(".")[0], "%Y-%m-%d %H:%M:%S")) * 1000 + float("0." + (text.split(".") + ["0"])[1]) * 1000
    comings = sorted((at(clocked), name) for clocked, name in comings)
    out, spans = [], (min(got["rows"]), max(got["rows"]))
    for n, (came, name) in enumerate(comings):
        till = min([came + within_s * 1000] + [next_at for next_at, _ in comings[n + 1 : n + 2]])
        row = {"name": name, "came": clock(came), **one(got, began, came, till, bool(saying))}
        if not spans[0] <= came <= spans[1]:
            row["door"] = "NOT IN THE RECORD"
        out.append(row)
    return out


def show(rows, voice):
    s = lambda x: "–" if x is None else f"{x}"
    print("| who | came | seen, s | hello wished, s | hello, s | how it ended | to read |\n|---|---|---:|---:|---:|---|---:|")
    for r in rows:
        late = "" if voice or r["hello_s"] is None else "~"
        print(f"| {r['name']} | {r['came']} | {s(r['seen_s'])} | {s(r['wished_s'])} | {late}{s(r['hello_s'])} | {r['door']}{', ' + str(r['hellos']) + ' TIMES' if r['hellos'] > 1 else ''} | {r['to_read'] or ''} |")
    rows = [r for r in rows if r["door"] != "NOT IN THE RECORD"]
    wanted, nobody = [r for r in rows if not r["name"].startswith("nobody")], [r for r in rows if r["name"].startswith("nobody")]
    soon = sum(r["hello_s"] is not None and r["hello_s"] <= SOON_S for r in wanted)
    twice, wrong = sum(r["hellos"] > 1 for r in rows), sum(r["hellos"] > 0 for r in nobody)
    print(f"\nhello {sum(r['hellos'] > 0 for r in wanted)} of {len(wanted)}, within {SOON_S} s {soon} of {len(wanted)}; twice {twice}; to nobody {wrong} of {len(nobody)}")
    for door, n in collections.Counter(r["door"] for r in wanted if not r["hellos"]).most_common():
        print(f"  {n} ended: {door}")
    if len(wanted) < 10:
        print("fewer than ten came: no verdict")
    else:
        print("HELD" if soon * 10 >= 9 * len(wanted) and not twice and not wrong else "MISSED")


def test():
    base = int(time.mktime(time.strptime("2026-12-31 11:00:00", "%Y-%m-%d %H:%M:%S")) * 1000)
    row = lambda s, by, what, id, facts, **words: {"at_ms": base + int(s * 1000), "by": by, "what": what, "id": id, "facts": facts, "words": words}
    rows, saying, n = [], [], 0

    def coming(at, seen=True, thought=True, wish="- talk: say hello", said=(None,), voice=True):
        nonlocal n
        n += 1
        id = f"b-{n}-4"
        if seen:
            rows.append(row(at + 1, "stream", "answered", "x-look", {"ended": "whole"}, text="changed: yes\nwho: came, somebody"))
        if thought:
            rows.append(row(at + 1.2, "stream", "asked", id, {"cause": "clock"}))
            rows.append(row(at + 2, "stream", "answered", id, {}, text="actions:\n" + wish + "\nthought: hi there"))
        for turn, quiet in enumerate(said if thought and wish.startswith("- talk") else ()):
            ask = id + "-1" + (f"-again-{turn}" if turn else "")
            rows.append(row(at + 2 + turn * 9, "act", "turn", "t", {"kind": "talk", "from": "thought", "cause": id}))
            rows.append(row(at + 4 + turn * 9, "talker", "ended", f"d-{n}-{turn}", {"cause": "moment", "cause_id": ask, "said": quiet is None, "quiet": quiet}))
            if quiet is None and voice:
                saying.extend({"header": {"at_unix_ms": base + int((at + 3 + turn * 9 + late) * 1000)}, "payload_b64": base64.b64encode(json.dumps({"of": f"d-{n}-{turn}-s1"}).encode()).decode()} for late in (0, 1))

    others = "others_are_talking"
    rows.append(row(90, "act", "light", "l", {}))
    coming(100)
    coming(200, seen=False, thought=False)
    coming(300, thought=False)
    coming(400, wish="- light: warm")
    coming(500, said=(others, "the_talks"))
    coming(600, voice=False)
    coming(700, said=(others, None))
    coming(800, wish="- talk: say that it's late")
    coming(900, said=(None, None))
    coming(1000, seen=False, said=("nobody_it_is_for",))
    rows.append(row(1103, "stream", "facts", "f", {}, world=json.dumps({"people": [{"here_s": 2, "visit": {"id": "v"}}]})))
    wanted = [("hello", 3.0, 1.0), ("not seen", None, None), ("seen, no thought", None, 1.0), ("no hello wished", None, 1.0), ("held: " + others, None, 1.0), ("lost at the voice", None, 1.0),
              ("hello", 12.0, 1.0), ("no hello wished", None, 1.0), ("hello", 3.0, 1.0), ("held: nobody_it_is_for", None, None), ("seen, no thought", None, 3.0), ("NOT IN THE RECORD", None, None)]
    comings = [(clock(base + s * 1000), f"c{s}") for s in range(100, 1101, 100)] + [("15:00:00", "late")]
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder)
        text = "\n".join(map(json.dumps, rows)).encode()
        for name, packed in (("a.jsonl", text), ("b.jsonl", gzip.compress(text)), ("c.xz", lzma.compress(text))):
            (folder / name).write_bytes(packed)
            (folder / "saying").write_text("\n".join(map(json.dumps, saying)))
            got = run([folder / name], folder / "saying", comings, 60)
            assert [(r["door"], r["hello_s"], r["seen_s"]) for r in got] == wanted, [(r["name"], r["door"], r["hello_s"], r["seen_s"]) for r in got]
            assert [r["hellos"] for r in got][8] == 2 and got[7]["to_read"] == 1, got
        # Without the bus: till it was over, and what the voice lost can't be told.
        got = run([folder / "a.jsonl"], None, comings, 60)
        assert (got[0]["hello_s"], got[5]["door"]) == (4.0, "hello"), got
        # The next one's coming ends the last one's minute.
        got = run([folder / "a.jsonl"], None, [(clock(base + 700000), "a"), (clock(base + 705000), "b")], 60)
        assert [r["door"] for r in got] == ["held: " + others, "hello"], got
        (folder / "empty").write_text("")
        try:
            run([folder / "empty"], None, comings, 60)
        except SystemExit:
            pass
        else:
            raise AssertionError("an empty record is no count")
    print("ok")


def main():
    say = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    say.add_argument("days", nargs="*")
    say.add_argument("--came", action="append", default=[])
    say.add_argument("--sheet")
    say.add_argument("--saying")
    say.add_argument("--within", type=float, default=60)
    say.add_argument("--test", action="store_true")
    args = say.parse_args()
    if args.test:
        return test()
    comings = [tuple(one.split("=", 1)) for one in args.came]
    if args.sheet:
        comings += [tuple(part.strip() for part in line.split(",")[:2]) for line in open(args.sheet, encoding="utf-8") if re.match(r"\s*\d", line)]
    if not comings or not args.days:
        say.error("who came when, and a day's record")
    show(run(args.days, args.saying, comings, args.within), bool(args.saying))


if __name__ == "__main__":
    main()
