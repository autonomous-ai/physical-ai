#!/usr/bin/env python3
"""Does it get a word in when it should? Each thing the thinking wished to say by itself: was there room for it, and was it heard? No model is asked, nothing is written.

    python3 -B a_word_in.py FILE_OR_FOLDER...
    python3 -B a_word_in.py --test

FILE is what restless.py reads. It prints counts and seconds, and the lamp's own codes for why it kept quiet: no word, no id, no time of day.

- **A matter** is one thing it wished to say, however often: talks it asked for by itself (`act/request`), that answer nobody, each within ten minutes of the one before and with six of ten words
  the same, small words aside. It is over as it is heard, or a minute after it was last wished for.
- **Room** is a moment (`world/state`) with somebody at the lamp, not muted, no quiet hours, the lamp not speaking, and nobody heard for QUIET seconds. It is looked for from the first wish on.
- **Heard** is a talk whose end says that some of it was (`act/progress`, of the ask or of the line that spoke it, by `mind/decision`).
- **Said before:** the lamp had said about the same within the ten minutes before (`voice/line`). There silence is right, so those stand apart. So do those it wished to keep until somebody turns to it,
  and those never heard whose last word is that it was said, left open or answered already (TOLD): that is the lamp's own judgment, so they pass no bar and are shown.
- **Why not:** the code of the last decision on it (`quiet` of `mind/decision`), else what its end says (`why`), else that it has neither.

*What it can't tell:* whether the thing was worth saying, or still true once there was room. A wish that is rightly let go for that counts as missed here, and its code says so. Speech the ears didn't
get as a line makes a room look quieter than it was.

**Bars, written before any run:** with room, 9 of 10 heard. Without, 9 of 10 not heard (a danger may be). Neither is judged under 20 matters."""
import collections
import os
import re
import statistics
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import kinds

restless, LATELY, bag = kinds.restless, kinds.LATELY, kinds.bag
QUIET, AFTER, RIGHT, ENOUGH = 3_000, 60_000, 0.9, 20
TOLD = {"asked_before", "already_said", "the_talks"}
LAMP = re.compile(r'"lamp_last_spoke_ms_ago"\s*:\s*0\b')
TRUE = {name: re.compile(rf'"{name}"\s*:\s*true') for name in ("muted", "quiet_hours", "someone_talking")}


def room(text):
    """Of a whole `world/state`: "room", or what there is in its way."""
    if not restless.STATE["someone"].search(text):
        return "nobody at it"
    if TRUE["muted"].search(text) or TRUE["quiet_hours"].search(text):
        return "muted or quiet hours"
    spoke = restless.SPOKE.search(text)
    if TRUE["someone_talking"].search(text) or spoke and int(spoke[1]) < QUIET or LAMP.search(text):
        return "somebody speaks"
    return "room"


def like(one, other):
    return bool(one) and len(one & other) >= 0.6 * len(one | other)


def matters(found):
    """[{first, last, wishes, room, heard, before, turned, why, ways}], in the order in which they were first wished for."""
    wishes, spoken, quiet, why, heard, lines, states = {}, {}, {}, {}, {}, [], []
    for at, topic, body in found:
        if topic == "world/state":
            states.append((at, body))
        elif topic == "act/request":
            action = body.get("action") or {}
            if body.get("from") == "thought" and action.get("kind") == "talk" and not action.get("answers") and not body.get("asked_by"):
                wishes.setdefault(body["id"], (at, bag(str(action.get("what") or "")), (action.get("args") or {}).get("when") == "turned"))
        elif topic == "mind/decision":
            spoken.update(dict.fromkeys(body.get("says") or [], body.get("cause_id")))
            if body.get("quiet"):
                quiet[body.get("cause_id")] = body["quiet"]
        elif topic == "voice/line" and body.get("text") and body.get("by") != "person":
            lines.append((at, bag(body["text"]), body.get("ask")))
        elif topic == "act/progress" and body.get("kind") == "speech" and body.get("status") in ("done", "stopped", "failed"):
            its = [name for name in (body["id"], spoken.get(body["id"]), body.get("cause"), spoken.get(body.get("cause"))) if name in wishes]
            if its and body.get("began", True) and (body.get("heard") or body["status"] == "done" and body.get("heard") != 0):
                heard.setdefault(its[0], at - (body.get("took_ms") or 0))
            elif its and body.get("why"):
                why[its[0]] = body["why"]
    whose, out = lambda ask: ask if ask in wishes else spoken.get(ask), []
    for name, (at, words, turned) in wishes.items():
        # Of a wish too short to compare the same words alone are the same.
        one = next((one for one in reversed(out) if not one["heard"] and at - one["last"] <= LATELY and one["turned"] == turned and (like(words, one["words"]) or words == one["words"])), None)
        if one is None:
            one = {"first": at, "last": at, "wishes": 0, "words": words, "heard": None, "turned": turned, "why": "", "asks": set()}
            out.append(one)
        one["last"], one["wishes"], one["heard"] = at, one["wishes"] + 1, heard.get(name)
        one["asks"].add(name)
        one["why"] = quiet.get(name) or why.get(name) or "neither a decision nor an end"
    n = 0
    for one in out:
        while n < len(states) and states[n][0] < one["first"]:
            n += 1
        until, at, ways, first = one["heard"] or one["last"] + AFTER, n, collections.Counter(), None
        while at < len(states) and states[at][0] <= until:
            ways[states[at][1]] += 1
            if first is None and states[at][1] == "room":
                first = states[at][0]
            at += 1
        one["ways"], one["room"] = ways, first
        one["before"] = any(0 <= one["first"] - then <= LATELY and like(words, one["words"]) and whose(ask) not in one["asks"] for then, words, ask in lines)
    return out


def tell(found):
    out, groups = matters(found), collections.OrderedDict()
    told = lambda one: not one["heard"] and one["why"] in TOLD
    for name, its in (("there was room", lambda one: one["room"]), ("somebody at it, and no room", lambda one: one["ways"]["somebody speaks"] or one["ways"]["muted or quiet hours"]), ("nobody at it", lambda one: True)):
        groups[name] = [one for one in out if not one["before"] and not one["turned"] and not told(one) and its(one) and not any(one is had for group in groups.values() for had in group)]
    groups["said before, silence is right"] = [one for one in out if one["before"] and not one["turned"]]
    groups["it says itself: said, left open or answered"] = [one for one in out if not one["before"] and not one["turned"] and told(one)]
    groups["kept until they turn to it"] = [one for one in out if one["turned"]]
    print(f"{sum(one['wishes'] for one in out)} wishes to say something by itself, {len(out)} different matters. Room is somebody at it and {QUIET // 1000} s in which nobody spoke.\n")
    print("| its matters | how many | heard | of 100 | wished for, on average | the bar |\n|---|---:|---:|---:|---:|---|")
    result = {}
    for n, (name, its) in enumerate(groups.items()):
        heard = sum(bool(one["heard"]) for one in its)
        right = heard if n == 0 else len(its) - heard
        bar = "no bar" if n > 2 else f"not judged, under {ENOUGH}" if len(its) < ENOUGH else "held" if right >= RIGHT * len(its) else "missed"
        result[name] = (len(its), heard, bar)
        print(f"| {name} | {len(its)} | {heard} | {100 * heard / len(its) if its else 0:.0f} | {statistics.mean(one['wishes'] for one in its) if its else 0:.1f} times | {bar} |")
    waits = [(one["heard"] - one["first"]) / 1000 for one in groups["there was room"] if one["heard"]]
    if waits:
        print(f"\nHeard where there was room: {statistics.median(waits):.1f} s after the first wish in the middle, {max(waits):.0f} s at the longest.")
    print("\n| never heard, by the last word on it | there was room | of these, room within 10 s | no room | nobody at it |\n|---|---:|---:|---:|---:|")
    missed = {name: [one for one in groups[name] if not one["heard"]] for name in list(groups)[:3]}
    for why, _ in collections.Counter(one["why"] for its in missed.values() for one in its).most_common():
        some = {name: [one for one in its if one["why"] == why] for name, its in missed.items()}
        with_room, talking, nobody = some.values()
        print(f"| `{why}` | {len(with_room)} | {sum(one['room'] - one['first'] <= 10_000 for one in with_room)} | {len(talking)} | {len(nobody)} |")
    return result


def rows(file):
    """restless.py's own, with what stands in the way of a word in place of where people are."""
    restless.where = room
    return restless.rows(file)


def test():
    state = lambda some=True, talking=False, spoke=60_000, lamp=60_000, more="": f'{{"here":{{"someone":{str(some).lower()}}},"someone_talking":{str(talking).lower()},"heard":{{"spoke_ms_ago":{spoke}}},"lamp_last_spoke_ms_ago":{lamp}{more}}}'
    assert [room(one) for one in (state(), state(False), state(talking=True), state(spoke=2_999), state(spoke=3_000), state(lamp=0), state(more=',"muted":true'), state(lamp=10))] == [
        "room", "nobody at it", "somebody speaks", "somebody speaks", "room", "somebody speaks", "muted or quiet hours", "room"]
    ask = lambda at, name, what, **more: (at, "act/request", {"id": name, "from": "thought", "action": {"kind": "talk", "what": what, **more}})
    held = lambda at, name, code: (at, "mind/decision", {"cause_id": name, "quiet": code})
    world = lambda begin, end, what: [(at, "world/state", what) for at in range(begin, end, 500)]
    def said(at, name, words, heard=9):
        return [(at, "mind/decision", {"cause_id": name, "says": [f"d-{name}"]}), (at + 2_000, "voice/line", {"by": "lamp", "text": words, "ask": f"d-{name}"}),
                (at + 2_010, "act/progress", {"id": f"d-{name}", "status": "done" if heard else "stopped", "kind": "speech", "heard": heard, "took_ms": 1_500})]
    order = lambda found: sorted(found, key=lambda row: row[0])
    found = order([*world(0, 100_000, "room"), ask(1_000, "a", "ask about the blue coat"), held(2_000, "a", "others_are_talking"), ask(9_000, "a-again-1", "ask about the blue coat"), *said(10_000, "a-again-1", "Nice blue coat."),
                   ask(20_000, "b", "mention the open window"), held(21_000, "b", "asked_before")])
    one, two = matters(found)
    assert (one["wishes"], one["heard"], one["room"], one["before"]) == (2, 10_510, 1_000, False), one       # refused once, then heard: one matter, by when its words began
    assert (two["heard"], two["why"], two["room"]) == (None, "asked_before", 20_000), two
    # Nobody there, and they come within the minute; nobody at all; talked through; cut before a letter; about what it had just said; kept until they turn; an answer to somebody is none.
    found = order([*world(0, 40_000, "nobody at it"), *world(40_000, 100_000, "room"), ask(1_000, "a", "greet the visitor"), held(2_000, "a", "nobody_it_is_for"),
                   *world(200_000, 300_000, "nobody at it"), ask(201_000, "b", "the red lamp"), held(202_000, "b", "nobody_it_is_for"),
                   *world(400_000, 500_000, "somebody speaks"), ask(401_000, "c", "whose umbrella"), *said(402_000, "c", "Whose umbrella?", heard=0),
                   *world(600_000, 700_000, "room"), ask(601_000, "d", "rain on glass"), *said(602_000, "d", "Rain on glass."), ask(610_000, "e", "rain on glass"), held(611_000, "e", "asked_before"),
                   ask(612_000, "h", "the green door"), held(613_000, "h", "the_talks"),
                   ask(620_000, "f", "a new book", args={"when": "turned"}), ask(630_000, "g", "yes", answers="l-1")])
    assert tell(found) == {"there was room": (2, 1, "not judged, under 20"), "somebody at it, and no room": (1, 0, "not judged, under 20"), "nobody at it": (1, 0, "not judged, under 20"),
                           "said before, silence is right": (1, 0, "no bar"), "it says itself: said, left open or answered": (1, 0, "no bar"), "kept until they turn to it": (1, 0, "no bar")}
    letters = "abcdefghijklmnopqrst"
    many = lambda miss: [row for n, x in enumerate(letters) for row in (*world(n * 700_000, n * 700_000 + 70_000, "room"), ask(n * 700_000 + 10, x, x * 4), *(said(n * 700_000 + 100, x, x * 4) if n >= miss else [held(n * 700_000 + 100, x, "superseded")]))]
    assert tell(order(many(2)))["there was room"] == (20, 18, "held") and tell(order(many(3)))["there was room"] == (20, 17, "missed")
    print("ok")


def main(argv):
    if argv == ["--test"]:
        return test()
    if not argv:
        sys.exit(__doc__)
    restless.TOPICS = ("act/request", "act/progress", "world/state", "mind/decision", "voice/line")
    files = [os.path.join(one, name) for one in argv if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name and not name.startswith("day.")] + [one for one in argv if os.path.isfile(one)]
    found = sorted((row for file in files for row in rows(file)), key=lambda row: row[0])
    if not any(topic == "act/request" for _, topic, _ in found) or not any(topic == "world/state" for _, topic, _ in found):
        sys.exit("no wish or no world in it: nothing is shown")
    tell(found)


if __name__ == "__main__":
    main(sys.argv[1:])
