#!/usr/bin/env python3
"""A made-up record in which each fact of `world/state` turns once, for the same record through two heads of the thinking. No model, nobody's words.

    python3 -B -I each_fact_once.py FOLDER         writes FOLDER/record.jsonl, answers.jsonl, waits.txt, skills.txt, found.txt
    pai-thought replay FOLDER/record.jsonl --waits FOLDER/waits.txt --answers FOLDER/answers.jsonl --skills FOLDER/skills.txt --found FOLDER/found.txt --record OUT      (each head, a new OUT)
    python3 -B -I each_fact_once.py FOLDER2 --ends OUT        the record once more, with the end of each act that the first pass asked for, once and by its own name; it goes through both heads
    python3 -B -I ../qwen/same_facts.py OUT_BEFORE OUT_AFTER
    python3 -B -I each_fact_once.py --told OUT     how each turned fact showed: in how many of the facts' turns the questions read otherwise than just before
    python3 -B -I each_fact_once.py --without "Your eyes:" OUT COPY        the record without the lines that begin so: the count of the two heads must see it, or its 0 says nothing
    python3 -B -I each_fact_once.py --test

A recorded hour has what happened in that hour. What it never had, a note somebody asked for, eyes that go from one thing to another, a hand in need, stands in no question of it, and "0 missing" says nothing of these. Here a full world is
told each second, and in turn each of its facts is changed for `HELD_S` and then left out for as long; an event in each turn begins a thought. The thoughts' own answers are written too, so that its notes, its eyes and its acts come back to it.
**What it can't say:** whether such a world can be. Some of its turns can't: it is for the text, not for what the lamp does. And what comes from memory's pages (whom it knows, what is due, what it was asked) the replay doesn't take in.
"""
import argparse, collections, copy, json, pathlib, re, sys, tempfile  # noqa: E401

WALL, HOST = 1_798_471_800_000, 500_000_000       # 28 December 2026, 22:30 in Vietnam, so that a midnight lies in it; ms
BLOCK_MS = 600_000
HELD_S, RUN = 12, "a1b2c3d4e5f60718"
LINE = f"{RUN}-line-"
OWN = f"a1b2c3d4-{WALL}"                                # how the thinking names its own steps
WHOM = ["person", "phone", "self", "pet", "radio", "own", "nobody", "not_known"]


class Ago(int):
    """So many seconds before the block of `BLOCK_MS` that it stands in: a time that moved with each second would be a new yawn, or a new forget, each second."""


class Fixed(int):
    """So many seconds before the record."""


FACE = {"n": 7, "ids": ["face-1"]}
WORLD = {
    "people_in_view": 1, "known_in_view": 1, "facing_lamp": 1, "someone_talking": False, "talking_to": "unknown", "voices_recent": 1, "lamp_last_spoke_ms_ago": 95_000, "lamp_last_spoke_kind": "answer", "conversation_open": False,
    "window_left_ms": 0, "tasks_running": 1, "privacy": "open", "muted": False, "quiet_hours": False, "room": "quiet", "watching_s": 4000, "zone": "Asia/Ho_Chi_Minh",
    "here": {"someone": True, "since_us": Ago(1500), "heard_us": Ago(100), "felt_us": Ago(400), "last_sign_us": Ago(5), "last_heard_us": Ago(100)},
    "turn": None,
    "self": {
        "doing": [{"who": "actions", "what": "scanning", "since_us": Ago(20), "asked_by": LINE + "3"}],
        "last": [{"ask": "act-1", "cause": LINE + "2", "act": "move.nod", "outcome": "cut", "why": "user_interrupted", "by": "person"}],
        "passed": [{"ask": "act-2", "cause": "d-1", "act": "light.warm", "outcome": "dropped", "why": "outranked", "by": "expression"}],
        "posture": {"stand": "standing", "share": 85, "since_us": Ago(300), "asked": None, "by_hand": False}, "hand": {"pushed": False, "since_us": Ago(900)},
        "light": {"on": True, "colour": "warm", "level": 40, "pattern": "solid", "whose": "person", "since_us": Ago(700), "drawn": True},
        "sign": {"what": "timer", "since_us": Ago(8), "looks": {"colour": "blue", "moves": "breathe"}},
        "timers": {"items": [{"id": "tm-1", "kind": "timer", "label": "the made-up tea", "due_unix_ms": WALL + 5_400_000, "set_unix_ms": WALL - 600_000}], "more": 0},
        "tasks": [{"id": "task-1", "status": "running", "line_us": Ago(200), "cause": LINE + "1", "goal": "a made-up list", "note": "half of it is there"}],
        "mood": {"energy": 0.6, "warmth": 0.4, "felt": {"kind": "happy", "since_us": Ago(30), "until_us": Ago(-60), "strength": "small", "dials": {"energy": 0.5, "warmth": 0.7, "direction": 1.0}}},
        "health": "ok", "unwell": [{"part": "camera", "level": "warn", "says": "a made-up fault", "since_us": Ago(50)}], "waiting": [{"kind": "answer", "since_us": Ago(3)}], "ready": True, "ready_us": Ago(3000),
    },
    "people": [{"track": "face-1", "ids": ["face-1"], "face": FACE, "known": True, "familiar": "regular", "near": True, "facing": True, "turned": "to", "speaking": False, "here_s": 1500, "away_s": 0, "visit": {"id": "visit-1", "spoken": True}}],
    "hold": [{"scope": "body", "why": "a_person"}], "touch": {"kind": "stroke", "source": "head", "patted": True, "ms_ago": 400_000}, "news": "someone laughed 8 s ago",
    "heard": {"laughed_ms_ago": 8_000, "spoke_ms_ago": 100_000, "called_ms_ago": 300_000, "music_playing_s": 240, "music_style_guess_best_first": ["jazz", "soul"]},
    "seen": {"raised_hand_ms_ago": 70_000, "face_ms_ago": 0, "light": {"dark": True, "since_us": Ago(120), "before_us": Ago(9000)}},
    "air": {"feel": "stuffy", "co2_ppm": 1450, "since_us": Ago(800), "stuffy_since_us": Ago(800)}, "focus": {"track": "face-1", "why": "facing"},
    "signals": {
        "slide": "open", "camera": True, "mute": {"muted": False}, "sits_since_us": Ago(300), "head": {"hand": False, "since_us": Ago(400)},
        "desk": {"state": "head_down", "since_us": Ago(90), "sitting_since_us": Ago(1500), "head_down": {"since_us": Ago(90)}, "first_today": True, "last_seen": {"since_us": Ago(1500), "watched_s": 1200, "drank_us": Ago(700), "ate_us": Ago(1100), "break_us": Ago(1300)}, "seen_more": {"yawned_us": Ago(600), "stretched_us": Ago(650), "drank_times": 2, "ate_times": 1}},
        "verdict": {"line": LINE + "3", "called": {"open": False}, "score": 0.1, "waited_ms": 900, "at_us": Ago(100), "kind": "start", "settled": True},
        "looking": [{"line": LINE + "3", "since_us": Ago(6), "what": ["a made-up question"]}], "waits_for": {"line": LINE + "3", "what": "the next made-up move", "since_us": Ago(15)},
        "keeps": [LINE + "2"], "stirred_us": Ago(5), "gone": [{"n": 5, "last_us": Ago(600), "at": 0.2, "wide": 0.1}], "stood_up": {"sat_s": 2400, "side": "left"},
        "talk": {"line": LINE + "3", "since_us": Ago(4), "said": "Some made-up words."},
        "now": {
            "online": {"at_us": Ago(1), "online": True, "from": "voice"}, "head": {"moves": False, "since_us": Ago(25)},
            "acts": {
                "at_us": Ago(1), "skills": {"now": None, "waiting": [{"id": "run-1", "from": "thought", "kind": "skill", "what": "made-up-skill", "since_us": Ago(5)}]},
                "posture": {"id": "act-7", "from": "app", "asked_by": LINE + "1", "what": "stand", "since_us": Ago(300)},
                "head": {"now": {"id": "act-8", "from": "expression", "kind": "body", "what": "nod", "since_us": Ago(2)}, "waiting": [{"id": "act-9", "from": "app", "kind": "body", "asked_by": LINE + "2", "what": "look_left", "since_us": Ago(1)}]},
                "voice": {"now": {"id": "say-8", "from": "talk", "kind": "talk", "since_us": Ago(2)}, "waiting": [{"id": "say-9", "from": "talk", "kind": "talk", "since_us": Ago(1)}]}}},
    },
    "happened": {"n": 20, "forgot_us": Fixed(20_000), "entries": [
        {"n": 11, "kind": "heard", "at_us": Fixed(100), "since_us": Fixed(102), "ref": LINE + "3", "face": FACE, "heard": {"words": "made-up words of the third line", "faced": True, "face": "face-1", "opened": "person", "called": {"open": False}}, "to_the_lamp": False},
        {"n": 12, "kind": "said", "at_us": Fixed(95), "since_us": Fixed(97), "ref": "say-1", "said": {"text": "A made-up answer.", "answers": LINE + "2", "by": "lamp"}},
        {"n": 13, "kind": "outcome", "at_us": Fixed(60), "since_us": Fixed(62), "ref": "act-1", "went": {"who": "body", "what": "move.nod", "outcome": "cut", "cause": LINE + "2", "why": "user_interrupted", "by": "person"}},
        {"n": 14, "kind": "touch", "at_us": Fixed(50), "since_us": Fixed(52), "touched": {"source": "head", "gesture": "stroke", "patted": True}}]},
}
# Another value a named one can have, where the field takes none but its own.
# Somebody who has left the desk, and what shuts the day's record while it is so and for a while behind it: each at the very end, as its own turn.
LAST = [(("signals", "desk"), {"state": "away", "since_us": Ago(200), "sat_until_us": Ago(200), "left_by": "left"}),
        (("self", "signed_out_since_us"), Ago(60)), (("self", "sign_in"), {"stands": "asking", "id": "in-1", "since_us": Ago(40), "in_app": False}), (("signals", "in_need_us"), Ago(500)), (("happened", "forgot_us"), Fixed(1))]
# The kinds of line that stood in a real question and in no play (tests-9674, 8252556131 on #13331), by how they begin or what is in them.
WANTED = ["Somebody was about to", "Notes you asked to", "You keep this until", "Your eyes: on", "On N December", "The lamp is still", "The lamp asked about", "you looked at who", "nobody could tell whom", "The most recent of", "It comes in these", "What you did of", "Asked for and still waiting", "because a person asked you to", "a person asked for it", "your own idea"]
OTHER = {"stand": "fold", "standing": "folded", "look_left": "look_right", "made-up-skill": "another-skill", "stuffy": "fresh", "quiet": "busy", "unknown": "each_other", "open": "closed", "regular": "new", "head_down": "leaning_in", "warm": "blue", "solid": "breathe", "attentive": "folded", "happy": "sad", "small": "large", "answer": "reminder", "running": "waiting",
         "person": "lamp", "to": "away", "facing": "called", "ok": "warn:body", "asking": "code", "timer": "alarm", "stroke": "hold", "body": "voice", "actions": "body", "cut": "did", "outcome": "outcome", "left": "right", "warn": "error"}
EVENTS = ["touch", "laughed", "sudden_sound", "hand_raised", "facing", "facing_away", "near", "moved_back", "face_came", "known", "face_gone", "left", "arrived", "room_busy", "room_quiet", "air", "called", "task_began", "task_ended", "muted", "unmuted", "health"]
ACTS = ["note: the made-up mug belongs to the made-up guest", "note: keep: the first made-up laugh", "move: nod", "light: blue", "talk: some made-up words", "when they turn to me: made-up words for later", "look: left", "web search: a made-up question"]
SEES = ["person, the one at the desk", "thing, the made-up mug", "still", "nothing", "thing, the made-up window"]
WAITS = ["8 s", "somebody speaks, or 10 s", "a thing that moves: the made-up mug, or 15 s"]


def leaves(value, path=()):
    if isinstance(value, dict):
        for name, one in value.items():
            yield from leaves(one, path + (name,))
        if path:
            yield path
    elif isinstance(value, list):
        for n, one in enumerate(value):
            yield from leaves(one, path + (n,))
        if value:
            yield path
    else:
        yield path


def turned(world, path, drop):
    world = copy.deepcopy(world)
    at = world
    for name in path[:-1]:
        at = at[name]
    was = at[path[-1]]
    if drop:
        if isinstance(at, list):
            del at[path[-1]]
        else:
            at[path[-1]] = None if was is not None else was
            del at[path[-1]]
    elif isinstance(was, Fixed):
        return None
    elif isinstance(was, bool):
        at[path[-1]] = not was
    elif isinstance(was, Ago):
        at[path[-1]] = Ago(int(was) * 3 + 7)
    elif isinstance(was, (int, float)):
        at[path[-1]] = 0.9 - was if isinstance(was, float) else was * 2 + 1
    elif isinstance(was, str):
        at[path[-1]] = OTHER.get(was, was + " otherwise" if " " in was else was)
    else:
        return None
    return world


def real(value, now_us):
    """The same with each `Ago` as a time on the lamp's own clock."""
    if isinstance(value, dict):
        return {name: real(one, now_us) for name, one in value.items()}
    if isinstance(value, list):
        return [real(one, now_us) for one in value]
    if isinstance(value, Fixed):
        return HOST * 1000 - int(value) * 1_000_000
    return max(1, now_us - int(value) * 1_000_000) if isinstance(value, Ago) else value


# What a world always has of these (`WorldFace`): without it nobody can read the world, so no lamp says one.
ALWAYS = [("people", 0, "face", "n"), ("people", 0, "face", "ids")]
# What older heads take from a topic of its own and newer ones from the world: told by both ways, word for word the same. A topic can't take back what it said, so nothing whole is left out there.
BOTH, MAY_LACK = {"online": "robot/online", "acts": "act/now"}, ("kind", "asked_by", "posture")


def turns():
    """[(what turns, the world while it does)], the world as it is before and between."""
    out = [("nothing", WORLD)]
    for path in leaves(WORLD):
        name = ".".join(map(str, path))
        for how, drop in (("changed", False), ("left out", True)):
            if drop and (path in ALWAYS or path[:2] == ("signals", "now") and path[-1] not in MAY_LACK):
                continue
            world = turned(WORLD, path, drop)
            if drop and path == ("signals",):
                world["signals"] = {"now": copy.deepcopy(WORLD["signals"]["now"])}
            if world is not None and world != WORLD and path[0] != "happened":  # what has happened stays so: a list that lost an entry and has it again tells it anew
                out += [(f"{name} {how}", world), ("nothing", WORLD)]
    for (part, name), value in LAST:
        world = copy.deepcopy(WORLD)
        world[part][name] = value
        out += [(f"{part}.{name} there", world), ("nothing", WORLD)]
    return out


def record(ended=()):
    """The record's lines, with the ends of its own acts (`ends`), and `[(at ms, what turned)]`."""
    lines, plan, ms, n, came = [], [], 0, 0, []

    def tells(at):
        """The world as it is at `at`: each second, and at once when something has come, as `pai-world` does it."""
        on = at - WALL
        body = real(world, (HOST + on // BLOCK_MS * BLOCK_MS) * 1000)
        body["at_ms"], body["seq"] = HOST + on, len(lines) + 1
        if came:
            body["happened"].update(n=came[-1]["n"], entries=body["happened"]["entries"] + copy.deepcopy(came))
        for name, topic in BOTH.items():
            body["signals"]["now"][name]["at_us"] = (HOST + on) * 1000
            lines.append({"t": topic, "at": at, "b": {key: one for key, one in body["signals"]["now"][name].items() if key != "at_us"}})
        lines.append({"t": "world/state", "at": at, "b": body})

    def comes(at, entry):
        """The same into the world's own list, which some heads take it from."""
        came.append({"n": 21 + (came[-1]["n"] - 20 if came else 0), **entry})
        del came[:-40]
        tells(at)

    for what, world in turns():
        plan.append((WALL + ms, what))
        for second in range(HELD_S if what != "nothing" else HELD_S // 2):
            wall, now_us = WALL + ms, (HOST + ms) * 1000
            while ended and ended[0]["at"] < wall:
                end, *ended = ended
                lines.append(end)
                act = end["b"]
                comes(end["at"] + 1, {"kind": "outcome", "at_us": act["at_us"], "since_us": act["at_us"] - 1_000_000, "ref": act["id"],
                                      "went": {"who": WHO[act["kind"]], "what": act["what"], "outcome": "did" if act["status"] == "done" else "dropped", "cause": act["cause"], **({"why": act["why"]} if "why" in act else {})}})
            tells(wall)
            if second == 2:
                kind = EVENTS[n % len(EVENTS)]
                about = "face-1" if kind in ("facing", "facing_away", "near", "moved_back", "face_came", "known", "face_gone") else {"air": "stuffy", "health": "warn:body"}.get(kind)
                event = {"kind": kind, "at_us": now_us, **({"ref": about} if about else {})}
                lines.append({"t": "world/events", "at": wall + 10, "b": event})
                comes(wall + 11, {**event, "since_us": now_us, **({"face": {"n": 7}} if about == "face-1" else {})})
                if n % 3 == 0:
                    line = f"{RUN}-line-{100 + n}"
                    said = {"words": f"made-up words number {n}", "faced": True, "called": {"open": False}, "opened": "person"}
                    lines.append({"t": "hearing/line", "at": wall + 20, "b": {"line": line, "final": True, "start_us": now_us - 1_500_000, **said}})
                    called, whom = ({"open": True, "why": "name"}, None) if n % 2 == 0 else ({"open": False}, WHOM[n // 6 % len(WHOM)])
                    lines.append({"t": "call/verdict", "at": wall + 20, "b": {"line": line, "called": called, "score": 0.5, "waited_ms": 20, "at_us": now_us + 20_000, "kind": "start", "settled": True, **({"said_to": whom} if whom else {})}})
                    comes(wall + 20, {"kind": "heard", "at_us": now_us, "since_us": now_us - 1_500_000, "ref": line, "heard": {**said, "called": called}, "call": {"kind": "start"}, "to_the_lamp": n % 2 == 0, **({"said_to": whom} if whom else {})})
                n += 1
            ms += 1000
    return lines, plan


def answers(many):
    out = []
    for n in range(many):
        act = ACTS[n % len(ACTS)]
        out.append("\n".join([f"seeing: a made-up desk, {n}", "listening: made-up music", "the people: one, reading", "the mood: calm", f"awareness: made-up notice {n}", f"thought: made-up thought {n}", f"attending: {SEES[n // 2 % len(SEES)]}", "habits: nothing",
                              "action selection: one small thing", "learning: nothing", f"my notes: made-up remark {n}", f"waits for: {WAITS[n % len(WAITS)]}", "actions:", f"- {act}"]) + "\n")
    return out


def questions(folder):
    """[(asked at, its whole text)] of the thoughts."""
    parts, out = {}, []

    def told(c):
        return "\n".join(map(told, c)) if isinstance(c, list) else parts.get(c["part"], "") if isinstance(c, dict) and "part" in c else str(c.get("text") or "") if isinstance(c, dict) else c if isinstance(c, str) else ""
    for path in sorted(pathlib.Path(folder).glob("day.*.jsonl")):
        for row in map(json.loads, path.read_text().splitlines()):
            if row.get("what") == "part":
                parts[row["is"]] = row["text"]
            elif row.get("what") == "asked" and (row.get("words") or {}).get("messages"):
                out.append((row["at_ms"], told([m.get("content") for m in row["words"]["messages"]])))
    return sorted(out)


SHAPE = [(re.compile(r'"[^"]*"|“[^”]*”'), '"…"'), (re.compile(r"\d+(\.\d+)?"), "N"), (re.compile(r"made-up [^.,;:]*"), "made-up …")]


def shapes(text):
    out = set()
    for line in text.split("\n"):
        for what, put in SHAPE:
            line = what.sub(put, line)
        if line.strip():
            out.add(line.strip())
    return out


def told(folder):
    _, plan = record()
    asked = questions(folder)
    if not asked:
        sys.exit("no question in the record: NOT COUNTED")
    at, seen, base, shown, every = 0, {}, set(), collections.defaultdict(set), set()
    for ms, text in asked:
        while at + 1 < len(plan) and plan[at + 1][0] <= ms:
            at += 1
        has = shapes(text)
        every |= has
        if plan[at][1] == "nothing":
            base |= has
        else:
            seen[plan[at][1]] = seen.get(plan[at][1], 0) + 1
            shown[plan[at][1]] |= has
    names = [what for _, what in plan if what != "nothing"]
    print(f"{len(asked)} questions, {len(every)} kinds of line. Of {len(names)} turns {sum(n in seen for n in names)} had a question, and in {sum(bool(shown[n] - base) for n in names)} a line stood that never stands else")
    for want in WANTED:
        print(f"   {'yes' if any(want in line for line in every) else 'NO '}  {want}")
    for line in sorted(every):
        print("  ", line[:180])


# What the acts of `ACTS` are called as they end.
WHO = {"move": "body", "light": "light", "speech": "voice", "skill": "skills"}
ENDS = [None, None, ("move", "nod"), ("light", "blue"), ("speech", "talk"), None, ("move", "aim_left"), None]


def ends(folder):
    """The ends of what the first pass asked for. Some words and skills found no room, as others talk, and wait for it."""
    out, thoughts, skills, had = [], 0, 0, set()
    rows = [json.loads(line) for path in sorted(pathlib.Path(folder).glob("day.*.jsonl")) for line in path.read_text().splitlines() if '"asked"' in line]
    # The one that has kinds was asked a second time, which of them.
    of_two = {row.get("id") for row in rows if (row.get("facts") or {}).get("round") == 2}
    for row in rows:
        ask = str(row.get("id"))
        if row.get("what") != "asked" or not ask.startswith(OWN) or ask in had:
            continue
        had.add(ask)
        if ask.endswith("-fits"):
            sort, what, no_room = "skill", "made-up-skill" if ask in of_two else "another-skill", skills > 400 and skills % 8 == 1   # one that waits for room isn't offered, so not from the beginning
            skills += 1
        elif re.fullmatch(re.escape(OWN) + r"-\d+", ask):
            end = ENDS[thoughts % len(ACTS)]
            no_room = thoughts // len(ACTS) % 2 == 0
            thoughts += 1
            if end is None:
                continue
            sort, what = end
            no_room = no_room and sort == "speech"
        else:
            continue
        at = row["at_ms"] + (9000 if ask in of_two else 6000)
        how = {"status": "stopped", "why": "others_are_talking", "began": False} if no_room else {"status": "done"}
        out.append({"t": "act/progress", "at": at, "b": {"id": ask + "-0", "kind": sort, "what": what, "cause": ask, "at_us": (HOST + at - WALL) * 1000, "took_ms": 1000, **how}})
    return sorted(out, key=lambda one: one["at"])


def without(begins, folder, copied):
    """The record in `copied`, without the lines that begin with `begins`."""
    copied = pathlib.Path(copied)
    copied.mkdir(parents=True)
    gone = 0

    def cut(value):
        nonlocal gone
        if isinstance(value, str) and begins in value:
            kept = [line for line in value.split("\n") if not line.strip().startswith(begins)]
            gone += value.count("\n") + 1 - len(kept)
            return "\n".join(kept)
        return {k: cut(one) for k, one in value.items()} if isinstance(value, dict) else [cut(one) for one in value] if isinstance(value, list) else value
    for path in sorted(pathlib.Path(folder).glob("day.*.jsonl")):
        (copied / path.name).write_text("".join(json.dumps(cut(json.loads(line))) + "\n" for line in path.read_text().splitlines()))
    print(f"{gone} lines taken out that begin with {begins!r}")


def write(folder, before=None):
    folder = pathlib.Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    of_its_own = ends(before) if before else []
    lines, plan = record(of_its_own)
    # Its first act says how the thinking names its asks (`its_run`).
    lines.insert(1, {"t": "act/progress", "at": WALL + 1, "b": {"id": f"{OWN}-0-0", "kind": "move", "what": "nod", "status": "done", "at_us": HOST * 1000, "took_ms": 10}})
    (folder / "record.jsonl").write_text("".join(json.dumps(one) + "\n" for one in lines))
    (folder / "answers.jsonl").write_text("".join(json.dumps(one) + "\n" for one in answers(4000) + [{"whether a skill fits": "made-up-skill: it is a made-up moment for it\nanother-skill: it is time for the other one\nanother-skill: once more"}]))
    (folder / "waits.txt").write_text("\n".join(WAITS) + "\n")
    finds = ["them they look made-up tired", "thing a made-up cup", "who somebody made up"]
    (folder / "found.txt").write_text("".join(f"{WALL + ms} {finds[n % 3]}\n" for n, ms in enumerate(range(45_000, lines[-1]["at"] - WALL, 300_000))))
    (folder / "skills.txt").write_text("made-up-skill: slow quick\nanother-skill\n")
    print(f"{len(plan)} turns, {len(lines)} lines, {len(of_its_own)} ends of its own acts, {(lines[-1]['at'] - lines[0]['at']) / 60_000:.0f} min")


def test():
    now = 10**12
    assert real({"a": Ago(3), "b": [Ago(-2)], "c": 3}, now) == {"a": now - 3_000_000, "b": [now + 2_000_000], "c": 3}
    world = turned(WORLD, ("self", "light", "on"), False)
    assert world["self"]["light"]["on"] is False and WORLD["self"]["light"]["on"] is True and "on" not in turned(WORLD, ("self", "light", "on"), True)["self"]["light"]
    names = [what for what, _ in turns()]
    assert "air.co2_ppm changed" in names and "signals.in_need_us there" in names and names[2] == "nothing"
    lines, plan = record()
    assert lines == record()[0] and [one["at"] for one in lines if one["t"] == "world/state"] == sorted(one["at"] for one in lines if one["t"] == "world/state")
    assert shapes('  - 12 s ago: "abc"\nIt is N') == {'- N s ago: "…"', "It is N"}
    with tempfile.TemporaryDirectory(prefix="each-fact-once-") as folder:
        write(folder)
        rows = [{"what": "asked", "id": f"{OWN}-{n}{'-fits' if n > 5 else ''}", "at_ms": WALL + n * 1000} for n in range(1, 8)]
        (pathlib.Path(folder) / "day.0.jsonl").write_text("".join(json.dumps(one) + "\n" for one in rows))
        ended = ends(folder)
        assert [(one["id"][len(OWN):], one["what"], one["status"]) for one in (line["b"] for line in ended)] == [("-3-0", "nod", "done"), ("-4-0", "blue", "done"), ("-5-0", "talk", "stopped"), ("-6-fits-0", "another-skill", "done"), ("-7-fits-0", "another-skill", "done")], ended
        with_ends, _ = record(ended)
        listed = [one for line in with_ends if line["t"] == "world/state" for one in (line["b"].get("happened") or {}).get("entries", []) if one.get("ref") == f"{OWN}-5-0"]
        assert sum(line["t"] == "act/progress" for line in with_ends) == 5 and listed[0]["went"] == {"who": "voice", "what": "talk", "outcome": "dropped", "cause": f"{OWN}-5", "why": "others_are_talking"}
        row = {"what": "part", "is": "p", "text": "one\nYour eyes: on it\ntwo"}
        (pathlib.Path(folder) / "day.1.jsonl").write_text(json.dumps(row) + "\n")
        without("Your eyes:", folder, folder + "/copy")
        assert json.loads((pathlib.Path(folder) / "copy/day.1.jsonl").read_text())["text"] == "one\ntwo"
    heard = [one["b"] for one in lines if one["t"] == "hearing/line"]
    last = [one["b"] for one in lines if one["t"] == "world/state"][-1]["happened"]["entries"]
    assert not any("until_us" in one for one in heard) and [one["n"] for one in last] == sorted({one["n"] for one in last}) and last[-1]["n"] > 800
    # The list's own rules (`Happened::check`) that a made-up entry broke once, and the thinking then read none of them.
    for one in last:
        assert ("judged" in one) == (one["kind"] == "judged") and ("went" in one) == (one["kind"] == "outcome") and ("heard" in one) == (one["kind"] == "heard") and one["since_us"] <= one["at_us"], one
    assert len({line["b"]["happened"]["forgot_us"] for line in lines if line["t"] == "world/state" and "forgot_us" in line["b"].get("happened", {})}) == 2
    print("ok", len(plan), "turns")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("folder", nargs="?")
    parser.add_argument("copied", nargs="?")
    parser.add_argument("--without")
    parser.add_argument("--ends")
    parser.add_argument("--lines", help="each question's lines that begin so, with the second it was asked in")
    parser.add_argument("--at", help="the whole text of each question asked between these two seconds, as 6240-6252")
    parser.add_argument("--told", action="store_true")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test()
    if not args.folder:
        parser.error("FOLDER, please")
    if args.without:
        return without(args.without, args.folder, args.copied)
    if args.at:
        since, until = map(float, args.at.split("-"))
        for ms, text in questions(args.folder):
            if since <= (ms - WALL) / 1000 <= until:
                print(f"=== {(ms - WALL) / 1000:.2f}\n{text}")
        return None
    if args.lines:
        for ms, text in questions(args.folder):
            print(f"{(ms - WALL) / 1000:.2f}", *[line.strip()[:200] for line in text.split("\n") if line.strip().startswith(args.lines)][-1:], sep="\t")
        return None
    return told(args.folder) if args.told else write(args.folder, args.ends)


if __name__ == "__main__":
    main()
