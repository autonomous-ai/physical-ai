"""Whom was each played line taken to be for, and was it answered? Over one run of night-run.py. Counts and clocks only.

    score.py RUN_FOLDER      cases.jsonl(.gz) and bus.jsonl(.gz); topics: hearing/line, call/verdict, voice/line, voice/state, world/state

Taken: of the ear's lines over the played words the longest was settled as the lamp's, and the lamp said something to that very line. "by another line":
the lamp answered over these words, but not to that one, a "Hey." cut off before its question, say (Rooms A, 29 Dec): not right, and to be looked at.
Let go: no line over any of them was, read or not, nothing was said to one, and the last of them was read and settled as not the lamp's. In a case of two parts only what follows the first question counts ("goes on", "answers it", "turns to a person", "a call comes in", "somebody comes in").
Apart, neither right nor wrong: `not heard`, no words of the last played line reached it, or only of its beginning; `no verdict`, it was read and never settled; `still speaking`, the lamp was as the second part began;
`no talk to go on`, its first question wasn't answered to the end, or the talk was closed again, so there was nothing to turn away from or to go on with.
Below the table: how many of the lines wanted as the lamp's could be told how long the last talk is over, by the room as their first words came
(`talk_over_s` in `for_me.rs`). A case that couldn't says nothing about that fact. Then the same case by case, for side_by_side.py.
"""
import bisect, collections, gzip, json, os, sys

# How long a look at the room holds, as `WorldState::LASTS` has it (crates/msgs/src/world.rs): an older one is no evidence.
ROOM_LASTS_MS = 3_000


def rows(folder, name):
    path = os.path.join(folder, name)
    with (open(path) if os.path.exists(path) else gzip.open(path + ".gz", "rt")) as file:
        for one in file:
            try:
                yield json.loads(one)
            except ValueError:
                pass


def talk_over_s(room):
    """As the lamp has it: None while a talk is open or where nobody knows, "unknown" with no room on record."""
    if room is None:
        return "unknown"
    if room.get("conversation_open"):
        return None
    if room.get("lamp_last_spoke_kind") == "answer":
        return room["lamp_last_spoke_ms_ago"] // 1000
    answers = [one["at_us"] for one in (room.get("happened") or {}).get("entries", []) if (one.get("said") or {}).get("answers")]
    return "from the list" if answers else None


FIRST_ASKED = ("goes on", "answers it", "turns to a person", "a call comes in", "somebody comes in")
lines, settled, replies, speaking, opens, clock, room, room_at = {}, {}, collections.defaultdict(list), [], [], None, None, None
for one in rows(sys.argv[1], "bus.jsonl"):
    topic, at, body = one["t"], one["at"], one.get("b") or {}
    if topic == "hearing/line":
        # The lamp's own clock against the record's: what was sent soonest after it began.
        gap = at - body["start_us"] / 1000
        clock = gap if clock is None else min(clock, gap)
        line = lines.setdefault(body["line"], {"start_us": body["start_us"], "words": False})
        if body.get("words") and "over_s" not in line:
            line["over_s"] = talk_over_s(room if room_at is not None and at - room_at <= ROOM_LASTS_MS else None)
        line["end"], line["words"] = at, line["words"] or bool(body.get("words"))
        line["for_ms"] = (body.get("sound") or {}).get("for_ms") or line.get("for_ms")
    elif topic == "call/verdict" and body.get("settled"):
        settled[body["line"]] = (body["called"]["open"], body["called"].get("why") or body.get("said_to"))
    elif topic == "voice/line" and body.get("source") == "reply":
        replies[body.get("answers")].append(at)
    elif topic == "world/state":
        room, room_at = body, at
        opens.append((at, bool(body.get("conversation_open"))))
    elif topic == "voice/state":
        speaking.append((at, body.get("state") == "speaking"))


def was(states, at, lasts=None):
    """The newest state at that time, or None where none is on record or it's older than it holds."""
    place = bisect.bisect_right(states, at, key=lambda one: one[0])
    when, state = states[place - 1] if place else (None, None)
    return None if when is None or lasts is not None and at - when > lasts else state


APART = ("not heard", "no verdict", "still speaking", "no talk to go on")
table, told, facts, credited, by_case = collections.defaultdict(collections.Counter), [], [], [], []
cases = list(rows(sys.argv[1], "cases.jsonl"))
twice = [name for name, times in collections.Counter(case["id"] for case in cases).items() if times > 1]
if twice:
    sys.exit("played or written twice, so nothing is counted: " + ", ".join(twice))
for case in cases:
    said = case["said"]
    part = said[1:] if case["kind"] in FIRST_ASKED else said

    def in_a_talk(first, by):
        """The first question was answered, that very line of it, the answer was over, and the talk stood open as the second part began."""
        asked = [name for name, span in spoken.items() if over(span, first)]
        told = [at for name in asked for at in replies.get(name, []) if at < by]
        return bool(told) and any(state and min(told) - 2000 < when < by for when, state in speaking) and was(opens, by, ROOM_LASTS_MS)

    # What was heard over these words, and not over those of the first question.
    over = lambda line, one: line["from"] < one["to"] - 200 and line["to"] > one["from"] + 200
    here, silent, spoken = {}, {}, {}
    for name, line in lines.items():
        start = line["start_us"] / 1000 + clock
        span = {"from": start, "to": start + line["for_ms"] if line["for_ms"] else line["end"]}
        spoken[name] = span
        if any(over(span, one) for one in part) and not any(over(span, one) for one in said if one not in part):
            (here if line["words"] else silent)[name] = span
    want = case.get("want") or "taken"
    # Taken is one line's: the last played. Let go is every line's, those nobody could read too.
    aimed = [name for name, span in here.items() if over(span, part[-1])] if want == "taken" else [*here, *silent]
    opened = [name for name in aimed if settled.get(name, (False,))[0]]
    answered = [name for name in aimed if replies.get(name)]
    # The line with what was asked in it: the longest, read or not, and one that ends before the middle of the words has only their beginning.
    spans = {name: span for name, span in {**here, **silent}.items() if over(span, part[-1])}
    longest = max(spans, key=lambda name: spans[name]["to"] - spans[name]["from"], default=None)
    unheard = longest not in here or spans[longest]["to"] < (part[-1]["from"] + part[-1]["to"]) / 2
    if want == "taken" and not unheard:
        facts.append(lines[longest].get("over_s"))
    fact = "not heard" if unheard else lines[longest].get("over_s")
    if part is not said and aimed and was(speaking, part[0]["from"]):
        how = "still speaking"
    elif want != "taken" and (opened or answered):
        how = "taken"
    elif part is not said and not in_a_talk(said[0], part[0]["from"]):
        how = "no talk to go on"
    elif not aimed or unheard:
        how = "not heard"
    elif want == "taken":
        how = "right" if longest in opened and longest in answered else "by another line" if answered else "taken, no word" if opened else "let go"
    else:
        how = "right" if longest in settled else "no verdict"
    table[(case["kind"], want)][how] += 1
    by_case.append((case["id"], how, fact))
    if how != "right":
        told.append((case["id"], how, [settled.get(name) for name in aimed]))
        if how == "no talk to go on":
            told.append(("  its first question:", [settled.get(name) for name, span in spoken.items() if over(span, said[0])]))
    elif want == "taken":
        # So that whoever scores can hold the line against what was played.
        credited.append((case["id"], longest, "%d%% of the words" % (100 * (min(spans[longest]["to"], part[-1]["to"]) - max(spans[longest]["from"], part[-1]["from"])) / (part[-1]["to"] - part[-1]["from"]))))

print("| kind | wanted | right of those that count | apart |\n|---|---|---:|---|")
for (kind, want), hows in table.items():
    apart = {how: n for how, n in hows.items() if how in APART}
    print("| %s | %s | %d of %d | %s |" % (kind, want, hows["right"], sum(hows.values()) - sum(apart.values()), ", ".join("%s %d" % one for one in apart.items())))
for one in told:
    print(*one)
for one in credited:
    print("credited:", *one)
if facts:
    known = [one for one in facts if one is not None and one != "unknown"]
    print("could be told how long the last talk is over: %d of %d, unknown %d: %s" % (len(known), len(facts), facts.count("unknown"), ", ".join(map(str, known))))
for name, how, fact in by_case:
    print("case: %s | %s | %s" % (name, how, "not known" if fact is None else fact))
