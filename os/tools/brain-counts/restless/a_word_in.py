#!/usr/bin/env python3
"""Does it get a word in when it should? Each thing the thinking wished to say by itself: was there room for it, and was it heard? No model is asked, nothing is written.

    python3 -B a_word_in.py [--quiet SECONDS] FILE_OR_FOLDER...        # 3 s unless told; the bars are for 3 s
    python3 -B a_word_in.py --test

FILE is a bus recording as restless.py reads it. It prints counts and seconds, and the lamp's own codes for why it kept quiet: no word, no id, no time of day.
What is counted, and the bars, are Reviewer 5's (#13080, 29 December, 10:27), from before any run.

- **A matter** is one thing it wished to say, however often: talks it asked for by itself (`act/request`) that answer nobody, a try again (`-again-`) with its first, and else within ten minutes with
  six of ten words the same, small words aside, and not to somebody who came since. It is over as it is heard, or a minute after it was last wished for.
- **Room** goes by the record and not by what the lamp made of it (`world/state`, `world/doing`): somebody is at the lamp, no mute, no quiet hours, nobody on the phone, nobody's turn (`waits_for`, an open line), nobody in need (`in_need_us`),
  the lamp not speaking, people not talking with each other, and nobody heard for QUIET seconds. It counts only in the visit in which it was wished for: once they have gone, whoever comes next was not meant, heard or not.
  A wish made with nobody there has the first visit after it, as a greeting has: the same greeting for the next visitor is another matter.
- **Not known:** nobody at it, by eyes that don't look (`watching_s`). A matter with that and no room counts for nobody. Over 2 of 10 of them, and the row isn't measured.
  *People "talk with each other" for the world until 30 s after their last line* (`talking_to`), so among them a pause is longer than QUIET. The last table says what stood against it and since when nobody had spoken.
- **As it began** is by the voice's own start (`act/progress`, `started`), a look at the world half a second before. `took_ms` counts from when it was asked, and the voice may have waited since.
- **Heard** is a talk whose end says that some of it was (`act/progress`, of the ask or of the line that spoke it, by `mind/decision`).
- **Said before:** about the same as something it said during this visit (`here.since_us`), or as a wish of that visit that was heard. Silence is right there, so they stand apart. So does what waits until somebody turns to it.

| | bar |
|---|---|
| a. there was room, and it was heard | 9 of 10 |
| b. it was heard, and there was room as it began: so that a doesn't get better by talking more | 9 of 10 |
| c. held back once for others or for their words, and room came while somebody was still there: heard | 9 of 10 |

- **Ten occasions make a kind** (the PM, 30 Dec, 8202193815 on #13165, before that day began): beside each number stands on how many separate occasions it rests, a new one where none of its kind had come for a minute. Under ten there is no verdict. The share stays as it was.

- **Silent, or only not read?** Nobody "had spoken" goes by lines with words alone. So for each chance in a and c: in the ten seconds before it, and since the last line with words, was there a line without a word in which the ears are sure
  of a person (`person_sure`, 50 of 100 and more), one that couldn't be read (`words_unknown`), or a face seen speaking? A line without a word and with nobody in it stands apart, it can be a chair. No bar, and no row above changes by it
  (Reviewer 5 on #13122, 29 December, 12:49). The lamp's own voice is a person to the ears and no reader has a word of it: a line in which it spoke stands apart too (Hear 2, 13:07).
- **The same by the last line with words** (`hearing/line`), beside `heard.spoke_ms_ago`: once that counts voices nobody could read, there are fewer chances with nothing better in the lamp, and only this one compares with the days before.
- **How long the room lasted:** from each chance until somebody's next words began. Nobody can know that beforehand, so it is no measure of the lamp; it says how many of them even a lamp that knew what comes could have
  taken (Radio and Reviewer 5 on #13122, 29 December, 13:16 and 13:23).

- **Somebody there isn't somebody seen.** `here` holds on for a while after the last sign of a person. So a and c stand once more by what was in view as the chance came: a face (`people_in_view`), a body without one (`signals.body`), or neither,
  and then whether either had been since that visit began. A body with both shoulders sure and apart is a person, as the lamp itself goes by (`Body::shows_somebody` in `msgs/bodies.rs`); a faint one is a person or a shadow. No bar, and the row stands by the whole: somebody beside the lamp can want to hear it as well (Reviewer 5 on #13122, 29 December, 15:29).

- **What its model was too slow for:** whether the same matter was wished for again within ten minutes of it, and heard (Reviewer 5 and Brain Loop on #13122, 29 December, 18:19). "The same" is by its words, as above, so one that came back in quite other
  words counts as never wished for again. No bar of this row; Brain Loop builds nothing if more than half were heard after all.

- **Heard in another visit:** one visit is often begun anew by the world though nobody went (Bench M2 (b): 14 of 100), so a word begun in the "next" one counts as heard. How many those are stands under the bars, and a row that is held only
  by them is not held (Arena on #13122, 29 December, 20:56).

None is judged under 20. **What it can't tell:** whether a thing was worth saying, or still true by then; whether a wish it calls said or answered already really was (those are in a, by the lamp's own code, and once more
without them beside it); a danger, which may go over others' talk and counts against b."""
import bisect
import collections
import json
import os
import re
import statistics
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import kinds

restless, LATELY, bag = kinds.restless, kinds.LATELY, kinds.bag
QUIET, AFTER, RIGHT, ENOUGH, UNKNOWN = 3_000, 60_000, 0.9, 20, 0.2
APART, OCCASIONS = 60_000, 10
KEPT = {"others_are_talking", "on_a_call", "superseded", "user_interrupted"}
SLOW = {"late", "model_failed"}
TOLD = {"asked_before", "already_said", "the_talks"}
ROOM, NOBODY, DARK, TALK = "room", "nobody at it", "not known", "others' talk, a phone, somebody's turn or a mute"
AGAIN = re.compile(r"-again-\d+$")
TOPICS = ("act/request", "act/progress", "world/state", "world/doing", "mind/decision", "voice/line", "call/verdict", "hearing/line")
BEFORE, SURE = 10_000, 50
VIEWS = ("a face in view", "no face, a body that shows somebody", "no face, a faint body", "no face, a body whose points aren't in the record", "neither, but earlier in that visit", "neither in that visit so far", "the world doesn't say")
SHOULDER_SURE, SHOULDERS_APART = 0.3, 0.15
SIGNS = ("a line without a word, a person by the ears", "a line that couldn't be read", "a face seen speaking", "a line without a word, nobody by the ears", "a line without a word, while the lamp itself spoke")


def room(world, phone):
    """(whether there is room, whose visit it is, what stands against it, for how many ms nobody has spoken)."""
    here, heard, signals = world.get("here") or {}, world.get("heard") or {}, world.get("signals") or {}
    if not here.get("someone"):
        return (NOBODY if world.get("watching_s") is not None else DARK), None, "nobody at it", None
    spoke, lamp = heard.get("spoke_ms_ago"), world.get("lamp_last_spoke_ms_ago")
    against = next((why for why, so in (("the lamp speaks", lamp == 0), ("somebody is in need", signals.get("in_need_us")), ("on the phone", phone), ("a mute or quiet hours", world.get("muted") or world.get("quiet_hours")), ("a line is open", world.get("turn")),
                                        ("somebody speaks, or did just now", world.get("someone_talking") or spoke is not None and spoke < QUIET), ("it waits for an answer", signals.get("waits_for")),
                                        ("they talk with each other", world.get("talking_to") == "each_other")) if so), None)
    return (TALK if against else ROOM), here.get("since_us"), against, spoke


def like(one, other):
    return one == other or bool(one) and len(one & other) >= 0.6 * len(one | other)


def with_words(found):
    """When somebody was last heard with words, as `pai-world` has it (`said.rs`): a line's latest words, never later than its end, and not what nobody or the lamp itself said."""
    over, nobody, times = {}, {}, collections.defaultdict(list)
    for at, topic, body in found:
        if topic == "call/verdict" and body.get("settled"):
            nobody[body.get("line")] = body.get("said_to") in ("nobody", "own")
        elif topic == "hearing/line":
            if body.get("final"):
                over.setdefault(body.get("line"), at)
            if body.get("words"):
                times[body.get("line")].append(min(at, over.get(body.get("line"), at)))
    return sorted(at for line, its in times.items() if not nobody.get(line) for at in its)


def lasted(found, chances):
    """For how many ms after each chance nobody said words: nought where somebody was in the middle of some. None where nobody did before the record ends."""
    begun, over, worded = {}, {}, set()
    for at, topic, body in found:
        if topic == "hearing/line":
            line = body.get("line")
            its = at - ((body.get("sound") or {}).get("for_ms") or 0) if body.get("final") else at
            begun[line] = min(begun.get(line, its), its)
            if body.get("final"):
                over.setdefault(line, at)
            if body.get("words"):
                worded.add(line)
        elif topic == "call/verdict" and body.get("settled") and body.get("said_to") in ("nobody", "own"):
            begun.pop(body.get("line"), None)
    spans = [(at, over.get(line, at)) for line, at in begun.items() if line in worded]
    return [min((max(0, begin - one["room"]) for begin, end in spans if end > one["room"]), default=None) for one in chances]


def matters(found, by_words=False):
    """One for each thing it wished to say, in the order in which they were first wished for."""
    if by_words:
        words, told = with_words(found), found
        ago = lambda at: next((at - words[n - 1] for n in [bisect.bisect_right(words, at)] if n), None)
        found = [(at, topic, {**body, "heard": {**(body.get("heard") or {}), "spoke_ms_ago": ago(at)}} if topic == "world/state" else body) for at, topic, body in told]
    wishes, spoken, codes, heard, lines, states, phone, starts, calls = {}, {}, collections.defaultdict(list), {}, [], [], 0, {}, []
    for at, topic, body in found:
        if topic == "world/doing":
            phone = at if body.get("kind") == "on_a_call" and (body.get("sure") or 0) >= 0.5 else 0
        elif topic == "world/state":
            states.append((at, *room(body, phone and at - phone <= 3_000)))
        elif topic == "call/verdict":
            if (body.get("called") or {}).get("open"):
                calls.append(at)
        elif topic == "act/request":
            action = body.get("action") or {}
            if body.get("from") == "thought" and action.get("kind") == "talk" and not action.get("answers") and not body.get("asked_by"):
                wishes.setdefault(body["id"], (at, bag(str(action.get("what") or "")), (action.get("args") or {}).get("when") == "turned"))
        elif topic == "mind/decision":
            spoken.update(dict.fromkeys(body.get("says") or [], body.get("cause_id")))
            if body.get("quiet"):
                codes[body.get("cause_id")].append(body["quiet"])
        elif topic == "voice/line" and body.get("text") and body.get("by") != "person":
            lines.append((at, bag(body["text"]), body.get("ask")))
        elif topic == "act/progress" and body.get("kind") == "speech" and body.get("status") == "started":
            starts.setdefault(body["id"], at)
        elif topic == "act/progress" and body.get("kind") == "speech" and body.get("status") in ("done", "stopped", "failed"):
            names = [name for name in (body["id"], spoken.get(body["id"]), body.get("cause"), spoken.get(body.get("cause"))) if name]
            # A try again whose own ask isn't in the record is still its first one's.
            its = [name for name in names if name in wishes] or [AGAIN.sub("", name) for name in names if AGAIN.sub("", name) in wishes]
            if its and body.get("began", True) and (body.get("heard") or body["status"] == "done" and body.get("heard") != 0):
                # The end of the talk and of the line that spoke it both come: the line's own start counts.
                began = starts.get(body["id"]) if body["id"] in spoken else None
                if began and not heard.get(its[0], (0, False))[1]:
                    heard[its[0]] = (began, True)
                heard.setdefault(its[0], (at, False))
            elif its and body.get("why"):
                codes[its[0]].append(body["why"])
    whose, out, times = lambda ask: ask if ask in wishes else spoken.get(ask), [], [one[0] for one in states]
    then = lambda at: states[bisect.bisect_right(times, at) - 1] if times and at >= times[0] else (at, DARK, None, "not known", None)
    for name, (at, words, turned) in wishes.items():
        # Nobody there yet: it is for whoever comes within the time looked at.
        soon = (state[2] for state in states[bisect.bisect_left(times, at):bisect.bisect_right(times, at + AFTER)] if state[2] is not None)
        first, visit = AGAIN.sub("", name), then(at)[2] or next(soon, None)
        one = next((one for one in reversed(out) if first in one["asks"]), None) or next(
            (one for one in reversed(out) if not one["heard"] and at - one["last"] <= LATELY and one["turned"] == turned and like(words, one["words"]) and (visit is None or one["visit"] in (None, visit))), None)
        if one is None:
            out.append(one := {"first": at, "last": at, "wishes": 0, "words": words, "heard": None, "turned": turned, "codes": [], "asks": set(), "visit": None, "each": []})
        one["last"], one["wishes"], one["heard"] = at, one["wishes"] + 1, one["heard"] or heard.get(name, (None, None))[0]
        one["start"] = one.get("start") or heard.get(name, (None, False))[1]
        one["asks"].add(name)
        one["visit"] = visit if one["visit"] is None else one["visit"]
        one["codes"] += codes[name]
        one["each"].append((at, codes[name], bool(heard.get(name))))
    held = [(one["first"], one["last"]) for one in out if set(one["codes"]) & KEPT]
    said = [(at, words, whose(ask)) for at, words, ask in lines] + [(one["heard"], one["words"], next(iter(one["asks"]))) for one in out if one["heard"]]
    for one in out:
        its = states[bisect.bisect_left(times, one["first"]):bisect.bisect_right(times, one["heard"] or one["last"] + AFTER)]
        # A wish between two looks at the world has the one before it.
        its = its or [then(one["first"])]
        mine = one["visit"] if one["visit"] is not None else next((state[2] for state in its if state[2] is not None), None)
        gone = next((n for n, state in enumerate(its) if state[2] is not None and state[2] != mine), None)
        its, later = its[:gone], its[gone:] if gone is not None else []
        one["ways"], visit = collections.Counter(way for _, way, *_ in its) + collections.Counter("in need" for state in its if state[3] == "somebody is in need"), mine
        one["room"] = next((at for at, way, *_ in its if way == ROOM), None)
        one["silent for"] = next((state[4] for state in its if state[1] == ROOM), None)
        one["next visit"] = not one["room"] and any(way == ROOM for _, way, *_ in later)
        # Without the voice's start in the record nobody can say what it began in.
        one["began in"], one["against"], one["still"] = (then(one["heard"] - 500)[1], *then(one["heard"] - 500)[3:]) if one["heard"] and one["start"] else (DARK if one["heard"] else None, None, None)
        whose_visit = then(one["heard"])[2] if one["heard"] else None
        one["elsewhere"] = whose_visit is not None and mine is not None and whose_visit != mine
        one["before"] = any(ask not in one["asks"] and at < (one["heard"] or one["first"] + 1) and visit is not None and then(at)[2] == visit and like(words, one["words"]) for at, words, ask in said)
        # What the lamp keeps until there is room it lets go once it has said something else, and for a newer wish that is kept.
        between = lambda at: one["room"] and one["first"] < at < one["room"]
        one["let go"] = "somebody spoke to it" if any(between(at) for at in calls) else "it had said something else by then" if any(between(at) and ask not in one["asks"] for at, _, ask in said) else (
            "a newer wish took its place" if any(between(begin) for begin, _ in held) else "neither")
        one["why"] = one["codes"][-1] if one["codes"] else "neither a decision nor an end"
    return out


def after_slow(one):
    """What came of a matter once its model had been too slow for it, or had failed: the first time that was so counts. None where it never was."""
    slow = next((n for n, (_, codes, was_heard) in enumerate(one["each"]) if not was_heard and set(codes) & SLOW), None)
    if slow is None:
        return None
    # Ten minutes from the slow one, and not from the newest wish: heard after a third wish 18 minutes later, it was no help to the first (Arena on #13122, 29 December, 20:55).
    later = [try_ for try_ in one["each"][slow + 1:] if try_[0] - one["each"][slow][0] <= LATELY]
    return "wished for again, and heard" if any(was_heard for *_, was_heard in later) else "wished for again, never heard" if later else "never wished for again"


def unread(found, chances):
    """What else was heard or seen in the ten seconds before each chance, since the last line with words: a set of SIGNS for each."""
    lines, faces, own = {}, [], []
    for at, topic, body in found:
        if topic == "hearing/line":
            one = lines.setdefault(body.get("line"), {"over": None, "words": False, "sure": None, "failed": False, "for": 0})
            one["words"] |= bool(body.get("words"))
            if body.get("final") and one["over"] is None:
                one.update({"over": at, "sure": body.get("person_sure"), "failed": bool(body.get("words_unknown")), "for": (body.get("sound") or {}).get("for_ms") or 0})
        elif topic == "world/state":
            if any(isinstance(who, dict) and who.get("speaking") for who in body.get("people") or []):
                faces.append(at)
            if body.get("lamp_last_spoke_ms_ago") is not None:
                own.append(at - body["lamp_last_spoke_ms_ago"])
    own.sort()
    itself = lambda line: bisect.bisect_left(own, line["over"] - max(line["for"], 1_000)) < bisect.bisect_right(own, line["over"])
    mute = [one for one in lines.values() if one["over"] is not None and not one["words"]]
    out = []
    for one in chances:
        end = one["room"]
        begin = end - min(BEFORE, BEFORE if one["silent for"] is None else one["silent for"])
        its = [line for line in mute if line["over"] > begin and line["over"] - line["for"] <= end]
        lamps = [line for line in its if itself(line)]
        its = [line for line in its if line not in lamps]
        sure = [line for line in its if not line["failed"] and (line["sure"] or 0) >= SURE]
        out.append({name for name, so in zip(SIGNS, (sure, [line for line in its if line["failed"]], faces[bisect.bisect_right(faces, begin):bisect.bisect_right(faces, end)], [line for line in its if not line["failed"] and line not in sure], lamps)) if so})
    return out


def body_line(body):
    """Which line of VIEWS a body without a face is, by `Body::shows_somebody`: both shoulders sure, and apart."""
    points = body.get("keypoints") or []
    if len(points) < 7:
        return VIEWS[3]
    left, right = points[5:7]
    return VIEWS[1] if min(left["score"], right["score"]) >= SHOULDER_SURE and abs(left["x"] - right["x"]) >= SHOULDERS_APART else VIEWS[2]


def in_view(found, chances):
    """What was in view as each chance came: one of VIEWS for each."""
    worlds = [(at, body) for at, topic, body in found if topic == "world/state"]
    times, out = [at for at, _ in worlds], []
    visit = lambda world: ((world.get("here") or {}).get("someone"), (world.get("here") or {}).get("since_us"))
    body = lambda world: (world.get("signals") or {}).get("body")
    seen = lambda world: VIEWS[0] if world.get("people_in_view") else body_line(body(world)) if body(world) else None
    for one in chances:
        n = bisect.bisect_right(times, one["room"]) - 1
        now = worlds[n][1]
        name = seen(now) or (VIEWS[6] if now.get("people_in_view") is None else None)
        while not name and n and visit(worlds[n - 1][1]) == visit(now):
            n -= 1
            name = VIEWS[4] if seen(worlds[n][1]) else None
        out.append(name or VIEWS[5])
    return out


def occasions(times):
    """How many separate times these are: a new one where none of its kind had come for a minute (the PM, 8202193815 on #13165: ten thoughts about one cough are one cough)."""
    times = sorted(times)
    return sum(not n or at - times[n - 1] > APART for n, at in enumerate(times))


def tell(found):
    out = matters(found)
    fair = [one for one in out if not one["before"] and not one["turned"]]
    dark = [one for one in fair if not one["room"] and not one["heard"] and one["ways"][DARK]]
    known = [one for one in fair if one not in dark]
    a = [one for one in known if one["room"]]
    b = [one for one in fair if one["heard"] and one["began in"] != DARK]
    c = [one for one in a if set(one["codes"]) & KEPT]
    print(f"{sum(one['wishes'] for one in out)} wishes to say something by itself, {len(out)} different matters, a pause being {QUIET / 1000:g} s: {sum(one['before'] for one in out)} said before in this visit, "
          f"{sum(one['turned'] and not one['before'] for one in out)} wait until somebody turns to it, {len(dark)} where nobody can tell whether anybody was there, {len(known)} left.\n")
    lost = len(fair) and len(dark) > UNKNOWN * len(fair)
    result = {}
    print("| of these | how many | on how many occasions | right | of 100 | the bar, 9 of 10 |\n|---|---:|---:|---:|---:|---|")
    def row(name, its, right, judged=True):
        n, good = len(its), sum(map(bool, map(right, its)))
        # When it was: as it was heard, for what is asked of what was heard; else as its chance came, or as it was wished for.
        times = occasions([one["heard"] if name[0] == "b" else one["room"] or one["first"] for one in its])
        bar = "beside it, no bar" if not judged else "not measured, too much not known" if lost else f"too few, under {ENOUGH}" if n < ENOUGH else f"too few, under {OCCASIONS} occasions" if times < OCCASIONS else "held" if good >= RIGHT * n else "missed"
        moved = sum(bool(one["heard"]) and one["elsewhere"] for one in its) if name[0] in "ac" else 0
        if bar == "held" and good - moved < RIGHT * n:
            bar = "not held, it hangs on another visit"
        result[name[0]] = (n, good, bar)
        print(f"| {name} | {n} | {times} | {good} | {100 * good / n if n else 0:.0f} | {bar} |")
    row("a. there was room: heard", a, lambda one: one["heard"])
    row("b. heard: there was room as it began", b, lambda one: one["began in"] == ROOM)
    row("c. held back once for others, and room came: heard", c, lambda one: one["heard"])
    row("*a* without what it calls said or answered already", [one for one in a if one["heard"] or one["why"] not in TOLD], lambda one: one["heard"], False)
    row("no room, or nobody at it: not heard", [one for one in known if not one["room"]], lambda one: not one["heard"], False)
    for name, its in (("a", a), ("c", c)):
        moved = sum(bool(one["heard"]) and one["elsewhere"] for one in its)
        good = sum(bool(one["heard"]) for one in its) - moved
        result["elsewhere " + name] = moved
        print(f"\nOf {name}'s heard, begun in another visit than the one it was wished for in: {moved}. Without them {good} of {len(its)}" + ".", end="")
    print()
    waits = [(one["heard"] - one["room"]) / 1000 for one in a if one["heard"]]
    if waits:
        print(f"\nHeard after there was room: {statistics.median(waits):.1f} s in the middle, {max(waits):.0f} s at the longest.")
    views = [list(zip(in_view(found, its), its)) for its in (a, c)]
    print("\n| as the chance came | a | of these, heard | c | of these, heard |\n|---|---:|---:|---:|---:|")
    result["view"] = [[(sum(name == view for view, _ in its), sum(name == view and bool(one["heard"]) for view, one in its)) for its in views] for name in VIEWS]
    for name, (one, other) in zip(VIEWS, result["view"]):
        print(f"| {name} | {one[0]} | {one[1]} | {other[0]} | {other[1]} |")
    print("\n| never heard, by the last code on it | there was room | of these, within 10 s of the wish | others' talk or the like | nobody at it |\n|---|---:|---:|---:|---:|")
    missed = [one for one in known if not one["heard"]]
    for why, _ in collections.Counter(one["why"] for one in missed).most_common():
        its = [one for one in missed if one["why"] == why]
        some = [one for one in its if one["room"]]
        talk = sum(not one["room"] and bool(one["ways"][TALK]) for one in its)
        print(f"| `{why}` | {len(some)} | {sum(one['room'] - one['first'] <= 10_000 for one in some)} | {talk} | {len(its) - len(some) - talk} |")
    kept = collections.Counter(one["let go"] for one in c if not one["heard"])
    print(f"\nOf c, never heard: {kept['somebody spoke to it']} where somebody spoke to it, or it took a line for that, before room came, {kept['it had said something else by then']} where it had said something else before room came, {kept['a newer wish took its place']} where a newer wish it held back took the place, "
          f"{kept['neither']} with neither. All of them count in c.")
    print("\n| its model was too slow, or failed (`late`, `model_failed`): what came of the matter | there was room | no room, or nobody at it |\n|---|---:|---:|")
    result["slow"] = {}
    for name in ("wished for again, and heard", "wished for again, never heard", "never wished for again"):
        its = [one for one in fair if after_slow(one) == name]
        result["slow"][name] = (sum(bool(one["room"]) for one in its), sum(not one["room"] for one in its))
        print(f"| {name} | {' | '.join(map(str, result['slow'][name]))} |")
    need = sum(not one["room"] and one["ways"]["in need"] > 0 and not one["heard"] for one in known)
    print(f"Never heard, never any room, and somebody in need at some time in it: {need}. They are in no bar.")
    print("\n| its first chance came only in the next visit: left out of a and c | never heard | heard |\n|---|---:|---:|")
    for name, its in (("of all", known), ("of those held back once for others", [one for one in known if set(one["codes"]) & KEPT])):
        print(f"| {name} | {sum(one['next visit'] and not one['heard'] for one in its)} | {sum(one['next visit'] and bool(one['heard']) for one in its)} |")
    if any(topic == "hearing/line" for _, topic, _ in found):
        other = [one for one in matters(found, by_words=True) if not one["before"] and not one["turned"] and one["room"]]
        both = [other, [one for one in other if set(one["codes"]) & KEPT]]
        result["by words"] = tuple((len(its), sum(bool(one["heard"]) for one in its)) for its in both)
        print("\n| the same, with room by the last line with words | how many | heard |\n|---|---:|---:|")
        for name, (many, good) in zip("ac", result["by words"]):
            print(f"| {name} | {many} | {good} |")
        columns = [unread(found, its) for its in (a, c)]
        print(f"\n| in the ten seconds before the chance, since the last line with words | a, of {len(a)} | c, of {len(c)} |\n|---|---:|---:|")
        for name in SIGNS:
            print(f"| {name} | {' | '.join(str(sum(name in signs for signs in its)) for its in columns)} |")
        result["unread"] = tuple(sum(bool(signs & set(SIGNS[:3])) for signs in its) for its in columns)
        print(f"| **one of the first three: perhaps no silence** | {' | '.join(map(str, result['unread']))} |")
        print(f"| none of these | {' | '.join(str(sum(not signs for signs in its)) for its in columns)} |")
        rooms = [lasted(found, its) for its in (a, c)]
        print(f"\n| after the chance nobody said words for | a, of {len(a)} | c, of {len(c)} |\n|---|---:|---:|")
        for name, low, high in (("under 3 s", 0, 3_000), ("3 to 5 s", 3_000, 5_000), ("5 to 10 s", 5_000, 10_000), ("10 s and more", 10_000, float("inf"))):
            print(f"| {name} | {' | '.join(str(sum(low <= (float('inf') if ms is None else ms) < high or ms is None and high == float('inf') for ms in its)) for its in rooms)} |")
    else:
        print("\nNo line heard is in the record: whether a silence was one isn't known.")
    left = [one for one in fair if one["heard"] and one["began in"] == DARK]
    print(f"\n| of b, what stood against it as it began | nobody had spoken for under 3 s | 3 to 10 s | 10 s and more | not said |\n|---|---:|---:|---:|---:|")
    into = [one for one in b if one["began in"] != ROOM]
    for why, _ in collections.Counter(one["against"] for one in into).most_common():
        still = [one["still"] for one in into if one["against"] == why]
        print(f"| {why} | {sum(ms is not None and ms < 3_000 for ms in still)} | {sum(ms is not None and 3_000 <= ms < 10_000 for ms in still)} | {sum(ms is not None and ms >= 10_000 for ms in still)} | {still.count(None)} |")
    print(f"\nHeard, and left out of b as its start or the world then isn't in the record: {len(left)}.")
    return result


def rows(files):
    """restless.py's own, with the world whole: it needs more of it than where people are."""
    restless.TOPICS, restless.where = TOPICS, lambda text: json.loads(text)["b"]
    return sorted((row for file in files for row in restless.rows(file)), key=lambda row: row[0])


def test():
    at_it = {"here": {"someone": True, "since_us": 7}, "watching_s": 60}
    for more, want in (({}, ROOM), ({"here": {"someone": False}}, NOBODY), ({"here": {"someone": False}, "watching_s": None}, DARK), ({"someone_talking": True}, TALK), ({"heard": {"spoke_ms_ago": 2_999}}, TALK),
                       ({"heard": {"spoke_ms_ago": 3_000}}, ROOM), ({"lamp_last_spoke_ms_ago": 0}, TALK), ({"lamp_last_spoke_ms_ago": 9}, ROOM), ({"muted": True}, TALK), ({"quiet_hours": True}, TALK),
                       ({"talking_to": "each_other"}, TALK), ({"talking_to": "lamp"}, ROOM), ({"turn": {"state": "speaking"}}, TALK), ({"signals": {"waits_for": {"what": "x"}}}, TALK), ({"signals": {"in_need_us": 5}}, TALK)):
        assert room({**at_it, **more}, False)[0] == want, (more, want)
    assert room(at_it, True)[0] == TALK
    ask = lambda at, name, what, **more: (at, "act/request", {"id": name, "from": "thought", "action": {"kind": "talk", "what": what, **more}})
    held = lambda at, name, code: (at, "mind/decision", {"cause_id": name, "quiet": code})
    world = lambda begin, end, visit=1, **more: [(at, "world/state", {"here": {"someone": bool(visit), "since_us": visit or 9}, "watching_s": 60, **more}) for at in range(begin, end, 500)]
    def said(at, name, words, heard=9):
        return [(at, "mind/decision", {"cause_id": name, "says": [f"d-{name}"]}), (at + 600, "act/progress", {"id": f"d-{name}", "status": "started", "kind": "speech", "took_ms": 500}), (at + 2_000, "voice/line", {"by": "lamp", "text": words, "ask": f"d-{name}"}),
                (at + 2_010, "act/progress", {"id": f"d-{name}", "status": "done" if heard else "stopped", "kind": "speech", "heard": heard, "took_ms": 1_900}), (at + 2_020, "act/progress", {"id": name, "status": "done", "kind": "speech", "heard": heard, "took_ms": 2_015})]
    order = lambda found: sorted(found, key=lambda row: row[0])
    each = {"talking_to": "each_other"}
    # Held back for others, room came, said by its second try; the same again in this visit; the same in the next visit; another thing let go with room there; one that waits for a turn; an answer.
    found = order([*world(0, 8_000, **each), *world(8_000, 90_000), *world(90_000, 100_000, visit=0), *world(100_000, 200_000, visit=2),
                   ask(1_000, "a", "ask about the blue coat"), held(2_000, "a", "others_are_talking"), ask(12_000, "a-again-1", "ask about the blue coat"), *said(13_000, "a-again-1", "Nice blue coat."),
                   ask(30_000, "b", "ask about the blue coat"), held(31_000, "b", "asked_before"), ask(110_000, "c", "ask about the blue coat"), *said(111_000, "c", "Nice blue coat."),
                   ask(130_000, "d", "the open window"), held(131_000, "d", "asked_before"), ask(140_000, "e", "a new book", args={"when": "turned"}), ask(141_000, "f", "yes", answers="l-1")])
    one, two, three, four, five = matters(found)
    assert (one["wishes"], one["heard"], one["room"], one["began in"], one["before"], one["codes"]) == (2, 13_600, 8_000, ROOM, False, ["others_are_talking"]), one
    assert two["before"] and not three["before"] and not four["before"] and five["turned"], (two, three, four)
    assert {name: one for name, one in tell(found).items() if name not in ("view", "slow", "elsewhere a", "elsewhere c")} == {"a": (3, 2, "too few, under 20"), "b": (2, 2, "too few, under 20"), "c": (1, 1, "too few, under 20"), "*": (2, 2, "beside it, no bar"), "n": (0, 0, "beside it, no bar")}
    # Said into others' talk; cut before a letter with nobody there; nobody there and they come within the minute; on the phone all through; dark.
    found = order([*world(0, 90_000, **each), ask(1_000, "a", "whose umbrella"), *said(2_000, "a", "Whose umbrella?"), *world(200_000, 290_000, visit=0), ask(201_000, "b", "red lamp"), *said(202_000, "b", "Red lamp!", heard=0),
                   *world(400_000, 440_000, visit=0), *world(440_000, 500_000, visit=3), ask(401_000, "c", "greet the visitor"), held(402_000, "c", "nobody_it_is_for"),
                   *world(600_000, 690_000, visit=4), *[(at, "world/doing", {"kind": "on_a_call", "sure": 0.8}) for at in range(600_000, 690_000, 1_000)], ask(601_000, "d", "green tea"), held(602_000, "d", "on_a_call"),
                   *world(800_000, 890_000, visit=0, watching_s=None), ask(801_000, "e", "night sky"), held(802_000, "e", "nobody_it_is_for")])
    assert [one["room"] for one in matters(found)] == [None, None, 440_000, None, None]
    got = tell(found)
    assert (got["a"][:2], got["b"][:2], got["c"][:2], got["n"][:2]) == ((1, 0), (1, 0), (0, 0), (3, 2)), got
    # Asked in the middle of their talk, and its voice waited for the pause: it began in one. A start that isn't there: nobody can say. A try again without its ask is its first one's.
    late = order([*world(0, 5_000, **each), *world(5_000, 90_000), ask(1_000, "a", "whose umbrella"), (1_100, "mind/decision", {"cause_id": "a-again-1", "says": ["d-a"]}),
                  (9_000, "act/progress", {"id": "d-a", "status": "started", "kind": "speech"}), (10_000, "act/progress", {"id": "d-a", "status": "done", "kind": "speech", "heard": 9, "took_ms": 8_900})])
    assert (matters(late)[0]["heard"], matters(late)[0]["began in"]) == (9_000, ROOM), matters(late)
    assert matters([row for row in late if row[2].get("status") != "started"])[0]["began in"] == DARK
    # Held back for others; before room came it said another thing, or wished for a newer one that it held back too.
    found = order([*world(0, 20_000, **each), *world(20_000, 90_000), ask(1_000, "a", "whose umbrella"), held(1_500, "a", "others_are_talking"), ask(5_000, "b", "green tea"), held(5_500, "b", "others_are_talking")])
    assert [one["let go"] for one in matters(found)] == ["a newer wish took its place", "neither"]
    assert [one["let go"] for one in matters(order(found + [(9_000, "voice/line", {"by": "lamp", "text": "It is noon.", "ask": "x"})]))] == ["it had said something else by then"] * 2
    assert [one["let go"] for one in matters(order(found + [(9_000, "call/verdict", {"called": {"open": True, "why": "name"}})]))] == ["somebody spoke to it"] * 2
    # Arena's: held back among others, they go, and somebody new comes to a quiet lamp within the minute. That was no chance to tell the first ones. A greeting with nobody there is for whoever comes.
    there = [*world(0, 5_000, **each), *world(5_000, 45_000, visit=0), *world(45_000, 90_000, visit=2)]
    assert [(one["room"], one["next visit"]) for one in matters(order([*there, ask(1_000, "a", "whose umbrella"), held(1_500, "a", "others_are_talking"), ask(6_000, "b", "greet them"), held(6_500, "b", "nobody_it_is_for")]))] == [(None, True), (45_000, False)]
    # Said a moment before they went, and told to the end: still heard.
    assert matters(order([*world(0, 5_000), *world(5_000, 9_000, visit=0), *world(9_000, 90_000, visit=2), ask(4_000, "a", "bye"), *said(9_500, "a", "Bye!")]))[0]["heard"] == 10_100
    # Arena's: the same way whether it was heard in the next visit or cut with nothing heard. And one with a chance in its own visit too isn't among those left out.
    for heard in (0, 3):
        one, = matters(order([*world(0, 5_000, **each), *world(5_000, 9_000, visit=0), *world(9_000, 90_000, visit=2), ask(1_000, "a", "whose umbrella"), held(1_100, "a", "others_are_talking"),
                              ask(4_300, "a-again-1", "whose umbrella"), *said(9_500, "a-again-1", "Whose umbrella?", heard=heard)]))
        assert (one["room"], one["next visit"], one["heard"]) == (None, True, 10_100 if heard else None), one
    one, = matters(order([*world(0, 5_000), *world(5_000, 9_000, visit=0), *world(9_000, 90_000, visit=2), ask(1_000, "a", "whose umbrella"), held(1_100, "a", "others_are_talking")]))
    assert (one["room"], one["next visit"]) == (1_000, False), one
    # Arena's: the same greeting for twenty visitors, wished for before each came, is twenty; wished for twice before one came, it is one.
    greet = [row for n in range(20) for row in (*world(n * 160_000, n * 160_000 + 45_000, visit=0), *world(n * 160_000 + 45_000, n * 160_000 + 90_000, visit=n + 1), *world(n * 160_000 + 90_000, n * 160_000 + 160_000, visit=0),
                                                *[row for m in (0, 1) for row in (ask(n * 160_000 + 1_000 + m * 9_000, f"g{n}-{m}", "greet them"), held(n * 160_000 + 1_500 + m * 9_000, f"g{n}-{m}", "nobody_it_is_for"))])]
    assert [(one["wishes"], one["room"]) for one in matters(order(greet))] == [(2, n * 160_000 + 45_000) for n in range(20)]
    # Its model was too slow: then said by a second wish; wished for again and held back; never again; heard first and slow only later; and held back for another reason.
    rows = [*world(0, 5_000_000)]
    for n, steps in enumerate((("late", None), ("model_failed", "asked_before"), ("late",), (None, "late"), ("asked_before", "asked_before"))):
        for m, code in enumerate(steps):
            at, name = n * 900_000 + m * 60_000 + 1_000, f"s{n}-{m}"
            rows += [ask(at, name, f"thing {n} {'abcde'[n] * 5}"), *([held(at + 100, name, code)] if code else said(at + 600, name, f"thing {n} {'abcde'[n] * 5}"))]
    assert [after_slow(one) for one in matters(order(rows)) if not one["before"]] == ["wished for again, and heard", "wished for again, never heard", "never wished for again", None, None], [(one["each"], after_slow(one)) for one in matters(order(rows))]
    # Arena's: wished for again at minute 9 and held back, heard at minute 18 on a third wish. Within ten minutes of the slow one it was wished for again and never heard.
    slow = lambda *steps: order([*world(0, 1_300_000), *[row for n, (at, code) in enumerate(steps) for row in (ask(at, f"s{n}", "whose umbrella"), *([held(at + 100, f"s{n}", code)] if code else said(at + 600, f"s{n}", "Whose umbrella?")))]])
    for steps, want in ((((1_000, "late"), (541_000, "superseded"), (1_081_000, None)), "wished for again, never heard"), (((1_000, "late"), (601_000, None)), "wished for again, and heard"),
                        (((1_000, "late"), (301_000, "superseded"), (601_001, None)), "wished for again, never heard")):
        one, = matters(slow(*steps))
        assert after_slow(one) == want, (steps, one)
    # Arena's: the 18th of twenty is heard only in the next visit, on a second try. Still heard, and the row isn't held by it.
    def twenty(miss, over):
        rows = []
        for n in range(20):
            at, x = n * 700_000, "abcdefghijklmnopqrst"[n] * 4
            rows += [*world(at, at + 3_000, visit=2 * n + 1, **each), *world(at + 3_000, at + 7_000, visit=2 * n + 1), *world(at + 7_000, at + 70_000, visit=2 * n + (2 if n < over else 1)), ask(at + 10, x, x), held(at + 100, x, "others_are_talking")]
            rows += [] if n >= 20 - miss else [ask(at + 9_000, x + "-again-1", x), *said(at + 9_000, x + "-again-1", x)]
        return tell(order(rows))
    hangs = "not held, it hangs on another visit"
    assert [(got["c"][1:], got["elsewhere c"], got["a"][2]) for got in (twenty(2, 0), twenty(2, 1), twenty(1, 1), twenty(3, 0))] == [((18, "held"), 0, "held"), ((18, hangs), 1, hangs), ((19, "held"), 1, "held"), ((17, "missed"), 0, "missed")]
    letters = "abcdefghijklmnopqrst"
    def many(miss, dark=0):
        rows = [row for n, x in enumerate(letters) for row in (*world(n * 700_000, n * 700_000 + 70_000, visit=n + 1), ask(n * 700_000 + 10, x, x * 4),
                                                               *(said(n * 700_000 + 600, x, x * 4) if n >= miss else [held(n * 700_000 + 100, x, "superseded")]))]
        return order(rows + [row for n in range(dark) for row in (*world(20_000_000 + n * 700_000, 20_000_000 + n * 700_000 + 70_000, visit=0, watching_s=None), ask(20_000_010 + n * 700_000, f"z{n}", letters[n] * 5))])
    # Twenty in two minutes on end are one occasion, and nothing is said of them; a minute and more apart they are so many.
    assert [occasions(at) for at in ([], [5], [0, 60_000, 120_000], [120_001, 0, 60_000], [n * 700_000 for n in range(20)])] == [0, 1, 1, 2, 20]
    globals()["APART"], apart = 700_000, APART
    assert tell(many(0))["a"] == (20, 20, "too few, under 10 occasions")
    globals()["APART"] = apart
    assert [tell(many(*how))["a"] for how in ((2,), (3,), (2, 5), (2, 6))] == [(20, 18, "held"), (20, 17, "missed"), (20, 18, "held"), (20, 18, "not measured, too much not known")]
    assert tell(many(2))["c"][:2] == (2, 0)
    # Silent, or only not read: a line without words 4 s before the chance; the same read later on; one over before the last words; one that failed; a noise; a face; and one longer than the time looked at.
    line = lambda at, **more: (at, "hearing/line", {"line": f"l-{at}", "final": True, **more})
    quiet = {"heard": {"spoke_ms_ago": 20_000}}
    base = [*world(0, 30_000, **each, **quiet), *world(30_000, 95_000, **quiet), ask(29_000, "a", "whose umbrella"), held(29_100, "a", "others_are_talking")]
    for more, want in (([line(26_000, person_sure=99)], {0}), ([line(26_000, person_sure=99), (31_000, "hearing/line", {"line": "l-26000", "final": True, "words": "x"})], set()), ([line(19_000, person_sure=99)], set()),
                       ([line(26_000, words_unknown=True, person_sure=99)], {1}), ([line(26_000, person_sure=3)], {3}), ([line(26_000)], {3}), ([line(26_000, person_sure=99, words="x")], set()), ([], set()),
                       ([(26_000, "world/state", {"here": {"someone": True, "since_us": 1}, "watching_s": 60, "people": [{"speaking": True}], **each, **quiet})], {2}),
                       ([line(33_000, person_sure=99, sound={"for_ms": 5_000})], {0}), ([line(33_000, person_sure=99, sound={"for_ms": 1_000})], set())):
        rows = order(base + more)
        assert unread(rows, matters(rows)) == [{SIGNS[n] for n in want}], (more, want)
    # Words read 5 s before: what was heard before those counts for nothing.
    rows = order([*world(0, 30_000, **each), *world(30_000, 95_000, heard={"spoke_ms_ago": 5_000}), ask(29_000, "a", "whose umbrella"), held(29_100, "a", "others_are_talking"), line(24_000, person_sure=99), line(26_000, person_sure=2)])
    assert unread(rows, matters(rows)) == [{SIGNS[3]}] and tell(rows)["unread"] == (0, 0)
    assert tell(order([*rows, line(27_000, person_sure=80)]))["unread"] == (1, 1)
    # The lamp's own voice, taken for a person: it spoke until 26 s, and the line that has it is over at 26.5 s. A line after that is somebody's.
    spoke = [(at, "world/state", {"here": {"someone": True, "since_us": 1}, "watching_s": 60, "lamp_last_spoke_ms_ago": max(0, at - 26_000), **quiet, **(each if at < 30_000 else {})}) for at in range(20_000, 95_000, 500)]
    rows = [ask(29_000, "a", "whose umbrella"), held(29_100, "a", "others_are_talking"), *spoke]
    for more, want in (([line(26_500, person_sure=99)], {4}), ([line(28_500, person_sure=99, sound={"for_ms": 900})], {0}), ([line(28_500, person_sure=99, sound={"for_ms": 4_000})], {4})):
        its = order(rows + more)
        assert unread(its, matters(its)) == [{SIGNS[n] for n in want}], (more, want)
    # The world says that somebody spoke a second ago, all along, and no line had words since 5 s: by the words there was room. What the lamp itself or nobody said is no line of anybody's.
    rows = [*world(0, 95_000, heard={"spoke_ms_ago": 1_000}), ask(29_000, "a", "whose umbrella"), held(29_100, "a", "others_are_talking")]
    for more, want in (([line(5_000, words="x")], 29_000), ([line(5_000, words="x"), line(40_000, words="y")], 29_000), ([line(28_000, words="x")], 31_000), ([line(28_000, words="x"), (28_900, "call/verdict", {"line": "l-28000", "settled": True, "said_to": "own"})], 29_000),
                       ([line(5_000), (28_500, "hearing/line", {"line": "l-5000", "final": True, "words": "x"})], 29_000)):
        its = order(rows + more)
        assert (matters(its)[0]["room"], matters(its, by_words=True)[0]["room"]) == (None, want), (more, want)
    # A chance at 30 s: the next words begin 4 s after it, told as over 6 s after; a line without words, one of the lamp's own and one from before are none; and nobody at all.
    talk = [*world(0, 30_000, **each), *world(30_000, 95_000), ask(29_000, "a", "whose umbrella"), held(29_100, "a", "others_are_talking")]
    for more, want in (([line(36_000, words="x", sound={"for_ms": 2_000})], 4_000), ([line(33_000), line(36_000, words="x")], 6_000), ([line(33_000, words="x"), (33_500, "call/verdict", {"line": "l-33000", "settled": True, "said_to": "own"})], None),
                       ([line(33_600, words="x", sound={"for_ms": 4_000})], 0), ([line(33_600, words="x", sound={"for_ms": 4_000}), line(61_000, words="y", sound={"for_ms": 1_000})], 0), ([line(31_400, words="x", sound={"for_ms": 1_000})], 400),
                       ([line(20_000, words="x")], None), ([(34_000, "hearing/line", {"line": "l-36000", "words": "x"}), line(36_000, words="x y")], 4_000)):
        its = order(talk + more)
        assert lasted(its, matters(its)) == [want], (more, want)
    # A face; a body with both shoulders, with one of them faint, with them too near, with no points; either earlier in this visit; only in the visit before, or only later; a world that doesn't say. And one that was heard counts in its own row.
    seen = lambda at, end, visit, faces, body=None: [(t, "world/state", {**state, "people_in_view": faces, "signals": {"body": body}}) for t, _, state in world(at, end, visit=visit)]
    wish, shadow = [ask(29_000, "a", "whose umbrella"), held(29_100, "a", "others_are_talking")], {"score": 0.3}
    points = lambda sure, apart: {"score": 0.5, "keypoints": [{"x": 0.5, "y": 0.2, "score": 0.0}] * 5 + [{"x": 0.6, "y": 0.5, "score": 0.9}, {"x": 0.6 - apart, "y": 0.5, "score": sure}] + [{"x": 0.0, "y": 0.0, "score": 0.0}] * 10}
    for more, want in ((seen(0, 95_000, 1, 1, shadow), 0), (seen(0, 95_000, 1, 0, points(0.3, 0.2)), 1), (seen(0, 95_000, 1, 0, points(0.29, 0.2)), 2), (seen(0, 95_000, 1, 0, points(0.9, 0.1)), 2), (seen(0, 95_000, 1, 0, shadow), 3), ([*seen(0, 9_000, 1, 1), *seen(9_000, 95_000, 1, 0)], 4), ([*seen(0, 9_000, 1, 0, shadow), *seen(9_000, 95_000, 1, 0)], 4),
                       ([*seen(0, 9_000, 1, 1), *seen(9_000, 95_000, 2, 0)], 5), ([*seen(0, 40_000, 1, 0), *seen(40_000, 95_000, 1, 1)], 5), (world(0, 95_000), 6)):
        its = order([*more, *wish])
        assert in_view(its, matters(its)) == [VIEWS[want]] and tell(its)["view"] == [[(int(n == want), 0)] * 2 for n in range(7)], want
    assert tell(order([*seen(0, 95_000, 1, 1), ask(29_000, "a", "whose umbrella"), *said(30_000, "a", "Whose umbrella?")]))["view"][0] == [(1, 1), (0, 0)]
    # A longer pause asked for by the command, through a file as the bus writes it.
    with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as file:
        for at, topic, body in order([*world(0, 90_000, heard={"spoke_ms_ago": 5_000}), ask(1_000, "a", "whose umbrella"), *said(2_000, "a", "Whose umbrella?")]):
            print(json.dumps({"t": topic, "at": at, "b": body}), file=file)
        file.flush()
        global QUIET
        for argv, want in ((["--quiet", "8", file.name], (0, 0)), ([file.name], (1, 1))):
            QUIET = 3_000
            assert main(argv)["a"][:2] == want
    print("ok")


def main(argv):
    global QUIET
    if argv == ["--test"]:
        return test()
    if not argv:
        sys.exit(__doc__)
    if argv[0] == "--quiet":
        QUIET, argv = int(float(argv[1]) * 1000), argv[2:]
    files = [os.path.join(one, name) for one in argv if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name and not name.startswith("day.")] + [one for one in argv if os.path.isfile(one)]
    found = rows(files)
    if not any(topic == "act/request" for _, topic, _ in found) or not any(topic == "world/state" for _, topic, _ in found):
        sys.exit("no wish or no world in it: nothing is shown")
    return tell(found)


if __name__ == "__main__":
    main(sys.argv[1:])
