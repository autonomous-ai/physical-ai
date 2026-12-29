#!/usr/bin/env python3
"""How restless is the lamp for somebody at the next desk? What could be seen and heard of it in an hour, and who asked for it. From the bus of one day; no model is asked, nothing is written.

    python3 -B -I restless.py --from 10:00 [--to 18:17] [--at 13:55] [--day YYYY-MM-DD] FILE_OR_FOLDER...
    python3 -B -I restless.py --test

FILE: `bus.jsonl`, {"t", "at", "b"} a line, packed or not, or a folder of them. Topics: `act/request`, `act/progress`, `attention/focus`, `light/show`, `speaker/played`, `thought/step`, `world/state`, `mind/decision`, `call/verdict`.
It prints counts, seconds and times of day, and the names of the lamp's own acts: no word, no id, and an act that isn't in this repository is only counted.

- **Seen or heard** is what began: a move, a light, a line, by `act/progress`. What was let go before it began isn't counted.
- **Who asked:** *a person,* where the ask names their line, touch or tap · *its answer,* a move or light it marks in its own words to somebody · else the program that asked by itself
  (`from` of `act/request`), or the body's own reflex.
- **Its look up at a call** (`move.called`, a light named so) goes by the line that called: *a call,* where that line was for the lamp when it was over, *a call that was none* else. The first is asked for,
  the second isn't. A sound that stood as a call to the end without anybody having called is in the first, as nothing here can tell it.
- **Unasked** is all but *a person*, *its answer* and *a call*. A minute is *still* when nothing unasked began in it and nothing unasked went on. It breathes and drifts all the same, by design never still
  for over 6 s: that has no ask, isn't in this record, and isn't counted here.
- **Where people were** (`world/state`): *with it*, a talk is open or somebody near is in view (a tenth of the picture tall) · *in the room*, no more than a face across it, or
  the world says that somebody is here · *words heard, nobody known here*, in the last 2 min: the ear makes some out of an empty room's noise · *nobody*. It was decided on 28 December that alone it is a cat on a windowsill and with somebody there stays as it is; the middle one has no word yet.
- **The head's turns to somebody** are `attention/focus` going from one face, or nobody, to another face. *To and fro* is back at the one before within 5 s.

**Bars, written before any run.** They are my first guess at a calm colleague, and somebody who sat beside it has the last word. For each hour in which people were there:
- unasked moves at most 20, and never more than 3 in one minute · unasked lights at most 12 · lines nobody asked for at most 4
- 3 of 4 minutes still · of the head's turns at most 1 in 10 to and fro"""
import argparse, bisect, collections, contextlib, datetime, gzip, io, json, os, pathlib, re, sys  # noqa: E401

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("act/request", "act/progress", "mind/decision", "call/verdict", "attention/focus", "light/show", "speaker/played", "thought/step", "world/state")
TOPIC, AT = re.compile(r'"t"\s*:\s*"([^"]+)"'), re.compile(r'"at"\s*:\s*(\d+)')
CALL, NO_CALL = "a call", "a call that was none"
WORDS = "words heard, nobody known here"
PERSON, ANSWER, LINE = "a person", "its answer", "a person's line"
KINDS = {"move": "moves", "light": "lights", "speech": "lines"}
BARS = {"moves": 20, "lights": 12, "lines": 4}
REPO = pathlib.Path(__file__).resolve().parents[4]
MINUTE = 60_000
PARTS = set("nothing line step remark talk skill due word name moment owed answer reply speech say said act call mind thought task job news timer reminder schedule greeting arrival begun voice typed own".split())


STATE = {"open": re.compile(r'"conversation_open"\s*:\s*true'), "near": re.compile(r'"near"\s*:\s*true'), "seen": re.compile(r'"people_in_view"\s*:\s*[1-9]'),
         "someone": re.compile(r'"here"\s*:\s*\{[^{}]*"someone"\s*:\s*true')}
STAND = re.compile(r'"posture"\s*:\s*\{[^{}]*"stand"\s*:\s*"([^"]+)"')
SPOKE = re.compile(r'"spoke_ms_ago"\s*:\s*(\d+)')


def where(text):
    """Of a whole `world/state` where people are by it, without reading the rest: it comes some twice a second."""
    if STATE["open"].search(text) or STATE["near"].search(text):
        return "with it"
    spoke = SPOKE.search(text)
    voice = spoke and int(spoke[1]) < 120_000
    if STATE["seen"].search(text) or STATE["someone"].search(text):
        return "in the room"
    # Told as "in the room" once, 53 minutes of an hour alone were read as the world's word that somebody was there (30 Dec, #13165).
    return WORDS if voice else "nobody"


def rows(file):
    with open(file, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    with (gzip.open if packed else open)(file, "rt", errors="replace") as lines:
        while True:
            try:
                text = lines.readline()
            except EOFError:        # one still being written
                return
            if not text:
                return
            topic = TOPIC.search(text[:300]) or TOPIC.search(text[-300:])
            if topic and topic[1] in TOPICS:
                try:
                    if topic[1] == "world/state":
                        at, stand = int((AT.search(text[:200]) or AT.search(text[-200:]))[1]), STAND.search(text)
                        yield at, topic[1], where(text)
                        if stand:
                            yield at, "stand", stand[1]
                        continue
                    row = json.loads(text)
                    yield int(row["at"]), topic[1], row["b"]
                except (ValueError, TypeError, KeyError):
                    continue


def ours():
    """The names of acts and moves that stand in this repository."""
    names = {path.stem for path in (REPO / "os/acts").rglob("*.py")} | {"idle", "tilt_left", "tilt_right", "look_up", "dip", "settle", "custom", "drawn"}
    for path in (REPO / "os/crates/body/src/gesture.rs", REPO / "os/crates/msgs/src/brain_v3.rs", REPO / "os/crates/body/src/clips.rs"):
        if path.is_file():
            names |= set(re.findall(r'"([a-z][a-z0-9_]{2,40})"', path.read_text(encoding="utf-8")))
    return names


def asker(asks, end, causes):
    """Who had it: by the ask, by the ask it came from, and without one by what the end says of itself."""
    ask, name = asks.get(end["id"]), end.get("cause")
    for _ in range(5):
        if ask or not name or name == LINE:
            break
        ask, name = asks.get(name), causes.get(name)
    if (ask and ask["person"]) or end.get("asked_by"):
        return PERSON
    if name == LINE:
        return ANSWER
    if not ask and "-line-" in (end.get("cause") or ""):
        return ANSWER
    if ask:
        return ANSWER if ask["from"] == "talk" and ask["answers"] else ask["from"]
    return {"reflex": "a reflex", "other": "without an ask"}.get(end.get("from"), "not known")


def shape(name):
    """What an id is made of, and not which one it is: a number is `#`, and any part that isn't a word of the programs' own is `…`, as it may be somebody's."""
    parts = re.findall(r"[^\W_]+", name or "nothing")
    return "-".join("#" if any(letter.isdigit() for letter in part) else part if part in PARTS else "…" for part in parts)


def unknown_lines(found):
    """Lines without an asker that this script knows: by what they say of themselves, how often. For a reader of this script, not of the lamp."""
    asks, seen = {body["id"] for _, topic, body in found if topic in ("act/request", "mind/decision")}, {}
    for _, topic, body in found:
        if topic == "act/progress" and body.get("kind") == "speech" and body["id"] not in asks and body.get("cause") not in asks and not body.get("asked_by") and "-line-" not in (body.get("cause") or ""):
            seen.setdefault(body["id"], (shape(body["id"]), shape(body.get("cause")), body.get("from") or "nobody"))
    return collections.Counter(seen.values())


def count(found):
    """[(ms, ms it ended, kind, who, name)] of all that began, the head's turns [(ms, to and fro)], the lights shown and the seconds that sounded."""
    asks, begun, ends, causes, turns, focus, lights, sounded = {}, {}, {}, {}, [], [], collections.Counter(), []
    opened, was_for_it = [], {}
    light = None
    for at, topic, body in found:
        if topic == "act/request":
            action = body.get("action") or {}
            asks.setdefault(body["id"], {"from": body.get("from"), "person": bool(body.get("asked_by")) or action.get("kind") != "talk" and bool(action.get("answers")),
                                         "answers": bool(action.get("answers")) or bool(body.get("when"))})
        elif topic == "call/verdict":
            if body["called"]["open"]:
                opened.append((at, body["line"]))
            if body.get("settled"):
                was_for_it[body["line"]] = body["called"]["open"]
        elif topic == "mind/decision":
            # What the voice says names the mind's decision, and only that says whether it was made for somebody's line.
            causes[body["id"]] = LINE if body.get("cause") == "line" else body.get("cause_id")
        elif topic == "act/progress" and body.get("kind") in KINDS:
            name = body["id"]
            if body.get("cause"):
                causes[name] = body["cause"]
            if body.get("status") == "started":
                begun.setdefault(name, (at, body))
            # One that failed was seen only if it is told to have begun.
            elif body.get("status") in ("done", "stopped") and body.get("began", True) or body.get("status") == "failed" and name in begun:
                ends.setdefault(name, (at, body))
        elif topic == "attention/focus":
            track = body.get("track")
            if not focus or focus[-1][1] != track:
                if track is not None and focus:
                    before = next((one for one in reversed(focus[:-1]) if one[1] is not None), None)
                    turns.append((at, bool(before) and before[1] == track and at - focus[-1][0] < 5_000 and focus[-1][1] is not None))
                focus.append((at, track))
        elif topic == "light/show":
            source = ((body.get("request") or {}).get("claim") or {}).get("source")
            if source != light:
                light = source
                if source:
                    lights["a skill" if source.startswith("skill:") else source] += 1
        elif topic == "speaker/played" and body.get("end_us", 0) > body.get("start_us", 0) and body.get("level", 0) > 0:
            sounded.append((body["end_us"] - body["start_us"]) / 1e6)
    shown, pieces = [], collections.Counter()
    told = {**{name: body for name, (_, body) in ends.items()}, **{name: body for name, (_, body) in begun.items()}}
    # What an act of the library's was for: where the drawn move of it names that, and not the act, it is the same one.
    acts = {body.get("cause") for body in told.values() if (body.get("what") or "").startswith("act.")} - {None}
    for name in {**begun, **ends}:
        since, body = begun.get(name) or ends[name]
        until = ends.get(name, (since,))[0]     # without an end it was still going on, or nobody told it
        if name not in begun:
            since = min(until, until - (body.get("took_ms") or 0))
        # A piece of an act that is told itself is no second one: a gesture ends as `act.curious` and as the `move.drawn` that drew it.
        inner = (body.get("what") or "").endswith(".drawn") and body.get("cause") in acts
        if inner or body.get("cause") in begun or body.get("cause") in ends:
            pieces[body.get("what") or ""] += 1
        else:
            who = asker(asks, body, causes)
            if (body.get("what") or "").endswith(".called"):
                # The body takes a verdict of the last 1.5 s for a call (`name_in.rs`); it tells of the move as that begins or ends.
                at = bisect.bisect_right(opened, (since, "~")) - 1
                line = opened[at][1] if at >= 0 and since - opened[at][0] < 3_000 else None
                who = who if line is None else CALL if was_for_it.get(line) else NO_CALL
            shown.append((since, until, KINDS[body["kind"]], who, body.get("what") or ""))
    return sorted(shown), turns, lights, sum(sounded), pieces


def holes(found):
    """[(ms, ms)] in which not one message of the seven topics came for over a minute: `world/state` alone comes every second, so the lamp was off or nobody recorded it."""
    return [(before[0], after[0]) for before, after in zip(found, found[1:]) if after[0] - before[0] > MINUTE]


def by_start(found):
    """The same messages with every id marked by the hole it came behind: a lamp that starts anew may count its ids anew, and a second `r-1` is no first one."""
    ends, at = [end for _, end in holes(found)], 0
    for ms, topic, body in found:
        while at < len(ends) and ms >= ends[at]:
            at += 1
        if at and isinstance(body, dict):
            body = {**body, **{key: f"{body[key]}#{at}" for key in ("id", "cause", "cause_id") if isinstance(body.get(key), str) and topic != "call/verdict" and (topic, key) != ("mind/decision", "cause")}}
        yield ms, topic, body


def stretches(found, topic):
    """[(ms, ms, what it said)] from each message of `topic` to the next. Without one for ten seconds nobody knows how it was, and that is no stretch."""
    seen = [(at, body) for at, one, body in found if one == topic]
    return [(at, after, body) for (at, body), (after, _) in zip(seen, seen[1:]) if after - at < 10_000]


def in_them(some, times):
    """({what it said: how many of `times` lie in its stretches}, those in none). A time counts from a stretch's first moment to the one before the next begins, so that
    time and what happens in it go by the same measure (Arena on #13122)."""
    begins, found, none = [begin for begin, _, _ in some], collections.Counter(), 0
    for time in times:
        at = bisect.bisect_right(begins, time) - 1
        if at >= 0 and time < some[at][1]:
            found[some[at][2]] += 1
        else:
            none += 1
    return found, none


def hours_of(some):
    hours = collections.Counter()
    for begin, end, what in some:
        hours[what] += (end - begin) / 3_600_000
    return hours


def stands(found, shown):
    """({how it stood: (hours, thoughts, the unasked moves that began in it)}, those that began while nobody said how), by `self.posture` of the world: one that lies
    folded is calm for another reason."""
    some = stretches(found, "stand")
    moves, untold = in_them(some, [since for since, _, kind, who, _ in shown if kind == "moves" and who not in (PERSON, ANSWER, CALL)])
    thoughts, _ = in_them(some, [at for at, topic, _ in found if topic == "thought/step"])
    return {stand: (its, thoughts[stand], moves[stand]) for stand, its in hours_of(some).most_common()}, untold


def clock(ms):
    return datetime.datetime.fromtimestamp(ms / 1000, ZONE).strftime("%H:%M")


def places(found, shown):
    """For each of the four: its hours, the thoughts, and the thinking's own moves in it. Words heard hold for 2 min and are a row of their own: they may be nobody's."""
    some = stretches(found, "world/state")
    hours = hours_of(some)
    thoughts, _ = in_them(some, [at for at, topic, _ in found if topic == "thought/step"])
    moves, _ = in_them(some, [one[0] for one in shown if one[2] == "moves" and one[3] == "thought"])
    return [(place, hours[place], thoughts[place], moves[place]) for place in ("with it", "in the room", WORDS, "nobody") if hours[place]]


def show(name, found, begin, end, known):
    shown, turns, lights, sound, pieces = count(by_start(found))
    off = holes(found)
    hours = (end - begin - sum(until - since for since, until in off)) / 3_600_000
    print(f"\n## {name}: {hours:.1f} h\n")
    if off:
        print("Left out, as nothing was recorded: " + ", ".join(f"{clock(since)} to {clock(until)}" for since, until in off) + "\n")
    who = collections.Counter((one[3], one[2]) for one in shown)
    long = collections.Counter()
    for since, until, kind, by, _ in shown:
        long[by, kind] += (until - since) / 1000
    split = places(found, shown)
    if split:
        print("| where people were | minutes | thoughts an hour | the thinking's own moves an hour | moves of 100 thoughts |\n|---|---:|---:|---:|---:|")
        for place, its, thoughts, moves in split:
            print(f"| {place} | {its * 60:.0f} | {thoughts / its:.0f} | {moves / its:.0f} | {100 * moves / thoughts if thoughts else 0:.0f} |")
        print()
    print("| an hour, by who asked | moves | their seconds | lights | lines |\n|---|---:|---:|---:|---:|")
    for by in sorted({by for by, _ in who}, key=lambda by: (by not in (PERSON, ANSWER, CALL), -sum(n for (one, _), n in who.items() if one == by))):
        print(f"| {by} | {who[by, 'moves'] / hours:.1f} | {long[by, 'moves'] / hours:.0f} | {who[by, 'lights'] / hours:.1f} | {who[by, 'lines'] / hours:.1f} |")
    unasked = [one for one in shown if one[3] not in (PERSON, ANSWER, CALL)]
    silent = {minute for since, until in off for minute in range(since // MINUTE, until // MINUTE + 1)}
    minutes = [minute for minute in range(begin // MINUTE, (end - 1) // MINUTE + 1) if minute not in silent]
    moves, busy = collections.Counter(one[0] // MINUTE for one in unasked if one[2] == "moves"), set()
    for since, until, *_ in unasked:
        busy.update(range(since // MINUTE, min(until, since + 10 * MINUTE) // MINUTE + 1))
    still = [minute not in busy for minute in minutes]
    longest, run, last = 0, 0, None
    for minute, one in zip(minutes, still):
        run = (run if last == minute - 1 else 0) + 1 if one else 0
        longest, last = max(longest, run), minute
    rate = {kind: sum(one[2] == kind for one in unasked) / hours for kind in BARS}
    fro, most = sum(one for _, one in turns), max(moves.values(), default=0)
    print("\n- **Unasked, an hour:** " + " · ".join(f"{kind} {rate[kind]:.1f} (bar {bar}{'' if rate[kind] <= bar else ', missed'})" for kind, bar in BARS.items()))
    stood, untold = stands(found, shown)
    if stood:
        print("- **How it stood:** " + " · ".join(f"{stand} {60 * its:.0f} min, {thoughts / its:.0f} thoughts and {n / its:.0f} unasked moves an hour" for stand, (its, thoughts, n) in stood.items() if its) + f" · began while nobody said how: {untold}")
    print(f"- **Still minutes:** {sum(still)} of {len(still)} (bar 3 of 4{'' if sum(still) * 4 >= len(still) * 3 else ', missed'}), the longest stretch {longest} min")
    print(f"- **Most unasked moves in one minute:** {most} (bar 3{'' if most <= 3 else ', missed'}), minutes over 3: {sum(n > 3 for n in moves.values())}. "
          "The worst five: " + (", ".join(f"{clock(minute * MINUTE)} {n}" for minute, n in moves.most_common(5)) or "none"))
    names = collections.Counter((one[4] if one[4].rsplit(".", 1)[-1] in known else f"{one[4].split('.')[0]}, a name not in this repository", one[3]) for one in unasked if one[2] == "moves")
    lines = unknown_lines(list(by_start(found)))
    if lines:
        print("- **Lines whose asker isn't known here:** " + " · ".join(f"id {name}, cause {cause}, from {by}: {n}" for (name, cause, by), n in lines.most_common(8)))
    print("- **Which moves, unasked:** " + (" · ".join(f"{what} by {by} {n}" for (what, by), n in names.most_common(14)) or "none"))
    print("- **Left out, as the inner half of an act counted already:** " + (" · ".join(f"{what} {n}" for what, n in pieces.most_common(4)) or "none"))
    print(f"- **The head turns to somebody:** {len(turns) / hours:.1f} an hour, to and fro {fro} of {len(turns)} (bar 1 in 10{'' if fro * 10 <= len(turns) else ', missed'})")
    print("- **Lights shown over the person's own:** " + (" · ".join(f"{source} {n}" for source, n in lights.most_common(10)) or "none"))
    print(f"- **It sounded:** {sound / hours:.0f} s an hour")


def test():
    ask = lambda name, of, **more: ("act/request", {"id": name, "from": of, "action": {"kind": "body", "what": "x", **more.pop("action", {})}, **more})
    told = lambda name, status, kind="move", **more: ("act/progress", {"id": name, "status": status, "kind": kind, "what": "move.look_up", **more})
    face = lambda track: ("attention/focus", {"track": track})
    found = [(0, *ask("p", "talk", asked_by="l-1")), (10, *told("p", "started")), (2_010, *told("p", "done")), (3_000, *ask("t", "thought")), (3_000, *told("t", "started")), (3_100, *told("t-1", "started", cause="t", what="move.drawn")), (3_900, *told("t-1", "done", cause="t", what="move.drawn")), (4_000, *told("t", "stopped")), (4_100, *told("u", "done", cause="step-1", what="act.curious", took_ms=100)), (4_100, *told("u-1", "done", cause="step-1", what="move.drawn", took_ms=100)),
             (5_000, *told("r", "done", **{"from": "reflex", "took_ms": 500})), (6_000, *ask("d", "thought")), (6_100, *told("d", "stopped", began=False)), (7_000, *ask("w", "talk", when={"phrase": 1})),
             (7_500, *told("w", "done", kind="light", took_ms=100)), (8_000, *told("t", "done")), (9_000, *face("a")), (10_000, *face("b")), (11_000, *face("a")), (20_000, *face(None)), (30_000, *face("a")),
             (31_000, "speaker/played", {"start_us": 0, "end_us": 2_000_000, "level": 0.2}), (32_000, *ask("g", "expression")), (32_000, *told("g", "started")), (40_000, *told("s", "done", kind="speech", cause="x-line-4")), (41_000, *told("v", "done", kind="speech", cause="d"))]
    shown, turns, lights, sound, pieces = count(found)
    assert pieces == {"move.drawn": 2}, pieces
    assert [(one[2], one[3]) for one in shown] == [("moves", PERSON), ("moves", "thought"), ("moves", "not known"), ("moves", "a reflex"), ("lights", ANSWER), ("moves", "expression"), ("lines", ANSWER), ("lines", "thought")], shown
    text = json.dumps({"conversation_open": False, "people_in_view": 1, "here": {"someone": True}, "people": [{"near": False}]})
    assert (where(text), where(text.replace("false", "true")), where('{"people_in_view": 0, "here": {"someone": false}}')) == ("in the room", "with it", "nobody")
    assert [where('{"people_in_view": 0, "heard": {"spoke_ms_ago": %d}}' % ms) for ms in (5_000, 500_000)] == [WORDS, "nobody"]
    split = places([(0, "world/state", "nobody"), (4_000, "world/state", "with it"), (4_500, "thought/step", {}), (6_000, "world/state", "with it")], [(3_000, 0, "moves", "thought"), (5_000, 0, "moves", "thought")])
    assert [(place, round(its * 3600), thoughts, moves) for place, its, thoughts, moves in split] == [("with it", 2, 1, 1), ("nobody", 4, 0, 1)], split
    assert [one[:2] for one in shown[:4]] == [(10, 2_010), (3_000, 4_000), (4_000, 4_100), (4_500, 5_000)] and [fro for _, fro in turns] == [False, True, False] and sound == 2, (shown, turns, sound)
    # Behind the last word of the world and in a hole of ten seconds neither a thought nor a move counts; in the very moment it changes both are of the new place.
    world = [(0, "world/state", "with it"), (1_000, "world/state", "in the room"), (2_000, "world/state", "in the room"), (12_000, "world/state", "with it"), (13_000, "world/state", "with it")]
    for at, place in ((500, "with it"), (1_000, "in the room"), (1_001, "in the room"), (2_000, None), (11_000, None), (12_000, "with it"), (13_000, None), (22_000, None)):
        split = places([*world, (at, "thought/step", {})], [(at, 0, "moves", "thought")])
        assert [(one, thoughts, moves) for one, _, thoughts, moves in split if thoughts or moves] == ([(place, 1, 1)] if place else []), (at, split)
    show("a made-up hour", found, 0, 3_600_000, {"look_up"})
    assert (shape("3fa9-remark-17"), shape("skill:annas_dance-4"), shape(None)) == ("#-remark-#", "skill-…-…-#", "nothing")
    said = [(0, *told("a-1", "started", kind="speech", cause="remark-3")), (1, *told("a-1", "done", kind="speech", cause="remark-3")), (2, *told("a-2", "done", kind="speech", cause="x-line-4"))]
    assert unknown_lines(said) == {("…-#", "remark-#", "nobody"): 1}, unknown_lines(said)
    lies = [(at * 1_000, "stand", "folded" if at >= 60 else "standing") for at in range(121)]
    lies.append((61_500, "thought/step", {}))
    assert {stand: (round(60 * its), thoughts, n) for stand, (its, thoughts, n) in stands(lies, [(5_000, 0, "moves", "thought", ""), (6_000, 0, "moves", CALL, ""), (70_000, 0, "moves", "thought", "")])[0].items()} == {"standing": (1, 0, 1), "folded": (1, 1, 1)}
    # Nine seconds into a hole of ten, and behind the last word: in no stretch, so in no rate either. At the first word behind the hole it counts again.
    hole = [(0, "stand", "standing"), (1_000, "stand", "standing"), (11_000, "stand", "folded"), (12_000, "stand", "folded")]
    move = lambda at: (at, 0, "moves", "thought", "")
    assert [stands(hole, [move(at)])[1] for at in (999, 1_000, 10_000, 11_000, 11_999, 12_000, 21_000)] == [0, 1, 1, 0, 0, 1, 1]
    assert STAND.search('{"self": {"posture": {"share": 0, "stand": "folded", "asked": null}}}')[1] == "folded"
    # It looks up at two calls: one was for it when the line was over, one wasn't.
    verdict = lambda line, open_, settled: ("call/verdict", {"line": line, "called": {"open": open_}, "settled": settled})
    calls = [(0, *verdict("l-1", True, False)), (300, *told("n-1", "started", what="move.called")), (4_000, *verdict("l-1", True, True)), (9_000, *verdict("l-2", True, False)),
             (9_300, *told("n-2", "started", what="move.called")), (12_000, *verdict("l-2", False, True)), (40_000, *told("n-3", "started", **{"what": "move.called", "from": "reflex"}))]
    assert [one[3] for one in count(calls)[0]] == [CALL, NO_CALL, "a reflex"], count(calls)[0]
    # An answer and a remark of its own: both name the mind's decision alone.
    decided = lambda name, cause, of: ("mind/decision", {"id": name, "cause": cause, "cause_id": of})
    lines = [(0, *decided("m-1", "line", "l-9")), (1, *told("v-1", "done", kind="speech", cause="m-1")), (2, *ask("s-9", "thought")), (3, *decided("m-2", "moment", "s-9")), (4, *told("v-2", "done", kind="speech", cause="m-2")), (5, *told("v-3", "done", kind="speech", cause="m-3"))]
    for some in (lines, by_start([(0, "world/state", "nobody"), *[(at + 2 * MINUTE, topic, body) for at, topic, body in lines]])):
        assert [one[3] for one in count(some)[0]] == [ANSWER, "thought", "not known"]
    assert sum(unknown_lines(lines).values()) == 1
    # The power goes for ten minutes, and the first reflex behind it has the id of the first one before it.
    reflex = lambda at: (at, *told("r", "done", **{"from": "reflex", "took_ms": 500}))
    tick = lambda begin, end: [(at, "world/state", "nobody") for at in range(begin, end, 1_000)]
    day = sorted([*tick(0, 5 * MINUTE), reflex(60_500), *tick(15 * MINUTE, 20 * MINUTE), reflex(16 * MINUTE + 500)], key=lambda row: row[0])
    assert holes(day) == [(299_000, 900_000)] and len(count(day)[0]) == 1 and len(count(by_start(day))[0]) == 2
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        show("a day with a hole", day, 0, 20 * MINUTE, set())
    assert "## a day with a hole: 0.2 h" in out.getvalue() and "moves 12.0" in out.getvalue(), out.getvalue()
    assert "- **Still minutes:** 6 of 8 " in out.getvalue() and "the longest stretch 3 min" in out.getvalue(), out.getvalue()
    print("OK")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--at", action="append", default=[])
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    files = [os.path.join(one, name) for one in given.files if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name] + [one for one in given.files if os.path.isfile(one)]
    if not files:
        sys.exit("no file")
    ms = lambda time: int(datetime.datetime.fromisoformat(f"{given.day}T{time}").replace(tzinfo=ZONE).timestamp() * 1000)
    found = sorted((row for file in files for row in rows(file) if ms(given.begin) <= row[0] < ms(given.to)), key=lambda row: row[0])
    if not found:
        sys.exit("none of the topics in that time")
    print("messages: " + ", ".join(f"{topic} {n}" for topic, n in collections.Counter(row[1] for row in found if row[1] != "stand").most_common()))
    edges, known = [given.begin, *sorted(given.at), given.to], ours()
    for begin, end in zip(edges, edges[1:]):
        # No longer than the record: an hour nobody recorded isn't a still one.
        its = [row for row in found if ms(begin) <= row[0] < ms(end)]
        if its:
            show(f"{begin} to {end}", its, its[0][0], its[-1][0] + 1, known)


if __name__ == "__main__":
    main()
