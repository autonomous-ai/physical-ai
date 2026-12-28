#!/usr/bin/env python3
"""Every hold of `pai-gate` in one day on the lamp: who asked for it, how long it was, did everything stop, did everything come back.

    python3 -B -I holds.py FILE... [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM]
    python3 -B -I holds.py --test

FILE: `bus.jsonl` ({"t", "at", "b"} a line) or `pai-bus record`'s, packed or not. No model is asked, nothing is started or written.
It prints counts, codes, seconds and times of day: never words, a name, an id, or what an act was about.

It wants `gate/hold`, `act/request` and `act/progress`, and says so if one is missing; with `gate/senses` and `voice/state` it says more.

**What is counted.** The gate holds for two reasons.
- *A stop* (`act/request`, `kind: stop`): `said`, by `touch` (a hand or the button), or a `wait`. For 3 s nothing of its own begins.
  - **It stopped:** each speech, move and skill's run that was under way and asked for before the stop has an end. How long after it, and whose end: the stop's own,
    or its own (it was just done). Lights, timers, settings and an agent's work aren't judged: a person's light stays, and so does work after a "wait".
  - **It held:** nothing of its own (`pai-act`'s rule: asked by no person, in no line, by no skill) begins while it holds.
  - **It came back:** the hold ends, and what a person asked for while it held is begun or done. Beside it, when the lamp first did something of its own again.
- *Maybe a stop:* it heard a word like "stop", and until the words are known no move begins and one under way stands still.
  - It ends as a stop, or is let go. **It came back:** what was under way when it was let go went on to its own end.
  - Where that time goes, if the record has `stop/heard`, `hearing/word` and `stop/settled`: the word is heard, its sound is read, `pai-mind` knows what it was.
- *An end that the record doesn't have* is no act that goes on: with none for two minutes, or with a program begun anew since, it isn't judged, and is told once
  for all stops. (The first run counted such a move again at each later stop: 19 where there were two or three each time.)
Beside them how long its senses were shut and why, and how often the hand that had stopped it put it to sleep 3 s later.

**Bars, set before any run** (28 Dec 2026, before the script had seen a recording). With fewer than 20 of a kind there is no verdict, only the list.
- it stopped: 19 of 20 within 1 s of the stop, and none still going 3 s after it
- it held: 0 things of its own begun
- a stop's hold: none longer than 3.5 s, and each ends
- maybe a stop: 9 of 10 known within 2 s, none after 10 s
- it came back: after one that was none 9 of 10 go on to their own end, and of what a person asked for meanwhile 19 of 20 are begun
- the hand that stopped it puts it to sleep: 0 (as from `touch/a-hand-that-stopped-it`; before it, whatever it is)"""
import argparse, base64, collections, datetime, gzip, json, re, sys  # noqa: E401

ZONE = datetime.timezone(datetime.timedelta(hours=7))
HOLD, ASK, WENT, SENSES, VOICE = "gate/hold", "act/request", "act/progress", "gate/senses", "voice/state"
WORD, READ, KNOWN = "stop/heard", "hearing/word", "stop/settled"
WANTED, BESIDE = (HOLD, ASK, WENT), (SENSES, VOICE, WORD, READ, KNOWN)
TOPIC = re.compile(r'"(?:t|topic)"\s*:\s*"([^"]+)"')
JUDGED = ("speech", "move", "skill")
OVER = ("done", "failed", "stopped")
OWN = ("thought", "attention", "expression")
ANSWERS = ("called", "touched", "thinks")        # the light that answers a call, a touch or a line is no act of its own (`ActRequest::answers_a_call`)
OWED = "owed"        # nor is a light that is owed, a watch's or a warning's
HOLDS_S, LASTS_S, NEW_START_S, SLEEP_S = 3.0, 3.0, 5.0, (2.8, 4.0)
STAYS = 5        # so many messages in a row by another clock: the lamp was started anew
GOES_ON_S = 120        # no move, speech or run of a skill was longer without a word of it
ENOUGH = 20


def messages(name):
    """(wall seconds, topic, body) of the wanted topics in one file; a line that can't be read counts under None."""
    with open(name, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    with (gzip.open if packed else open)(name, "rt", errors="replace") as lines:
        try:
            for text in lines:
                found = TOPIC.search(text[:600]) or TOPIC.search(text[-300:])
                if not found or found[1] not in WANTED + BESIDE:
                    continue
                try:
                    one = json.loads(text)
                    if "payload_b64" in one:
                        yield one["header"]["at_unix_ms"] / 1e3, one["header"]["topic"], json.loads(base64.b64decode(one["payload_b64"]))
                    elif "b" in one:
                        yield one["at"] / 1e3, one["t"], one["b"]
                except (ValueError, KeyError, TypeError):
                    yield 0, None, None
        except EOFError:        # one still being written
            return


class Act:
    """One act: what sort, asked when and by whom, begun and over when, each by the wall clock."""
    def __init__(self):
        self.sort = self.asked = self.began = self.over = self.how = self.why = self.of = self.cause = None
        self.own = self.persons = self.untold = False


class Day:
    def __init__(self):
        self.acts, self.stops, self.holds, self.senses = {}, [], [], []
        self.topics, self.bad, self.first, self.last = collections.Counter(), 0, None, None
        self.ahead, self.boots, self.voice = None, [], []
        self.odd, self.strange = [], 0
        self.words, self.reads, self.knows = {}, {}, []
        self.hold_at = None

    def when(self, at, us):
        """A time of the lamp's own clock, by the wall, told in a message that came at `at`. That clock begins anew as the lamp does,
        and then every message has the new one. A sender with a clock of its own is no new start: it goes by when it was heard."""
        ahead = at - us / 1e6
        if self.ahead is None or abs(ahead - self.ahead) <= NEW_START_S:
            self.ahead, self.odd = min(ahead, self.ahead or ahead), []        # the least time on the way is the nearest to the truth
        else:
            self.odd = [one for one in self.odd if abs(one[1] - ahead) <= NEW_START_S] + [(at, ahead)]
            if len(self.odd) < STAYS:
                self.strange += 1
                return at
            self.boots.append(self.odd[0][0])
            self.strange -= STAYS - 1
            self.ahead, self.odd = min(one[1] for one in self.odd), []
        return us / 1e6 + self.ahead

    def take(self, at, topic, body):
        if topic is None:
            self.bad += 1
            return
        self.topics[topic] += 1
        self.first, self.last = self.first or at, at
        if topic == ASK:
            when = self.when(at, body["at_us"])
            action = body["action"]
            if action["kind"] == "stop":
                if body.get("from") == "gate":
                    said = body.get("said_us") or body["at_us"]
                    self.stops.append({"by": action["what"], "at": when, "said": when - (body["at_us"] - said) / 1e6})
                return
            act = self.acts.setdefault(body["id"], Act())
            act.asked = when
            act.of = body.get("from")
            act.persons = bool(body.get("asked_by") or action.get("answers")) or act.of == "app"
            act.own = act.of in OWN and not body.get("asked_by") and not action.get("answers") and OWED not in (action.get("args") or {})
            if act.of == "expression" and action["kind"] == "light" and body.get("cause") in ANSWERS:
                act.own = False
            act.cause = body.get("cause") if act.of == "expression" else None
        elif topic == WENT:
            when = self.when(at, body["at_us"])
            act = self.acts.setdefault(body["id"], Act())
            act.sort = body["kind"]
            if act.asked is None:
                act.asked = when - body.get("took_ms", 0) / 1e3
            if body.get("asked_by"):
                act.persons, act.own = True, False
            if body["status"] == "started":
                act.began = act.began or when
            elif body["status"] in OVER and act.over is None:
                act.over, act.how, act.why = when, body["status"], body.get("why")
                act.untold = act.began is None and body.get("began", True)
        elif topic == HOLD:
            held, why = bool(body.get("scopes")), body.get("why")
            now = self.holds[-1] if self.holds and self.holds[-1]["to"] is None else None
            if now and self.hold_at and at - self.hold_at > LASTS_S:        # nothing said for so long holds nothing
                now["to"], now["silent"], now = self.hold_at + LASTS_S, True, None
            if now and (not held or why != now["why"]):
                now["to"], now = at, None
            if held and not now:
                self.holds.append({"why": why, "from": at, "to": None, "silent": False, "word": body.get("word_us")})
            self.hold_at = at
        elif topic == SENSES:
            why = None if body.get("open") and not body.get("why") else body.get("why") or "shut"
            if not self.senses or self.senses[-1][1] != why:
                self.senses.append((at, why))
        elif topic == WORD:
            self.words.setdefault(body["word_us"], at)
        elif topic == READ:
            self.reads.setdefault(body["word_us"], (at, "words" if body.get("words") else "not read" if body.get("words_unknown") else "no words"))
        elif topic == KNOWN:
            if not self.knows or self.knows[-1][1] != body["until_us"]:
                self.knows.append((at, body["until_us"]))
        elif topic == VOICE:
            state = body.get("state")
            if not self.voice or self.voice[-1][1] != state:
                self.voice.append((at, state))


def parted(day, a, b):
    """Whether the lamp, or its programs, were started anew in between."""
    return any(a <= boot <= b for boot in day.boots) or any(a <= at <= b for at, why in day.senses if why == "gate_stopping")


def under_way(day, at, before):
    """What had begun by `at` and wasn't over, asked for before `before`."""
    return [act for act in day.acts.values() if act.sort in JUDGED and act.asked is not None and act.asked < before
            and act.began is not None and act.began <= at and (act.over is None or act.over > at)]


def judge(day):
    stops, maybes, own, theirs = [], [], [], []
    spoke = [at for at, state in day.voice if state == "speaking"]
    lost = set()
    for stop in day.stops:
        found = under_way(day, stop["at"], stop["said"])
        one = dict(stop, went=[])
        for act in found:
            if act.over is None and (stop["at"] - act.began > GOES_ON_S or parted(day, act.began, stop["at"]) or parted(day, stop["at"], stop["at"] + GOES_ON_S)):
                lost.add(id(act))
                continue
            if act.over is not None and parted(day, act.began, act.over) or act.over is None and day.last - stop["at"] < HOLDS_S:
                continue
            one["went"].append((act.sort, None if act.over is None else act.over - stop["at"], act.how))
        one["untold"] = sum(act.untold and act.sort in JUDGED and act.asked < stop["said"] and stop["at"] < act.over < stop["at"] + 60
                            for act in day.acts.values() if act.asked is not None and act.over is not None)
        began = max([at for at in spoke if at <= stop["at"]], default=None)
        quiet = min([at for at, state in day.voice if state != "speaking" and began is not None and at > began], default=None)
        one["voice"] = quiet - stop["at"] if quiet is not None and quiet > stop["at"] and not parted(day, stop["at"], quiet) else None
        until = stop["said"] + HOLDS_S
        if stop["by"] != "wait":        # nothing is held after a "wait"
            for act in day.acts.values():
                if act.asked is None or act.sort is None:
                    continue
                if act.own and act.began and stop["at"] + 0.05 < act.began < until and act.sort in JUDGED + ("light",):
                    own.append((stop["at"], act.sort, act.began - stop["at"], act.of + (f", {act.cause}" if act.cause else "")))
                if act.persons and not act.own and stop["at"] < act.asked < until and day.last - act.asked > 30:
                    theirs.append((act.asked, act.sort, bool(act.began or act.how == "done"), act.why))
        later = [act.began for act in day.acts.values() if act.own and act.began and act.began > max(until, stop["at"])]
        one["alive"] = min(later) - stop["at"] if later and not parted(day, stop["at"], min(later)) else None
        near = [at for at, why in day.senses if why == "put_to_sleep" and SLEEP_S[0] <= at - stop["said"] <= SLEEP_S[1]]
        one["slept"] = stop["by"] == "touch" and bool(near)
        stops.append(one)
    for hold in day.holds:
        if hold["why"] != "maybe_stop":
            continue
        end = hold["to"]
        one = dict(hold, stopped=False, went=[])
        if end is not None:
            one["stopped"] = any(hold["from"] - 0.5 <= stop["at"] <= end + 0.5 for stop in day.stops)
            if not one["stopped"]:
                later = [stop["at"] for stop in day.stops if stop["at"] > end]
                for act in under_way(day, hold["from"], hold["from"]):
                    if act.sort == "skill" or act.over is None or parted(day, end, act.over) or later and act.over >= min(later):
                        continue        # a later stop's to answer for
                    one["went"].append((act.sort, act.how, act.why))
        maybes.append(one)
    day.lost = len(lost)
    return stops, maybes, own, theirs


def clock_of(at):
    return datetime.datetime.fromtimestamp(at, ZONE).strftime("%H:%M:%S")


def spread(values):
    values = sorted(values)
    if not values:
        return "none"
    return f"middle {values[len(values) // 2]:.2f} s, nine in ten {values[min(len(values) - 1, len(values) * 9 // 10)]:.2f} s, longest {values[-1]:.2f} s"


def verdict(right, of, share, name):
    if of < ENOUGH:
        return f"  {name}: {right} of {of} (too few for a verdict)"
    return f"  {name}: {right} of {of}, bar {share:.0%}: {'held' if right >= share * of else 'MISSED'}"


def none_of(bad, of, name):
    """A bar of none at all; with nothing to judge it isn't held either."""
    return f"  {name}: {len(bad)}, bar 0: {'nothing to judge' if not of else 'held' if not bad else 'MISSED'}"


def show(day):
    print(f"{clock_of(day.first)} to {clock_of(day.last)}; lines that can't be read: {day.bad}; started anew: {', '.join(map(clock_of, day.boots)) or 'never'}; told by another clock: {day.strange}")
    print("messages: " + ", ".join(f"{topic} {day.topics[topic]}" for topic in WANTED + BESIDE))
    gone = [topic for topic in WANTED + BESIDE if not day.topics[topic]]        # the last three from 29 December on
    if gone:
        print("NOT IN THE RECORDING: " + ", ".join(gone))
    if any(topic in WANTED for topic in gone):
        return
    stops, maybes, own, theirs = judge(day)

    print(f"\nA. stops: {len(stops)}")
    for by in ("said", "touch", "wait"):
        of = [stop for stop in stops if stop["by"] == by]
        idle = sum(not stop["went"] for stop in of)
        print(f"  {by}: {len(of)}, of these with nothing of speech, move or skill under way {idle}; from asked to taken: {spread([stop['at'] - stop['said'] for stop in of])}")
    went = [(stop, *one) for stop in stops for one in stop["went"]]
    print(f"  under way at a stop: {len(went)}")
    for sort in JUDGED:
        of = [one for one in went if one[1] == sort]
        ends = collections.Counter(one[3] or "no end" for one in of)
        print(f"    {sort}: {len(of)} ({', '.join(f'{how} {n}' for how, n in ends.most_common()) or '-'}); over after: {spread([one[2] for one in of if one[2] is not None])}")
    print(f"  and beside them, over within a minute and never told as begun, so not judged: {sum(stop['untold'] for stop in stops)}")
    print(f"  begun long before and never told as over, so not judged, each once: {day.lost}")
    print(f"  its voice sounded as the stop was taken {sum(stop['voice'] is not None for stop in stops)} times; silent after: {spread([stop['voice'] for stop in stops if stop['voice'] is not None])}")
    print(verdict(sum(one[2] is not None and one[2] <= 1 for one in went), len(went), 0.95, "it stopped within 1 s"))
    still = [one for one in went if one[2] is None or one[2] > HOLDS_S]
    print(none_of(still, went, "still going 3 s after it"))
    for stop, sort, late, how in sorted(went, key=lambda one: -(one[2] if one[2] is not None else 1e9))[:5]:
        print(f"    {clock_of(stop['at'])} {stop['by']}: {sort} {'never told as over' if late is None else f'over after {late:.2f} s'} {how or ''}")
    print(none_of(own, [stop for stop in stops if stop["by"] != "wait"], "begun of its own while it held"))
    for at, sort, late, of in own[:8]:
        print(f"    {clock_of(at)}: {sort} after {late:.2f} s, asked by {of}")
    print(verdict(sum(one[2] for one in theirs), len(theirs), 0.95, "asked by a person while it held, and begun"))
    for at, sort, begun, why in [one for one in theirs if not one[2]][:5]:
        print(f"    {clock_of(at)}: {sort} never begun, {why or 'no reason told'}")
    print(f"  the first thing of its own after a stop: {spread([stop['alive'] for stop in stops if stop['alive'] is not None])}; never again {sum(stop['alive'] is None for stop in stops)}")
    slept = [stop for stop in stops if stop["slept"]]
    print(f"  the hand that stopped it put it to sleep: {len(slept)} of {sum(stop['by'] == 'touch' for stop in stops)}" + "".join(f" {clock_of(stop['at'])}" for stop in slept))

    held = [hold for hold in day.holds if hold["why"] == "stop"]
    print(f"\nB. holds after a stop: {len(held)}; {spread([hold['to'] - hold['from'] for hold in held if hold['to']])}")
    long = [hold for hold in held if hold["to"] is None or hold["to"] - hold["from"] > 3.5]
    print(none_of(long, held, "longer than 3.5 s, or with no end") + "".join(f" {clock_of(hold['from'])}" for hold in long[:5]))
    others = collections.Counter(hold["why"] for hold in day.holds if hold["why"] not in ("stop", "maybe_stop"))
    print(f"  holds for another reason: {dict(others) or 0}; ended as the gate said nothing for 3 s: {sum(hold['silent'] for hold in day.holds)}")

    ended = [one for one in maybes if one["to"] is not None]
    print(f"\nC. maybe a stop: {len(maybes)}; it was one {sum(one['stopped'] for one in ended)}, it was none {sum(not one['stopped'] for one in ended)}, no end in the recording {len(maybes) - len(ended)}")
    print(f"  until it was known: {spread([one['to'] - one['from'] for one in ended])}")
    print(verdict(sum(one["to"] - one["from"] <= 2 for one in ended), len(ended), 0.9, "known within 2 s"))
    late = [one for one in ended if one["to"] - one["from"] > 10]
    print(none_of(late, ended, "known only after 10 s"))
    for one in sorted(ended, key=lambda one: one["from"] - one["to"])[:5]:
        print(f"    {clock_of(one['from'])}: {one['to'] - one['from']:.2f} s, {'a stop' if one['stopped'] else 'none'}")
    print(f"    of these a stop, and so long until it was taken: {spread([one['to'] - one['from'] for one in ended if one['stopped']])}")
    if day.words:
        words = [one["word"] for one in ended if one["word"] in day.words]
        read = [word for word in words if word in day.reads]
        knew = [(word, min([at for at, until in day.knows if until >= word], default=None)) for word in words]
        print(f"  from the word heard to its sound read: {spread([day.reads[word][0] - day.words[word] for word in read])}; {dict(collections.Counter(day.reads[word][1] for word in read)) or 'none read'}")
        print(f"  from there until it was known: {spread([at - day.reads[word][0] for word, at in knew if at and word in day.reads and at >= day.reads[word][0]])}")
    back = [(one["from"], *how) for one in ended for how in one["went"]]
    print(f"  under way, and it was none: {len(back)} ({', '.join(f'{sort} {n}' for sort, n in collections.Counter(one[1] for one in back).most_common()) or '-'})")
    print(verdict(sum(one[2] == "done" for one in back), len(back), 0.9, "and went on to its own end"))
    reasons = collections.Counter((one[1], one[2], one[3] or "-") for one in back if one[2] != "done")
    for (sort, how, why), n in reasons.most_common(8):
        print(f"    {n} {sort}: {how}, {why}")

    if day.senses:
        print("\nD. its senses, by the gate's own word")
        total = collections.defaultdict(lambda: [0, 0.0])
        for (at, why), (to, _) in zip(day.senses, day.senses[1:] + [(day.last, None)]):
            total[why or "open"][0] += 1
            total[why or "open"][1] += to - at
        for why, (times, seconds) in sorted(total.items(), key=lambda one: -one[1][1]):
            print(f"  {why}: {times} times, {seconds / 60:.1f} min in all")


def test():
    """An invented day, in which each answer is known."""
    import contextlib, io, os, tempfile  # noqa: E401
    wall, rows = 1_800_000_000.0, []
    boot = wall - 500

    def us(at):
        return round((wall + at - boot) * 1e6)

    def say(at, topic, **body):
        rows.append((wall + at, {"t": topic, "at": round((wall + at) * 1e3), "b": body}))

    def ask(at, name, by, kind="talk", what="say", **more):
        say(at, ASK, id=name, at_us=us(at), **{"from": by}, action={"kind": kind, "what": what}, **more)

    def went(at, name, status, sort, **more):
        say(at, WENT, id=name, at_us=us(at), status=status, kind=sort, what="x", took_ms=100, **more)

    def stop(at, said, what):
        say(at, ASK, id=f"s{at}", at_us=us(at), said_us=us(said), asked_by=f"s{at}", **{"from": "gate"}, action={"kind": "stop", "what": what})
        if what != "wait":
            say(at, HOLD, scopes=["all"], why="stop")
            say(said + 3, HOLD, scopes=[])

    say(0, HOLD, scopes=[]), say(0, SENSES, open=True), say(0, VOICE, state="resting")
    # 10 s: it speaks and moves, a hand stops both; the move ends late. The hand stays and puts it to sleep.
    ask(5, "a", "talk", asked_by="l1"), went(6, "a", "started", "speech"), say(6, VOICE, state="speaking")
    ask(5, "b", "thought", "act"), went(6, "b", "started", "move")
    ask(5, "light", "talk", "call", asked_by="l1"), went(6, "light", "started", "light")
    stop(10, 9.95, "touch"), went(10.2, "a", "stopped", "speech", why="stopped", by="person"), say(10.2, VOICE, state="resting")
    ask(11, "c", "talk", asked_by="l2"), went(11.4, "c", "started", "speech"), went(12, "c", "done", "speech")        # asked meanwhile, and done
    went(12, "b", "stopped", "move", why="stopped")
    say(13, SENSES, open=False, why="put_to_sleep"), say(16, SENSES, open=True)
    ask(20, "d", "thought", "act"), went(20.5, "d", "started", "move"), went(21, "d", "done", "move")                    # alive again
    # 30 s: a stop with nothing under way; something of its own begins all the same, and somebody's wish never does.
    stop(30, 29, "said"), ask(30.5, "e", "thought", "act"), went(31, "e", "started", "move"), went(31.5, "e", "done", "move")
    ask(30.6, "lit", "expression", "light", cause=ANSWERS[0]), went(30.7, "lit", "started", "light")        # somebody has called it again: no fault
    ask(31, "f", "talk", asked_by="l3"), went(31.2, "f", "stopped", "speech", began=False, why="late")
    # 40 s: a "wait" ends the words and holds nothing.
    ask(38, "g", "talk", asked_by="l4"), went(39, "g", "started", "speech"), stop(40, 39.8, "wait"), went(40.1, "g", "stopped", "speech", why="user_interrupted")
    # 50 s: maybe a stop, and none: the move goes on to its end, the words were cut.
    ask(48, "h", "thought", "act"), went(49, "h", "started", "move"), ask(48, "i", "talk", asked_by="l5"), went(49, "i", "started", "speech")
    say(50, HOLD, scopes=["move"], why="maybe_stop", word_us=1), say(51.5, HOLD, scopes=[]), went(53, "h", "done", "move")
    went(54, "i", "stopped", "speech", why="outranked")
    # 60 s: maybe a stop, and it was.
    say(60, HOLD, scopes=["move"], why="maybe_stop", word_us=2), stop(60.8, 60, "said")
    # 70 s: the gate dies in the middle of a hold. 80 s: the lamp starts anew with a move under way.
    say(70, HOLD, scopes=["move"], why="maybe_stop", word_us=3), say(90, HOLD, scopes=[])
    say(50, WORD, word_us=1, score=0.9), say(51.2, READ, word_us=1, from_us=1, until_us=1, words="x"), say(51.4, KNOWN, until_us=1)
    ask(-300, "old", "thought", "act"), went(-299, "old", "started", "move")        # its end is lost: no stop has to answer for it
    ask(94, "j", "thought", "act"), went(95, "j", "started", "move"), stop(96, 96, "said")
    boot = wall + 97
    for at in (100, 105, 110):
        ask(at, f"k{at}", "thought", "act"), went(at + 1, f"k{at}", "started", "move"), went(at + 2, f"k{at}", "done", "move")
    boot = wall - 9000
    ask(120, "odd", "part")
    boot = wall + 97
    ask(130, "m", "thought", "act"), say(140, HOLD, scopes=[])
    rows.sort(key=lambda row: row[0])
    with tempfile.TemporaryDirectory() as folder:
        name = os.path.join(folder, "bus.jsonl")
        with open(name, "w") as out:
            out.writelines(json.dumps(row) + "\n" for _, row in rows)
            out.write('{"t": "gate/hold", "at": 1, "b": {"sco\n')
        day = read([name])
    stops, maybes, own, theirs = judge(day)
    known = [(round(stop["at"] - wall, 1), stop["by"], sorted((sort, late and round(late, 1), how) for sort, late, how in stop["went"]), stop["slept"]) for stop in stops]
    assert known == [(10, "touch", [("move", 2.0, "stopped"), ("speech", 0.2, "stopped")], True), (30, "said", [], False), (40, "wait", [("speech", 0.1, "stopped")], False),
                     (60.8, "said", [], False), (96, "said", [], False)], known
    assert round(stops[0]["voice"], 1) == 0.2 and round(stops[0]["alive"], 1) == 10.5, stops[0]
    assert [(round(at - wall), sort, round(late, 1), of) for at, sort, late, of in own] == [(30, "move", 1.0, "thought")], own
    assert [(round(at - wall), begun, why) for at, _, begun, why in theirs] == [(11, True, None), (31, False, "late")], theirs
    assert [(round(one["to"] - one["from"], 1), one["stopped"], one["silent"], sorted(one["went"])) for one in maybes] == [
        (1.5, False, False, [("move", "done", None), ("speech", "stopped", "outranked")]), (0.8, True, False, []), (3.0, False, True, [])], maybes
    assert day.lost == 2, day.lost        # that one, and the one under way as the lamp was started anew
    held = [round(hold["to"] - hold["from"], 1) for hold in day.holds if hold["why"] == "stop"]
    assert held == [3.0, 2.0, 2.2, 3.0], held
    assert (day.bad, [round(at - wall) for at in day.boots], day.strange) == (1, [100], 1), (day.bad, day.boots, day.strange)
    with contextlib.redirect_stdout(io.StringIO()) as out:
        show(day)
    print(out.getvalue(), end="")
    print("the script's own test: right")


def read(names, first=None, last=None, date=None):
    day = Day()
    rows = [row for name in names for row in messages(name)]
    for at, topic, body in sorted(rows, key=lambda row: row[0]):
        when = datetime.datetime.fromtimestamp(at, ZONE)
        if topic and (date and when.strftime("%Y-%m-%d") != date or first and when.strftime("%H:%M") < first or last and when.strftime("%H:%M") >= last):
            continue
        try:
            day.take(at, topic, body)
        except (KeyError, TypeError, ValueError):
            day.bad += 1
    return day


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("files", nargs="*")
    args.add_argument("--day")
    args.add_argument("--from", dest="first")
    args.add_argument("--to", dest="last")
    args.add_argument("--test", action="store_true")
    args = args.parse_args()
    if args.test:
        return test()
    day = read(args.files, args.first, args.last, args.day)
    if day.first is None:
        sys.exit("nothing of it in these files at that time")
    return show(day)


if __name__ == "__main__":
    main()
