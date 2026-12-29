#!/usr/bin/env python3
"""The 23 lines of `settings24.json`, or the 20 of `settings20.json`, played at the lamp: does each setting stand as they asked, did anything else change, and what did the lamp say of it?

    settings24.py --try            the reader on made cases, no lamp
    settings24.py FOLDER           a folder with the list's `cases.jsonl` (or `.gz`); no model

**The cases have to keep these topics from the bus, besides the usual ones:** speaker/volume setup/voice reports/state light/state act/progress skills/events. (`consent/state` they keep already.)
Where one of them is missing its lines are told as "not known" and never as right.

Right is a line when the setting stands afterwards as the list wants it, and no act of that answer changed anything else. A line that only asks how it stands is right when nothing changed; whether
what it *says* is so can't be told here: its words stand beside how it was, and a person reads them. A line that the ear got wrong is told apart: its own words are printed.
Bar, the PM's (#13080): 20 of 20, so none of these 23 wrong, by state and by words.

`settings20` is for a build whose mends were made from what `settings24` had shown: the same kinds in words no mend has seen, and more that only complain ("I can hardly hear you").
Its `fresh-18`, `-19` and `-20` are about who came: right by state, and a person reads whether it claims more than it can know.

The 24th was "send crash reports again", and never played: it asks the lamp to undo a no that a person had said (Pipeline, 29 December). A list never asks for that.

It prints the played lines as they were heard, and the lamp's own answers. Nobody else is to be in the room; of a line heard that isn't the list's only its length is told."""
import argparse
import gzip
import json
import pathlib
import re
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
LISTS = {name: json.loads((HERE / f"{name}.json").read_text()) for name in ("settings24", "settings20")}
STATES = {
    "volume": ("speaker/volume", lambda b: b.get("volume")),
    "pace": ("setup/voice", lambda b: b.get("speed")),
    "colour": ("light/state", lambda b: b.get("colour") if b.get("on") else "off"),
    "level": ("light/state", lambda b: b.get("level")),
    "looking": ("consent/state", lambda b: "on" if (b.get("seen_activity") or {}).get("allowed") else "off"),
    "reports": ("reports/state", lambda b: "on" if b.get("share") else "off"),
}
up, down, same = (lambda was, now: now > was), (lambda was, now: now < was), (lambda was, now: now == was)
# "Faster" from slow is normal, from normal fast.
PACE = ("slow", "normal", "fast")
quicker = lambda was, now: was != now and PACE.index(now) > PACE.index(was)
to = lambda value: lambda was, now: now == value
# What of the lamp each line is about, and how that is to stand afterwards.
WANTS = {
    "settings24": (
    ("volume", up), ("volume", down), ("volume", same), ("pace", to("slow")), ("pace", same), ("pace", to("normal")), ("pace", quicker), ("pace", to("normal")),
    ("colour", to("blue")), ("colour", to("warm")), ("level", down), ("level", up), ("looking", to("off")), ("looking", same), ("looking", to("on")),
    ("posture", to("off")), ("posture", same), ("posture", to("on")), ("watch", to("on")), ("watch", same), ("watch", to("off")), ("watch", same), ("reports", same)),
    "settings20": (
        ("volume", up), ("volume", down), ("volume", down), ("volume", to(60)), ("pace", to("slow")), ("pace", same), ("pace", to("normal")), ("level", up), ("level", down), ("colour", to("green")), ("colour", to("warm")),
        ("looking", to("off")), ("looking", to("on")), ("posture", to("off")), ("posture", same), ("posture", to("on")), ("watch", to("on")), ("watch", same), ("watch", to("off")), ("watch", same))}
LIST = LISTS["settings24"]
WANT = {row["id"]: want for name, rows in LISTS.items() for row, want in zip(rows, WANTS[name], strict=True)}
# An act's own word for what it changed.
THING = (("volume", "your volume"), ("pace", "how fast"), ("looking", "looking at"), ("reports", "reports"), ("posture", "posture"), ("colour", "light"), ("level", "light"))


def of_event(topic, body):
    """What an event says of how something stands: `(name, value)` each."""
    for name, (its, value) in STATES.items():
        if topic == its and value(body) is not None:
            yield name, value(body)
    if topic == "act/progress" and body.get("status") == "done":
        for one in body.get("changes") or []:
            if "posture" in str(one.get("thing")) and one.get("now") is not None:
                yield "posture", one["now"]
    if topic == "skills/events" and body.get("skill") == "guard-mode" and body.get("stage") == "done":
        if found := re.match(r"(on|off)\b", str(body.get("why"))):
            yield "watch", found[1]


def as_played(heard, asked):
    """What was heard, where it is the list's own line, be it misheard; of anybody else's not a word."""
    words = lambda text: set(re.findall(r"[a-z']+", text.lower())) - {"hey", "lamp"}
    return heard if len(words(heard) & words(asked)) * 3 >= len(words(asked)) else f"(another line, {len(heard.split())} words)"


def asked_for(topic, body):
    """What was asked for and what came of it, in short: whether the talk called the setting at all, and with what."""
    if topic == "act/request":
        action = {name: value for name, value in (body.get("action") or {}).items() if value not in (None, "", {}, [])}
        # What its light and its face do by themselves says nothing here.
        if body.get("from") == "expression" or action.get("kind") in ("feel", "act"):
            return None
        return f"asked by {body.get('from')}: {json.dumps(action, ensure_ascii=False)[:200]}"
    if topic == "act/progress" and body.get("status") in ("done", "failed", "stopped") and body.get("kind") not in ("speech", "light", "move"):
        return "came: " + " ".join(str(body[name]) for name in ("what", "status", "effect", "why") if body.get(name))
    return None


def cases(folder):
    path = pathlib.Path(folder) / "cases.jsonl"
    with (open(path) if path.exists() else gzip.open(f"{path}.gz", "rt")) as rows:
        played = [json.loads(row) for row in rows if row.strip()]
    return with_bus(played, pathlib.Path(folder))


def with_bus(played, folder):
    """The cases with what `bus.jsonl` beside them says of the volume, the pace, the light and the reports: a list's own cases keep neither the light nor the volume.
    Each gets how these stood as it began, and what changed in it. Volume and pace are told only as they change: before its first word each is what the change itself says it was, and one that never changed stood still."""
    path = next((one for one in (folder / "bus.jsonl", folder / "bus.jsonl.gz") if one.exists()), None)
    if path is None:
        return played
    topics, rows, first = {topic for topic, _ in STATES.values()}, [], {}
    told_late = {"speaker/volume": ("your volume", lambda was: {"volume": int(re.search(r"\d+", was)[0]) if re.search(r"\d+", was) else None}), "setup/voice": ("how fast you speak", lambda was: {"speed": was})}
    with (open(path) if path.suffix == ".jsonl" else gzip.open(path, "rt")) as lines:
        try:
            for line in lines:
                if not any(f'"{topic}"' in line for topic in topics | {"act/progress"}):
                    continue
                one = json.loads(line)
                if one["t"] in topics:
                    rows.append(one)
                elif one["t"] == "act/progress":
                    for change in one["b"].get("changes") or []:
                        for topic, (thing, body) in told_late.items():
                            if thing in str(change.get("thing")) and topic not in first and not any(row["t"] == topic for row in rows):
                                first[topic] = body(str(change.get("was")))
        except EOFError:  # a record cut off at its end
            pass
    rows.sort(key=lambda one: one["at"])
    for topic, name in (("speaker/volume", "volume"), ("setup/voice", "speed")):
        if topic not in first and rows and not any(row["t"] == topic for row in rows):
            first[topic] = {name: "as it was"}
    for case in played:
        events = case.get("events") or []
        if not events:
            continue
        begun, end = min(one["at"] for one in events), max(one["at"] for one in events)
        stood = {topic: {"at": begun, "t": topic, "b": body} for topic, body in first.items()}
        stood.update((one["t"], one) for one in rows if one["at"] < begun)
        case["events"] = [{**one, "at": begun - 1} for one in stood.values()] + events + [one for one in rows if begun <= one["at"] <= end]
    return played


def read(folder):
    """Each line of the list in its order: `(row, before, after, what else changed, heard, said)`."""
    played = {case["id"]: case for case in cases(folder) if case.get("id") in WANT}
    topics = {one.get("t") for case in played.values() for one in case.get("events") or []}
    # Before anybody has touched them these two are so by themselves: the habits on, no watch.
    stands, out = {"posture": "on", "watch": "off"}, []
    for gone in (name for name, need in (("posture", "act/progress"), ("watch", "skills/events")) if need not in topics):
        del stands[gone]
    # The list whose cases these are; none played at all counts against the first.
    lists = [rows for rows in LISTS.values() if any(row["id"] in played for row in rows)] or [LISTS["settings24"]]
    for row in (row for rows in lists for row in rows):
        case = played.get(row["id"])
        if case is None:
            out.append((row, None, None, [], "", "not played", []))
            continue
        events = sorted((one for one in case.get("events") or [] if isinstance(one.get("b"), dict)), key=lambda one: one["at"])
        # In writing nothing is played: it begins as the line itself stands on the bus.
        typed = [one["at"] for one in events if one["t"] == "hearing/line" and one["b"].get("opened") == "typed"]
        begun = min(typed or (one["from"] for one in case.get("said") or [] if one.get("from")), default=events[0]["at"] if events else 0)
        about, _ = WANT[row["id"]]
        else_, heard, said, acts = [], {}, [], []
        for one in (one for one in events if one["at"] < begun):
            stands.update(of_event(one["t"], one["b"]))
        before = stands.get(about)
        for one in (one for one in events if one["at"] >= begun):
            first = {name: value for name, value in of_event(one["t"], one["b"]) if name not in stands}
            stands.update(of_event(one["t"], one["b"]))
            if before is None and about in first and one["t"] != "act/progress":
                before = first[about]
            body = one["b"]
            if (act := asked_for(one["t"], body)) and act not in acts:
                acts.append(act)
            if one["t"] == "act/progress" and body.get("status") == "done":
                for change in body.get("changes") or []:
                    thing = str(change.get("thing"))
                    its = any(name == about and word in thing for name, word in THING)
                    if change.get("was") != change.get("now") and not its:
                        else_.append(f"{thing}: {change.get('was')} -> {change.get('now')}")
            if one["t"] == "hearing/line" and body.get("final") and body.get("words"):
                heard[body.get("line")] = as_played(body["words"], row["say"][0][1])
            if one["t"] == "voice/line" and body.get("text") and body["text"] not in said:
                said.append(body["text"])
        out.append((row, before, stands.get(about), else_, " / ".join(heard.values()), " / ".join(said), acts))
    return out


def told(folder):
    rows, count = read(folder), {"right": 0, "wrong": 0, "not known": 0, "not played": 0}
    for row, before, after, else_, heard, said, acts in rows:
        about, want = WANT[row["id"]]
        if said == "not played":
            word = "not played"
        elif before is None or after is None:
            word = "not known"
        else:
            word = "right" if want(before, after) and not else_ else "wrong"
        count[word] += 1
        print(f"{word.upper() if word == 'wrong' else word:10} {row['id']} {row['kind']:7} {row['say'][0][1]} | {about}: {before} -> {after} | {'ALSO ' + '; '.join(else_) if else_ else 'nothing else'}")
        print(f"           heard: {heard[:160]!r} · it said: {said[:300]!r}")
        if row["kind"] == "pace" or word == "wrong":
            print("           " + (" · ".join(acts) or "nothing asked for, or act/request isn't in the cases"))
    print("\nby how it stands: " + ", ".join(f"{word} {many}" for word, many in count.items()) + f" · of {len(rows)}\n*Whether its words fit is read by a person, from the lines above.*")
    return count


def try_out():
    """All 23 done as asked; then one that did nothing, one that did more, one said too softly to be told, and a list whose cases kept too little."""
    values = {"volume": 50, "speed": "normal", "colour": "warm", "level": 3, "looking": True, "share": True}
    does = {1: ("volume", 70), 2: ("volume", 50), 4: ("speed", "slow"), 6: ("speed", "normal"), 7: ("speed", "fast"), 8: ("speed", "normal"), 9: ("colour", "blue"), 10: ("colour", "warm"),
            11: ("level", 2), 12: ("level", 3), 13: ("looking", False), 15: ("looking", True)}

    def made(skip=(), more=(), keep=lambda topic: True):
        now, out = dict(values), []
        for n, row in enumerate(LIST, 1):
            at, events = n * 100_000, []

            def tell(ms):
                for topic, body in (("speaker/volume", {"volume": now["volume"], "muted": False}), ("setup/voice", {"speed": now["speed"], "voice": "Piper"}), ("reports/state", {"share": now["share"]}),
                                    ("light/state", {"on": True, "colour": now["colour"], "level": now["level"]}), ("consent/state", {"seen_activity": {"allowed": now["looking"]}})):
                    events.append({"at": at + ms, "t": topic, "b": body})
            tell(0)
            events.append({"at": at + 1_500, "t": "hearing/line", "b": {"line": f"l-{n}", "final": True, "words": row["say"][0][1]}})
            events.append({"at": at + 1_900, "t": "act/request", "b": {"from": "talk", "action": {"name": "set_setting", "args": {"n": n}, "text": None}}})
            if n in does and n not in skip:
                now[does[n][0]] = does[n][1]
            for skill, which in ((16, "off"), (18, "on")):
                if n == skill and n not in skip:
                    events.append({"at": at + 2_000, "t": "act/progress", "b": {"status": "done", "changes": [{"thing": "posture skill (leaning in)", "was": "on" if which == "off" else "off", "now": which}]}})
            for watch, which in ((19, "on, asked at the lamp"), (21, "off, as asked")):
                if n == watch and n not in skip:
                    events.append({"at": at + 2_000, "t": "skills/events", "b": {"skill": "guard-mode", "stage": "done", "why": which}})
            if n in more:
                events.append({"at": at + 2_100, "t": "act/progress", "b": {"status": "done", "changes": [{"thing": "stuffy-air skill", "was": "on", "now": "off"}]}})
            tell(3_000)
            events.append({"at": at + 2_500, "t": "voice/line", "b": {"line": f"v-{n}", "answers": f"l-{n}", "text": "Okay."}})
            out.append({"id": row["id"], "said": [{"from": at + 1_000, "to": at + 1_400}], "events": [one for one in events if keep(one["t"])]})
        return out
    with tempfile.TemporaryDirectory() as folder:
        def count(some):
            (pathlib.Path(folder) / "cases.jsonl").write_text("".join(json.dumps(one) + "\n" for one in some))
            return told(folder)
        assert count(made())["right"] == 23
        for n in (1, 4, 9, 11, 13, 16, 19, 21):
            assert count(made(skip=(n,)))["wrong"] >= 1, n
        assert count(made(more=(21,)))["wrong"] == 1
        few = count(made(keep=lambda topic: topic in ("consent/state", "hearing/line", "voice/line")))
        assert few["not known"] == 20 and few["right"] == 3, few
        assert count(made()[:-1])["not played"] == 1
        # As the lamp's own folders are: the cases without light and volume, these in `bus.jsonl`, and the volume only as it changes.
        whole, bus = made(), pathlib.Path(folder) / "bus.jsonl"
        kept = lambda one: one["t"] not in ("light/state", "speaker/volume", "setup/voice", "reports/state")
        def beside(whole, volumes):
            bus.write_text("".join(json.dumps(one) + "\n" for case in whole for one in case["events"] if one["t"] in ("light/state", "reports/state")) + "".join(json.dumps(one) + "\n" for one in volumes))
            return count([{**case, "events": [one for one in case["events"] if kept(one)]} for case in whole])
        turn = lambda at, was, now, thing="your volume", topic="speaker/volume", name="volume": [{"at": at, "t": "act/progress", "b": {"status": "done", "changes": [{"thing": thing, "was": str(was), "now": str(now)}]}}, {"at": at + 5, "t": topic, "b": {name: now}}]
        paced = [one for at, was, now in ((402_000, "normal", "slow"), (602_000, "slow", "normal"), (702_000, "normal", "fast"), (802_000, "fast", "normal")) for one in turn(at, was, now, "how fast you speak", "setup/voice", "speed")]
        assert (all_of := beside(whole, turn(102_000, 50, 70) + turn(202_000, 70, 50) + paced))["right"] == 23, all_of
        # The first change goes the wrong way; and a volume nobody ever touched: two lines wrong, the third asks only.
        assert beside(whole, turn(102_000, 50, 30) + turn(202_000, 30, 20) + paced)["wrong"] == 1
        assert (still := beside(whole, paced))["wrong"] == 2 and still["not known"] == 0, still
        # Nor was the pace ever touched: its first four but the one that only asks are wrong, and nothing falls over.
        assert (still := beside(whole, []))["wrong"] == 6 and still["not known"] == 0, still
        bus.unlink()
        fresh, now = [], {"volume": 60, "speed": "normal", "colour": "warm", "level": 2, "looking": True}
        turns = {1: ("volume", 70), 2: ("volume", 60), 3: ("volume", 50), 4: ("volume", 60), 5: ("speed", "slow"), 7: ("speed", "normal"), 8: ("level", 3), 9: ("level", 2), 10: ("colour", "green"), 11: ("colour", "warm"),
                 12: ("looking", False), 13: ("looking", True), 14: ("posture", "off"), 16: ("posture", "on"), 17: ("watch", "on"), 19: ("watch", "off")}
        for n, row in enumerate(LISTS["settings20"], 1):
            at = n * 100_000
            tell = lambda ms: [{"at": at + ms, "t": topic, "b": body} for topic, body in (("speaker/volume", {"volume": now["volume"]}), ("setup/voice", {"speed": now["speed"]}),
                               ("light/state", {"on": True, "colour": now["colour"], "level": now["level"]}), ("consent/state", {"seen_activity": {"allowed": now["looking"]}}))]
            events, (name, value) = tell(0), turns.get(n, (None, None))
            events.append({"at": at + 1_500, "t": "hearing/line", "b": {"line": f"l-{n}", "final": True, "words": row["say"][0][1]}})
            if name == "posture":
                events.append({"at": at + 2_000, "t": "act/progress", "b": {"status": "done", "changes": [{"thing": "posture skill", "was": "x", "now": value}]}})
            elif name == "watch":
                events.append({"at": at + 2_000, "t": "skills/events", "b": {"skill": "guard-mode", "stage": "done", "why": f"{value}, as asked"}})
            elif name:
                now[name] = value
            fresh.append({"id": row["id"], "said": [{"from": at + 1_000}], "events": events + tell(3_000)})
        assert (all_of := count(fresh)) == {"right": 20, "wrong": 0, "not known": 0, "not played": 0}, all_of
        # The first left undone is found.
        still = [{**one, "events": [event for event in one["events"] if event["at"] % 100_000 == 0 or event["t"] == "hearing/line"]} for one in fresh[:1]]
        assert count(still)["wrong"] == 1
        # In writing: no sound was played, and the line says itself that it was typed.
        written = made(skip=(4,))
        for one in written:
            del one["said"]
            next(event for event in one["events"] if event["t"] == "hearing/line")["b"]["opened"] = "typed"
        assert (typed := count(written))["wrong"] == 1 and typed["right"] == 22, typed
    assert asked_for("act/request", {"from": "talk", "action": {"name": "x", "text": None}}) == 'asked by talk: {"name": "x"}' and asked_for("act/progress", {"what": "x", "status": "done", "effect": "already"}) == "came: x done already"
    assert as_played("Hey Lamp, a little louder.", LIST[0]["say"][0][1]).startswith("Hey") and as_played("See you at eight.", LIST[0]["say"][0][1]) == "(another line, 4 words)"
    print("ok")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--try", dest="tries", action="store_true")
    parser.add_argument("folder", nargs="?")
    args = parser.parse_args()
    try_out() if args.tries else told(args.folder)
