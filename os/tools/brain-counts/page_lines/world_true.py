#!/usr/bin/env python3
"""Does the world say what is so within half a second? On a real lamp's own record: each case is something its senses or its programs said, and how long after it `world/state` had it.

    world_true.py --from 08:02 --to 12:15 {BUS}
    world_true.py --test

| kind | a case | right once `world/state` |
|---|---|---|
| who is here | another number of faces in view, that stays for 0.6 s | has that number |
| who has left | the last face goes, and none is there for 0.6 s | has nobody in view |
| a full room | the same with three faces or more, before or after | has that number |
| what was said | a line with words is over; and what it was, said to the lamp or not, is settled | has the line under its id; and has it so |
| what was done | an act has ended (`act/progress`), that isn't a piece of another | has it under its id, with that end; a speech by its words, or an exact wordless end in `self.last` |
| how long | once a minute: how long ago the last face and the last touch were | is right to half a second |
| the air | another reading | has its carbon dioxide and its fine dust |
| after a forget | everything is forgotten, or one person | has no words heard or reply begun at or before the forget mark |

A face counts as `humans/faces/tracked` has it: 0.70 sure or a tenth of the picture tall; one that is neither may count or not. Where `world/state` wasn't recorded nothing is a case.
**An occasion** is what makes a kind count, ten of them (the PM's ruling, 8202193815): one talk, one coming and going. A new one begins where no case of the kind had come for a minute; for the ages and the air, which go on by themselves, with each ten minutes. The share stays that of the cases.
**Who comes and goes is parted by the stretch and not by its cases:** somebody who sits there and turns away for two seconds every now and then has left seventeen times in twenty minutes else, and three who sit together are eighteen full rooms. A new occasion
of the first two begins once a whole minute without any face has been seen, and one of a full room once it was one with fewer than three (Stage's ruling, 8206820708 on #13196). Seen: looks no more than two seconds apart, as for the ages, since the eyes look every 0.6 s into an empty
room. A hole in the record begins the minute anew: what it hides can be somebody who sat there (Learn). A case is still each time the number changes; how many occasions there'd be by the cases alone stands below.
For completed speech with zero letters played, an exact `self.last` match from 150 ms before the event through 500 ms after also counts.
The subtotal includes only cases without an on-time match in `happened`. The remaining misses are split by letters played and whether the same end is in `self.last`. An absent count is unknown.
A completed talk with letters played may be told under a different ask. A moment's mind/decision links the talk's id (cause_id) to its voice asks (says).
Only an uncut said under one of those asks within the same window counts. The subtotal excludes cases already matched by the original test.
For talks counted by that link alone, the report compares distinct voice requests named with those seen uncut across the scoring window. This changes no score.
For speech with letters played, a second table reports all matching `said` links and cut flags over that window, once per missed end.
For those with no link, look for `said` under the same ask from `started` through 10 s after the end. Delay is to the first recorded match.
Without a start or with a gap over 500 ms in the sampled list, absence is inconclusive. These tables change no score.
The first state at or after each eligible minute is checked against face sightings and touches through that state.
Record controls/touch and controls/pet. Only enabled touches and active strokes of a pat refresh the touch time.
In the last 50 ms an input may still be in transit. The last table shows separately when only the preceding reading fits.
The old minute-based verdict is for comparison only. No age is scored twice.
**No word, no name and no id is printed.** The two passes read a day of the bus in some minutes, as `world/state` is large: ask for the hours that are wanted."""
import argparse
import bisect
import collections
import datetime
import json
import pathlib
import re
import sys

import page_lines

HALF, WAITS, STAYS, BEFORE, LOOKS = 500, 2_500, 600, 150, 400
# Measurement tolerance for ordering of an input and the first state in the bus record.
AGE_SKEW_MS = 50
WORLD = "world/state"
TOPICS = ("humans/faces/tracked", "hearing/line", "call/verdict", "act/progress", "act/turns", "mind/decision", "controls/touch", "controls/pet", "air/state", "memory/forgot", "memory/forgot_one")
KINDS = ("who is here", "who has left", "a full room", "what was said", "what was done", "how long", "the air", "after a forget")


REST = ('idle', 'tilt_left', 'tilt_right', 'look_up', 'dip', 'settle')        # `REST_MOVES` of `pai-world`: its own small life at rest, which the world keeps no end of


def went(body):
    """What an act came to, as `ActProgress::end` has it; None while it goes."""
    status = body.get("status")
    return {"done": "did", "failed": "failed"}.get(status) or ("dropped" if body.get("began") is False else "cut") * (status == "stopped") or None


def at_rest(body):
    """As `Grown::outcome` leaves it out: one of those, of nothing, over or cut."""
    return body.get("kind") == "move" and not body.get("cause") and went(body) in ("did", "cut") and str(body.get("what")).removeprefix("move.") in REST


def faces(body):
    seen = body.get("faces") or []
    tall = lambda one: (one.get("ymax") or 0) - (one.get("ymin") or 0)
    return sum((one.get("confidence") or 0) >= 0.7 or tall(one) >= 0.1 for one in seen), len(seen)


def happened(state):
    return ((state.get("happened") or {}).get("entries")) or []


def has_words(heard, words):
    """The line is there with its words, as they were first read or better, or it says that it keeps them back: a care line. Compared here and never shown."""
    return bool(heard) and ((heard.get("words") or "").strip() in words - {""} or heard.get("words") is None and heard.get("care") is True)


def to_the_lamp(state, line):
    """As `WorldHappened::to_the_lamp`: the newest judgment of that line, else what it was heard with. None: it doesn't say."""
    its = [one for one in happened(state) if one.get("ref") == line]
    for one in reversed(its):
        if one.get("judged") is not None:
            called, by = one["judged"], one
            break
    else:
        one = next((one for one in its if (one.get("heard") or {}).get("called") is not None), None)
        if one is None:
            return None
        called, by = one["heard"]["called"], one
    if by.get("to_the_lamp") is not None:
        return by["to_the_lamp"]
    return True if called.get("open") else False if by.get("said_to") is not None else None


def cases(said):
    """[(kind, when, test of a `world/state`)] of what was `said`: {topic: [(when, body)]}, each in order."""
    out = []
    looks = [(at, faces(body)) for at, body in said["humans/faces/tracked"]]
    at_look = [at for at, _ in looks]
    before = None
    for n, (at, (low, high)) in enumerate(looks):
        if before is not None and (high < before[0] or low > before[1]):
            stays = looks[n:bisect.bisect_right(at_look, at + STAYS)]
            seen_at = [when for when, _ in stays] + [at_look[bisect.bisect_right(at_look, at + STAYS)]] if at_look[-1] > at + STAYS else [at, at + 10 * STAYS]
            looked = all(later - when <= LOOKS for when, later in zip(seen_at, seen_at[1:]))        # a face at 0 and 100 ms and then no look is nobody who stayed (Learn, 29 Dec)
            if looked and all(is_low <= high and is_high >= low for _, (is_low, is_high) in stays):
                kind = "a full room" if max(low, before[0]) >= 3 else "who has left" if high == 0 else "who is here"
                out.append((kind, at, lambda state, low=low, high=high: low <= (state.get("people_in_view") or 0) <= high))
        before = low, high
    told, words = set(), collections.defaultdict(set)
    for at, body in said["hearing/line"]:
        if body.get("final"):        # the world keeps a line once it's over: the words on the way there are no answer (Learn, 29 Dec)
            words[body.get("line")].add((body.get("words") or "").strip())
    for at, body in said["hearing/line"]:
        line = body.get("line")
        if body.get("final") and (body.get("words") or "").strip() and line and line not in told:
            told.add(line)
            out.append(("what was said", at, lambda state, line=line: any(one.get("ref") == line and has_words(one.get("heard"), words[line]) for one in happened(state))))
    for at, body in said["call/verdict"]:
        line = body.get("line")
        if body.get("settled") and line in told and not body.get("again"):
            meant = bool((body.get("called") or {}).get("open")) or body.get("kind") in ("stop", "pause")
            if meant or body.get("said_to") is not None:
                out.append(("what was said", at, lambda state, line=line, meant=meant: to_the_lamp(state, line) is meant))
    # The pieces of an act of the library's are none of the world's ends. `act/turns` alone says which those are; without it whatever a piece can come of is one.
    acts = {body.get("id") for _, body in said["act/turns"] if body.get("kind") == "act" and body.get("turn") in ("given", "follows")} if said["act/turns"] else {body.get("id") for _, body in said["act/progress"]}
    # A moment names the talk itself. A line decision names the caller's line instead.
    voices = collections.defaultdict(dict)
    for at, decision in said.get("mind/decision", []):
        if decision.get("cause") == "moment" and decision.get("said") is True and isinstance(decision.get("says"), list):
            for ref in decision["says"]:
                if isinstance(ref, str) and ref:
                    voices[decision.get("cause_id")].setdefault(ref, at)
    ended, parts = set(), collections.defaultdict(set)
    for _, body in said["act/progress"]:
        if body.get("kind") == "speech" and body.get("cause"):
            parts[body["cause"]].add(body.get("id"))
    for at, body in said["act/progress"]:
        ask, end = body.get("id"), went(body)
        rests = at_rest(body)        # its own small life at rest is no act the world keeps
        if end and ask and ask not in ended and body.get("cause") not in acts and not rests:
            ended.add(ask)
            says = {ref for ref, sent in voices.get(ask, {}).items() if sent <= at + HALF}
            out.append((f"what was done|{body.get('kind')}, {body.get('status')}, {'by ' + str(body.get('from')) if body.get('from') else 'by nobody named'}, {'of something' if body.get('cause') else 'of nothing'}", at, ENDED(body, end, parts[ask], says)))
    air = None
    for at, body in said["air/state"]:
        now = body.get("co2_ppm"), body.get("pm2_5")
        if air is not None and now != air and None not in now:
            out.append(("the air", at, lambda state, now=now: same_air(state.get("air") or {}, *now)))
        air = now
    for topic in ("memory/forgot", "memory/forgot_one"):
        out.extend(("after a forget", at, FORGOT()) for at, _ in said[topic])
    seen, surely = [at for at, (_, high) in looks if high], [at for at, (low, _) in looks if low]
    # World::touch and World::patted use the time of the last active stroke.
    touched = [at for at, b in said["controls/touch"] if b.get("enabled") is True]
    touched.extend(at for at, b in said.get("controls/pet", ())
                   if b.get("enabled") is True and b.get("resting") is False and b.get("ended") is False)
    touched.sort()
    first = max((times[0] for times in (at_look, [at for at, _ in said["air/state"]]) if times), default=0)
    for at in range((first // 60_000 + 1) * 60_000, (at_look[-1] if at_look else 0), 60_000):
        if not (looks[bisect.bisect_right(at_look, at) - 1][1][1] == 0 and at_look[bisect.bisect_right(at_look, at) - 1] > at - 2_000):
            continue        # somebody is in view, or the eyes don't look
        for times, way in ((seen, ("seen", "face_ms_ago")), (touched, ("touch", "ms_ago"))):
            n = bisect.bisect_right(times, at)
            if n:
                # A face too unsure to count for certain may be the last or not: each look from the last sure one on that had one, and no time between them.
                out.append(("how long", at, AGE(times, surely if times is seen else times, at, *way)))
    return sorted(out, key=lambda one: one[1])


def same_air(air, co2, dust):
    told = air.get("pm2_5_ug_m3")
    return air.get("co2_ppm") == co2 and told is not None and abs(told - dust) < 0.06


class AGE:
    """An age told once a minute, held against when it was. The first `world/state` from then on alone counts: right or wrong, and no waiting for a better one."""
    def __init__(self, times, sure, minute, *way):
        self.times, self.sure, self.minute, self.way = times, sure, minute, way

    def candidates(self, until, *, in_transit=False):
        # A sure sighting supersedes all earlier ones. A touch is always sure.
        if in_transit:
            n = bisect.bisect_left(self.sure, until - AGE_SKEW_MS)
        else:
            n = bisect.bisect_right(self.sure, until)
        since = bisect.bisect_left(self.times, self.sure[n - 1]) if n else 0
        return self.times[since:bisect.bisect_right(self.times, until)]

    def __call__(self, state, at, ages=None):
        told = (state.get(self.way[0]) or {}).get(self.way[1])
        if told is None:
            return None

        def matches(times):
            return any(abs(at - told - was) <= HALF for was in times)

        current = self.candidates(at)
        exact = matches(current)
        right = exact or matches(self.candidates(at, in_transit=True))
        if ages is not None:
            before = self.candidates(self.minute)
            result = "current" if exact else "in transit only" if right else "miss"
            ages[self.way[0], current != before, matches(before), result] += 1
        return right


class ENDED:
    """An act's end is in the world as an entry of its own, with that very end. A speech that's over is told by its words instead, its own or its parts' or the ones that answer its line; one that was cut by its own words, marked as cut, if any were heard (`Happened::told_by_its_words`)."""
    def __init__(self, body, end, parts, says=()):
        self.end, self.ask, self.asks = end, body["id"], {body["id"], *parts}
        self.speech, self.line = body.get("kind") == "speech", body.get("cause")
        self.what, self.heard = body.get("what"), body.get("heard")
        self.says = says if self.speech and self.what == "talk" and end == "did" and type(self.heard) is int and self.heard > 0 else ()
        self.kind = body.get("kind") if body.get("kind") in ("speech", "move") else "other"

    def in_last(self, state):
        """None if this sample cannot tell. Only compare the same act, including the count if given."""
        last = (state.get("self") or {}).get("last")
        if last is None:
            return None
        return any(one.get("ask") == self.ask and one.get("act") == self.what and one.get("outcome") == self.end
                   and one.get("cause") == self.line and one.get("heard") == self.heard
                   and type(one.get("heard")) is type(self.heard) for one in last)

    def said_links(self, entries):
        """Only fixed labels. An answer can match both the ask and the line."""
        for entry in entries:
            words = entry.get("said")
            if not words:
                continue
            flag = " cut" if words.get("cut") else " uncut"
            if entry.get("ref") in self.says:
                yield "decision" + flag
            if entry.get("ref") and entry["ref"] in self.asks:
                yield ("ask" if entry["ref"] == self.ask else "part") + flag
            if self.line and words.get("answers") == self.line:
                yield "answer" + flag

    def __call__(self, state):
        for one in happened(state):
            words = one.get("said")
            if one.get("ref") == self.ask and (one.get("went") or {}).get("outcome") == self.end:
                return True
            if self.speech and words and (self.end == "did" and not words.get("cut") and (one.get("ref") in self.asks or self.line and words.get("answers") == self.line)
                                          or self.end == "cut" and one.get("ref") == self.ask and words.get("cut")):
                return True
        return False


class FORGOT:
    """The world marks each forget it knows of (`forgot_us`): right once that mark is later than it was before this one, and no words from before it are left. With no mark before it nobody can say, and it is no case."""
    def __init__(self):
        self.was = None

    def __call__(self, state, at):
        told = state.get("happened") or {}
        mark = told.get("forgot_us")
        if at is None:
            self.was = mark
            return None
        if mark is None or mark <= self.was:
            return False
        for one in told.get("entries") or ():
            at_us = one.get("at_us", 0)
            if (one.get("heard") or {}).get("words") and at_us <= mark:
                return False
            # A reply can finish after the mark even though it began before it.
            if (one.get("said") or {}).get("text") and one.get("since_us", at_us) <= mark:
                return False
        return True


def read(files, since, until, topics):
    for line in page_lines.rows(files, "*.jsonl*"):
        text = line[:400].decode("utf-8", "replace")
        found = page_lines.TOPIC.search(text)
        when = page_lines.WHEN.search(text)
        if not found or found[1] not in topics or when and not since <= int(when[1]) < until:
            continue
        try:
            row = json.loads(line)
        except ValueError:
            continue
        at = row.get("at_unix_ms") or row.get("at")
        body = row.get("b") if isinstance(row.get("b"), dict) else row.get("body") if isinstance(row.get("body"), dict) else None
        if at and body is not None and since <= at < until:
            yield found[1], at, body


class SpeechWindow:
    """Report coverage for linked talks and follow each unlinked miss under its own ask."""
    AFTER = 10_000

    def __init__(self, todo, progress):
        self.ends = {test.ask: when for _, when, test in todo
                     if isinstance(test, ENDED) and test.speech and test.end == "did" and (test.heard or 0) > 0}
        self.starts = {}
        for at, body in progress:
            ask = body.get("id")
            if body.get("status") == "started" and body.get("kind") == "speech" and ask in self.ends and at <= self.ends[ask]:
                self.starts.setdefault(ask, at)
        self.first = {}
        self.coverage = []
        self.missed = []
        self.by_decision = collections.Counter()

    def watch(self, states):
        # One pass with the score. Keep times only, never the entries themselves.
        for at, state in states:
            entries = (state.get("happened") or {}).get("entries")
            if entries is not None:
                if not self.coverage or at - self.coverage[-1][1] > HALF:
                    self.coverage.append([at, at])
                else:
                    self.coverage[-1][1] = at
                for entry in entries:
                    if not entry.get("said"):
                        continue
                    ask = entry.get("ref")
                    if ask in self.ends and ask not in self.first:
                        end = self.ends[ask]
                        if self.starts.get(ask, end) <= at <= end + self.AFTER:
                            self.first[ask] = at
            yield at, state

    def counts(self):
        rows = collections.Counter()
        for ask in self.missed:
            start, end = self.starts.get(ask), self.ends[ask]
            length = "unknown" if start is None else "under 60 s" if end - start < 60_000 else "60 s or more"
            first = self.first.get(ask)
            if first is not None:
                found = "while speaking" if first <= end else "after end"
            elif start is not None and any(a <= start and end + self.AFTER <= b for a, b in self.coverage):
                found = "never through 10 s"
            else:
                found = "incomplete record"
            rows[length, found, first - end if first is not None and first > end else 0] += 1
        return rows

    def show(self):
        if self.by_decision:
            print("\n| Voice requests named | Seen uncut within 500 ms | Talks credited by decision alone |")
            print("|---:|---:|---:|")
            for (named, seen), count in sorted(self.by_decision.items()):
                print(f"| {named} | {seen} | {count} |")
        if self.missed:
            print("\n| No link at 500 ms, speech duration | First said under this ask | Delay after end, ms | Ends |")
            print("|---|---|---:|---:|")
            for (length, found, delay), count in sorted(self.counts().items()):
                print(f"| {length} | {found} | {delay or '–'} | {count} |")


def held(todo, states, misses=None, speech=None, ages=None, credited=None, window=None):
    """{kind: [ms until it was so, or None]} of cases against `states`: [(when, body)] in order. A case with no `world/state` in its first second isn't one."""
    out, open_, n = collections.defaultdict(list), [], 0
    links = collections.defaultdict(set)
    alternatives = {}
    seen_asks = collections.defaultdict(set)
    if window is not None:
        states = window.watch(states)
    for at, state in states:
        while n < len(todo) and todo[n][1] - 1_200 <= at:        # the last word before a forget can be a second old
            open_.append([*todo[n], None, None])
            n += 1
        left = []
        for one in open_:
            kind, when, test, began, last = one
            if isinstance(test, AGE):
                if at < when:
                    left.append(one)
                elif at <= when + 2_000 and (right := test(state, at, ages)) is not None:
                    out[kind].append(0 if right else None)
                continue
            if isinstance(test, FORGOT) and at < when:
                test(state, None)
                left.append(one)
                continue
            if at < when - BEFORE:
                left.append(one)
                continue
            if began is None and at > when + 1_100 or isinstance(test, FORGOT) and test.was is None:
                continue
            one[3] = began or at
            done = isinstance(test, ENDED) and test.end == "did"
            silent = done and test.speech and type(test.heard) is int and test.heard == 0 and bool(test.what)
            check_last = done and (silent or misses is not None)
            check_words = done and (speech is not None or window is not None) and test.speech and (test.heard or 0) > 0
            if at > when + WAITS:
                delay = None
            elif test(state, at) if isinstance(test, FORGOT) else test(state):
                delay = max(0, at - when)
            else:
                if done and test.says and at <= when + HALF:
                    for entry in happened(state):
                        if entry.get("ref") in test.says and entry.get("said") and not entry["said"].get("cut"):
                            alternatives.setdefault(test, max(0, at - when))
                            seen_asks[test].add(entry["ref"])
                if check_words and at <= when + HALF:
                    entries = (state.get("happened") or {}).get("entries")
                    if entries is not None:
                        links[test].update(test.said_links(entries))
                if check_last and at <= when + HALF and not last:
                    seen = test.in_last(state)
                    if seen is not None:
                        one[4] = seen
                        if silent and seen:
                            alternatives[test] = max(0, at - when)
                left.append(one)
                continue
            # Prefer a direct match in happened if it arrived in time. A truncated record stays unscored.
            fallback = alternatives.pop(test, None) if done else None
            matched_asks = seen_asks.pop(test, None) if done and test.says else None
            if fallback is not None and at > when + HALF:
                if window is not None and matched_asks:
                    window.by_decision[len(test.says), len(matched_asks)] += 1
                delay = fallback
                if credited is not None:
                    credited["wordless" if silent else "decision"] += 1
            out[kind].append(delay)
            if check_words:
                found = links.pop(test, None)
                if fallback is None and at > when + HALF:
                    label = "no sample" if found is None else ", ".join(sorted(found)) or "no link"
                    if speech is not None:
                        speech[test.what if test.what in ("talk", "say") else "other", label] += 1
                    if window is not None and label == "no link":
                        window.missed.append(test.ask)
            if done and misses is not None and fallback is None and at > when + HALF:
                heard = "absent" if test.heard is None else "zero" if test.heard == 0 else "positive"
                misses[test.kind, heard, last] += 1
        open_ = left
    return out


ALONG = ("how long", "the air")        # what goes on by itself: a stretch of ten minutes is an occasion


def occasions(kind, times):
    """How many occasions the cases of a kind come from (the PM's ruling, 8202193815: ten make a kind). A new one where none had come for a minute, as `lost_where.py` has it; of what goes on by itself, each ten minutes of the clock."""
    times = sorted(times)
    return len({at // 600_000 for at in times}) if kind in ALONG else sum(n == 0 or at - times[n - 1] > 60_000 for n, at in enumerate(times))


def stretches(looks):
    """{kind: when each stretch began} of the kinds that go by the faces in view, from [(when, (surely, at most))]."""
    out = {}
    for kinds, least in ((("who is here", "who has left"), 1), (("a full room",), 3)):
        began, since, last, over = [], None, None, True
        for at, (_, high) in looks:
            if since is not None:
                if at - last > 2_000:
                    since = at        # a hole: the minute begins anew
                over = over or at - since >= 60_000
            if high >= least:
                if over:
                    began.append(at)
                since, over = None, False
            elif since is None:
                since = at
            last = at
        out.update(dict.fromkeys(kinds, began))
    return out


def by_kind(scored):
    """`held` with each case under a key of its own, (kind, when, which), as `held` gives it by kind, and when each was."""
    found, times = collections.defaultdict(list), collections.defaultdict(list)
    for (what, when, _), got in scored.items():
        found[what].extend(got)
        times[what.split("|")[0]].extend([when] * len(got))
    return found, times


def show(name, found, times=None, began=None):
    never = collections.Counter({what.split("|")[1]: sum(one is None or one > HALF for one in got) for what, got in found.items() if "|" in what})
    joined = collections.defaultdict(list)
    for what, got in found.items():
        joined[what.split("|")[0]].extend(got)
    found = joined
    print(f"\n## {name}\n\n| kind | cases | occasions | within half a second | of 100 | the middle, ms | nine in ten, ms | not within {WAITS / 1000:.1f} s |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    all_, right_ = 0, 0
    by_cases = lambda kind: occasions(kind, times[kind])
    many = lambda kind: "–" if times is None else len({bisect.bisect_right(began[kind], at) for at in times[kind]}) if began and kind in began else by_cases(kind)
    for kind in KINDS:
        got = found.get(kind) or []
        right = sum(one is not None and one <= HALF for one in got)
        came = sorted(one for one in got if one is not None)
        all_, right_ = all_ + len(got), right_ + right
        middle = (f"{came[len(came) // 2]} | {came[min(len(came) - 1, len(came) * 9 // 10)]}" if came else "– | –") if kind != "how long" else "– | –"
        print(f"| {kind} | {len(got)} | {many(kind)} | {right} | {100 * right / len(got):.0f} | {middle} | {len(got) - len(came)} |" if got else f"| **{kind}** | **0** | – | – | – | – | – | – |")
    if sum(never.values()):
        print("\n| an act's end the world hadn't in time: kind, how it ended, whose, of what | |\n|---|---:|")
        print("\n".join(f"| {what} | {n} |" for what, n in never.most_common(12) if n))
    if began and times is not None and any(times[kind] for kind in began):
        print("\nOccasions if each change of the number parted them: " + ", ".join(f"{kind} {by_cases(kind)}" for kind in KINDS if kind in began and times[kind]))
    few = [kind for kind in KINDS if (many(kind) if times is not None else len(found.get(kind) or [])) < 10]
    under = [kind for kind in KINDS if (got := found.get(kind)) and sum(one is not None and one <= HALF for one in got) < 0.9 * len(got)]
    print(f"\n**{all_} cases on this lamp, {right_} right.** Under nine of ten: {', '.join(under) or 'none'}. Fewer than ten {'occasions' if times is not None else 'cases'}: {', '.join(few) or 'none'}.")


def show_misses(misses):
    if misses:
        print("\n| Completed acts missed at 500 ms | heard | exact in self.last | no match | no sample |")
        print("|---|---|---:|---:|---:|")
        for act, heard in sorted({(a, h) for a, h, _ in misses}):
            counts = " | ".join(str(misses[act, heard, state]) for state in (True, False, None))
            print(f"| {act} | {heard} | {counts} |")


def test():
    t, state = 1_767_000_000_000, {}
    said = collections.defaultdict(list)
    face = {"ymin": 0.1, "ymax": 0.5, "confidence": 0.9}
    count = lambda s: 0 if s < 20 else 1 if s < 40 else 4 if s < 60 else 0
    for n in range(0, 1_300):
        said["humans/faces/tracked"].append((t + n * 100, {"faces": [face] * count(n / 10)}))
    said["hearing/line"] = [(t + 30_000, {"line": "l-1", "words": "x", "final": True}), (t + 31_000, {"line": "l-2", "words": " ", "final": True})]
    said["call/verdict"] = [(t + 30_400, {"line": "l-1", "settled": True, "called": {"open": False}, "said_to": "person"})]
    said["act/progress"] = [(t + 33_000, {"id": "a-1", "status": "started"}), (t + 35_000, {"id": "a-1", "status": "done", "cause": "l-1"}), (t + 35_000, {"id": "a-1/2", "status": "done", "cause": "a-1"})]
    said["controls/touch"] = [(t + 50_000, {"enabled": True})]
    said["air/state"] = [(t + n * 5_000, {"co2_ppm": 600 + n // 6, "pm2_5": 7.0}) for n in range(26)]
    said["memory/forgot"] = [(t + 100_000, {})]
    late = {"faces": 200, "line": 100, "act": 900, "forget": 300}

    def world(n):
        at = n * 100
        entries = []
        if at >= 30_000 + late["line"] and at < 100_000 + late["forget"]:
            entries.append({"ref": "l-1", "at_us": 1, "heard": {"words": "x"}, **({"judged": {"open": False}, "said_to": "person"} if at >= 30_500 else {})})
        if at >= 35_000 + late["act"]:
            entries.append({"ref": "a-1", "at_us": 2, "went": {"outcome": "did"}})
        return {"people_in_view": count((at - late["faces"]) / 1000), "seen": {"face_ms_ago": max(0, at - 59_900)}, "touch": {"ms_ago": at - 50_000} if at >= 50_000 else None,
                "air": {"co2_ppm": 600 + at // 5_000 // 6, "pm2_5_ug_m3": 7.0}, "happened": {"entries": entries, "forgot_us": 100 if at >= 100_300 else 0}}
    todo = cases(said)
    kinds = collections.Counter(kind.split("|")[0] for kind, *_ in todo)
    assert kinds == {"who is here": 1, "a full room": 2, "what was said": 2, "what was done": 1, "the air": 4, "after a forget": 1, "how long": kinds["how long"]} and kinds["how long"] >= 1, kinds
    found = held(todo, [(t + n * 100, world(n)) for n in range(1_300)])
    assert found["who is here"] == [200] and found["a full room"] == [200, 200] and found["what was said"] == [100, 100] and found["what was done|None, done, by nobody named, of something"] == [900] and found["after a forget"] == [300], dict(found)
    assert found["the air"] == [0] * 4 and set(found["how long"]) == {0}, dict(found)
    late["faces"] = 9_000
    assert held(todo, [(t + n * 100, world(n)) for n in range(1_300)])["who is here"] == [None]
    assert held(todo, [(t + n * 100, world(n)) for n in range(250, 1_300)])["who is here"] == []        # not recorded then
    import contextlib
    import io
    with contextlib.redirect_stdout(io.StringIO()) as out:
        show("a test", found)
    assert "who has left** | **0**" in out.getvalue() and "| what was done | 1 | – | 0 | 0 | 900 | 900 | 0 |" in out.getvalue(), out.getvalue()
    # Ten cases of one talk are one occasion; each case keeps its result whether it has a key of its own or not.
    assert occasions("what was said", [t, t + 50_000, t + 110_000, t + 170_001, t + 500_000]) == 3 and occasions("the air", [t, t + 5_000, t + 600_000]) == 2 and occasions("what was said", []) == 0
    rows = [(t + n * 100, world(n)) for n in range(1_300)]
    alone, when = by_kind(held([((what, at, n), at, test) for n, (what, at, test) in enumerate(todo)], rows))
    assert {what: sorted(got, key=str) for what, got in alone.items()} == {what: sorted(got, key=str) for what, got in held(todo, rows).items()} and {kind: len(got) for kind, got in when.items()} == dict(kinds)
    with contextlib.redirect_stdout(io.StringIO()) as out:
        show("a test", alone, when)
    assert "| a full room | 2 | 1 | " in out.getvalue() and "Fewer than ten occasions: who is here" in out.getvalue(), out.getvalue()
    # Turned away for two seconds every 70 s for twenty minutes: nobody has left but once. Gone for 90 s each time, and a third one who comes and goes among two.
    def sat(count, seconds=1_200):
        looks = {"humans/faces/tracked": [(t + n * 250, {"faces": [face] * count(n / 4)}) for n in range(seconds * 4) if count(n / 4) is not None]}
        _, times = by_kind({(what, at, n): [0] for n, (what, at, _) in enumerate(cases(collections.defaultdict(list, looks)))})
        began = stretches([(at, faces(body)) for at, body in looks["humans/faces/tracked"]])
        with contextlib.redirect_stdout(io.StringIO()) as out:
            show("a test", {what: [0] * len(when) for what, when in times.items()}, times, began)
        return {line.split(" | ")[0][2:]: tuple(map(int, line.split(" | ")[1:3])) for line in out.getvalue().splitlines() if line.startswith("| ") and line.split(" | ")[0][2:] in KINDS[:3] and line.split(" | ")[1].isdigit()}
    assert sat(lambda s: s >= 5 and s % 70 >= 2) == {"who is here": (18, 1), "who has left": (17, 1)}
    assert sat(lambda s: s % 130 < 40)["who has left"] == (9, 9) and sat(lambda s: 0 if s < 5 else 2 if s % 70 < 2 else 3) == {"a full room": (35, 1)}
    assert sat(lambda s: 3 if s % 130 < 40 else 2)["a full room"] == (18, 10)
    # Learn's, 30 December: a face for 8 s, two seconds of an empty room and then no look for 70 s; the same with the empty room seen; two of three for just a minute, and for a little less; an empty room with a hole in it, that is no minute on either
    # side, and one that had been a whole minute before the hole.
    left = lambda count, seconds=800: sat(count, seconds)["who has left"]
    assert left(lambda s: None if s % 80 >= 10 else s % 80 < 8) == (10, 1) and left(lambda s: s % 80 < 8) == (10, 10)
    assert sat(lambda s: 3 if s % 80 < 20 else 2, 800)["a full room"][1] == 10 and sat(lambda s: 3 if s % 79.75 < 20 else 2, 800)["a full room"][1] == 1
    hole = lambda first, second: lambda s: None if 10 + first <= s < 80 + first else s < 10 or 80 + first + second <= s < 100 + first + second
    assert left(hole(31, 31), 300)[1] == 1 and left(hole(59, 59), 300)[1] == 1 and left(hole(61, 5), 300)[1] == 2 == left(hole(5, 61), 300)[1]
    slow = [(t + n * 600, (int(n < 9 or 120 < n < 130),) * 2) for n in range(200)]
    assert len(stretches(slow)["who has left"]) == 2, "an empty room is looked at every 0.6 s"
    # Learn's, 29 December: a forget nobody carried out; a line that has only its id; dust of 0.0; two looks and then none; an answer that comes after a hole.
    old = {"happened": {"forgot_us": 5, "entries": [{"ref": "l-1", "at_us": 9, "heard": {"words": "x"}}]}}
    ten = [(t + n * 100, old) for n in range(50)]
    one_case = lambda topic, body, rows: dict(held(cases(collections.defaultdict(list, {topic: [(t + 1_000, body)]})), rows))
    assert one_case("memory/forgot", {}, ten) == {"after a forget": [None]} == one_case("memory/forgot_one", {"forgot": "x"}, ten)
    new = {"happened": {"forgot_us": 50, "entries": []}}
    assert one_case("memory/forgot", {"person": "p-1"}, ten[:13] + [(at, new) for at, _ in ten[13:]]) == {"after a forget": [300]}
    assert one_case("memory/forgot", {}, [(at, {"happened": {"entries": []}}) for at, _ in ten]) == {}

    def after_mark(topic, entry):
        state = {"happened": {"forgot_us": 50, "entries": [entry]}}
        return one_case(topic, {}, ten[:10] + [(at, state) for at, _ in ten[10:]])["after a forget"]

    for topic in ("memory/forgot", "memory/forgot_one"):
        for when in (49, 50, 51):
            expected = [None] if when <= 50 else [0]
            assert after_mark(topic, dict(at_us=when, heard=dict(words="x"))) == expected
            assert after_mark(topic, dict(at_us=60, since_us=when, said=dict(text="x"))) == expected
        assert after_mark(topic, dict(at_us=30, said=dict(text=""))) == [0]
        assert after_mark(topic, dict(at_us=30, heard=dict(words_unknown=True))) == [0]

    def touch_age(touch, pet, age):
        inputs = collections.defaultdict(list, {
            "humans/faces/tracked": [(59_000, {}), (61_000, {})],
            "controls/touch": touch, "controls/pet": pet})
        return held(cases(inputs), [(60_000, {"touch": {"ms_ago": age}})])["how long"]

    tap = [(52_000, dict(enabled=True))]
    active = dict(enabled=True, resting=False, ended=False)
    pat = [(56_000, active)]
    assert "controls/pet" in TOPICS
    assert touch_age([], pat, 4_000) == touch_age(tap, pat, 4_000) == [0]
    assert touch_age(tap, pat, 8_000) == [None]
    assert touch_age(tap + [(58_000, dict(enabled=True))], pat, 2_000) == [0]
    disabled = [(56_000, dict(enabled=False))]
    assert touch_age(disabled, [], 4_000) == []
    assert touch_age(tap + disabled, [], 8_000) == [0]
    assert touch_age(tap + disabled, [], 4_000) == [None]
    for change in (dict(enabled=False), dict(resting=True), dict(ended=True, resting=True)):
        assert touch_age(tap, [(56_000, dict(active, **change))], 8_000) == [0]
    line = {"line": "l-9", "words": "x", "final": True}
    only_id = lambda **heard: [(at, {"happened": {"entries": [{"ref": "l-9", "heard": heard}]}}) for at, _ in ten]
    assert one_case("hearing/line", line, only_id(words_unknown=True)) == {"what was said": [None]} and one_case("hearing/line", line, only_id(care=True)) == {"what was said": [0]} == one_case("hearing/line", line, only_id(words="x"))
    piece = {"act/turns": [(t, {"id": "a-7", "kind": "act", "turn": "given"})], "act/progress": [(t + 9, {"id": "a-7-1", "cause": "a-7", "kind": "light", "status": "done"})]}
    assert cases(collections.defaultdict(list, piece)) == []
    piece["act/turns"][0][1]["kind"] = "move"
    assert len(cases(collections.defaultdict(list, piece))) == 1
    alone = {"act/progress": [(t, {"id": "m-1", "kind": "move", "what": "move." + REST[0], "status": "done"}), (t, {"id": "m-2", "kind": "move", "what": "move." + REST[0], "status": "failed"}), (t, {"id": "m-3", "kind": "move", "what": "move.x", "status": "done"}), (t, {"id": "m-4", "cause": "l-1", "kind": "move", "what": "move.x", "status": "done"})]}
    assert len(cases(collections.defaultdict(list, alone))) == 3 and [at_rest(body) for _, body in alone["act/progress"]] == [True, False, False, False]
    spoke = lambda entry, **more: dict(held(cases(collections.defaultdict(list, {"act/progress": [(t + 1_000, {"id": "d-1", "kind": "speech", "status": "done", "cause": "l-1", **more})]})), [(at, {"happened": {"entries": [entry]}}) for at, _ in ten]))
    assert [list(got.values()) for got in (spoke({"ref": "d-1", "said": {"text": "x"}}), spoke({"ref": "d-1-s1", "said": {"text": "x", "answers": "l-1"}}), spoke({"ref": "d-1-s1", "said": {"text": "x", "answers": "l-2"}}), spoke({"ref": "d-1", "said": {"text": "x"}}, status="failed"))] == [[[0]], [[0]], [[None]], [[None]]]
    assert [list(got.values()) for got in (spoke({"ref": "d-1", "said": {"text": "x", "cut": True}}), spoke({"ref": "d-1-s1", "said": {"text": "x", "cut": True, "answers": "l-1"}}))] == [[[None]], [[None]]]        # told as cut, and it was said whole
    ended_so = lambda entry, **more: [*spoke({"ref": "d-1", **entry}, status="stopped", **more).values()]
    assert [ended_so({"said": {"text": "x"}}, heard=4), ended_so({"said": {"text": "x", "cut": True}}, heard=4), ended_so({}, heard=0), ended_so({"went": {"outcome": "cut"}}, heard=0)] == [[[None]], [[0]], [[None]], [[0]]]
    for name, began, said_so, right in [(REST[0], False, "dropped", [[0]]), (REST[0], False, "cut", [[None]]), (REST[0], True, "cut", []), ("nod", None, "cut", [[0]]), ("nod", None, "dropped", [[None]]), ("nod", False, "dropped", [[0]]), ("nod", False, "cut", [[None]])]:
        got = ended_so({"went": {"outcome": said_so}}, kind="move", what="move." + name, cause=None, **({} if began is None else {"began": began}))
        assert got == right, (name, began, said_so, got)
    partial = {"hearing/line": [(t + 900, {"line": "l-9", "words": "y"}), (t + 1_000, line)]}
    assert dict(held(cases(collections.defaultdict(list, partial)), only_id(words="y"))) == {"what was said": [None]}
    unsure = {"ymin": 0.1, "ymax": 0.15, "confidence": 0.5}
    age = {"humans/faces/tracked": [(t + n * 250, {"faces": [face] if n == 80 else [unsure] if n == 200 else []}) for n in range(245)]}
    told = lambda was: dict(held(cases(collections.defaultdict(list, age)), [(t + n * 100, {"seen": {"face_ms_ago": n * 100 - was}}) for n in range(590, 615)]))
    at_60 = {kind for kind, *_ in cases(collections.defaultdict(list, age))}
    assert "how long" in at_60 and told(20_000)["how long"] == [0] == told(50_000)["how long"] and told(35_000)["how long"] == [None], (at_60, told(20_000), told(35_000))
    air = {"air/state": [(t, {"co2_ppm": 600, "pm2_5": 1.0}), (t + 1_000, {"co2_ppm": 610, "pm2_5": 0.0})]}
    assert dict(held(cases(collections.defaultdict(list, air)), [(at, {"air": {"co2_ppm": 610, "pm2_5_ug_m3": 0.0}}) for at, _ in ten])) == {"the air": [0]}
    two = {"humans/faces/tracked": [(t, {"faces": []}), (t + 1_000, {"faces": [face]}), (t + 1_100, {"faces": [face]}), (t + 6_500, {"faces": []})]}
    assert cases(collections.defaultdict(list, two)) == []
    assert one_case("hearing/line", line, [(t + 1_000, {}), (t + 9_000, only_id(words="x")[0][1])]) == {"what was said": [None]}
    # A timer that rang alone has an exact end in self.last but no words in happened.
    ring = {"id": "d-1", "cause": "l-1", "kind": "speech", "what": "talk", "status": "done", "heard": 0}
    last = {"ask": "d-1", "cause": "l-1", "act": "talk", "outcome": "did", "heard": 0}
    words = {"happened": {"entries": [{"ref": "d-1", "said": {"text": "x"}}]}}

    def split(at, sample, end=ring, then=None):
        todo = cases(collections.defaultdict(list, {"act/progress": [(t, end)]}))
        states = [(t, {}), (t + at, {"self": {"last": [sample]}}), (t + 600, then or {}), (t + WAITS + 1, {})]
        misses = collections.Counter()
        assert held(todo, states, misses) == held(todo, states)
        return misses

    assert not split(HALF, last)
    assert split(HALF + 1, last) == {("speech", "zero", None): 1}
    for different in ({"ask": "d-2"}, {"act": "say"}, {"cause": None}, {"outcome": "cut"}, {"heard": None}):
        assert split(4, {**last, **different}) == {("speech", "zero", False): 1}
    for count, label in [(None, "absent"), (3, "positive")]:
        assert split(4, dict(last, heard=count), dict(ring, heard=count), words) == {("speech", label, True): 1}
    assert not split(4, last, dict(ring, status="failed"))
    # Already counted in happened, repeated snapshots, both edges of the window and a truncated record.
    def scored(delta, direct=None, end=ring, sample=last, complete=True):
        todo = cases(collections.defaultdict(list, {"act/progress": [(t, end), (t + 1, end)]}))
        rows = [(t, {}), (t + delta, {"self": {"last": [sample]}})]
        rows.append((t + delta + 1, rows[-1][1]))
        if direct is not None:
            rows.append((t + direct, words))
        if complete:
            rows.append((t + WAITS + 1, {}))
        rows.sort(key=lambda row: row[0])
        credited = collections.Counter()
        got = held(todo, rows, credited=credited)
        assert got == held(todo, rows)
        return [ms for times in got.values() for ms in times], credited["wordless"]

    assert scored(-BEFORE - 2) == scored(HALF + 1) == ([None], 0)
    assert scored(-BEFORE - 1) == ([0], 1)  # second snapshot just in time
    assert scored(-BEFORE) == scored(0) == ([0], 1)
    assert scored(HALF, HALF + 1) == ([HALF], 1)
    assert scored(5, HALF) == ([HALF], 0) and scored(5, 2) == ([2], 0)
    assert scored(5, complete=False) == ([], 0)
    for change in ({"status": "failed"}, {"kind": "move"}, {"heard": False}, {"heard": None}, {"heard": 2}):
        sample = dict(last, heard=change.get("heard", 0), outcome=went(dict(ring, **change)))
        assert scored(5, end=dict(ring, **change), sample=sample) == ([None], 0)
    assert scored(5, end=dict(ring, what=None), sample=dict(last, act=None)) == ([None], 0)
    assert scored(5, sample=dict(last, heard=False)) == ([None], 0)
    # A repeated snapshot is one end. An answer to the same line may be another ask.
    def observed(entries, delay=HALF, heard=3):
        progress = [(t, dict(ring, heard=heard)), (t, dict(ring, id="part", status="started", cause="d-1"))]
        todo = cases(collections.defaultdict(list, {"act/progress": progress}))
        state = {"happened": {"entries": entries}}
        states = [(t, {}), (t + delay, state), (t + delay, state), (t + WAITS + 1, {})]
        speech = collections.Counter()
        assert held(todo, states, speech=speech) == held(todo, states)
        return speech

    cut = {"ref": "d-1", "said": {"cut": True, "answers": "l-1"}}
    assert observed([cut]) == {("talk", "answer cut, ask cut"): 1}
    assert observed([dict(cut, ref="other")]) == {("talk", "answer cut"): 1}
    assert observed([dict(cut, ref="part")]) == {("talk", "answer cut, part cut"): 1}
    assert observed([dict(cut, ref="other", said={"cut": True, "answers": "l-2"})]) == {("talk", "no link"): 1}
    assert observed([cut], HALF + 1) == {("talk", "no sample"): 1}
    assert not observed([cut], heard=0) and not observed([cut], heard=None)
    assert not observed([cut, {"ref": "d-1", "said": {"text": "x"}}])
    # A talk can be told under either of the voice asks its decision names.
    def linked(delta, *, decision=None, progress=None, ref="voice-2", cut=False, direct=False, sent=-1_000, other=None, coverage=None):
        end = {**ring, "heard": 3, **(progress or {})}
        link = {"cause": "moment", "cause_id": end["id"], "said": True, "says": ["voice-1", "voice-2"], **(decision or {})}
        said = collections.defaultdict(list, {"act/progress": [(t, end)], "mind/decision": [(t + sent, link)] * 2})
        todo = cases(said)
        entry = {"ref": ref, "said": {"text": "x", "cut": cut}}
        state = {"happened": {"entries": [entry]}}
        rows = [(t, {}), (t + delta, state), (t + delta, state), (t + WAITS + 1, {})]
        if other is not None:
            after, interrupted = other
            rows.append((t + after, {"happened": {"entries": [{"ref": "voice-1", "said": {"text": "y", "cut": interrupted}}]}}))
        if direct:
            rows.append((t + HALF, words))
        rows.sort(key=lambda pair: pair[0])
        credit, misses, links = collections.Counter(), collections.Counter(), collections.Counter()
        window = SpeechWindow(todo, said["act/progress"])
        got = held(todo, rows, misses, links, credited=credit, window=window)
        assert got == held(todo, rows)
        assert sum(window.by_decision.values()) == credit["decision"]
        if coverage is not None:
            assert window.by_decision == {coverage: 1}
        if credit:
            assert not (misses or links or window.missed)
        return [ms for times in got.values() for ms in times], credit["decision"]

    assert linked(10, other=(HALF, False), coverage=(2, 2)) == ([10], 1)
    assert linked(10, other=(HALF + 1, False), coverage=(2, 1)) == ([10], 1)
    assert linked(10, other=(20, True), coverage=(2, 1)) == ([10], 1)
    assert linked(10, decision={"says": ["voice-2"] * 2}, coverage=(1, 1)) == ([10], 1)
    assert linked(-BEFORE) == ([0], 1) and linked(HALF) == ([HALF], 1)
    assert linked(-BEFORE - 1) == linked(HALF + 1) == ([None], 0)
    assert linked(1, ref="voice-1") == ([1], 1) and linked(1, direct=True) == ([HALF], 0)
    assert linked(1, ref="other") == linked(1, cut=True) == linked(1, sent=HALF + 1) == ([None], 0)
    for change in ({"cause_id": "other"}, {"cause": "line"}, {"said": False}, {"says": []}, {"says": "voice-2"}):
        assert linked(5, decision=change) == ([None], 0)
    for change in ({"status": "failed"}, {"heard": None}, {"heard": 0}, {"kind": "move"}, {"what": "say"}):
        assert linked(5, progress=change) == ([None], 0)
    # The no-link table follows the same ask beyond the scoring window, even when a different reply is present.
    def history(length, offset=None, *, gap=None, until=10_000, ref="d-1", heard=3):
        end = dict(ring, heard=heard)
        progress = [(t, end)]
        if length is not None:
            progress.insert(0, (t - length, dict(end, status="started")))
        todo = cases(collections.defaultdict(list, {"act/progress": progress}))
        rows = [(t + ms, {"happened": {"entries": []}}) for ms in range(-61_000, until + 1, HALF) if ms != gap]
        if offset is not None:
            row = (t + offset, {"happened": {"entries": [{"ref": ref, "said": {"text": "x"}}]}})
            rows.extend([row, row])
            rows.sort(key=lambda pair: pair[0])
        window = SpeechWindow(todo, progress)
        links = collections.Counter()
        assert held(todo, iter(rows), speech=links, window=window) == held(todo, rows)
        assert sum(window.counts().values()) == links["talk", "no link"]
        return window.counts()

    assert history(60_000, -60_000) == {("60 s or more", "while speaking", 0): 1}
    assert history(59_999, -60_000) == history(1_000, -800, ref="other") == {("under 60 s", "never through 10 s", 0): 1}
    assert not history(5_000, HALF) and not history(5_000, 1_000, heard=0)
    for delay in (HALF + 1, 10_000):
        assert history(5_000, delay) == {("under 60 s", "after end", delay): 1}
    assert history(5_000, 10_001) == {("under 60 s", "never through 10 s", 0): 1}
    assert history(None) == {("unknown", "incomplete record", 0): 1}
    assert history(5_000, gap=3_000) == history(5_000, until=9_999) == {("under 60 s", "incomplete record", 0): 1}
    # Reference changes after the minute. An event in the final 50 ms may still be on its way.
    for way in (("seen", "face_ms_ago"), ("touch", "ms_ago")):
        def sample(gap, told):
            times = [t + 20_000, t + 60_090 - gap]
            todo = [("how long", t + 60_000, AGE(times, times, t + 60_000, *way))]
            first = {way[0]: {way[1]: told}}
            ages = collections.Counter()
            got = held(todo, [(t + 60_090, first), (t + 60_110, {way[0]: {way[1]: 80}})], ages=ages)
            return got["how long"], dict(ages)

        assert sample(60, 60) == ([0], {(way[0], True, False, "current"): 1})
        assert sample(51, 40_090) == ([None], {(way[0], True, True, "miss"): 1})
        assert sample(50, 40_090) == ([0], {(way[0], True, True, "in transit only"): 1})
        assert sample(50, 50)[0] == [0] and sample(50, 10_000)[0] == [None]
        assert sample(-1, 0)[0] == [None] and sample(-1, 40_090)[0] == [0]
    print("ok")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("bus", nargs="?", type=pathlib.Path)
    ask.add_argument("--day", default="2026-12-29")
    ask.add_argument("--from", dest="since", default="00:00")
    ask.add_argument("--to", dest="until", default="23:59")
    ask.add_argument("--test", action="store_true")
    asked = ask.parse_args()
    if asked.test or not asked.bus:
        return test()
    at = lambda clock: int(datetime.datetime.fromisoformat(f"{asked.day}T{clock}:00").replace(tzinfo=page_lines.ZONE).timestamp() * 1000)
    since, until = at(asked.since), at(asked.until)
    said = collections.defaultdict(list)
    for topic, when, body in read([asked.bus], since, until, TOPICS):
        said[topic].append((when, body))
    for rows in said.values():
        rows.sort(key=lambda one: one[0])
    todo = cases(said)
    print("Moves at rest, which the world keeps no end of, left out of \"what was done\":", len({body.get("id") for _, body in said["act/progress"] if at_rest(body)}))
    if not todo:
        sys.exit("no case in that time")
    misses, speech, ages = collections.Counter(), collections.Counter(), collections.Counter()
    states = ((when, body) for _, when, body in read([asked.bus], since, until, (WORLD,)))
    credited = collections.Counter()
    window = SpeechWindow(todo, said["act/progress"])
    show(f"{asked.day}, {asked.since} to {asked.until}", *by_kind(held([((what, when, n), when, test) for n, (what, when, test) in enumerate(todo)], states, misses, speech, ages, credited, window)), stretches([(at, faces(body)) for at, body in said["humans/faces/tracked"]]))
    print("\nWordless speech ends confirmed only by self.last within 500 ms, already included in what was done:", credited["wordless"])
    print("Talk ends confirmed only by mind/decision and an uncut said within 500 ms, already included in what was done:", credited["decision"])
    show_misses(misses)
    if speech:
        print("\n| Completed speech missed at 500 ms, heard positive | said in happened | ends |")
        print("|---|---|---:|")
        for (act, links), count in sorted(speech.items()):
            print(f"| {act} | {links} | {count} |")
    window.show()
    if ages:
        print("\n| Age | Input since minute | Matched at minute | Matches at state | Only with 50 ms allowance | Miss |")
        print("|---|---|---|---:|---:|---:|")
        for field, changed, old in sorted({key[:3] for key in ages}):
            counts = [ages[field, changed, old, how] for how in ("current", "in transit only", "miss")]
            print(f"| {field} | {'yes' if changed else 'no'} | {'yes' if old else 'no'} | " + " | ".join(map(str, counts)) + " |")


if __name__ == "__main__":
    main()
