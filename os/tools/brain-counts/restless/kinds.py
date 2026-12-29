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
had wished the very same act (its kind and what it is, whatever the thought) in the last ten minutes. The same look again may be right, the same thing to say hardly ever. No bar, it is for whoever mends it. An act counts once in each kind of moment it falls in.

**The fifth: what came of it,** the row's first line since 29 December, 10:07 (the PM, after Quiet 2): a wish that was refused bothers nobody, so what it *wished* has no bar any more, and what it *said aloud by itself* has: 90 of 100, from 20 on,
and with fewer it says "too few". Its own is a talk the thinking asked for (`act/request`) that answers nobody; aloud is one whose end says that some of it was heard (`act/progress`, of the ask or of the line that spoke it, by `mind/decision`).
Right is one that came from a new thought, as above, and whose words (`voice/line`) are not about the same as something the lamp said in the ten minutes before, to whomever. Without its words in the record it goes by what it wished to say.
**Moves** it began by itself stand beside it with no bar: how often the very same one was made in the ten minutes before. It may well look at everybody who comes in.

**Left out** (`LEFT_OUT`): 29 December, 12:38 to 12:58. Three counts ran on the model it thinks with, and most of its thoughts got no answer (the PM, 12:58). From 14:53 to 15:22 the lamp had no connection and thought nothing (the PM, 14:54),
and from 17:49 on the evening's lists were played to it (the PM, 18:08). The first version left out all from 14:53 on, before anybody knew that it would be back. Nothing of these times counts, nor a case that runs into one.
For ten minutes after one less can be found to have come before."""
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
RIGHT, ENOUGH, LATELY, SAID_ENOUGH = 0.9, 10, 600_000, 20
LEFT_OUT = [tuple(int(datetime.datetime(2026, 12, 29, *clock, tzinfo=restless.ZONE).timestamp() * 1000) for clock in pair) for pair in (((12, 38), (12, 58)), ((14, 53), (15, 22)), ((17, 49), (23, 59, 59)))]
SMALL = set("a an the and or but of to in on at is are was were be it its i my me you your that this there with for as so not no do does did will would could can if what who where why how still just now".split())


def kept(found):
    """The rows without those of the times that are left out."""
    return [row for row in found if not any(since <= row[0] < to for since, to in LEFT_OUT)]


def cases(found):
    """{kind: [(ms it began, ms it is over)]}. The last one that the recording doesn't hold whole is left out."""
    out, end = collections.defaultdict(list), found[-1][0]
    for at, topic, body in found:
        for kind, (names, long) in KINDS.items():
            if topic == EVENTS and body.get("kind") in names and at + long <= end and not any(at < to and at + long > since for since, to in LEFT_OUT) and (not out[kind] or at >= out[kind][-1][1]):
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


def one_by_one(found, news=None):
    """{kind: (its thoughts, how many are new)}, and in `news` of each step by its id whether it was. `bag`, SMALL and the 0.6 are `qwen/what_it_sees.py`'s own."""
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
        if news is not None and body.get("id"):
            news[body["id"]] = new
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
    print("\n| thought by thought | thoughts | new, not in the last ten minutes | of 100 | the bar | it wished to act on | of them new, of 100, no bar |\n|---|---:|---:|---:|---|---:|---:|")
    said = lambda n, new: "not shown, fewer than 100" if n < 100 else "held" if new >= RIGHT * n else "missed"
    for kind in (*KINDS, NIGHT, "all the rest"):
        n, new = out[kind]
        its = acted[kind]
        print(f"| {kind} | {n} | {new} | {100 * new / n if n else 0:.0f} | {said(n, new)} | {its['of']} | {100 * its['new'] / its['of'] if its['of'] else 0:.0f} |")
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


def came_of_it(found, news):
    """What it said aloud by itself and the moves it made by itself, by what became of each ask."""
    asks, spoken, ends, lines = {}, {}, {}, {}
    for at, topic, body in found:
        action = body.get("action") or {} if topic == "act/request" else {}
        if topic == "act/request" and body.get("from") == "thought" and not action.get("answers") and not body.get("asked_by"):
            asks.setdefault(body["id"], (body.get("cause"), action.get("kind"), " ".join(str(action.get("what") or "").lower().split())))
        elif topic == "mind/decision":
            spoken.update(dict.fromkeys(body.get("says") or [], body.get("cause_id")))
        elif topic == "voice/line" and body.get("ask") and body.get("text"):
            lines.setdefault(body["ask"], body["text"])
    ours = lambda name: name if name in asks else spoken.get(name) if spoken.get(name) in asks else None
    talks, moves, had = {}, {}, []
    for at, topic, body in found:
        if topic == "voice/line" and body.get("text") and body.get("by") != "person":
            had.append((at, bag(body["text"]), ours(body.get("ask"))))
        if topic != "act/progress":
            continue
        ask, status = ours(body["id"]) or ours(body.get("cause")), body.get("status")
        ends.setdefault(body["id"], status)
        if ask and body.get("kind") == "speech" and (status == "done" and body.get("heard") != 0 or status == "stopped" and body.get("heard")) and body.get("began", True):
            # The talk's own end and that of the line which spoke it are one thing said, and its words may stand under either.
            its = talks.setdefault(ask, [at, ""])
            its[1] = its[1] or lines.get(body["id"], "")
        elif ask and body.get("kind") == "move" and body.get("began", True) and status in ("started", "done", "stopped"):
            moves.setdefault(ask, at)
    count, wished = collections.Counter(), sum(kind == "talk" for _, kind, _ in asks.values())
    for ask, (at, text) in talks.items():
        cause, _, what = asks[ask]
        words, new = bag(text or what), news.get(cause)
        again = any(other != ask and 0 <= at - then <= LATELY and words and len(words & past) >= 0.6 * len(words | past) for then, past, other in had)
        # Its words come as they end, so its own line isn't one from before; one of the same words that has no ask we know of is.
        count["said"] += 1
        count["no words of it"] += not text
        count["thought not known"] += new is None
        count["old thought"] += new is False
        count["said again"] += again
        count["right"] += new is True and not again
    before = {}
    for ask, at in sorted(moves.items(), key=lambda one: one[1]):
        what = asks[ask][2]
        count["moves"] += 1
        count["moves again"] += at - before.get(what, -LATELY - 1) <= LATELY
        before[what] = at
    n = count["said"]
    bar = f"too few, under {SAID_ENOUGH}" if n < SAID_ENOUGH else "held" if count["right"] >= RIGHT * n else "missed"
    print("\n| what came of it | wished to say | said aloud by itself | from a new thought, and not said lately | from an old thought | said lately | its thought not known | the bar, 90 of 100 |\n|---|---:|---:|---:|---:|---:|---:|---|")
    print(f"| all kinds | {wished} | {n} | {count['right']} | {count['old thought']} | {count['said again']} | {count['thought not known']} | {bar} |")
    print(f"\nOf what it said {count['no words of it']} went by what it wished, as their words aren't in the record. Moves it made by itself: {count['moves']}, the very same one in the ten minutes before: {count['moves again']} (no bar).")
    return n, count["right"], count["old thought"], count["said again"], count["moves"], count["moves again"], bar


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
    # What came of it. Said: a new one, by its own end and by its line's (one thing); the same words again four minutes on, from a new thought; one from an old thought. Not said: refused, cut before a letter, an answer.
    ask = lambda at, name, step_, what, kind="talk", **more: (at, "act/request", {"id": name, "cause": step_, "from": "thought", "action": {"kind": kind, "what": what, **more}})
    end = lambda at, name, status="done", kind="speech", **more: (at, "act/progress", {"id": name, "status": status, "kind": kind, **more})
    def line(at, name, words, act):
        return [(at, "mind/decision", {"cause_id": act, "says": [name]}), (at + 2_000, "voice/line", {"by": "lamp", "text": words, "ask": name}), end(at + 2_010, name, heard=9), end(at + 2_020, act)]
    found = [step(noon, "a blue coat", id="s-1"), ask(noon + 10, "s-1-1", "s-1", "greet"), *line(noon + 100, "d-1", "Nice blue coat you have.", "s-1-1"),
             step(noon + 240_000, "rain, window", id="s-2"), ask(noon + 240_010, "s-2-1", "s-2", "the coat"), *line(noon + 240_100, "d-2", "Nice blue coat you have!", "s-2-1"),
             step(noon + 250_000, "window, rain", id="s-3"), ask(noon + 250_010, "s-3-1", "s-3", "the weather"), *line(noon + 250_100, "d-3", "It rains outside.", "s-3-1"),
             step(noon + 260_000, "a red cup", id="s-4"), ask(noon + 260_010, "s-4-1", "s-4", "the cup"), end(noon + 260_100, "s-4-1", "stopped", began=False), ask(noon + 260_020, "s-4-2", "s-4", "the cup"), end(noon + 261_000, "s-4-2", "stopped", heard=0),
             ask(noon + 260_030, "s-4-3", "s-4", "yes", answers="l-1"), end(noon + 262_000, "s-4-3", heard=3),
             ask(noon + 263_000, "s-4-4", "s-4", "peek", "body"), end(noon + 263_100, "s-4-4", "started", "move"), end(noon + 264_000, "s-4-4", "done", "move"), ask(noon + 270_000, "s-4-5", "s-4", "peek", "body"), end(noon + 271_000, "s-4-5", "done", "move"),
             ask(noon + 272_000, "s-4-6", "s-4", "nod", "body"), end(noon + 272_100, "s-4-6", "failed", "move")]
    news = {}
    one_by_one(found, news)
    assert news == {"s-1": True, "s-2": True, "s-3": False, "s-4": True}, news
    assert (got := came_of_it(found, news)) == (3, 1, 1, 1, 2, 1, "too few, under 20"), got
    many = [row for n in range(20) for row in (step(noon + n * 700_000, f"thought of {'abcdefghijklmnopqrst'[n] * 3}", id=f"m-{n}"), ask(noon + n * 700_000 + 10, f"m-{n}-1", f"m-{n}", "it"), *line(noon + n * 700_000 + 100, f"e-{n}", "Look at that.", f"m-{n}-1"))]
    one_by_one(many, news := {})
    assert came_of_it(many, news)[::6] == (20, "held")
    # What is left out: a thought and a talk's end in it, and a case that began before it and runs into it.
    since, to = LEFT_OUT[0]
    found = [step(since - 200_000, "a coat"), event(since - 100_000, "conversation_over"), step(since - 99_000, "a blue cup"), event(since - 10_000, "conversation_over"), step(since + 1_000, "rain, window"), event(since + 2_000, "conversation_over"),
             event(to, "conversation_over"), step(to + 1_000, "the window, rain"), (to + 900_000, "world/state", "nobody")]
    assert len(kept(found)) == len(found) - 2 and one_by_one(kept(found))["right after a talk"] == (2, 2), one_by_one(kept(found))
    assert [begin for begin, _ in cases(kept(found))["right after a talk"]] == [since - 100_000, to]
    print("ok")


def main(argv):
    if argv == ["--test"]:
        return test()
    if not argv:
        sys.exit(__doc__)
    restless.TOPICS = (*restless.TOPICS, EVENTS, "mind/decision", "voice/line")
    files = [os.path.join(one, name) for one in argv if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name and not name.startswith("day.")] + [one for one in argv if os.path.isfile(one)]
    if not files:
        sys.exit("no file")
    rows = sorted((row for file in files for row in restless.rows(file)), key=lambda row: row[0])
    whole, rows = len(rows), kept(rows)
    if not rows:
        sys.exit("none of the topics in it")
    if len(rows) < whole:
        print("Left out: 29 December, 12:38 to 12:58, as counts held the model it thinks with; from 14:53 to 15:22, as the lamp had no connection; and from 17:49 on, as lists were played to it.\n")
    tell(rows)
    news = {}
    one_by_one(rows, news)
    came_of_it(rows, news)


if __name__ == "__main__":
    main(sys.argv[1:])
