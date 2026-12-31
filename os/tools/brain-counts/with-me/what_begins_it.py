#!/usr/bin/env python3
"""A thought is to begin only for a reason that's a fact, 251 an hour down to 40 (Brain Loop's list, 8260845283 on #13392, 1 January). By that list 80 of 207 were left at 13:30 of 31 December, and 44 of these were only "all else". Which facts are they, with whom there, and
which of what both readers found fitting begins at once? From the lamp's own record; no model is asked and no word is printed.

    python3 -B what_begins_it.py RECORD --from "2026-12-31 13:30" --to "2026-12-31 14:30" --bus FILE... [--sheet FOLDER --part desk --marks A.txt B.txt]
    python3 -B what_begins_it.py --test
    topics: body/joint_states world/events, and with --sheet act/request act/progress mind/decision voice/line thought/step

**A row** is what the lamp's record has as the reason (`new`), and more nearly:
- *looked*, *a place*: which find, as `interested.py` has it. Its "no find by its record" is told apart: the look saw only what somebody does or who is near · it says that nothing changed · no look is in the record between the two thoughts · no joints for that place
- *event*: which one, by `world/events` since the thought before was asked. Of several the first in `EVENTS`, so that each thought has one row. *Later builds would say it themselves; that day's didn't.*
**Where:** `near`, somebody by the word of the world's `people` · `in view or heard`, a face, or somebody is taken to be here or has spoken within two minutes · `nobody`.
**At once or gathered** is that list, with what Brain Loop said of the open kinds (8261174685), as `151283e80c` has it. A thing that wasn't here before begins one by the look's own word `new`, whether or not an older look had such a thing. What nobody has named is `not in the list`, and is counted as at once.

**Gathered thoughts begin one as well:** once twelve wait. So for every twelve reasons that wait with none at once between them one more is counted.

**Somebody by a look:** 24 of the 53 at 13:30. For each: how long since a sense had last told that somebody came or left (`arrived`, `left`), whether that was in the thought just before, and whether anybody is near. *One whom the senses told of a moment ago is the same visit a second time; one of whom they told nothing passes by, or is only in the look.*

**No bar of its own: it's to be seen where the 40 is won.** Told is whether 40 holds, for what's at once and for the full ones with it.

*What it can't say:* whether a lamp that thinks less often would have had the same reasons, as a third of the places came by its own moves. Nor what comes between two thoughts that were asked close together: today the second one would often be told in the first."""
import argparse, bisect, collections, csv, datetime, json, pathlib, re, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "qwen")]
import interested  # noqa: E402
import what_it_sees as sees  # noqa: E402
import what_was_lost as lost  # noqa: E402
import what_would_i_miss as miss  # noqa: E402
import whose_new_place as whose  # noqa: E402
import would_a_friend as friend_  # noqa: E402
from with_me import MINUTE, ZONE, of, rows as record_rows  # noqa: E402

WANTED, FULL = 40, 12
AT_ONCE, GATHERED, UNNAMED = "at once", "gathered", "not in the list"
WHERE = ("near", "in view or heard", "nobody")
AGO = ((10_000, "under 10 s before"), (MINUTE, "under a minute"), (5 * MINUTE, "under five"), (float("inf"), "longer ago, or never"))
DOES, NOTHING, NO_LOOK, NO_JOINTS = "only what somebody does, or who is near", "its look says that nothing changed", "no look between the two thoughts", "a place without its joints"
FIRST = "a thing that wasn't here before"
# The more a reason is somebody's, the earlier it stands: the first that is there names the thought.
EVENTS = {**dict.fromkeys(("called", "arrived", "left", "known", "touch", "hand_on", "hand_off", "hand_raised", "conversation", "conversation_over", "laughed", "sudden_sound", "task_ended"), AT_ONCE),
          **dict.fromkeys(("muted", "unmuted", "slide_shut", "slide_open", "quiet_hours", "quiet_hours_over", "health"), AT_ONCE), **dict.fromkeys(("room_quiet", "room_busy", "air"), GATHERED)}
FINDS = {"somebody": AT_ONCE, FIRST: AT_ONCE, "gone": GATHERED, "moved or changed": GATHERED, "a place new to it": GATHERED, "a place it knows": GATHERED, DOES: GATHERED, NOTHING: GATHERED, NO_LOOK: UNNAMED, NO_JOINTS: GATHERED}
# What the record's word is by the list; any other is a thing that it had said it waits for, or a program's own word, and is told as it stands.
WORDS = {"light": GATHERED, "the air": GATHERED, "a feeling": GATHERED, "a meal": GATHERED, "music": GATHERED, "gathered": AT_ONCE, "first": UNNAMED, "clock": UNNAMED}


def place(world):
    lately = of(world, "heard", "spoke_ms_ago")
    if any(one.get("near") for one in world.get("people") or [] if isinstance(one, dict)):
        return WHERE[0]
    heard = isinstance(lately, (int, float)) and lately < 2 * MINUTE
    return WHERE[1] if (world.get("people_in_view") or 0) > 0 or of(world, "here", "someone") is True or heard else WHERE[2]


def the_worlds(folder):
    """{a thought's id: the world it was told}"""
    return {row.get("id"): of(row, "words", "world") or {} for row in record_rows(folder) if row.get("by") == "stream" and row.get("what") == "facts"}


def no_find(one, since, looks):
    if one["new"] == "a place":
        its = [look for look in looks if look["new"] == "never seen" and one["at"] - lost.LOOKED_MS <= look["taken"] <= one["at"]]
        return NO_JOINTS if its else NO_LOOK
    ended = [interested.fields(look["text"]) for look in looks if since < look["ended"] <= one["at"]]
    if not ended:
        return NO_LOOK
    return DOES if any(said.get("changed", "").lower().startswith("yes") for said in ended) else NOTHING


def is_first(since, until, looks):
    """Whether one of the finds between them wasn't here before by the look's own word (`names_new`); else all that wasn't there any more is gone."""
    said = [interested.fields(look["text"]).get("thing", "") for look in looks if since < look["ended"] <= until]
    return FIRST if any(re.match(r"(?i)\W*new\b", thing) for thing in said) else "gone"


def reason(one, since, looks, times, poses, events):
    """(the record's word, more nearly, by the list)"""
    word = one["new"] or "not said"
    if word in ("looked", "a place"):
        kind = interested.why(one, since, looks, times, poses)
        if word == "looked" and kind.startswith("a thing"):
            kind = is_first(since, one["at"], looks)
        kind = no_find(one, since, looks) if kind == "no find by its record" else kind
        return word, kind, FINDS[kind]
    if word == "event":
        begin, end = (bisect.bisect_right(events, (at, "~")) for at in (since, one["at"]))
        been = {kind for _, kind in events[begin:end]}
        kind = next((kind for kind in EVENTS if kind in been), None)
        return word, kind or "none that begins one is in the record", EVENTS.get(kind, UNNAMED)
    return word, "", WORDS.get(word, AT_ONCE)


def count(thoughts, looks, times, poses, events, worlds, inside):
    """[(the thought, its word, more nearly, by the list, where, did something)]"""
    out, since = [], float("-inf")
    for one in thoughts:
        if inside(one["at"]):
            out.append((one, *reason(one, since, looks, times, poses, events), place(worlds.get(one["id"], {})), bool(lost.its_acts(one["text"]))))
        since = one["at"]
    return out


def full_ones(rows):
    """How many begin because as much waits as one is told whole."""
    waits = full = 0
    for row in rows:
        waits = waits + 1 if row[3] == GATHERED else 0
        if waits == FULL:
            waits, full = 0, full + 1
    return full


def tell(rows):
    by = collections.defaultdict(lambda: [0] * 5)
    for _, word, more, lists, where, did in rows:
        its = by[lists, word, more]
        its[0] += 1
        its[1 + WHERE.index(where)] += 1
        its[4] += did
    order = (AT_ONCE, UNNAMED, GATHERED)
    print("| by the list | what began it | more nearly | thoughts | " + " | ".join(WHERE) + " | did something |\n|---|---|---|" + "---:|" * 5)
    for (lists, word, more), its in sorted(by.items(), key=lambda one: (order.index(one[0][0]), -one[1][0], one[0])):
        print(f"| {lists} | {word} | {more} | " + " | ".join(map(str, its)) + " |")
    print()
    for lists in order:
        its = [row for row in rows if row[3] == lists]
        print(f"- **{lists}: {len(its)}** · " + " · ".join(f"{name} {sum(row[4] == name for row in its)}" for name in WHERE) + f" · did something {sum(row[5] for row in its)}")
    named, open_, full = sum(row[3] == AT_ONCE for row in rows), sum(row[3] == UNNAMED for row in rows), full_ones(rows)
    held = named + full <= WANTED, named + open_ + full <= WANTED
    print(f"\n{len(rows)} thoughts → {named} by the list's own words, {open_} it doesn't name, {full} as enough waits: **{named + open_ + full}**")
    print(f"**at most {WANTED}: {'HELD' if held[1] else 'only if the list says what of the unnamed waits' if held[0] else 'MISSED, by what is at once alone'}**")
    return named, open_, full


def again(rows, events, looks):
    """{(what the look says, how long since a sense told of anybody, where, whether the look has somebody at its desk): [thoughts, a thought begun by that came just before, did something]}"""
    told = [at for at, kind in events if kind in ("arrived", "left")]
    out = collections.defaultdict(lambda: [0, 0, 0])
    for n, (one, word, more, _, where, did) in enumerate(rows):
        if (word, more) != ("looked", "somebody"):
            continue
        since = rows[n - 1][0]["at"] if n else float("-inf")
        said = [interested.fields(look["text"]).get("who", "").lower() for look in looks if since < look["ended"] <= one["at"]]
        near = [interested.fields(look["text"]).get("near", "").lower() for look in looks if since < look["ended"] <= one["at"]]
        near = "at its desk: yes" if any(word.startswith("yes") for word in near) else "at its desk: no" if any(near) else "not asked"
        how = "came" if any(re.match(r"\W*came\b", who) for who in said) else "left"
        last = bisect.bisect_right(told, one["at"]) - 1
        ago = one["at"] - told[last] if last >= 0 else float("inf")
        its = out[how, next(name for most, name in AGO if ago < most or most == float("inf")), where, near]
        its[0] += 1
        its[1] += bool(n) and rows[n - 1][2] in ("arrived", "left")
        its[2] += did
    return out


def tell_again(found):
    print("\n| a look found somebody | a sense had told of anybody coming or leaving | where | by the look itself | thoughts | right behind the thought that this began | did something |\n|---|---|---|---|---:|---:|---:|")
    names = [name for _, name in AGO]
    for (how, ago, where, near), its in sorted(found.items(), key=lambda one: (one[0][0], names.index(one[0][1]), WHERE.index(one[0][2]), one[0][3])):
        print(f"| {how} | {ago} | {where} | {near} | " + " | ".join(map(str, its)) + " |")


def tell_letters(rows, did, letter):
    """What both readers found fitting, by what had begun its thought."""
    known, by, strange = {row[0]["id"]: row for row in rows}, collections.Counter(), 0
    for at, name, _ in did:
        if letter.get(at) != "fitting":
            continue
        row = miss.of_its_thought(name, known)
        strange += row is None
        if row:
            by[row[3], " · ".join(filter(None, row[1:3]))] += 1
    print("\n| what both readers found fitting, begun by | by the list | things |\n|---|---|---:|")
    for (lists, name), n in sorted(by.items(), key=lambda one: (one[0][0], -one[1])):
        print(f"| {name} | {lists} | {n} |")
    print(f"\n**{sum(n for (lists, _), n in by.items() if lists == AT_ONCE)} at once, {sum(n for (lists, _), n in by.items() if lists == UNNAMED)} not named, {sum(n for (lists, _), n in by.items() if lists == GATHERED)} gathered**; {strange} whose thought isn't in the record")
    return by


def test():
    pose = dict.fromkeys(whose.NAMES, 0.0)
    look = lambda at, changed, thing="no", who="no": {"taken": at, "at": at, "ended": at + 500, "new": "another", "text": f"changed: {changed}\nthing: {thing}\nwho: {who}\nseen: a desk"}  # noqa: E731
    looks = [look(1_000, "yes", "moved, a cup"), look(10_000, "yes"), look(20_000, "no"), look(30_000, "yes", who="came, a man"), look(100_000, "yes", "new, a cup"), look(110_000, "yes", "gone, the cup")]
    given = [(2_000, "looked"), (11_000, "looked"), (21_000, "looked"), (25_000, "looked"), (31_000, "looked"), (40_000, "event"), (50_000, "event"), (60_000, "event"), (70_000, "a look"), (80_000, "their call"), (90_000, None), (101_000, "looked"), (111_000, "looked")]
    thoughts = [{"id": f"r-{n}", "at": at, "new": new, "cause": "change", "text": "actions:\n- look: left" if n == 5 else "actions: none"} for n, (at, new) in enumerate(given)]
    events = sorted([(39_000, "facing"), (38_000, "laughed"), (39_500, "arrived"), (49_000, "room_quiet"), (59_000, "facing")])
    worlds = {"r-0": {"people": [{"near": True}]}, "r-1": {"people_in_view": 1, "people": [{"near": False}]}, "r-2": {"here": {"someone": True}}, "r-3": {"heard": {"spoke_ms_ago": 5_000}}, "r-4": {"heard": {"spoke_ms_ago": 500_000}}}
    rows = count(thoughts, looks, [0], [pose], events, worlds, lambda at: True)
    assert [row[2] for row in rows] == ["moved or changed", DOES, NOTHING, NO_LOOK, "somebody", "arrived", "room_quiet", "none that begins one is in the record", "", "", "", FIRST, "gone"], [row[2] for row in rows]
    assert [row[3] for row in rows] == [GATHERED, GATHERED, GATHERED, UNNAMED, AT_ONCE, AT_ONCE, GATHERED, UNNAMED, AT_ONCE, AT_ONCE, AT_ONCE, AT_ONCE, GATHERED], [row[3] for row in rows]
    assert [row[4] for row in rows][:6] == [WHERE[0], WHERE[1], WHERE[1], WHERE[1], WHERE[2], WHERE[2]] and [row[5] for row in rows].count(True) == 1
    assert full_ones([rows[0]] * 25) == 2 and full_ones(([rows[0]] * 11 + [rows[4]]) * 3) == 0
    assert tell(rows) == (6, 2, 0) and tell(rows * 5)[0] == 30
    did = [(100, "r-4", []), (200, "r-0-fits", []), (300, "r-1", []), (400, "x-9", []), (500, "r-5", [])]
    by = tell_letters(rows, did, {100: "fitting", 200: "fitting", 300: "needless", 400: "fitting", 500: "fitting"})
    assert by == {(AT_ONCE, "looked · somebody"): 1, (GATHERED, "looked · moved or changed"): 1, (AT_ONCE, "event · arrived"): 1}, by
    # The look finds the one who arrived two seconds before, behind the thought which that had begun.
    twice = [{**thoughts[5], "id": "s-1", "at": 28_500}, thoughts[4]]
    found = again(count(twice, looks, [0], [pose], [(28_000, "arrived")], worlds, lambda at: True), [(28_000, "arrived")], looks)
    assert found == {("came", AGO[0][1], WHERE[2], "not asked"): [1, 1, 0]}, found
    assert {key: its[0] for key, its in again(rows, events, looks).items()} == {("came", AGO[3][1], WHERE[2], "not asked"): 1}
    at_desk = [{**look, "text": look["text"] + "\nnear: yes"} for look in looks]
    assert [key[3] for key in again(rows, events, at_desk)] == ["at its desk: yes"]
    tell_again(found)
    with tempfile.TemporaryDirectory() as folder:
        record = [{"what": "facts", "at_ms": 1, "words": {"world": {"people_in_view": 2}}}]
        # The answer about a skill is no thought.
        for name, cause in (("r-1", "change"), ("r-1-fits", "skills")):
            record += [{"id": name, "what": "asked", "at_ms": 2, "facts": {"cause": cause}}, {"id": name, "what": "answered", "at_ms": 3, "facts": {"ended": "whole"}, "words": {"text": "none"}}]
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(json.dumps({"by": "stream", "id": "r-1", **row}) for row in record) + "\n")
        assert the_worlds(folder) == {"r-1": {"people_in_view": 2}} and [one["id"] for one in lost.the_thoughts(folder)[0]] == ["r-1"]
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="begin")
    given.add_argument("--to")
    given.add_argument("--bus", nargs="+")
    given.add_argument("--sheet", type=pathlib.Path)
    given.add_argument("--part")
    given.add_argument("--marks", nargs=2, type=pathlib.Path)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not all((given.record, given.begin, given.to, given.bus)) or bool(given.sheet) != bool(given.part and given.marks):
        sys.exit(__doc__)
    since, until = (int(sees.moment_of(text)) for text in (given.begin, given.to))
    # The joints of the whole record: which place it had been at before.
    _, times, poses = whose.read(given.bus, set())
    real_talk = friend_.lost_remarks.real_talk
    real_talk.WANTED = friend_.TOPICS
    told = sorted((row for file in given.bus for row in real_talk.rows(file) if since - 600_000 <= row[0] < until), key=lambda row: row[0])
    events = sorted((at, str(body.get("kind"))) for at, topic, body in told if topic == "world/events")
    thoughts, looks = lost.the_thoughts(given.record)
    worlds = the_worlds(given.record)
    rows = count(thoughts, looks, times, poses, events, worlds, lambda at: since <= at < until)
    if not (rows and times and events):
        sys.exit(f"NO COUNT: {len(rows)} thoughts, {len(times)} readings of the joints, {len(events)} events")
    print(f"{datetime.datetime.fromtimestamp(since / 1000, ZONE):%d %b, %H:%M} on; {sum(row[0]['id'] in worlds for row in rows)} of {len(rows)} thoughts with their world, {len(events)} events\n")
    tell(rows)
    tell_again(again(rows, events, looks))
    if given.sheet:
        key = json.loads((given.sheet / "key.json").read_text())
        with open(given.sheet / "doings.csv", encoding="utf-8") as file:
            letter = miss.letters(key, list(csv.DictReader(file)), given.part, [friend_.read_marks(path.read_text(), len(key["rows"]))[0] for path in given.marks])
        tell_letters(rows, [one for one in friend_.doings(told) if since <= one[0] < until], letter)


if __name__ == "__main__":
    main()
