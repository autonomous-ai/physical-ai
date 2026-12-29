#!/usr/bin/env python3
"""Row `pai-think`: four kinds of moment that nothing shows yet. Right after a talk, somebody comes or goes, a sound, at night. No model is asked, nothing is written.

    python3 -B kinds.py FILE_OR_FOLDER...
    python3 -B kinds.py --test

FILE is what restless.py reads, with `thought/step` and `world/events` in it. It prints counts and seconds: no word, no id, no time of day.

- **A case** is one time that it happened, by `world/events`: a talk that ended (60 s from then), somebody who came or everybody who left (30 s), a laugh or a sudden sound (15 s).
  At night, from 22:00 to 7:00, it is ten minutes on end. One that begins while the one before of its kind still runs is no second case. A case of the night can be one of another kind as well.
- **Right** is a case in which it thought something, and nothing that it had thought before word for word. `alone_hour.py` says what "nothing" is and what the same word for word is.
  *That is the least one may ask:* the same thing in other words counts as new.
- **No thought in that time** is a case too, and not right. How long the first one took stands beside it.
- **Not shown:** whether a thought is about what is really there, and whether it is about what happened. One has to read them for that.

**Bars, written before any run:** 9 of 10 cases right in each kind, and no kind is shown with fewer than 10 cases.

**The second table, since the first run (29 December): thought by thought.** A minute has some twenty thoughts, so one that comes again takes the whole case with it, and a day has thousands it could
have been before. So it says how many of a kind's thoughts are new, just as Brain Loop's `qwen/what_it_sees.py` has it: not one that shares six of ten words with one of the last ten minutes, small words
aside, and a thought of fewer than two words isn't counted. That is stricter than word for word.
Beside them all thoughts outside of the three, so that one sees whether it is worse there. Its bar is Brain Loop's own, 90 of 100, from before this table was written. The first table and its bar stay.

**The third: does it go on from what happened, or hang on to what it had?** The thoughts of a case by their place in it, and of those that aren't new, whether the one they repeat is from before it
happened or since. No bar, it is for whoever mends it: new at first and then not, and it lacks something to think about; not even new at first, and what happened doesn't reach its thoughts. **Only thoughts that began after it** (`at_us` of both, one clock): a thought takes two seconds and more, so the one that comes out right behind it was
under way and couldn't know. The first run of this table had those in it as "the first".

**What it acts on,** in the second table: the thoughts by which it moves, speaks, writes a note or looks something up by itself, which are what a person meets (the PM, 29 December, 0:41). The same bar.

**The fourth: what kind of act,** since the first hour and a half of 29 December: 59 of 100 of what it acted on was new as somebody came or went, 78 of all the rest. Of each kind of act how many came from a new thought, and how often it
had wished the very same act (its kind and what it is, whatever the thought) in the last ten minutes. The same look again may be right, the same thing to say hardly ever. No bar, it is for whoever mends it. An act counts once in each kind of moment it falls in."""
import collections
import datetime
import os
import re
import statistics
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import alone_hour

restless, EVENTS = alone_hour.restless, "world/events"
KINDS = {"right after a talk": ({"conversation_over"}, 60_000), "somebody comes or goes": ({"arrived", "left"}, 30_000), "a sound": ({"laughed", "sudden_sound"}, 15_000)}
NIGHT, STRETCH, FROM, TO = "at night", 600_000, 22, 7
PLACES = (("the first", 1), ("the 2nd and 3rd", 3), ("the 4th to 10th", 10), ("later", 10**9))
RIGHT, ENOUGH, LATELY = 0.9, 10, 600_000
SMALL = set("a an the and or but of to in on at is are was were be it its i my me you your that this there with for as so not no do does did will would could can if what who where why how still just now".split())


def cases(found):
    """{kind: [(ms it began, ms it is over)]}. The last one that the recording doesn't hold whole is left out."""
    out, end = collections.defaultdict(list), found[-1][0]
    for at, topic, body in found:
        for kind, (names, long) in KINDS.items():
            if topic == EVENTS and body.get("kind") in names and at + long <= end and (not out[kind] or at >= out[kind][-1][1]):
                out[kind].append((at, at + long))
    held = collections.Counter(at // STRETCH for at, topic, _ in found if topic == "world/state")
    for stretch in sorted(held):
        hour = datetime.datetime.fromtimestamp(stretch * STRETCH / 1000, restless.ZONE).hour
        # `world/state` comes some twice a second: with under one in two seconds the recording has a hole there.
        if (hour >= FROM or hour < TO) and held[stretch] >= STRETCH / 2_000:
            out[NIGHT].append((stretch * STRETCH, (stretch + 1) * STRETCH))
    return out


def thoughts(found):
    """[(ms, whether it is a thought, whether it had it before word for word, what it wished)] of each step."""
    had, out = set(), []
    for at, topic, body in found:
        if topic != "thought/step":
            continue
        text = " ".join(alone_hour.words((body.get("answers") or {}).get("thought")))
        thought = text not in alone_hour.NONE
        out.append((at, thought, thought and text in had, [one.get("kind") for one in body.get("actions") or [] if not one.get("answers")]))
        had.add(text)
    return out


def tell(found):
    steps, by_kind, out = thoughts(found), cases(found), {}
    if not steps or not any(topic == EVENTS for _, topic, _ in found):
        sys.exit(f"{len(steps)} thoughts and {sum(topic == EVENTS for _, topic, _ in found)} of `{EVENTS}`: nothing is shown")
    print("| kind | cases | right | no thought at all | only \"nothing\" | one it had before | first thought after, s | wished something | the bar |\n|---|---:|---:|---:|---:|---:|---:|---:|---|")
    for kind in (*KINDS, NIGHT):
        count, first = collections.Counter(), []
        for begin, end in by_kind[kind]:
            its = [one for one in steps if begin <= one[0] < end]
            real = [one for one in its if one[1]]
            again = any(one[2] for one in real)
            count["none"] += not its
            count["nothing"] += bool(its) and not real
            count["again"] += again
            count["right"] += bool(real) and not again
            count["wished"] += any(one[3] for one in its)
            first += [(real[0][0] - begin) / 1000] if real else []
        n = len(by_kind[kind])
        bar = f"not shown, fewer than {ENOUGH}" if n < ENOUGH else "held" if count["right"] >= RIGHT * n else "missed"
        out[kind] = (n, count["right"], count["none"], count["nothing"], count["again"], bar)
        print(f"| {kind} | {n} | {count['right']} | {count['none']} | {count['nothing']} | {count['again']} | {f'{statistics.median(first):.0f}' if first else ''} | {count['wished']} | {bar} |")
    return out


def bag(text):
    return frozenset(re.findall(r"[a-z']+", (text or "").lower())) - SMALL


def one_by_one(found):
    """{kind: (its thoughts, how many are new)}. `bag`, SMALL and the 0.6 are `qwen/what_it_sees.py`'s own."""
    by_kind, late, out = cases(found), collections.deque(), collections.defaultdict(lambda: [0, 0])
    spans, place, nth = {kind: by_kind[kind] for kind in (*KINDS, NIGHT)}, collections.Counter(), collections.Counter()
    steps, happened, acted = collections.defaultdict(collections.Counter), {at: body.get("at_us") for at, topic, body in found if topic == EVENTS}, collections.defaultdict(collections.Counter)
    acts, wished = collections.defaultdict(collections.Counter), {}
    for at, topic, body in found:
        if topic != "thought/step":
            continue
        mine = {(str(one.get("kind")), " ".join(str(one.get("what") or "").lower().split())) for one in body.get("actions") or [] if not one.get("answers")}
        again = {act for act in mine if at - wished.get(act, -LATELY - 1) <= LATELY}
        wished.update(dict.fromkeys(mine, at))
        words, its = bag((body.get("answers") or {}).get("thought")), []
        while late and at - late[0][0] > LATELY:
            late.popleft()
        if len(words) < 2:
            continue
        like = [then for then, past in late if len(words & past) >= 0.6 * len(words | past)]
        new = not like
        late.append((at, words))
        for kind, list_ in spans.items():
            while place[kind] < len(list_) and list_[place[kind]][1] <= at:
                place[kind] += 1
            if place[kind] < len(list_) and list_[place[kind]][0] <= at:
                its.append(kind)
                began = list_[place[kind]][0]
                if kind in KINDS and not (body.get("at_us") and happened.get(began) and body["at_us"] >= happened[began]):
                    steps[kind, "under way"]["of"] += 1
                    continue
                nth[kind, began] += 1
                row = steps[kind, next(name for name, most in PLACES if nth[kind, began] <= most)]
                row["of"], row["new"] = row["of"] + 1, row["new"] + new
                row["before"] += bool(like) and min(like) < began
        for kind in its + ["all the rest"] * (not set(its) & set(KINDS)):
            out[kind][0] += 1
            out[kind][1] += new
            for act in mine:
                row = acts[act[0], kind]
                row["of"], row["new"], row["again"] = row["of"] + 1, row["new"] + new, row["again"] + (act in again)
            if any(not one.get("answers") for one in body.get("actions") or []):
                acted[kind]["of"], acted[kind]["new"] = acted[kind]["of"] + 1, acted[kind]["new"] + new
    print("\n| thought by thought | thoughts | new, not in the last ten minutes | of 100 | the bar | it acts on | of them new, of 100 | the bar |\n|---|---:|---:|---:|---|---:|---:|---|")
    said = lambda n, new: "not shown, fewer than 100" if n < 100 else "held" if new >= RIGHT * n else "missed"
    for kind in (*KINDS, NIGHT, "all the rest"):
        n, new = out[kind]
        its = acted[kind]
        print(f"| {kind} | {n} | {new} | {100 * new / n if n else 0:.0f} | {said(n, new)} | {its['of']} | {100 * its['new'] / its['of'] if its['of'] else 0:.0f} | {said(its['of'], its['new'])} |")
    print("\n| by its place in the case | " + " | ".join(name for name, _ in PLACES) + " | under way, left out |\n|---|" + "---|" * (len(PLACES) + 1))
    for kind in KINDS:
        cells = [steps[kind, name] for name, _ in PLACES]
        print(f"| {kind} | " + " | ".join(f"{100 * one['new'] / one['of']:.0f} of 100 new, {100 * one['before'] / one['of']:.0f} from before it, {one['of']} thoughts" if one["of"] else "" for one in cells) + f" | {steps[kind, 'under way']['of']} |")
    shown = [kind for kind in (*KINDS, NIGHT, "all the rest") if any(kind == when for _, when in acts)]
    print("\n| what it acts on, by the kind of act | " + " | ".join(shown) + " |\n|---|" + "---|" * len(shown))
    for name in sorted({name for name, _ in acts}, key=lambda name: -sum(row["of"] for (one, _), row in acts.items() if one == name)):
        cells = [acts[name, kind] for kind in shown]
        print(f"| {name} | " + " | ".join(f"{one['of']}: {100 * one['new'] / one['of']:.0f} of 100 from a new thought, {100 * one['again'] / one['of']:.0f} the very same act again" if one["of"] else "" for one in cells) + " |")
    return {**{kind: tuple(pair) for kind, pair in out.items()}, "acts": {key: (one["of"], one["new"], one["again"]) for key, one in acts.items() if one["of"]}, "places": {key: (one["of"], one["new"], one["before"]) for key, one in steps.items() if one["of"]}}


def test():
    # A thought comes out 500 ms after it began, unless told otherwise.
    event = lambda at, kind: (at, EVENTS, {"kind": kind, "at_us": at * 1000})
    step = lambda at, text, **more: (at, "thought/step", {"answers": {"thought": text}, "at_us": (at - 500) * 1000, **more})
    noon = int(datetime.datetime(2026, 12, 28, 12, tzinfo=restless.ZONE).timestamp() * 1000)
    found = [(noon, "world/state", "nobody")]
    for n in range(10):                                         # ten talks that end, each with a new thought after it, and somebody who leaves in the middle of what is no second case
        at = noon + n * 100_000
        found += [event(at, "conversation_over"), step(at + 5_000, f"thought {n}"), event(at + 10_000, "conversation_over"), step(at + 70_000, "outside of it")]
    at = noon + 2_000_000
    found += [event(at, "arrived"), step(at + 1_000, "Thought 3!"), event(at + 40_000, "left"), step(at + 41_000, "nothing"), event(at + 80_000, "left"), event(at + 120_000, "arrived"), step(at + 121_000, "a coat", actions=[{"kind": "note"}])]
    found += [event(at + 200_000, "laughed"), (at + 210_000, "world/state", "nobody")]        # a laugh, and it thinks nothing at all
    night = noon + 11 * 3_600_000
    found += [(night + n * 500, "world/state", "nobody") for n in range(2_400)] + [step(night + 5_000, "it is dark"), step(night + 605_000, "it is dark")]
    found.append(event(night + 1_199_000, "laughed"))           # the recording ends before its 15 s are over
    out = tell(sorted(found, key=lambda row: row[0]))
    assert out["right after a talk"] == (10, 10, 0, 0, 0, "held"), out
    assert out["somebody comes or goes"][:5] == (4, 1, 1, 1, 1), out
    assert out["a sound"][0] == 1 and out["a sound"][2] == 1, out
    assert out[NIGHT][:5] == (2, 1, 0, 0, 1), out
    # Six of ten words the same is the same thought, also in another order; ten minutes on it is new again; one word is not counted.
    found = [step(noon - 5_000, "a coffee cup"), event(noon, "conversation_over"), step(noon + 1_000, "Rain on the window"), step(noon + 2_000, "the window, rain!"), step(noon + 3_000, "rain, window, a red cup"), step(noon + 4_000, "nothing"),
             step(noon + 300_000, "the red cup"), step(noon + 700_000, "rain on the window"), (noon + 900_000, "world/state", "nobody")]
    one = one_by_one(found)
    places = one.pop("places")
    assert one.pop("acts") == {}, one
    assert {kind: pair for kind, pair in one.items() if pair[0]} == {"right after a talk": (3, 2), "all the rest": (3, 3)}, one
    assert places == {("right after a talk", "the first"): (1, 1, 0), ("right after a talk", "the 2nd and 3rd"): (2, 1, 0)}, places
    places = one_by_one([step(noon - 5_000, "rain, window"), event(noon, "conversation_over"), step(noon + 1_000, "Rain on the window"), (noon + 900_000, "world/state", "nobody")])["places"]
    assert places == {("right after a talk", "the first"): (1, 0, 1)}, places
    # One that was under way as the talk ended is none of its thoughts, new or not; the one after it is the first.
    places = one_by_one([event(noon, "conversation_over"), step(noon + 1_000, "the red cup", at_us=(noon - 1_500) * 1000), step(noon + 3_500, "rain, window", actions=[{"kind": "note"}]), (noon + 900_000, "world/state", "nobody")])["places"]
    assert places == {("right after a talk", "under way"): (1, 0, 0), ("right after a talk", "the first"): (1, 1, 0)}, places
    # The same thing to say, once from an old thought and once from a new one; another thing to say; one that answers a person is none of its own.
    say = lambda what, **more: {"kind": "talk", "what": what, **more}
    acts = one_by_one([event(noon, "arrived"), step(noon + 1_000, "a blue coat", actions=[say("greet them")]), step(noon + 3_000, "a blue coat", actions=[say("Greet  them")]), step(noon + 5_000, "rain, window", actions=[say("greet them"), {"kind": "note", "what": "rain"}]),
                       step(noon + 7_000, "a red cup", actions=[say("ask", answers="l-1")]), step(noon + 700_000, "a red door", actions=[say("greet them")]), (noon + 900_000, "world/state", "nobody")])["acts"]
    assert acts == {("talk", "somebody comes or goes"): (3, 2, 2), ("note", "somebody comes or goes"): (1, 1, 0), ("talk", "all the rest"): (1, 1, 0)}, acts
    print("ok")


def main(argv):
    if argv == ["--test"]:
        return test()
    if not argv:
        sys.exit(__doc__)
    restless.TOPICS = (*restless.TOPICS, EVENTS)
    files = [os.path.join(one, name) for one in argv if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name and not name.startswith("day.")] + [one for one in argv if os.path.isfile(one)]
    if not files:
        sys.exit("no file")
    rows = sorted((row for file in files for row in restless.rows(file)), key=lambda row: row[0])
    if not rows:
        sys.exit("none of the topics in it")
    tell(rows)
    one_by_one(rows)


if __name__ == "__main__":
    main(sys.argv[1:])
