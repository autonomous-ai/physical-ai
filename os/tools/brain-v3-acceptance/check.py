#!/usr/bin/env python3
"""Brain v3, the first loop's acceptance: checks one scene's bus recording.

Reads a `pai-bus record-all` file (one JSON object per line) and says, for one
of the scenes in docs/brain-v3-acceptance.md, whether what must be on the
bus afterwards is there. Every check prints PASS, FAIL or WARN with the line
numbers (`n`) it rests on; any FAIL makes the exit status 1.

    check.py SCENE RECORDING [--asked model.asked.jsonl] [--line TEXT] [--stand standing] [--speed 10]

SCENE is one of `SCENES`.
Times are the bus header's `at_us` (the scene's clock); `recv_us` when a
header has none. Shapes are the contract's (docs/brain-v3-contract.md).
`--speed` is the one the scene was played at (`pai-sim scene --speed`): a
bound the contract gives in real time is that many times longer on the
scene's clock.
"""
import argparse
import base64
import bisect
import datetime
import glob
import importlib.util
import json
import math
from collections import Counter
import os
import re
import struct
import sys
import zlib

sys.path[:0] = [os.path.dirname(os.path.abspath(__file__)), os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")]
import act_ends  # noqa: E402
import come_and_go  # noqa: E402

SCENES = ("line", "posture", "reminder", "reminder-stalled",
          "task", "task-write", "task-plan", "task-stop", "task-stop-late", "task-two", "task-waits", "task-waits-stopped", "task-waits-next", "task-both",
          "task-fails", "task-long", "task-long-talk", "task-long-cut", "task-long-company",
          "thought-step", "thought-hey", "thought-cancel", "thought-busy", "thought-nonstop", "thought-summary", "thought-talk",
          "thought-laugh", "thought-note", "thought-pale", "thought-welcome",
          "first-arrival", "first-arrival-awake", "first-look", "first-hey", "first-stop", "first-unnamed", "first-two-talking", "first-faced", "first-rest",
          "sleep-afternoon", "sleep-night", "sleep-wakes", "sleep-muted", "told-to-sleep", "slide-sleeps", "slide-waits", "sleeps-and-rings", "story-due", "story-talked-into", "asleep-called-off", "slide-job", "slide-look", "act-rank", "first-pause", "thought-mood", "first-stop-word")
# The skill the question picks in `thought-welcome`: matched by its name exactly.
PICKED_SKILL = "posture"
PICK_ANSWERED = "thanks, i will"
# Later scenes, apart from the list above so that two PRs that each add one don't conflict there.
SCENES += ("thought-said", "thought-knock", "thought-curious", "thought-reply", "thought-reply-over",
           "thought-v1-moves", "thought-saw", "thought-feelings", "thought-feeling-acts", "thought-skill", "thought-skill-asked", "thought-skill-twice", "thought-tools",
           "alone-awake", "act-turns", "first-joke", "thought-look-stays", "thought-lets-go", "thought-finds-thing", "thought-learned",
           "thought-looks-alone", "seam-one-giver", "seam-asks-end", "seam-answer-waits", "seam-stop-waits", "seam-sight-age", "seam-nobody-told", "seam-record", "seam-forget", "seam-same-ask", "seam-wish-left", "model-gone", "setting-not-kept", "power-gone", "made-timers", "made-stories", "made-mutes", "made-updates", "made-settings", "made-settings-more", "made-wishes", "made-new-lamp", "made-stops", "made-forgets", "made-reminders", "made-forgets-more",
           "made-timers-restarted", "made-timers-steps", "made-forgets-restarted", "made-forgets-nothing", "made-gate", "made-arrivals",
           "seam-need-focus", "seam-looks-line", "idle-sitting", "night-rest", "idle-feeling", "idle-shift", "repeat-focus", "repeat-quiet", "repeat-long", "mind-arrives", "mind-bang", "mind-both-know", "mind-quiet-talk", "seam-one-judge", "seam-stand-fold", "seam-offer-yes", "seam-asked-stop",
           "living-heard", "cut-then-go-on", "skill-dance", "skill-dance-stop", "skill-dance-mind-gone", "skill-start", "skill-start-stop", "skill-look", "act-dance", "act-dance-called", "act-dance-stop", "act-dance-wait", "go-on-after-wait", "act-nod-called", "act-asks-doing", "act-two-marks", "answer-noise", "act-added",
           "first-hold-silent", "first-hold-wait", "first-hold-stop", "first-hold-new-wish",
           "split-hey", "split-reply", "split-unnamed", "split-room", "split-long", "split-two", "split-stop",
           "split-conversation", "new-lamp", "new-lamp-restarted", "settings")
SCENES += ("reminder-asked", "asked-at-a-pause", "need-as-it-rings", "need-and-a-call", "asked-while-writing", "light-at-its-lowest")
SCENES += ("made-asleep", "made-timers-whole", "made-timers-prompt", "made-timers-pairs")
SCENES += ("yours-later", "made-promises")
SCENES += ("act-sounds", "act-sounds-talk", "act-sounds-stop")
SCENES += ("see-says", "see-unwatched")
SCENES += ("first-minute", "first-minute-there")
SCENES += ("come-and-go", "seam-mind-anew", "come-back", "come-back-off", "come-back-told", "once-back", "once-music", "once-away", "once-thing", "made-returns", "photo-question", "photo-cut", "photo-other-yes", "who-set-up", "skill-yes")
SCENES += ("memory-put-right", "words-of-harm", "forget-everything", "unplug-asks")
SCENES += ("asked-from-then-on",)
SCENES += ("glances", "glances-between", "glances-quiet", "glances-while-talking", "glances-again", "glances-after-talk")
SCENES += ("forget-everything-anew", "forget-everything-meanwhile", "asked-from-then-on-anew")
SCENES += ("known-next-morning",)
SCENES += ("thought-hello-waits",)
SCENES += ("thought-acts-first", "thought-theirs-first")
SCENES += ("made-touches", "made-slide", "made-company", "made-beside")
SCENES += ("hand-dance", "hand-own-move")
SCENES += ("made-airs", "made-skills", "made-skill-lines", "made-moments", "made-room", "made-room-night")
SCENES += ("thought-gave-way", "thought-waited", "seam-tap-stop")
SCENES += ("warning-talked-into",)
SCENES += ("talk-no-world", "talk-with-world")
SCENES += ("thought-no-room", "thought-wish-stands", "thought-wish-told")
SCENES += ("door-hand", "door-pat", "door-still", "door-said", "door-kept", "door-phone", "door-hour", "door-anew", "door-cut", "door-nod")
SCENES += ("due-no-model", "rings-on-the-phone", "news-on-the-phone", "held-at-the-last", "made-unnamed")
SCENES += ("skill-light-scenes", "skill-point-light", "skill-light-out")
SCENES += ("made-one-gone", "made-world-anew", "made-world-gap")
SCENES += ("two-one-goes", "two-both-lost", "two-talk-one-calls", "two-first-goes", "two-second-calls")
# Scenes whose checks are written but whose scene word the virtual lamp lacks yet. Checked here (check-test reads them),
# not played: run-scene has no row for them until the word lands.
WAITING = (# The speech split's rows that need `touch`, `type` and `stt … down`, which come with Builder 2b's PRs.
           "split-tap", "split-typed", "split-deepgram-down", "split-parakeet-down",
           # Sleep is parked (PM 18:56 ruling 4; #12714): these three wait until it's back.
           "sleep-body", "sleep-folded", "sleep-wake-name")
# The contract's own topics: none may carry a person's words, but `hearing/line`'s `words` (contracts 0.42 and 0.158).
CONTRACT_TOPICS = (
    "body/posture", "robot/outcome", "hearing/turn", "hearing/line",
    "skills/impulses", "mood/impulses", "policy/decisions", "mind/decision", "mind/state", "world/state",
    "world/events", "gate/senses", "gate/hold", "world/doing", "memory/ahead",
)
# The stream (the Dec 22 design, contract 0.33, `pai_msgs::ThoughtStep`): `pai-thought` writes one `thought/step`
# a step, `{id, at_us, cause: change|clock, cause_id, answers{nine}, actions[{kind, what, answers?, args}]}`. pai-choice asks
# each actor with the ask `<step>-<n>` and the cause `<step>` (piece 3), and the actors say `robot/outcome` as always.
STEP_TOPIC = "thought/step"
STEP_ANSWERS = ("seeing", "listening", "people", "mood", "awareness", "thought", "habits", "selection", "learning")
STEP_KINDS = ("act", "body", "light", "skill", "talk", "task", "note", "intention", "timer", "search")
ACTORS = {"body": "body", "light": "light"}
# A change is stepped on at once: the step that answers it comes within this of the change, on real time (`--speed`
# times longer on a played scene's clock): the stand-in's record plus the step's own work.
STEP_AFTER_CHANGE_US = 3_000_000
# An actor's outcome for a step's act comes within this of the step, on real time.
ACT_AFTER_STEP_US = 3_000_000
# pai-choice's light claim (#12370 `run.rs`, `HOLDS_US`): its ask ends, with its one outcome, when this lapses.
LIGHT_HOLDS_US = 10_000_000
# The first minute (the product owner's bar, 23 Dec): the body answers first.
BODY_FIRST_US = 1_000_000  # arrival: the light, then the head, each begun within 1 s; a look: the light within 1 s
STOP_WITHIN_US = 1_000_000  # "stop": the voice stops within 1 s
UNANSWERED_FOR_US = 10_000_000  # a line with no name: nothing said for 10 s after it
QUIET_FOR_US = 120_000_000  # two minutes of silence
REST_SHOWN_US = 30_000_000  # and the last 30 s of them with no act
ANSWER_MS = 3000  # decision 7: never past three seconds
# Where an `own` impulse may stand.
OWN_TOPICS = ("mood/impulses", "skills/impulses")
# When the choice gives a go (contract 0.10, "When the choice gives a go"): the
# openings each kind of impulse may go at, and how long something owed waits
# over others' talk (`busy`) before it goes anyway, counted from its `since_us`.
GO_AT = {
    "moment": ("arrived", "settled"),
    "owed": ("away", "arrived", "settled", "paused"),
    "own": ("arrived", "settled"),
}
OWED_WAITS_AT_MOST_US = 120_000_000
# The head's aim (`body/gaze_command`, docs/attention-focus.md, "Aiming the head"): pai-attention says one after
# each look of the eyes, within this of real time (`--speed` times this on a played scene's clock); the eyes' own
# aim took a face this near (its height a share of the picture's); a skill's look is the topic's other writer; and an
# aim's sight is the focused face's box to this.
AIM_WITHIN_US = 200_000
# How often `world/state` is said at the least. A look at nobody after a look at nobody is no word of its own there, so
# pai-attention, which looks by it alone, aims at nobody again only with the next word.
WORLD_SAID_US = 1_000_000
THING_FRESH_US = 1_500_000   # `pai-body`'s `FRESH_US`: how long the head stays at a thing with no other aim
NEAR = 0.15
AIM_WRITERS = ("attention", "skills")
AIM_CLOSE = 0.01
# The focus is said at most every 100 ms (pai-attention's least gap), so an aim may name a face a focus says
# up to that much later: real time, as the aim's bound (`--speed` times this on a played scene's clock).
FOCUS_LAG_US = 100_000
# The scene's clock moves a look's step at a time (`pai-sim`'s `LOOK_EVERY`), so a part's least gap measured on it ends
# only with the next step: a bound on the scene's clock shorter than a step is a step. That clock is the header's
# `clock` `pai-sim-scene` (`sim/src/scene.rs` `BOOT_ID`); a recording on a real clock has no steps.
STEP_US = 200_000
SCENE_CLOCK = "pai-sim-scene"
# A person's stop is asked on `act/request` by `pai-gate` (contract 0.151). It takes no turn and has no outcome, so it is
# sorted out as it is read, under a name of its own: `{id, by, at_us, said_us}`.
STOPS = "act/request: stop"


class Message:
    def __init__(self, n, at_us, topic, payload, gap, clock, source=None, seq=None, boot=None, recv_us=None, unix_ms=None, expires_ms=None):
        self.n, self.at_us, self.topic, self.payload, self.gap, self.clock = n, at_us, topic, payload, gap, clock
        # When the recorder took it, on the host's clock: the one clock every message shares, scene or not.
        self.recv_us = recv_us or at_us
        # The wall clock of who said it: a scene's own hour, or the computer's for the body.
        self.unix_ms = unix_ms
        # The publisher's own count of what it said (`seq`), under its `boot`: a number skipped was said and isn't here.
        self.source, self.seq, self.boot = source, seq, boot
        # How long it's good for, by who said it: the bus gives it to nobody who comes to read it later.
        self.expires_ms = expires_ms


def a_stop(topic, payload):
    """The person's stop an `act/request` asks, else None."""
    action = payload.get("action") if topic == "act/request" and isinstance(payload, dict) else None
    if not isinstance(action, dict) or action.get("kind") != "stop":
        return None
    return {"id": payload.get("id"), "by": action.get("what"), "at_us": payload.get("at_us"), "said_us": payload.get("said_us")}


def read(path):
    messages = []
    with open(path, encoding="utf-8") as lines:
        for raw in lines:
            whole, raw = raw.endswith("\n"), raw.strip()
            if not raw:
                continue
            try:
                row = json.loads(raw)
            except ValueError:
                if whole:
                    raise
                break  # the recorder was stopped while it wrote its last line
            header = row.get("header")
            if header is None or "payload_b64" not in row:
                continue  # the recording's head, declarations, notices, skipped media
            try:
                payload = json.loads(base64.b64decode(row["payload_b64"]))
            except (ValueError, UnicodeDecodeError):
                continue
            at = header.get("at_us") or row.get("recv_us") or 0
            topic, stop = header.get("topic"), a_stop(header.get("topic"), payload)
            if stop is not None:
                topic, payload = STOPS, stop
            messages.append(Message(row.get("n"), at, topic, payload, row.get("gap", 0), header.get("clock"),
                                    header.get("source"), header.get("seq"), header.get("boot"), row.get("recv_us"),
                                    header.get("at_unix_ms"), header.get("expires_ms")))
    # An end told on `act/progress` alone (contract 0.336) stands where the checks look for it.
    for place, end in act_ends.ends_beside([(m.topic, m.payload) for m in messages]):
        m = messages[place]
        messages.append(Message(m.n, m.at_us, act_ends.ENDS, end, m.gap, m.clock, m.source, m.seq, m.boot, m.recv_us, m.unix_ms, m.expires_ms))
    messages.sort(key=lambda m: (m.at_us, m.n or 0))
    return messages


class Report:
    def __init__(self):
        self.failed = False
        self.said = 0   # lines printed

    def say(self, verdict, name, detail):
        if verdict == "FAIL":
            self.failed = True
        self.said += 1
        print(f"{verdict} {name}: {detail}")

    def check(self, ok, name, detail):
        self.say("PASS" if ok else "FAIL", name, detail)
        return ok


# The recording's messages by topic, made once (a scene's recording holds half a million): by `id` of the list, the
# list itself (so that id stays its own while kept), its length when sorted out, and its topics.
_TOPICS = {}


class Times:
    """One topic's messages, in the recording's order, and their times when those are in order (else None): a time's
    place is then found by bisection, with the same answer as reading them all."""

    def __init__(self, found):
        self.found = found
        times = [m.at_us for m in found]
        self.times = times if all(a <= b for a, b in zip(times, times[1:])) else None

    def at_or_before(self, at_us):
        """How many of them are at `at_us` or before, when in order."""
        return bisect.bisect_right(self.times, at_us)


def topic_times(messages, topic):
    """`topic`'s messages in `messages`, kept: never changed by a caller (`on` gives a copy)."""
    kept = _TOPICS.get(id(messages))
    if kept is None or kept[0] is not messages or kept[1] != len(messages):
        by = {}
        for m in messages:
            by.setdefault(m.topic, []).append(m)
        kept = (messages, len(messages), by, {})
        _TOPICS.clear()  # one recording at a time: an earlier one is let go
        _TOPICS[id(messages)] = kept
    _, _, by, made = kept
    if topic not in made:
        made[topic] = Times(by.get(topic, []))
    return made[topic]


def on(messages, topic):
    found = list(topic_times(messages, topic).found)
    if topic != "mind/decision":
        return found
    # A decision told again only to say that its words are over (`over`, 0.359) is no second one.
    acts = {}
    for m in found:
        if not m.payload.get("over"):
            acts[m.payload.get("id")] = m.payload.get("acts") or []
    return [m for m in found if not (m.payload.get("over") and acts.get(m.payload.get("id")) == (m.payload.get("acts") or []))]


def its_name(messages):
    """The hearings that call the lamp by themselves, as `pai-mind` takes them (`LEAST_SCORE`, 0.9), each from the
    moment it is that sure: `name/heard` tells every hearing, from its first sign (contract 0.342)."""
    calls, sure = [], False
    for m in on(messages, "name/heard"):
        now = (m.payload.get("score") or 0) >= 0.9
        if now and not sure:
            calls.append(m)
        sure = bool(m.payload.get("rising")) and (now or sure)
    return calls


def ns(found):
    return "n=" + ",".join(str(m.n) for m in found[:8]) + ("…" if len(found) > 8 else "")


def latest_before(messages, topic, at_us):
    kept = topic_times(messages, topic)
    if kept.times is not None:
        n = kept.at_or_before(at_us)
        return kept.found[n - 1] if n else None
    found = [m for m in kept.found if m.at_us <= at_us]
    return found[-1] if found else None


def speaking_spans(messages):
    """When anyone is speaking, as the world view says it: [(start, end)].
    The contract's `people[].speaking`; today's `someone_talking` while the
    view has no `people[]` yet."""
    spans, start = [], None
    for m in on(messages, "world/state"):
        people = m.payload.get("people")
        speaking = (any(p.get("speaking") for p in people) if people is not None
                    else bool(m.payload.get("someone_talking")))
        if speaking and start is None:
            start = m.at_us
        elif not speaking and start is not None:
            spans.append((start, m.at_us))
            start = None
    if start is not None:
        spans.append((start, float("inf")))
    return spans


def inside(spans, at_us):
    return any(start <= at_us < end for start, end in spans)


def voice_did(messages):
    return [m for m in on(messages, "robot/outcome")
            if m.payload.get("who") == "voice" and m.payload.get("outcome") == "did"]


def scene_at(messages, message):
    """When `message` was taken, on the scene's clock: its own stamp when it is the scene's, else the newest
    `world/state` recorded before it (within a second: a schedule on the computer's clock can't be set beside the
    scene's talk by its own stamp)."""
    if message.clock == SCENE_CLOCK:
        return message.at_us
    before = [m for m in on(messages, "world/state") if (m.n or 0) <= (message.n or 0)]
    return before[-1].at_us if before else message.at_us


def words_began(messages, outcome):
    """When the voice began the words `outcome` ended: the last change of
    `voice/state` to speaking recorded before it, or None. Never the
    outcome's `at_us` minus `took_ms`: that is when the words were asked for."""
    start, speaking = None, False
    for m in on(messages, "voice/state"):
        if (m.n or 0) > (outcome.n or 0):
            continue
        now = m.payload.get("state") == "speaking"
        if now and not speaking:
            start = m.at_us
        speaking = now
    return start


def heard_lines(messages):
    return [m for m in on(messages, "voice/heard")
            if m.payload.get("finished", True) and m.payload.get("text")]


def asked(path):
    """The scripted model's calls. pai-sim removes its file at the start and
    writes it at the first call, so a file that isn't there is no call."""
    if not path:
        return None
    if not os.path.exists(path):
        return []
    with open(path, encoding="utf-8") as lines:
        return [json.loads(line) for line in lines if line.strip()]


# How `pai_mind::for_me`'s question ends, one word asked for beside the stream's steps.
SAID_TO_ME = "answer with one word: lamp, person, phone, self, pet or radio."


def without_said_to_me(requests):
    """The stream's asks without "was it said to me?", which pai-thought asks the same model beside them: no step, and
    its answer is followed by nobody."""
    return requests if requests is None else [r for r in requests if SAID_TO_ME not in request_text(r)]


def request_text(request):
    return json.dumps(request.get("body", request), ensure_ascii=False).lower()


# Where pai-mind's prompt puts the world view (`mind/src/lib.rs`, `prompt()`): this line, then the
# view as one JSON object. Recalled memory comes after it, under RECALL_IN_PROMPT, and may hold a copy
# of an old prompt, so the view is looked for only before that header.
WORLD_IN_PROMPT = "The moment, from the lamp's own senses and body (the world view, counts and states only):\n"
RECALL_IN_PROMPT = "\n\nWhat memory holds that may bear on this line, oldest first"


def world_in_call(request):
    """The world view the call carries, decoded from the system message, or None: no view, a cut
    one, or one that is not JSON fails closed."""
    for message in (request.get("body", request).get("messages") or []):
        content = message.get("content")
        if message.get("role") != "system" or not isinstance(content, str):
            continue
        content = content.split(RECALL_IN_PROMPT, 1)[0]
        if WORLD_IN_PROMPT not in content:
            continue
        try:
            view, _ = json.JSONDecoder().raw_decode(content, content.index(WORLD_IN_PROMPT) + len(WORLD_IN_PROMPT))
        except ValueError:
            return None
        return view if isinstance(view, dict) else None
    return None


def carries_stand(request, stand):
    """The world view in the call says `self.posture.stand` is `stand`: the word elsewhere
    ("not standing", or a recalled line after the view) is no match. Since 27 Dec it stands there in words."""
    if f"your body: {stand}" in request_text(request):
        return True
    value = world_in_call(request)
    for key in ("self", "posture", "stand"):
        if not isinstance(value, dict):
            return False
        value = value.get(key)
    return value == stand


# The checks every scene shares.
def goes_fit_the_opening(messages, report):
    """Every go on `policy/decisions` came at an opening the contract's table allows for its impulse's kind,
    read from the `opening` the choice says it saw."""
    goes = [m for m in on(messages, "policy/decisions") if m.payload.get("verdict") == "go"]
    if not goes:
        return
    impulses = {}
    for m in messages:
        if m.topic in OWN_TOPICS:
            for i in m.payload.get("impulses") or []:
                since = i.get("since_us")
                impulses.setdefault(i.get("id"), (i.get("kind"), since if isinstance(since, int) else m.at_us))
    # Since #12548, `pai-act` writes one decision per `act/request` turn, its `impulse` the request's id; the opening is
    # kept for the record and decides nothing (Quiet 2 c7996703092). Such a go is matched to the turn instead.
    # One sent again under an id that had its turn is told `passed`, `seen`: that says nothing new of the first.
    turns = {m.payload.get("id"): m.payload.get("turn") for m in on(messages, "act/turns")
             if m.payload.get("why") != "seen"}
    asked = {m.payload.get("id") for m in on(messages, "act/request")}
    bad = []
    for go in goes:
        if go.payload.get("impulse") in asked or go.payload.get("impulse") in turns:
            turn = turns.get(go.payload.get("impulse"))
            if turn != "given":
                bad.append(f"n={go.n}: a go for `act/request` {go.payload.get('impulse')}, whose turn was {turn or 'not said'}")
            continue
        kind, since = impulses.get(go.payload.get("impulse"), (None, None))
        opening = go.payload.get("opening")
        fits = opening in GO_AT.get(kind, ()) or (
            kind == "owed" and opening == "busy" and go.at_us - since >= OWED_WAITS_AT_MOST_US)
        if not fits:
            what = f"an impulse of kind {kind}" if kind else "an impulse on neither topic"
            bad.append(f"n={go.n}: {what}, at {opening}")
    report.check(not bad, "go-fits-the-opening",
                 f"each of {len(goes)} go(es) came at an opening its kind may go at (contract 0.10), or was a given turn" if not bad
                 else "a go the contract's table doesn't allow: " + "; ".join(bad))


def without_its_words(message):
    """A message's payload, less the fields of the contract's topics that carry a line's words: `words` on `hearing/line`
    (contract 0.42; so far, on a line not final yet, 0.158), and on `world/state` `happened` (0.149), `signals.line`
    (0.158) and the lines in `signals.steps` (0.604)."""
    payload = message.payload
    if message.topic == "hearing/line" and isinstance(payload, dict):
        return {key: value for key, value in payload.items() if key != "words"}
    if message.topic == "world/state" and isinstance(payload, dict):
        kept = {key: value for key, value in payload.items() if key != "happened"}
        if isinstance(kept.get("signals"), dict):
            kept["signals"] = {key: value for key, value in kept["signals"].items() if key != "line"}
            if isinstance(steps := kept["signals"].get("steps"), dict):
                kept["signals"]["steps"] = {key: value for key, value in steps.items() if key != "lines"}
        return kept
    return payload


def acts_done(messages):
    """The acts that were done, or begun and cut, as each actor's `robot/outcome` says."""
    return [m for m in on(messages, "robot/outcome") if m.payload.get("outcome") in ("did", "cut")]


# What the contract keeps in the body as a reflex, with no turn: its look at who calls it by name, and its giving way to a
# hand (seam 1's lines, `20d2fd210c`). By name, so anything else the body does by itself still counts.
BODY_REFLEXES = ("move.called", "move.yield")


def told_answers(messages):
    """The `robot/outcome`s of the voice's answers to a person that `voice/now` told: an answer waits for no turn, it is told, never
    asked (contract 0.120). One for each line it named as being answered, so a reply it never told still counts."""
    lines, told, begun = set(), [], [(m.recv_us, 0, m) for m in on(messages, "voice/now") if m.payload.get("answers")]
    ends = [(m.recv_us, 1, m) for m in acts_done(messages) if m.payload.get("who") == "voice" and m.payload.get("what") == "reply"]
    for _, ended, m in sorted(begun + ends, key=lambda row: row[:2]):
        if not ended:
            lines.add(m.payload["answers"])
        elif len(told) < len(lines):
            told.append(m)
    return told


def had_their_turn(messages):
    """What each part of the lamp was doing as the recording began: its turn came before. The recorder writes all that the bus still held in one instant,
    its first, the newest `act/now` among it, and what comes later is new. No program's clock says as much: the scene's and theirs lie minutes apart."""
    return [slot["now"] for m in on(messages, "act/now") if m.recv_us == messages[0].recv_us
            for slot in m.payload.values() if isinstance(slot, dict) and slot.get("now")]


def turnless(messages):
    """Of those, the ones `pai-act` gave no turn: neither the act's own ask nor what caused it is on `act/turns` as `given`
    or `follows` (the stage 1 seam: `pai-act` the only turn-giver), but for the body's reflexes, work and its stop (a start moves nothing, 0.217, and a stop is a reflex too) and the answers told. Words the
    talk says for the thinking name its decision, which names the ask that had the turn. One that began before the recording had its
    turn before it, so it isn't judged: a light may shine already as the recorder starts (3 of 20 plays, 26 Dec)."""
    told = {id(m) for m in told_answers(messages)}
    before = {id(m) for m in acts_done(messages) if m.recv_us - (m.payload.get("took_ms") or 0) * 1_000 < messages[0].recv_us}
    turned = {m.payload.get("id") for m in on(messages, "act/turns") if m.payload.get("turn") in ("given", "follows")}
    turned |= {act.get("id") for act in had_their_turn(messages)}
    turned |= {m.payload.get("id") for m in on(messages, "mind/decision") if m.payload.get("cause_id") in turned}
    return [m for m in acts_done(messages) if id(m) not in told | before and not {m.payload.get("ask"), m.payload.get("cause")} & turned
            and not (m.payload.get("who") == "body" and m.payload.get("what") in BODY_REFLEXES)
            and not (m.payload.get("who") == "tasks" and m.payload.get("what") in ("run", "stop"))]


# The topics on which the body and the light are asked for an act: `pai-act` alone writes them (contract 0.194).
ACT_WRITES = ("body/request", "light/request", "light/command")


def round_pai_act(messages):
    """What asked the body or the light for an act and didn't go through `pai-act`: who wrote one of its topics, and each act of theirs
    that was done with no turn."""
    wrote = {}
    for topic in ACT_WRITES:
        for m in on(messages, topic):
            # `light/call` takes `pai-act`'s asks alone, and `pai-light` says the person's new light for them.
            if m.source not in (None, "act", "gate") and (topic, m.source) != ("light/command", "light"):
                way = f"{m.source} on `{topic}`"
                wrote[way] = wrote.get(way, 0) + 1
    ways = [f"{way} {n}" for way, n in sorted(wrote.items())]
    free = [m for m in turnless(messages) if m.payload.get("who") in ("body", "light")]
    return ways + ([f"done with no turn: {acts_by_actor(free)} ({asks_of(free)})"] if free else [])


def asks_of(outcomes):
    """The first few of them by their ask and its cause: ids, no words."""
    return "; ".join(f"{m.payload.get('what')} is ask {m.payload.get('ask')}, cause {m.payload.get('cause')}" for m in outcomes[:5])


def acts_by_actor(outcomes):
    counts = {}
    for m in outcomes:
        name = f"{m.payload.get('who')} {m.payload.get('what')}"
        counts[name] = counts.get(name, 0) + 1
    return ", ".join(f"{name} {n}" for name, n in sorted(counts.items(), key=lambda c: (-c[1], c[0])))


# How long before a recording's end an ask may still be under way, so isn't judged.
ASK_ENDS_US = 5_000_000


def asks_ended(messages, speed=1.0):
    """Each ask on `act/request`, the first message of each id, with its `robot/outcome`s and its last turn on `act/turns`;
    those of the recording's last moments left out (by receipt: the scene's clock leaps as the scene ends), a note, which no part plays, a feeling (contract 0.175), which plays nothing and has no end, and a
    feeling's light, whose end is told to nobody (`docs/act.md`)."""
    ends, turns, asks = {}, {}, {}
    for m in on(messages, "robot/outcome"):
        ends.setdefault(m.payload.get("ask"), []).append(m)
    for m in on(messages, "act/turns"):
        turns[m.payload.get("id")] = m
    last = messages[-1].recv_us if messages else 0
    for m in on(messages, "act/request"):
        feels = act_kind(m) in ("feel", "note") or act_kind(m) == "light" and m.payload.get("cause") == "feeling"
        if m.recv_us <= last - ASK_ENDS_US * speed and not feels:
            asks.setdefault(m.payload.get("id"), m)
    return [(m, ends.get(i, []), turns.get(i)) for i, m in asks.items()]


def unended(asks):
    counts = {}
    for m, ends, turn in asks:
        if not ends:
            how = "no turn" if turn is None else turn.payload.get("turn") + (f" ({turn.payload.get('why')})" if turn.payload.get("why") else "")
            name = f"{m.payload.get('from')}'s {act_kind(m)}, {how}"
            counts[name] = counts.get(name, 0) + 1
    return ", ".join(f"{name} {n}" for name, n in sorted(counts.items(), key=lambda c: (-c[1], c[0])))


# `pai-world` tells an entry on its next look; what came nearer the recording's end than this may not be told yet.
HAPPENED_WITHIN_US = 2_000_000


WORLD = "lamp_world"   # the name `pai-world` signs with (`WorldState::SOURCE`; check-test.py reads it from the code)


def still_says(was, now):
    """Whether an entry says what it did. Who said a line may be read only after it was told, so an entry that names nobody may get its `face`, `who` and
    `person` later (contract 0.354), and with them that face's number beside them, and `unseen`, that nobody in view said it, may come and go until then (0.373). How
    that was seen, and which faces it plainly wasn't (`seen_by`, `not_by`, 0.486), come with the same word. A name that was told stays.
    How the ring looked for an act (`went.looks`, 0.487) comes once that sign is over, and whom a face is plainly not (`unlike`, 0.504) once it was read:
    either may come later, and what was told of it stays. So may, of a line, that it was taken for a call before anybody had settled it (`early`, 0.587) and what the
    talk made of it (`became`, 0.592). That it is being read again, and then that this brought nothing (`again`, 0.589), comes in that order; what a
    second reading did bring is `reads_better`'s."""
    def parts(entry):
        heard = dict(entry.get("heard") or {})
        by = {part: heard.pop(part, None) for part in ("face", "who", "person", "unseen", "seen_by", "not_by")}
        by["number"] = entry.get("face")
        again = heard.pop("again", None)
        went, others = dict(entry.get("went") or {}), set(entry.get("unlike") or [])
        later = (went.pop("looks", None), heard.pop("early", None), heard.pop("became", None)), others
        return {**entry, "heard": heard, "face": None, "went": went, "unlike": None}, by, later, again
    (was, had, (looked, others), again), (now, has, (looks, all_others), rereads) = parts(was), parts(now)
    if again != rereads and (again, rereads) not in ((None, "coming"), (None, "not_read"), ("coming", "not_read")):
        return False
    if any(before not in (None, after) for before, after in zip(looked, looks)) or not others <= all_others:
        return False
    return was == now and (had == has or had["face"] is None and had["number"] is None)


def upto(text, played):
    """`text` up to its first `played` characters, as the voice counts them (`heard`): the spaces are left out."""
    for at, one in enumerate(text):
        if not one.isspace():
            if not played:
                return text[:at].rstrip()
            played -= 1
    return text


def tells_its_end(was, now, cuts):
    """Whether `now` is `was` with the end of the lamp's words put to it, once (`said.ended`): when they were cut, by whom, and of an announcement, told whole
    as it began, no more words than were heard (`os/docs/world.md`). `cuts`: the cuts that have come, by ask."""
    before, after = was.get("said") or {}, now.get("said") or {}
    if before.get("ended") or not after.get("ended") or not after.get("cut") or now.get("ref") not in cuts:
        return False
    rest = lambda entry: ({k: v for k, v in entry.items() if k not in ("said", "at_us", "since_us")},
                          {k: v for k, v in entry["said"].items() if k not in ("text", "cut", "ended")})
    whole, left = before.get("text") or "", after.get("text") or ""
    played = cuts[now["ref"]].get("heard")
    return rest(was) == rest(now) and (whole == left if before.get("cut") else whole.startswith(left) if played is None else left == upto(whole, played))


def takes_its_verdict(was, now, verdicts):
    """Whether `now` is `was` with the word on whom that line was for, as an entry of its own had it: in a full list that entry gives way and the line's says it from
    then on (`one_gives_way`). A line judged twice has two such entries, and each gives way in its turn: a newer word may take the place of an older one, and never the
    other way round. `verdicts`: what those entries told, by line, the oldest first."""
    if not (was.get("heard") and now.get("heard")):
        return False
    word = lambda entry: (entry["heard"].get("called"), entry.get("said_to"), entry.get("to_the_lamp"))
    words = verdicts.get(now.get("ref"), [])
    if word(now) not in words or word(was)[0] is not None and word(was) in words[words.index(word(now)):]:
        return False
    rest = lambda entry: {**{k: v for k, v in entry.items() if k not in ("said_to", "to_the_lamp", "call")}, "heard": {k: v for k, v in entry["heard"].items() if k != "called"}}
    return still_says(rest(was), rest(now))


def happened_once(messages, report):
    """The one list of what happened (`world/state`'s `happened`; `world/happened` in contract 0.145): every line heard, every line the lamp said and every act's
    end is on it once, with the words it had, and an entry keeps its number and what it says (`still_says`), but for a line's better reading and the end of
    the lamp's own words (`tells_its_end`)."""
    lists = [(m, m.payload) for m in on(messages, "world/happened")]
    views = [m for m in on(messages, "world/state") if m.source == WORLD]
    lists += [(m, m.payload["happened"]) for m in views if m.payload.get("happened")]
    if not lists:
        if views:
            report.check(False, "happened-once", "`pai-world` says the world and no list of what happened in it")
        return
    told, changed, unordered, ended_later, verdicts = {}, {}, [], set(), {}
    # A line read once more, whole: its words are put right under the same number (`os/docs/world.md`).
    read_again = {m.payload.get("line"): m.payload.get("words") or "" for m in on(messages, "hearing/line") if m.payload.get("again") in ("better", "none")}
    cuts = {m.payload.get("ask"): m.payload for m in on(messages, "robot/outcome") if m.payload.get("outcome") == "cut"}
    def reads_better(was, now):
        words = ("words", "words_unknown", "sound", "care", "harm", "cut_answer", "person_sure", "voices", "words_before_name", "again", "language", "other_reading", "first_words")
        same = lambda entry: {**entry, "heard": {k: v for k, v in (entry.get("heard") or {}).items() if k not in words}}
        return read_again.get(now.get("ref")) == ((now.get("heard") or {}).get("words") or "") and still_says(same(was), same(now))
    # Whom they asked it to forget is named by no entry from then on (`memory/forgot`): the entry stays, without who it was.
    forgotten = [(m.at_us, m.payload.get("person")) for m in on(messages, "memory/forgot")]
    def forgets(was, now, at_us):
        who = was.get("person")
        nameless = lambda entry: {k: v for k, v in entry.items() if k != "person"}
        return bool(who) and "person" not in now and any(person == who and since <= at_us for since, person in forgotten) and still_says(nameless(was), now)
    # What the talk made of a line, told otherwise, has a number of its own beside it in the same list, new there (0.592).
    def became_otherwise(was, now, new):
        rest = lambda entry: {**entry, "heard": {k: v for k, v in (entry.get("heard") or {}).items() if k != "became"}}
        rights = {"n": now.get("n"), "what": "what_became"}
        return bool((now.get("heard") or {}).get("became")) and any(e.get("rights") == rights for e in new) and still_says(rest(was), rest(now))
    for m, listed in lists:
        entries = listed.get("entries") or []
        new = [e for e in entries if e.get("n") not in told]
        numbers = [e.get("n", 0) for e in entries]
        if numbers != sorted(set(numbers)) or (numbers and listed.get("n", 0) < numbers[-1]):
            unordered.append(m)
        for e in entries:
            if e.get("judged") is not None:
                its = verdicts.setdefault(e.get("ref"), [])
                if (word := (e["judged"], e.get("said_to"), e.get("to_the_lamp"))) not in its:
                    its.append(word)
        for e in entries:
            before = told.get(e.get("n"), e)
            if tells_its_end(before, e, cuts):
                ended_later.add(e.get("ref"))
            elif not still_says(before, e) and not reads_better(before, e) and not forgets(before, e, m.at_us) and not takes_its_verdict(before, e, verdicts) and not became_otherwise(before, e, new):
                parts = sorted(k for k in {**before, **e} if before.get(k) != e.get(k))
                changed.setdefault(e.get("n"), f"{e.get('kind')} {e.get('n')} in its {', '.join(parts)}")
            told[e.get("n")] = e
    report.check(not unordered and not changed, "happened-numbers", f"{len(told)} entries, each with its own number and never changed"
                 if not unordered and not changed else f"{len(unordered)} list(s) out of order, {len(changed)} entries changed after they were told"
                 + (": " + "; ".join(changed.values()) if changed else ""))
    def of(kind, part):
        return [(e.get("ref"), e[part]) for e in told.values() if e.get("kind") == kind and e.get(part)]
    began, until = lists[0][0].at_us, max(m.at_us for m, _ in lists) - HAPPENED_WITHIN_US
    came = lambda topic: [m for m in on(messages, topic) if began <= m.at_us <= until]
    wrong = []
    # A forget, of one thing or of a person, takes what was heard and said before it off the list, and the answer to such a line never
    # comes onto it.
    forgot = [m.at_us for topic in ("memory/forgot_one", "memory/forgot") for m in on(messages, topic)]
    heard_at = {m.payload.get("line"): m.at_us for m in on(messages, "hearing/line")}
    let_go = lambda m: any(heard_at.get(m.payload.get("answers"), m.at_us) <= at and m.at_us > at - HAPPENED_WITHIN_US for at in forgot)
    heard = of("heard", "heard")
    for line in {m.payload.get("line"): m for m in came("hearing/line")}.values():
        its = [h for ref, h in heard if ref == line.payload.get("line")]
        if len(its) != 1 or (its[0].get("words") or "") != (line.payload.get("words") or ""):
            wrong.append(f"a line heard is there {len(its)} time(s)")
    said, spoken = of("said", "said"), {}
    went_with = {m.payload["ask"] for m in came("voice/line") if m.payload.get("ask") and let_go(m)}
    for m in came("voice/line"):
        if (m.payload.get("text") or "").strip() and m.payload.get("own") != "care" and not let_go(m):
            key = (m.payload.get("ask"), m.payload["text"].strip())
            spoken[key] = spoken.get(key, 0) + 1
    for (ask, text), times in spoken.items():
        there = sum(1 for ref, s in said if ref == ask and (s.get("text") == text or ask in ended_later and text.startswith(s.get("text") or text)))
        # Cut before one whole word of it was heard, there is nothing to quote: its end alone stays.
        cut = next((m.payload for m in on(messages, "robot/outcome") if ask and m.payload.get("ask") == ask and m.payload.get("outcome") == "cut"), {})
        if not there and cut.get("heard") is not None and cut["heard"] < len(text.split()[0]):
            continue
        if there != times:
            wrong.append(f"what the lamp said {times} time(s) is there {there}")
    # The end of a cut answer comes before its words, and gives way to them (World, #12831 c8054479675): it isn't there twice
    # when no list has both.
    refs = lambda listed, kind: {e.get("ref") for e in listed.get("entries") or [] if e.get("kind") == kind}
    both = {ref for _, listed in lists for ref in refs(listed, "outcome") & refs(listed, "said")}
    went = [ref for ref, _ in of("outcome", "went") if ref in both or ref not in {r for r, _ in said}]
    # A skill's words name no ask: they are known by the skill, a reminder's by what the voice calls it. An answer of the lamp's names
    # no skill, and an end that names none (`say` alone) isn't found by it.
    by_skill = lambda p, s: p.get("who") == "skills" and bool(s.get("app")) and s["app"] == str(p.get("what")).partition(".")[2] or (
        p.get("what") == "say.reminders" and s.get("own") == "reminder")
    # What the lamp did is the act, never its pieces, whose ends carry the act's id as their `cause` (contract 0.197).
    acts = {m.payload.get("id") for m in on(messages, "act/turns") if m.payload.get("kind") == "act"}
    acts |= {act.get("id") for act in had_their_turn(messages) if act.get("kind") == "act"}
    # A skill's run ends under the ask that started it. When the talk words its line, the end of that talk is the entry (contract 0.326).
    lines_of = {}
    for m in on(messages, "act/turns"):
        if m.payload.get("from") == "skill" and m.payload.get("kind") == "talk":
            lines_of.setdefault(m.payload.get("cause"), set()).add(m.payload.get("id"))
    # A talk said to its end is told by its words, those told while it went on, and its end is no entry beside them (`HappenedAct::is_speech`).
    worded = {e.get("at_us") for _, listed in lists for e in listed.get("entries") or [] if (e.get("said") or {}).get("by") == "lamp"}
    talked = {m.payload.get("ask") for m in came("robot/outcome") if m.payload.get("who") == "voice" and m.payload.get("what") == "talk"
              and m.payload.get("outcome") == "did"
              and any(m.at_us - (m.payload.get("took_ms") or 0) * 1_000 <= at <= m.at_us for at in worded)}
    # So is a remark's, whose words are under asks of their own: the mind says which wish they came from.
    talked |= {m.payload.get("cause_id") for m in came("mind/decision") if m.payload.get("cause") == "moment" and {ref for ref, _ in said} & set(m.payload.get("says") or [])}
    for ask in {m.payload.get("ask"): m for m in came("robot/outcome")}.values():
        if ask.payload.get("cause") in acts:
            if went.count(ask.payload.get("ask")):
                wrong.append(f"{ask.payload.get('what')}, a piece of an act, is there beside it")
            continue
        # The body's own moves at rest, which nobody asked for, are no entry (World, #12831 c8034591135).
        if ask.payload.get("who") == "body" and not ask.payload.get("cause"):
            continue
        p, there = ask.payload, went.count(ask.payload.get("ask"))
        what = str(p.get("what", "")).split(".")[0]
        # An answer that ended whole with no words (`heard` 0), or a timer's ring alone: nothing was said, so it is no entry.
        if what in ("say", "talk") and p.get("outcome") == "did" and p.get("heard") == 0 and not there and not any(ref == p.get("ask") for ref, _ in said):
            continue
        # Words that were told are the entry; the end of the same words isn't a second thing. A reply and a fixed line have no
        # ask on `voice/line` (Reviewer 1, #12831 c8031639007), so theirs is known by what it is.
        by_words = p.get("outcome") in ("did", "cut") and bool(p.get("ask") in talked and not there or what in ("reply", "exact", "cached", "recording")
                                                          or what == "say" and any(ref == p.get("ask") or by_skill(p, s) for ref, s in said)
                                                          or p.get("who") == "skills" and what == "say" and not there and lines_of.get(p.get("ask"), set()) & (set(went) | talked)
                                                          or what == "say" and p.get("ask") in went_with)
        # An end that came after its words were told is an entry beside them (contract 0.234), and so is a cut a line told as it began
        # can't say. Words that tell their own end (`ended`) leave none for it, but where the words were told first: then the end is put to
        # them and has a number of its own too, for whoever had read them already.
        if by_words and p.get("outcome") == "cut" and what == "say" and there == 1 and (
                p.get("ask") in ended_later or not any(ref == p.get("ask") and s.get("ended") for ref, s in said)):
            continue
        if there + by_words != 1:
            wrong.append(f"{p.get('who')} {p.get('what')} {p.get('outcome')} is there {there + by_words} time(s)")
    for at in forgot:
        before = [listed for m, listed in lists if m.at_us < at][-1:]
        after = [listed for m, listed in lists if m.at_us > at + HAPPENED_WITHIN_US]
        gone = {e.get("n") for listed in before for e in listed.get("entries") or [] if e.get("heard") or e.get("said")}
        kept = {e.get("n") for listed in after for e in listed.get("entries") or []} & gone
        if gone and after:
            report.check(not kept, "forget-empties-list", f"the {len(gone)} line(s) heard and said before the forget are off the list" if not kept
                         else f"{len(kept)} of the {len(gone)} line(s) heard and said before the forget are still on the list")
    counts = {w: wrong.count(w) for w in wrong}
    report.check(not wrong, "happened-once", f"{len(heard)} line(s) heard, {len(said)} said and {len(went)} act(s) ended, each on the list once"
                 if not wrong else "; ".join(f"{w}{f', {n} such' if n > 1 else ''}" for w, n in sorted(counts.items())))


# What `world/state`'s `signals` holds just as a sense said it, and the topic it was said on (World, #12831 c8033350420).
SIGNALS = {"turn": "hearing/turn", "verdict": "call/verdict", "mute": "gate/muted", "touch": "controls/touch", "press": "controls/gesture",
           "mind": "mind/state", "stop_heard": "stop/heard", "sudden": "ears/sudden", "faces": "humans/faces/tracked"}
SAID_AT = ("stop_heard", "sudden", "faces")   # has no time of its own, so `pai-world` puts one beside it (`SaidAt`)
CLOCK_JUMPS_US = 300_000_000   # the lamp says its world each second: five silent minutes are a scene that let them pass (`pass`)


def in_32_bits(value):
    """`value` with each fraction as the messages hold it (`f32`): one program writes 0.95 and another 0.949999988 for the same number."""
    if isinstance(value, dict):
        return {k: in_32_bits(v) for k, v in value.items()}
    if isinstance(value, list):
        return [in_32_bits(v) for v in value]
    return struct.unpack("f", struct.pack("f", value))[0] if isinstance(value, float) and abs(value) < 3e38 else value


def shows_someone(face):
    """The eyes' own bar for somebody (`pai_msgs::shows_someone`)."""
    return (face.get("confidence") or 0) >= 0.70 or (face.get("ymax") or 0) - (face.get("ymin") or 0) >= 0.10


def as_said(name, held, said):
    """Whether the world holds `said` as it was said. Of a look it leaves out faces that show nobody, and nothing else (contract 0.247)."""
    if name != "faces" or held == said:
        return held == said
    left, rest = list(held.get("faces") or []), []
    for face in said.get("faces") or []:
        if left and left[0] == face:
            left.pop(0)
        else:
            rest.append(face)
    return not left and not any(map(shows_someone, rest)) and {**held, "faces": 0} == {**said, "faces": 0}


def clock_jumps(messages):
    """Where a scene let hours pass at once, as (before, after): there its own clock jumps. What the computer's clock stamps stands anywhere, also between the two."""
    times = sorted({m.at_us for m in messages if m.clock == SCENE_CLOCK} or {m.at_us for m in messages})
    return [(at, then) for at, then in zip(times, times[1:]) if then - at > CLOCK_JUMPS_US]


def told_once_more(messages):
    """The verdicts given while `pai-world` was gone that a new one was told of (`world/missed`, contract 0.606) and has on its list, as (line, when). `signals` holds
    the newest of now, so one of then stands on the list alone: with its line, called or not and what for as it was said."""
    views = [m for m in on(messages, "world/state") if m.payload.get("happened")]
    entries = views[-1].payload["happened"].get("entries") or [] if views else []
    judged = {}
    for e in entries:
        called = e.get("judged") or (e.get("heard") or {}).get("called")
        if called is not None:
            judged[e.get("ref")] = (called.get("open"), (e.get("call") or {}).get("kind"))
    again = [(m.payload.get("body") or {}, m.payload.get("at_us")) for m in on(messages, "world/missed") if m.payload.get("topic") == "call/verdict"]
    return {(b.get("line"), at) for b, at in again if judged.get(b.get("line")) == ((b.get("called") or {}).get("open"), b.get("kind"))}


EXPIRY_GRACE_MS = 50   # `pai_bus::EXPIRY_GRACE_MS`: for so long past its time the bus still gives a message to whoever comes to read it


def signals_as_said(messages, report, speed=1):
    """Everything the senses say goes through `pai-world`: each message is in `world/state`'s `signals` as it was said. How long it took is a count.
    A state tells the newest: where `pai-world` came to look only after the next one was said too, that one stands for both. What the bus itself
    could not give it is another matter (`nothing_dropped`), and so is one that ran out before `pai-world` looked: that's said, and is no red.
    The times are the scene's, and the lamp works at its own pace: at 10 times speed it has 10 times as much of the scene's."""
    within_us = HAPPENED_WITHIN_US * speed
    views = [m for m in on(messages, "world/state") if m.payload.get("signals")]
    if not views:
        return
    until = views[-1].at_us - within_us
    # A scene may let hours pass at once: where the whole recording's clock jumps, what was said just before it has no time left to come in.
    jumps = [at for at, _ in clock_jumps(messages)]
    lost, took, soon, jumped, ran_out = [], [], 0, 0, []
    once_more, late = told_once_more(messages), 0
    forgets = [m.at_us for topic in ("memory/forgot", "memory/forgot_one") for m in on(messages, topic)]
    for name, topic in SIGNALS.items():
        timed = name in SAID_AT
        # What the mind noticed before a forget goes with it (contract 0.162): the world leaves it out, though the mind may still say it.
        gone = lambda k, v, at: name == "mind" and k in ("aware", "saw", "withheld") and any(v["at_us"] <= f <= at + within_us for f in forgets)
        what = lambda p, at: in_32_bits({k: v for k, v in p.items() if v is not None and not (timed and k == "at_us") and not gone(k, v, at)})
        said = [m for m in on(messages, topic) if views[0].at_us <= m.at_us]
        k = 0
        for i, m in enumerate(said):
            if m.at_us > until:   # only told as the newer one of the last that had the time to come in
                break
            while k < len(views) and views[k].at_us < m.at_us:
                k += 1
            told = None
            for view in views[k:]:
                if view.at_us > m.at_us + within_us:
                    break
                held = view.payload["signals"].get(name)
                if held is not None and as_said(name, what(held, m.at_us), what(m.payload, m.at_us)):
                    told = view
                    break
            if told is not None:
                took.append((told.at_us - m.at_us) / 1e3)
            elif i + 1 < len(said) and said[i + 1].at_us - m.at_us < within_us and sum(
                    v.at_us < said[i + 1].at_us for v in [v for v in views[k:k + 8] if v.at_us > m.at_us][:2]) < 2:
                # A newer one came first. `pai-world` reads, then takes the time, then tells: the first it told after the message may be of a look
                # begun before it, and the second can't be. One told at the very same time says nothing: the scene's clock stands still
                # while a model is waited for, and which of the two came first isn't known (4 of 46 in thought-feelings, 28 Dec).
                soon += 1
            elif any(m.at_us <= at < m.at_us + within_us for at in jumps):
                jumped += 1
            elif m.expires_ms and next(v.at_us for v in views[k:] if v.at_us > m.at_us) > m.at_us + (m.expires_ms + EXPIRY_GRACE_MS) * 1_000:
                # Said once, good for a moment, and `pai-world` told nothing at all in that moment: the bus no longer gave it (3 of 40 in repeat-long,
                # 31 Dec: an ended turn's 500 ms, a computer too full). On a real lamp 0 of 6,273 ends were lost so (8242942775 on #13331).
                ran_out.append(topic)
            elif name == "verdict" and (m.payload.get("line"), m.at_us) in once_more:
                late += 1
            else:
                lost.append(topic)
    report.check(not lost, "signals-as-said", f"{len(took)} message(s) of the senses are in the world as they were said"
                 + (f"; {soon} had a newer one of their kind at once" if soon else "")
                 + (f"; {jumped} said just before the clock jumped on" if jumped else "")
                 + (f"; {late} verdict(s) given while `pai-world` was gone are on its list" if late else "") if not lost
                 else "; ".join(f"{lost.count(t)} of `{t}` never came into the world as said" for t in sorted(set(lost))))
    if ran_out:
        report.say("WARN", "signals-ran-out", "; ".join(f"{ran_out.count(t)} of `{t}` ran out before `pai-world` looked again" for t in sorted(set(ran_out))))
    if took:
        took.sort()
        report.say("INFO", "signals-took", f"half of them within {took[len(took) // 2]:.0f} ms, the slowest {took[-1]:.0f} ms")


def nothing_dropped(path, report):
    """What the bus could not give a reader, as its publishers count it (`pai-bus drops`, and their own lines of it in the lamp's log, which stay
    when a publisher has ended): the one place that knows of a message that was lost on its way."""
    lost = {}
    with open(path) as rows:
        for line in rows:
            told = re.match(r"(?:pai-bus: drops topic=)?(\S+) (?:publisher=\S+ subscriber=)?(\S+) dropped=(\d+)(?: total=(\d+))?", line)
            if told and int(told[3]):
                topic, reader = told[1], told[2].split(".")[0]
                lost[topic, reader] = max(lost.get((topic, reader), 0), int(told[4] or told[3]))
    # The recorder is a reader too, and none of the lamp's: what it missed is a hole in the recording alone.
    holes = {topic: lost.pop((topic, reader)) for topic, reader in sorted(lost) if reader == "record"}
    if holes:
        report.say("WARN", "recording-whole", "the recorder missed " + ", ".join(f"{many} of `{topic}`" for topic, many in holes.items()))
    # `world/state` has the whole world in each message, twice a second: who missed one has it all with the next.
    missed = {reader: lost.pop((topic, reader)) for topic, reader in sorted(lost) if topic == "world/state"}
    if missed:
        report.say("WARN", "state-missed", "the next `world/state` told it again: " + ", ".join(f"{reader} missed {many}" for reader, many in missed.items()))
    report.check(not lost, "nothing-dropped", "the bus gave every reader on the lamp each message" if not lost
                 else "; ".join(f"{many} of `{topic}` never reached {reader}" for (topic, reader), many in sorted(lost.items())))


def talks_heard(messages, report):
    """A talk said in pieces (0.153) ends once, and its end says how much of it was heard: all of it when it was done, and no more than its words
    when it was cut. The pieces are asks, so no recording has them. `pai-act`'s own end of the talk it was asked for (`what: talk`) says the
    same of the same words, whose `voice/line` names the voice's ask (0.209)."""
    ends = [m for m in on(messages, "robot/outcome") if "heard" in m.payload and m.payload.get("what") != "talk"]
    if not ends:
        return
    words = {m.payload.get("ask"): m.payload.get("text") or "" for m in on(messages, "voice/line")}
    wrong = []
    for m in ends:
        ask, heard = m.payload.get("ask"), m.payload["heard"]
        if ask not in words:
            wrong += ["a talk was heard and no `voice/line` has its words"] if heard else []
            continue
        whole = len("".join(words[ask].split()))
        if heard > whole or m.payload.get("outcome") == "did" and heard < whole:
            wrong.append(f"a talk that ended `{m.payload.get('outcome')}` says {heard} of its {whole} characters were heard")
    report.check(not wrong, "talks-heard", f"{len(ends)} talk(s) in pieces, each with how much of it was heard" if not wrong else "; ".join(wrong))


LINE_DEALT_WITHIN_US = 20_000_000   # a line this near the recording's end may still go on


def mind_away(messages, args):
    """From when to when, as it was received, `made-one-gone` had taken `pai-mind` away: until its first word after it is started again, or for good."""
    try:
        with open(args.cases) as handle:
            case = json.load(handle)["cases"][0]
    except (OSError, TypeError, ValueError, KeyError, IndexError):
        return None
    timer = next((m.recv_us for m in heard_lines(messages) if "a timer of sixty seconds" in m.payload["text"].lower()), None)
    if args.scene != "made-one-gone" or case.get("gone") != "pai-mind" or timer is None:
        return None
    gone = timer + (case.get("gone_after_s") or 10) * 1_000_000
    again = gone + (case.get("back_s") or 0) * 1_000_000
    back = next((m.recv_us for m in messages if m.source == "mind" and m.recv_us >= again), math.inf) if case.get("back_s") else math.inf
    return gone, back


def lines_dealt_with(messages, report, away=None):
    """Every line heard while `pai-mind` was there is judged for good (`call/verdict`, `settled`), and one that was for the lamp
    has a `mind/decision`, its own or that of a later line that answers it too (`also`). An answer that says nothing says why."""
    there = on(messages, "mind/state")
    if not there:
        return
    # On the mind's own clock: another may be far ahead (a timer's end is told on the host's).
    until = max(m.at_us for m in messages if m.clock == there[0].clock) - LINE_DEALT_WITHIN_US
    lines = {m.payload.get("line") for m in on(messages, "hearing/line") if m.payload.get("final")
             and (m.payload.get("words") or "").strip() and there[0].at_us <= m.at_us <= until
             and not (away and away[0] <= m.recv_us < away[1])}
    if not lines:
        return
    verdicts = {m.payload.get("line"): m.payload.get("called") or {} for m in on(messages, "call/verdict") if m.payload.get("settled") is True}
    decided = {line for m in on(messages, "mind/decision") if m.payload.get("cause") == "line"
               for line in (m.payload.get("cause_id"), *(m.payload.get("also") or []))}
    never = lines - verdicts.keys()
    left = {line for line in lines - never if verdicts[line].get("open") and line not in decided}
    bad = [f"{len(of)} line(s) {what}" for of, what in ((never, "never judged for good"), (left, "for the lamp, and no decision")) if of]
    report.check(not bad, "lines-dealt-with", f"{len(lines)} line(s) heard, each judged, and each for the lamp decided on" if not bad else "; ".join(bad))


def common(messages, report, speed=1.0, away=None, no_world=()):
    timed = [m for m in messages if m.topic in CONTRACT_TOPICS or m.topic in ("voice/heard", "voice/state")]
    clocks = {}
    for m in timed:
        # `pai-actions` and `pai-schedule` (a timer's) end an ask on the host's clock: they take no scene clock (World, 24 Dec). A lamp has one clock.
        if m.topic == "robot/outcome" and m.source in ("actions", "schedule"):
            continue
        # So does the volume, a setting's end of the voice's own.
        if m.topic == "robot/outcome" and m.payload.get("what") == "set_setting.volume":
            continue
        clocks.setdefault(m.clock or "wall", set()).add(m.topic)
    report.check(len(clocks) <= 1, "one-clock",
                 f"every timed topic is stamped on one clock ({next(iter(clocks), 'none')})" if len(clocks) <= 1
                 else "times on more than one clock, so no time here can be compared: "
                 + "; ".join(f"{clock}: {sorted(topics)}" for clock, topics in sorted(clocks.items())))
    texts = [m.payload["text"].lower() for m in heard_lines(messages) if len(m.payload["text"].split()) >= 2]
    leaks = [m for m in messages if m.topic in CONTRACT_TOPICS
             and any(t in json.dumps(without_its_words(m), ensure_ascii=False).lower() for t in texts)]
    report.check(not leaks, "no-words", "no contract topic carries a line's words" if not leaks
                 else f"a person's words on {sorted({m.topic for m in leaks})} ({ns(leaks)})")
    outcomes = on(messages, "robot/outcome")
    asks = {}
    for m in outcomes:
        asks.setdefault(m.payload.get("ask"), []).append(m)
    twice = [ms for ms in asks.values() if len(ms) > 1]
    report.check(not twice, "one-outcome-per-ask",
                 f"{len(asks)} asks, each ended once" if not twice
                 else f"{len(twice)} asks ended more than once ({ns([m for ms in twice for m in ms])})")
    if on(messages, "act/turns"):
        free = turnless(messages)
        if free:
            report.say("WARN", "one-turn-giver", f"{len(free)} of {len(acts_done(messages))} acts done with no turn from `pai-act`: {acts_by_actor(free)}")
        ways = round_pai_act(messages)
        report.check(not ways, "all-through-act", f"the body or the light was asked round `pai-act`: {'; '.join(ways)} (contract 0.194)" if ways
                   else "every act of the body and the light was asked of `pai-act`")
        asked = asks_ended(messages, speed)
        if any(not ends for _, ends, _ in asked):
            report.say("WARN", "every-ask-ends", f"of {len(asked)} asks these had no `robot/outcome` of their own: {unended(asked)}")
    # A check that finds nothing to look at says so: `happened-once` once looked for the wrong program and passed in silence.
    idle = []
    for name, check_it in (("happened-once", happened_once), ("signals-as-said", lambda messages, report: signals_as_said(messages, report, speed)), ("talks-heard", talks_heard), ("lines-dealt-with", lambda messages, report: lines_dealt_with(messages, report, away))):
        before = report.said
        check_it(messages, report)
        if report.said == before:
            idle.append(name)
    if idle:
        report.say("INFO", "nothing-to-check", f"no message these look at: {', '.join(idle)}")
    gaps = [m for m in messages if m.topic in CONTRACT_TOPICS and m.gap]
    if gaps:
        report.say("WARN", "recording-gaps", f"the recorder missed messages on {sorted({m.topic for m in gaps})} ({ns(gaps)})")
    aims_the_focus(messages, report, speed, no_world)
    stays_at_the_thing(messages, report, speed)


def stays_at_the_thing(messages, report, speed=1.0):
    """The body stays at a thing only while an aim with it comes at least every `THING_FRESH_US` (`FRESH_US` in `pai-body`'s `gaze.rs`): while the eyes
    look, no two aims are further apart than that, also with nobody in view, where the world says a look a second at the least. What it has to
    spare over that second is the lamp's own time, so it's `speed` times longer on the scene's clock."""
    aims = sorted((m for m in on(messages, "body/gaze_command") if m.source == "attention"), key=lambda m: (m.at_us, m.n or 0))
    pairs = [(a, b) for a, b in zip(aims, aims[1:]) if a.payload.get("thing")]
    if not pairs:
        return
    most_us = WORLD_SAID_US + int((THING_FRESH_US - WORLD_SAID_US) * speed)
    looks, jumps = [m.at_us for m in on(messages, "humans/faces/tracked")], clock_jumps(messages)

    def judged(a, b):
        """The recorder passed over none between them, the eyes looked, and no hours were let pass."""
        numbered = isinstance(a.seq, int) and isinstance(b.seq, int)
        return (not numbered or a.boot == b.boot and b.seq - a.seq == 1) and any(a.at_us < at < b.at_us for at in looks) and not any(a.at_us <= at < b.at_us for at, _ in jumps)
    far = [a for a, b in pairs if b.at_us - a.at_us > most_us and judged(a, b)]
    longest = max(b.at_us - a.at_us for a, b in pairs) / 1000
    report.check(not far, "stays-at-the-thing", f"{len(far)} of {len(pairs)} aims with a thing had no other within {most_us // 1000} ms ({ns(far)})" if far
                 else f"{len(pairs)} aims with a thing, the longest gap behind one {longest:.0f} ms of {most_us // 1000}")


def near(face):
    return (face.get("ymax", 0) - face.get("ymin", 0)) >= NEAR


# How wide a whole face's box is by its height, as shares of the picture (`pai_msgs::FACE_WIDE_BY_TALL`).
FACE_WIDE_BY_TALL = 0.755 * 3 / 4


def middle_across(face):
    """The whole face's middle across the picture, also of one the picture's side cuts (`Face::middle_across`)."""
    half, middle = (face["ymax"] - face["ymin"]) * FACE_WIDE_BY_TALL / 2, (face["xmin"] + face["xmax"]) / 2
    left, right = face["xmax"] - half, face["xmin"] + half
    if right + half > 1 and left - half >= 0:
        return max(right, middle)
    if left - half < 0 and right + half <= 1:
        return min(left, middle)
    return middle


def sight_of(face):
    """The sight pai-attention makes of a face's box (0 to 1 of the picture): the whole face's middle from the
    picture's middle, -1 to 1 and past them where it lies outside, and its height."""
    return (2 * middle_across(face) - 1, face["ymin"] + face["ymax"] - 1, face["ymax"] - face["ymin"])


def face_ids(messages):
    """The ids each person's face has had, by their track (`world/state`'s `people`): the eyes give a face they lost and found another."""
    ids = {}
    for m in on(messages, "world/state"):
        for person in m.payload.get("people") or []:
            ids.setdefault(person.get("track"), set()).update(person.get("ids") or [])
    return ids


def world_away(messages):
    """From the last word of one `pai-world` to the first of the next, for each new start of it, in the recording's own time."""
    words = on(messages, "world/state")
    return [(before.at_us, after.at_us) for before, after in zip(words, words[1:]) if before.boot != after.boot]


def aims_the_focus(messages, report, speed=1.0, away=()):
    """The head's aim: one after each look, from pai-attention alone (or a skill's look), at the focused face
    when the look has it near, else no face. Run only when a look has a near face. `speed`: the scene's, so the
    bound in real time is `speed` times longer on its clock. `away`: while a scene has `pai-world` gone on purpose nobody
    tells `pai-attention` of a look, on any lamp; those aren't judged, and the first behind it is again."""
    looks = on(messages, "humans/faces/tracked")
    if not any(near(f) for m in looks for f in m.payload.get("faces") or []):
        return
    gazes = on(messages, "body/gaze_command")
    others = [m for m in gazes if m.source not in AIM_WRITERS]
    report.check(not others, "one-aim-writer",
                 f"every `body/gaze_command` is pai-attention's or a skill's look ({len(gazes)})" if not others
                 else f"another writer aims the head: {sorted({str(m.source) for m in others})} ({ns(others)})")
    aims = [m for m in gazes if m.source == "attention"]
    end = messages[-1].at_us if messages else 0
    within_us = int(AIM_WITHIN_US * speed)
    # Whether an aim came within the bound after a look, by bisection on the aims' times (a recording holds tens of
    # thousands of each). pai-attention aims once each time it reads, from the newest look read, so one aim may
    # follow two looks. The scene's clock moves a look's step (200 ms) at a time: at ten times, a look read a step
    # late is aimed two steps after it, 40 ms of real time.
    by_time = sorted(aims, key=lambda a: (a.at_us, a.n or 0))
    aim_times = [a.at_us for a in by_time]

    # A look at nobody after a look at nobody, nobody's body in view either and no thing the thinking attends to: its aim
    # says what the last one said, and comes with the world's next word. The first look at nobody and each with somebody have the bound above.
    words = on(messages, "world/state")
    told_at = [m.at_us for m in words]

    def nobodys(look):
        i = bisect.bisect_right(told_at, look.at_us) - 1
        signals = (words[i].payload.get("signals") or {}) if i >= 0 else {}
        thing = ((signals.get("mind") or {}).get("attends") or {}).get("at")
        return not look.payload.get("faces") and not signals.get("body") and not thing
    again = {id(look) for before, look in zip(looks, looks[1:]) if nobodys(before) and nobodys(look)}

    def bound_us(look):
        return within_us + (WORLD_SAID_US if id(look) in again else 0)

    def aimed(look):
        i = bisect.bisect_left(aim_times, look.at_us)
        return i < len(aim_times) and aim_times[i] <= look.at_us + bound_us(look)

    # An aim said and not recorded: the recorder's subscriber passes over a message read more than 50 ms after its
    # `expires_ms` (an aim's 250 ms is 25 ms of real time at ten times), so a recorder a moment behind loses aims that
    # pai-attention said. It numbers them (`seq`, under its `boot`): where the aims recorded either side of a look skip
    # a number, an aim the recording doesn't hold was said between them, and a look there isn't judged on it.
    def skipped(i):
        before, after = by_time[i - 1], by_time[i]
        return (before.boot == after.boot and isinstance(before.seq, int) and isinstance(after.seq, int)
                and after.seq - before.seq - 1)

    # Each number skipped excuses what one aim could cover of its gap, the earliest first: its time isn't known, so it
    # is put as late as it could be for the first look not yet excused, the bound after it, and covers that look and
    # those after it within the bound, as an aim recorded there would. One lost aim never covers a part that then
    # stopped aiming. At ten times the bound is ten looks of the scene's clock, and pai-attention aims about two looks
    # in three, so one lost aim may stand for several looks.
    missing = sum(max(skipped(i), 0) for i in range(1, len(by_time)))
    late = sorted((look for look in looks if look.at_us + bound_us(look) <= end and not aimed(look)),
                  key=lambda m: (m.at_us, m.n or 0))
    unaimed, unknown, excused, covers = [], [], {}, {}
    for look in late:
        i = bisect.bisect_left(aim_times, look.at_us)
        if 0 < i < len(by_time) and look.at_us <= covers.get(i, -1):
            unknown.append(look)
        elif 0 < i < len(by_time) and excused.get(i, 0) < max(skipped(i), 0):
            excused[i] = excused.get(i, 0) + 1
            covers[i] = look.at_us + bound_us(look)
            unknown.append(look)
        else:
            unaimed.append(look)
    # What the machine itself stood still says nothing of pai-attention: it comes off the wait. What is left has to be in the bound, and an
    # aim has to come: one that has stopped for good is never excused (Reviewer 6, 26 Dec).
    held = {}
    for look in unaimed:
        aim = next((a for a in by_time if a.at_us > look.at_us), None)
        still_us = stood_still_us(messages, look, aim) if aim else 0
        if still_us and aim.at_us - look.at_us - still_us * speed <= bound_us(look):
            held[id(look)] = still_us
    stalled, unaimed = [m for m in unaimed if id(m) in held], [m for m in unaimed if id(m) not in held]
    # A look said just as a scene let hours pass had no time left either: its aim is the first after them.
    jumps = clock_jumps(messages)
    over = [m for m in unaimed if any(m.at_us <= at < m.at_us + bound_us(m) and any(then <= a.at_us <= then + bound_us(m) for a in aims) for at, then in jumps)]
    unaimed = [m for m in unaimed if m not in over]
    untold = [m for m in unaimed if any(since < m.at_us < until for since, until in away)]
    unaimed = [m for m in unaimed if m not in untold]
    judged = len(looks) - len(unknown) - len(stalled) - len(over) - len(untold)
    bound = f"{AIM_WITHIN_US // 1000} ms" + (f" ({within_us // 1000} ms on the scene's clock at {speed:g} times)"
                                             if speed != 1 else "")
    lost = f"; {missing} aims said aren't in the recording" if missing else ""
    late_at_nobody = f"; {len(again)} at nobody again, up to a second later" if again else ""
    if unaimed:
        said = f"{len(unaimed)} of {len(looks)} looks had no aim within {bound} ({ns(unaimed)}){whose_delay(messages, unaimed, aims)}"
    elif looks and not judged:
        said = f"none of {len(looks)} looks could be judged: nothing shown"
    else:
        said = f"each of {judged} looks had pai-attention's aim within {bound}{lost}{late_at_nobody}"
    report.check(not unaimed and (judged or not looks), "aim-each-look", said)
    if stalled:
        longest = max(held[id(m)] for m in stalled) / 1000
        report.say("WARN", "aim-each-look", f"{len(stalled)} looks with no aim within {bound}, where the machine stood still for up to {longest:.0f} ms, by"
                   f" the body's own clock: not judged ({ns(stalled)})")
    if untold:
        report.say("INFO", "aim-each-look", f"{len(untold)} looks while the scene had `pai-world` gone: not judged")
    if over:
        report.say("INFO", "aim-each-look", f"{len(over)} looks said just before the clock jumped on: not judged ({ns(over)})")
    if unknown:
        report.say("WARN", "aim-each-look",
                   f"{len(unknown)} looks with no aim in the recording within {bound}, where pai-attention's aims skip"
                   f" a number: aimed by one the recorder passed over as expired, so not judged ({ns(unknown)})")
    focuses = topic_times(messages, "attention/focus")
    stepped = any(m.clock == SCENE_CLOCK for m in looks)
    lag_us = max(int(FOCUS_LAG_US * speed), STEP_US if stepped else 0)
    looks_by_time = topic_times(messages, "humans/faces/tracked")

    def tracks_at(at_us):
        """The focus as it stood at `at_us`, then each one said within the least gap after it."""
        if focuses.times is not None:
            i, j = focuses.at_or_before(at_us), focuses.at_or_before(at_us + lag_us)
            said = focuses.found[i - 1:j] if i else focuses.found[:j]
            return [f.payload.get("track") for f in said]
        return [f.payload.get("track") for f in focuses.found
                if f.at_us <= at_us][-1:] + [f.payload.get("track") for f in focuses.found
                                             if at_us < f.at_us <= at_us + lag_us]
    received = sorted({m.recv_us for m in messages}) if stepped else []

    def stood_still(aim):
        """On a slow machine the scene's clock skips a step, and the focus is said a step late. It counts for the aim before the skip
        when it tells that it stood by then (`since_us`) and nothing at all was received between the two."""
        after = next((f for f in focuses.found if f.recv_us > aim.recv_us), None)
        if not received or after is None or (after.payload.get("since_us") or aim.at_us + 1) > aim.at_us:
            return []
        i = bisect.bisect_right(received, aim.recv_us)
        return [after.payload.get("track")] if received[i:i + 1] == [after.recv_us] else []

    def until_then(aim):
        """In one step of the scene's clock an aim and a change of the focus bear the same time, and the recorder reads one topic after
        the other, so their order says nothing: `pai-attention` says the aim first. Such an aim may be for the focus that stood until then."""
        upto = [f for f in focuses.found if f.at_us <= aim.at_us]
        then = [f for f in upto if f.at_us == aim.at_us]
        return [upto[-len(then) - 1].payload.get("track")] if then and len(upto) > len(then) else []

    def read_from(aim):
        """The looks an aim may be from: pai-attention aims from the newest look it has read, and reads a look within
        the aim's bound (`aim-each-look`), so at ten times a look read a step late is aimed at the next step's stamp.
        The newest at or before the aim, and each one within the bound before it."""
        if looks_by_time.times is not None:
            i, j = looks_by_time.at_or_before(aim.at_us - within_us - 1), looks_by_time.at_or_before(aim.at_us)
            return looks_by_time.found[min(i, max(j - 1, 0)):j]
        found = [m for m in looks_by_time.found if aim.at_us - within_us <= m.at_us <= aim.at_us]
        return found or [m for m in looks_by_time.found if m.at_us <= aim.at_us][-1:]

    # The focus is a person's track; a look has the ids of faces.
    ids = face_ids(messages)

    def fits(aim, look, tracks):
        faces = {f.get("id"): f for f in look.payload.get("faces") or []}
        wanted = [sight_of(faces[i]) for t in tracks for i in {t} | ids.get(t, set()) if i in faces and near(faces[i])]
        face = (aim.payload or {}).get("face")
        if face is None:
            return not wanted or len(tracks) > 1
        got = (face.get("x"), face.get("y"), face.get("size"))
        # Among people busy with each other nobody is the focus, and one of them is told all the same, not to be followed: there
        # for a look the lamp is asked for (`let_go`).
        if aim.payload.get("let_go") is True and None in tracks:
            wanted += [sight_of(one) for one in faces.values() if near(one)]
        return any(all(isinstance(g, (int, float)) and abs(g - w) <= AIM_CLOSE for g, w in zip(got, want))
                   for want in wanted)

    wrong = []
    for aim in aims:
        looks_read = read_from(aim)
        # An aim received before the recording's first look is from one that isn't in it.
        if not looks_read or aim.recv_us < looks[0].recv_us:
            continue
        # The focus as it stood at the aim, or one said within the least gap after it (a step at least on a scene).
        tracks = tracks_at(aim.at_us) + stood_still(aim) + until_then(aim)
        if not any(fits(aim, look, tracks) for look in looks_read):
            wrong.append(aim)
    report.check(not wrong, "aims-the-focus",
                 f"each of {len(aims)} aims is the focused face's place, or none when it isn't near in the look"
                 if not wrong else f"{len(wrong)} aims aren't the focused face ({ns(wrong)}); the first is at "
                 f"{(wrong[0].payload or {}).get('face') or 'no face'}, with the focus on {tracks_at(wrong[0].at_us) or 'nobody'}")


# The small questions the mind asks beside a talk, of the same model: each quotes their words, so a count of the talks isn't a
# count of what holds their line. The virtual lamp answers them itself (`SMALL_QUESTIONS`, crates/sim/src/brain.rs).
SMALL_QUESTIONS = ("waits_new", "waits_over", "waits_still", "may_be_hurt", "same_again", "guest", "guest-wait", "guest-hello", "counts_on", "says_it_looks",
                   "rest", "rest_first", "rest_later", "rest_turns_away", "same_job", "still_on", "own_words", "own_word", "stop_word",
                   "turn-belongs", "turn-now", "turn-still", "asked_for", "a_no", "is_for", "harm", "answers", "talks_on",
                   "taken_back", "unheard", "unheard_sure", "goes_on", "reminded")


def talk_requests(requests):
    """The requests without the mind's small questions."""
    folder = os.path.join(os.path.dirname(__file__), "..", "..", "crates", "mind", "src")
    asked_as = []
    for name in SMALL_QUESTIONS:
        with open(os.path.join(folder, name + ".md"), encoding="utf-8") as prompt:
            # Its text with their words in its places.
            asked_as.append(re.compile(".*".join(map(re.escape, re.split(r"\{[a-z]+\}", prompt.read().strip()))), re.DOTALL))
    for request in requests:
        body = request.get("body", request)
        first = str(((body.get("messages") or [{}])[0]).get("content")).strip()
        if body.get("tools") or not any(one.fullmatch(first) for one in asked_as):
            yield request


def answered_line(messages, report, text, requests):
    """Scene 1's core, also scene 2's: the line, one decision, a spoken answer in time."""
    lines = [m for m in heard_lines(messages) if not text or text.lower() in m.payload["text"].lower()]
    if not report.check(bool(lines), "the-line", f"heard at n={lines[0].n}" if lines else "no `voice/heard` line in the recording"):
        return None
    line = lines[0]
    later_lines = [m for m in heard_lines(messages) if m.at_us > line.at_us]
    until = later_lines[0].at_us if later_lines else float("inf")
    decisions = [m for m in on(messages, "mind/decision")
                 if m.payload.get("cause") == "line" and line.at_us <= m.at_us < until]
    report.check(len(decisions) == 1, "one-decision",
                 f"`mind/decision` for the line: {len(decisions)} ({ns(decisions)})")
    said = [m for m in decisions if m.payload.get("said")]
    report.check(bool(said), "decided-to-speak", "the decision says `said: true`" if said else "no decision with `said: true`")
    answers = [(m, at_us) for m in voice_did(messages) for at_us in [words_began(messages, m)]
               if at_us is not None and line.at_us <= at_us < until]
    if report.check(bool(answers), "spoken", f"the voice's outcome `did` at n={answers[0][0].n}" if answers
                    else "no `robot/outcome` from the voice with `did` for words `voice/state` shows begun after the line"):
        late_ms = (answers[0][1] - line.at_us) / 1000
        report.check(late_ms <= ANSWER_MS, "in-time", f"speech began {late_ms:.0f} ms after the line (at most {ANSWER_MS})")
    if requests is not None:
        # As the person's words: the next talk's ask tells of the line again, in what was said before it.
        sent = [r for r in requests if any(m.get("role") == "user" and line.payload["text"].lower() in request_text(m)
                                           for m in r.get("body", r).get("messages") or [])]
        report.check(len(sent) == 1, "one-model-call", f"the scripted model was asked with the line {len(sent)} time(s)")
    return line, decisions, requests


def scene_line(messages, report, args, requests):
    answered_line(messages, report, args.line, requests)


def scene_posture(messages, report, args, requests):
    got = answered_line(messages, report, args.line or "standing", requests)
    if not got:
        return
    line, decisions, _ = got
    at = decisions[0].at_us if decisions else line.at_us
    posture = latest_before(messages, "body/posture", at)
    report.check(posture is not None and posture.payload.get("stand") == args.stand, "body-posture",
                 f"`body/posture` before the decision: {posture.payload.get('stand') if posture else None} (want {args.stand})")
    world = latest_before(messages, "world/state", at)
    stand = (((world.payload.get("self") or {}).get("posture") or {}).get("stand")) if world else None
    report.check(stand == args.stand, "world-posture", f"`world/state.self.posture.stand` the mind could read: {stand} (want {args.stand})")
    if requests is not None:
        sent = [r for r in requests if line.payload["text"].lower() in request_text(r)]
        report.check(any(carries_stand(r, args.stand) for r in sent), "posture-in-the-call",
                     f"the model call for the line carries the world view's `stand: {args.stand}`")


def says(m):
    """Whether an outcome is the lamp speaking: the voice's own, or one whose act is a say (the plain words'
    outcome, which the choice or the skill writes). A glow or a nod for the same decision is no saying.
    The act leads its name (`say`, `say.task-news` as pai-skills names it, `move.nod`, `light.glow`)."""
    act = (m.payload.get("what") or "").split(".")[0]
    return m.payload.get("who") == "voice" or act == "say"


def due_reminder(messages, report):
    """A reminder fell due while someone talked: the first `schedule/due` with one pending."""
    due = [m for m in on(messages, "schedule/due") if m.payload.get("pending")]
    if not need(report, due, "due", "`schedule/due` with a reminder pending"):
        return None
    at_us = scene_at(messages, due[0])
    talking = inside(speaking_spans(messages), at_us)
    report.check(talking, "due-while-speaking", f"it fell due at n={due[0].n}, " +
                 ("while the person spoke" if talking else "when nobody spoke: the scene doesn't make the case"))
    return due[0], at_us


def scene_reminder(messages, report, args, requests):
    """A due reminder is a talk the mind asks `pai-act` for, under an id that begins `due-`: it waits for the talk's pause
    (the PM, 23 Dec 04:04), is said once, soon after it, and is then done in the schedule."""
    found = due_reminder(messages, report)
    if not found:
        return
    due, due_us = found
    said = [m for m in on(messages, "robot/outcome")
            if m.payload.get("outcome") == "did" and str(m.payload.get("ask")).startswith("due-")]
    asks = {m.payload.get("ask") for m in said}
    report.check(len(asks) == 1, "said-once", f"the reminder was said {len(asks)} time(s) ({ns(said)})")
    if not said:
        return
    began = words_began(messages, said[0])
    if not report.check(began is not None, "words-seen", "`voice/state` shows when its words began" if began is not None
                        else "`voice/state` never shows when its words began"):
        return
    spans = speaking_spans(messages)
    over = inside(spans, began)
    report.check(not over, "not-over-the-person", "said while nobody spoke" if not over else "said while the person spoke")
    pause = next((end for start, end in spans if start <= due_us < end), due_us)
    if not over:
        ms = (began - pause) / 1000
        report.check(ms <= ANSWER_MS, "at-the-pause", f"its words began {ms:.0f} ms after the talk ended (at most {ANSWER_MS})")
    after = [m for m in on(messages, "schedule/due") if (m.n or 0) > (due.n or 0)]
    done_at = next((i for i, m in enumerate(after) if m.payload.get("pending") == 0), None)
    kept = done_at is not None and all(m.payload.get("pending") == 0 for m in after[done_at:])
    report.check(kept, "done-in-the-schedule", f"nothing pending from n={after[done_at].n} to the end" if kept
                 else "the reminder is still pending after it was said")


def scene_reminder_stalled(messages, report, args, requests):
    """The same with a model that has no words: the reminder is then said in plain ones, as soon."""
    scene_reminder(messages, report, args, requests)


def scene_reminder_asked(messages, report, args, requests):
    """Somebody asks of the reminder as it falls due: it is told as they end, and then their line is answered, which doesn't tell it again."""
    due = [m for m in on(messages, "schedule/due") if m.payload.get("pending")]
    heard = [m for m in on(messages, "hearing/line") if m.payload.get("final", True)]
    if not need(report, due, "due", "`schedule/due` with a reminder pending") or not need(report, heard, "line", "the person's line"):
        return
    begun = [m for m in on(messages, "hearing/turn") if m.payload.get("line") == heard[0].payload.get("line")]
    under_way = bool(begun) and begun[0].n < due[0].n < heard[0].n
    report.check(under_way, "due-in-the-line", f"it fell due at n={due[0].n}, the line heard at n={heard[0].n}")
    said = [m for m in on(messages, "voice/line") if m.payload.get("by") == "lamp" and m.n > due[0].n]
    line = heard[0].payload.get("line")
    first = bool(said) and said[0].payload.get("own") == "reminder"
    report.check(first, "rings-first", f"the lamp's first words after that are the reminder's own ({ns(said[:1])})")
    answers = [m for m in said if m.payload.get("answers") == line]
    report.check(len(answers) == 1, "answered", f"{len(answers)} line(s) of the lamp's answer theirs ({ns(answers)})")
    told = [m for m in said if "call" in str(m.payload.get("text")).lower()]
    report.check(len(told) == 1, "told-once", f"{len(told)} line(s) after it fell due tell of the call ({ns(told)})")
    last = on(messages, "schedule/due")[-1]
    report.check(last.payload.get("pending") == 0, "done-in-the-schedule", f"{last.payload.get('pending')} pending at the end (n={last.n})")


def scene_asked_at_a_pause(messages, report, args, requests):
    """The same, with their answer begun at a pause just before the reminder's words are there: it is asked anew, and the news told once."""
    paused = [m for m in on(messages, "hearing/line") if m.payload.get("until_us") and not m.payload.get("final", True)]
    due = [m for m in on(messages, "schedule/due") if m.payload.get("pending")]
    if not need(report, paused, "pause", "a pause in their line") or not need(report, due, "due", "a reminder pending"):
        return
    report.check(due[0].n < paused[0].n, "paused-as-due", f"due at n={due[0].n}, the pause at n={paused[0].n}")
    scene_reminder_asked(messages, report, args, requests)


def scene_need_as_it_rings(messages, report, args, requests):
    """Somebody in need says so as what they set falls due: their answer is the lamp's first word, whole, and what they set is told behind it, once."""
    due = [m for m in on(messages, "schedule/due") if m.payload.get("pending")]
    heard = [m for m in on(messages, "hearing/line") if m.payload.get("final", True)]
    if not need(report, due, "due", "`schedule/due` with a reminder pending") or not need(report, heard, "line", "the person's line"):
        return
    line = heard[0].payload.get("line")
    begun = [m for m in on(messages, "hearing/turn") if m.payload.get("line") == line]
    report.check(bool(begun) and begun[0].n < due[0].n < heard[0].n, "due-in-the-line", f"it fell due at n={due[0].n}, the line heard at n={heard[0].n}")
    said = [m for m in on(messages, "voice/line") if m.payload.get("by") == "lamp" and m.n > due[0].n]
    lines = {m.payload.get("line") for m in heard}
    theirs = [m for m in said if m.payload.get("answers") in lines]
    report.check(bool(theirs) and said[0] is theirs[0], "answered-first", f"the lamp's first words after that answer them ({ns(said[:1])})")
    text = " ".join(str(m.payload.get("text")) for m in theirs)
    report.check(any(place in text for place in places_to_turn()), "a-place-to-turn", f"with the line with a place to turn ({ns(theirs)})")
    rang = [m for m in said if m.payload.get("own") == "reminder"]
    report.check(len(rang) == 1 and bool(theirs) and rang[0].n > theirs[-1].n, "told-behind-it", f"what they set was told {len(rang)} time(s) ({ns(rang)}), and once behind it is right")


def scene_need_and_a_call(messages, report, args, requests):
    """The same, and they call the lamp right behind it: whichever line its answer goes by, nothing rings before that is over."""
    heard = [m for m in on(messages, "hearing/line") if m.payload.get("final", True)]
    if need(report, heard[1:], "call", "a second line of theirs"):
        scene_need_as_it_rings(messages, report, args, requests)


def scene_asked_while_writing(messages, report, args, requests):
    """Two questions after one whose answer was still being written: both are answered."""
    heard = on(messages, "hearing/line")
    if not need(report, heard[2:], "lines", "the person's three lines"):
        return
    said = [m for m in on(messages, "voice/line") if m.payload.get("by") == "lamp"]
    for at, name in ((1, "second"), (2, "third")):
        line = heard[at].payload.get("line")
        answers = [m for m in said if m.payload.get("answers") == line]
        report.check(bool(answers), f"{name}-answered", f"the {name} line, heard at n={heard[at].n}, has {len(answers)} answer(s) ({ns(answers)})")
    # Those that wait stand in the talk before the newest, each once.
    said_to_it = [(m.payload.get("words") or "").lower() for m in heard[:3]]
    twice = [r for r in requests or [] for t in texts(r, newest=True) if any(w and t.count(w) > 1 for w in said_to_it)]
    report.check(not twice, "each-told-once", f"{len(twice)} request(s) have a line twice")


def scene_light_at_its_lowest(messages, report, args, requests):
    """A light at its lowest, asked to go lower after "There, a bit dimmer." was said: its end says that nothing changed, and the lamp
    puts its words right. The step up that follows changes it, and nothing more is said. Each end tells the light before and
    after, each from where the one before it left it, in the list of what happened too."""
    heard = heard_lines(messages)
    if not need(report, heard[2:], "lines", "the person's three lines"):
        return
    # The lamp's own signs, as it is called, are asked for by itself.
    own = {m.payload.get("id") for m in on(messages, "act/request") if m.payload.get("from") == "expression"}
    ends = [m for m in on(messages, "act/progress") if m.payload.get("status") == "done" and str(m.payload.get("what")).startswith("light.")
            and m.payload.get("id") not in own]
    spoken = [m for m in on(messages, "voice/line") if m.payload.get("by") == "lamp"]
    until = [m.recv_us for m in heard[1:]] + [float("inf")]
    def of(found, n):
        return [m for m in found if heard[n].recv_us < m.recv_us < until[n]]
    effects = [[m.payload.get("effect") for m in of(ends, n)] for n in range(3)]
    said = [" ".join(str(m.payload.get("text")) for m in of(spoken, n)).lower() for n in range(3)]
    report.check(effects[1] == ["already"], "end-says-so", f"the light at its lowest ended done, effect: {effects[1] or 'no end'}")
    report.check("a bit dimmer" in said[1] and "as dim as i go" in said[1], "put-right", f"said: {said[1] or 'nothing'}")
    report.check(effects[2] == ["changed"], "a-step-is-a-step", f"the light a step up ended done, effect: {effects[2] or 'no end'}")
    report.check("a bit brighter" in said[2] and "as dim" not in said[2] and "okay" not in said[2], "no-more-words", f"said: {said[2] or 'nothing'}")
    steps = [[(c.get("was"), c.get("now")) for c in m.payload.get("changes") or [] if c.get("thing") == "your light"] for m in ends]
    whole = len(steps) == 3 and all(len(step) == 1 for step in steps)
    follow = whole and steps[0][0][1] == steps[1][0][0] == steps[1][0][1] == steps[2][0][0] != steps[2][0][1]
    report.check(follow, "before-and-after", f"the light at each end, before and after: {steps}")
    listed = {e.get("ref"): (e.get("went") or {}).get("changes") for m in on(messages, "world/state") for e in (m.payload.get("happened") or {}).get("entries") or []}
    lost = [m.payload["id"] for m in ends if listed.get(m.payload["id"]) != m.payload.get("changes")]
    report.check(not lost, "kept-in-the-list", f"ends whose before and after isn't in what happened: {lost or 'none'}")


def looked_back(world):
    """Someone near faces the lamp, as the world view says it (today's
    `facing_lamp` while it has no `people[]`)."""
    people = world.payload.get("people")
    if people is not None:
        return any(p.get("facing") and p.get("near") for p in people)
    return (world.payload.get("facing_lamp") or 0) > 0


def task_acts(decision):
    """The decision's acts of the tasks (`MindAct`, contract 0.6): [verb, setting], the setting `accepted` or the
    refusal's code."""
    return [(a.get("verb"), a.get("setting")) for a in decision.payload.get("acts") or [] if a.get("actor") == "tasks"]


def scene_task(messages, report, args, requests):
    """Scene 11: an agent task is handed over because the person asks for it. The ask's decision runs it, and the whole
    recording has exactly one run ended by the tasks: `did`, its `ask` an act of that decision and its `cause` the line.
    What came on which line is by the recording's order (`n`), not by time, so it holds whichever clock the mind
    stamps its decisions on (`one-clock` judges that)."""
    lines = heard_lines(messages)
    asks = [m for m in lines if not args.line or args.line.lower() in m.payload["text"].lower()]
    if not report.check(bool(asks), "the-ask", f"heard at n={asks[0].n}" if asks else "no `voice/heard` line"):
        return
    ask = asks[0]
    decisions = [m for m in on(messages, "mind/decision") if m.payload.get("cause") == "line" and m.n > ask.n]
    ran = [m for m in decisions if ("run", "accepted") in task_acts(m)]
    if not report.check(len(ran) == 1, "run-on-the-asking", f"the ask's decision ran it, accepted ({ns(ran)})"
                        if len(ran) == 1 else f"{len(ran)} decisions with an accepted run "
                        f"(acts of the tasks: {[task_acts(m) for m in decisions]})"):
        return
    decision = ran[0].payload
    line = decision.get("cause_id")
    runs = [m for m in on(messages, "robot/outcome") if m.payload.get("who") == "tasks"
            and (m.payload.get("what") or "").partition(".")[0] == "run"]
    act = re.compile(re.escape(decision.get("id") or "") + r"-a\d+")
    did = [m for m in runs if m.n > ask.n and m.payload.get("outcome") == "did" and line
           and m.payload.get("cause") == line and act.fullmatch(m.payload.get("ask") or "")]
    report.check(len(runs) == 1 and len(did) == 1, "task-did",
                 f"the recording's one run ended `did` from the tasks, the ask's act, caused by its line ({ns(did)})"
                 if len(runs) == 1 and did
                 else f"the runs the tasks ended: {[(m.n, m.payload.get('ask'), m.payload.get('outcome'), m.payload.get('cause')) for m in runs]}"
                 f" (wanted exactly one: `did`, an act of {decision.get('id')}, cause {line})")
    begun_once(messages, report)
    # The agents' news back (#11876, the System 2 arrows): the run's task said working on `tasks/status`, read by
    # pai-world into `world/state`'s `tasks_running`, and settled again by the run's end.
    states = [m for m in on(messages, "world/state") if m.n > ask.n]
    end = did[0].n if did else None
    working = [m for m in states if (m.payload.get("tasks_running") or 0) >= 1 and (end is None or m.n < end)]
    report.check(bool(working), "news-running",
                 f"world/state says a task running after the ask (n={working[0].n})" if working
                 else "no world/state after the ask says a task running before the run ended")
    if working:
        settled = [m for m in states if m.n > working[0].n and (m.payload.get("tasks_running") or 0) == 0]
        report.check(bool(settled), "news-settled",
                     f"world/state says none running again (n={settled[0].n})" if settled
                     else "world/state still says a task running at the recording's end")
    work_told_once(messages, report)


def work_told_once(messages, report):
    """What came of work somebody asked for aloud is owed to them until they heard it (0.261): `tasks/progress` has the
    number of its last word (`untold`), the lamp asks for one talk of it at a time, one of them is heard whole, and then
    the number is gone and it isn't told again."""
    def owed(m):
        return any(w.get("untold") is not None for w in m.payload.get("tasks") or [])

    told = on(messages, "tasks/progress")
    first = next((m for m in told if owed(m)), None)
    if not need(report, [first] if first else [], "work-owed", "`tasks/progress` with work nobody told them of"):
        return
    ends = [m for m in on(messages, "robot/outcome") if m.payload.get("what") == "talk"
            and (m.payload.get("ask") or "").startswith("work-")]
    # Asked for it once more, the lamp keeps quiet as they have had it: that is no telling.
    ends = [m for m in ends if (m.payload.get("outcome"), m.payload.get("why")) != ("dropped", "already_said")]
    heard = [m for m in ends if m.payload.get("outcome") == "did"]
    report.check(len(heard) == 1 and ends[-1] is heard[0], "work-told-once",
                 f"told once, heard whole at n={heard[0].n}" if len(heard) == 1 and ends[-1] is heard[0]
                 else f"its tellings ended {[(m.n, m.payload.get('outcome')) for m in ends]}, wanted one `did`, the last")
    left = bool(heard) and not owed(told[-1])
    report.check(left, "work-let-go", "told, it is owed no more" if left else "it is still owed at the recording's end")


def scene_task_write(messages, report, args, requests):
    """As `task`, with something to write."""
    scene_task(messages, report, args, requests)


def scene_task_plan(messages, report, args, requests):
    """As `task`, with something to plan."""
    scene_task(messages, report, args, requests)


def scene_task_stop_late(messages, report, args, requests):
    """As `task-stop`, with an agent that confirms the stop only after the answer: the stop's act says `unconfirmed`."""
    scene_task_stop(messages, report, args, requests, answered="unconfirmed")


def scene_task_stop(messages, report, args, requests, answered="accepted"):
    """Work under way is stopped by the person's word alone. One run begins on the asking; the first decision after the
    line that stops it has an act of the tasks `stop`, `accepted`; and the run then ends once, `cut`, from the tasks."""
    lines = heard_lines(messages)
    stops = [m for m in lines if "stop" in m.payload["text"].lower()]
    if not report.check(bool(stops), "the-stop", f"heard at n={stops[0].n}" if stops else "no line that stops it"):
        return
    line = stops[0]
    decisions = [m for m in on(messages, "mind/decision") if m.payload.get("cause") == "line"]
    began = [m for m in decisions if m.n < line.n and ("run", "accepted") in task_acts(m)]
    report.check(len(began) == 1, "under-way", f"one run began before it ({ns(began)})" if len(began) == 1
                 else f"{len(began)} runs began before the stop")
    stopped = [m for m in decisions if m.n > line.n and ("stop", answered) in task_acts(m)]
    report.check(len(stopped) == 1, "stopped", f"the stop's own decision has it `{answered}` ({ns(stopped)})" if len(stopped) == 1
                 else f"acts of the tasks after the stop: {[task_acts(m) for m in decisions if m.n > line.n]}")
    ends = [m for m in on(messages, "robot/outcome") if m.payload.get("who") == "tasks"
            and (m.payload.get("what") or "").partition(".")[0] == "run"]
    cut = len(ends) == 1 and ends[0].n > line.n and ends[0].payload.get("outcome") == "cut"
    report.check(cut, "run-cut", f"the run ended `cut`, {(ends[0].at_us - line.at_us) / 1e6:.1f} s after the line" if cut
                 else f"the runs the tasks ended: {[(m.n, m.payload.get('outcome')) for m in ends]}"
                 f" (wanted one, `cut`, after n={line.n})")


def task_ends(messages):
    """How the runs of the tasks ended: (ask, outcome, message), as the recording has them."""
    return [(m.payload.get("ask"), m.payload.get("outcome"), m) for m in on(messages, "robot/outcome")
            if m.payload.get("who") == "tasks" and (m.payload.get("what") or "").partition(".")[0] == "run"]


# How the talk is asked to tell what came of a job (`WORK_ASK`, `pai-mind`); the scenes' scripts wait for it too.
TELLS_WORK = "there is news of a job"


def work_told(requests, words):
    """The work as the talk was told it when it was first asked with `words` in the newest line: one line for each,
    None when it was never asked. What a call before it answered of the same work (`going`) is no such line."""
    ask = next((r for r in requests or [] if any(words in t for t in texts(r, newest=True))), None)
    return ask and [line for t in texts(ask) for line in t.splitlines() if re.search(r"^- .*\(number \d+\), asked for", line)]


def scene_task_two(messages, report, args, requests):
    """Two jobs at once: each begins on its own asking, the second as work beside the first, and ends once; asked about in between, the talk is told both as under way; the one
    stopped by name is the one that ends `cut`, and the other goes on to its end, which is told once."""
    decisions = [m for m in on(messages, "mind/decision") if m.payload.get("cause") == "line"]
    ran = [m for m in decisions if ("run", "accepted") in task_acts(m)]
    if not report.check(len(ran) == 2, "two-begun", f"two jobs began, each on its asking ({ns(ran)})" if len(ran) == 2
                        else f"{len(ran)} jobs began"):
        return
    # Work of theirs is going, and this is other work: it begins, with one call.
    asked = [setting for verb, setting in task_acts(ran[1]) if verb == "run"]
    report.check(asked == ["accepted"], "beside-what-goes", f"the second was asked for as {asked}")
    first, second = (m.payload.get("id") for m in ran)
    stop = next((m for m in heard_lines(messages) if "stop the packing list" in m.payload["text"].lower()), None)
    if not report.check(stop is not None, "the-stop", f"heard at n={stop.n}" if stop else "no line that stops one"):
        return
    told = work_told(requests, "what are you working on")
    if report.check(told is not None, "asked-between", "the talk was asked while both went on" if told is not None else "the talk was never asked"):
        both = [any(words in line and "under way" in line for line in told) for words in ("tidy my notes", "packing list")]
        report.check(all(both) and len(told) == 2, "told-both", f"it was told: {told}")
    ends = task_ends(messages)
    of = lambda ident: [(outcome, m) for ask, outcome, m in ends if str(ask).startswith(f"{ident}-")]
    cut, went_on = of(second), of(first)
    ok = [how for how, _ in cut] == ["cut"] and cut[0][1].n > stop.n
    report.check(ok, "the-one-named-ends", f"the packing list ended `cut`, {(cut[0][1].at_us - stop.at_us) / 1e6:.1f} s after the line" if ok
                 else f"the packing list ended {[how for how, _ in cut]}")
    ok = [how for how, _ in went_on] == ["did"] and went_on[0][1].n > stop.n
    report.check(ok, "the-other-goes-on", f"the notes ended `did`, {(went_on[0][1].at_us - stop.at_us) / 1e6:.1f} s after it" if ok
                 else f"the notes ended {[how for how, _ in went_on]}")
    report.check(len(ends) == 2, "each-ends-once", f"{len(ends)} runs ended")
    work_told_once(messages, report)


def two_jobs(messages, report):
    """Two jobs as `tasks/progress` has them, over its tellings: (message, the first, the second)."""
    told = [m for m in on(messages, "tasks/progress") if len(m.payload.get("tasks") or []) >= 2]
    need(report, told, "two-asked", "`tasks/progress` with two jobs")
    return [(m, *sorted(m.payload["tasks"], key=lambda w: w["id"])[:2]) for m in told]


def job_begun(work):
    return work["status"] == "started" and work.get("waits_for") is None


def two_ends(messages, report, pairs, wanted):
    """The two end as `wanted`, each once, and he is told of each that came to its own end, once."""
    ends = [how for _, how, _ in task_ends(messages)]
    stands = [work["status"] for work in pairs[-1][1:]]
    report.check(stands == wanted and len(ends) == 2, "each-ends-once", f"they stand {stands} after {len(ends)} ends, wanted {wanted}")
    heard = [m for m in on(messages, "robot/outcome") if m.payload.get("what") == "talk" and m.payload.get("outcome") == "did"
             and (m.payload.get("ask") or "").startswith("work-")]
    owed = [work["id"] for work in pairs[-1][1:] if work.get("untold") is not None]
    report.check(len(heard) == wanted.count("done") and not owed, "each-told-once",
                 f"told {len(heard)} times of {wanted.count('done')} that ended by themselves, {len(owed)} still owed")


def scene_task_both(messages, report, args, requests):
    """Two jobs of an agent that does them side by side end at the same moment: he is told of each, once."""
    pairs = two_jobs(messages, report)
    if not pairs:
        return
    both = [m for m, one, two in pairs if job_begun(one) and job_begun(two)]
    report.check(bool(both), "side-by-side", f"both under way from n={both[0].n}" if both else "never both under way")
    two_ends(messages, report, pairs, ["done", "done"])


def task_waits(messages, report, second_waits_then, wanted):
    """Two jobs of an agent that does one at a time, as `tasks/progress` has them: they are never both under way, the second says that
    it waits its turn, and it begins only once the first is over (`second_waits_then`: whether it ever does). They end as `wanted`, each
    once, and he is told of each that came to its own end, once."""
    pairs = two_jobs(messages, report)
    if not pairs:
        return
    begun = job_begun
    both = [m for m, one, two in pairs if begun(one) and begun(two)]
    report.check(not both, "one-at-a-time", f"never both under way, over {len(pairs)} tellings" if not both else f"both under way at {ns(both)}")
    waits = [m for m, one, two in pairs if begun(one) and two.get("waits_for") == "turn"]
    report.check(bool(waits), "the-second-waits", f"it said so from n={waits[0].n}" if waits else "the second never said that it waits its turn")
    went = [m for m, _, two in pairs if begun(two)]
    over = next((m for m, one, _ in pairs if one["status"] != "started"), None)
    ok = bool(went) == second_waits_then and (not went or over is not None and over.n <= went[0].n)
    report.check(ok, "its-turn-comes" if second_waits_then else "never-began", f"the second began at {ns(went[:1])}, the first was over at {over and over.n}")
    two_ends(messages, report, pairs, wanted)


def scene_task_waits(messages, report, args, requests):
    """Two jobs asked for in one line. Asked in the middle, the talk is told the first as under way and the second as not begun."""
    task_waits(messages, report, True, ["done", "done"])
    told = work_told(requests, "what are you working on")
    if report.check(told is not None, "asked-between", "the talk was asked while one waited" if told is not None else "the talk was never asked"):
        right = [any(words in line and stands in line for line in told)
                 for words, stands in (("tidy my notes", "under way"), ("packing list", "taken, waiting for the agent"))]
        report.check(all(right) and len(told) == 2, "told-which-waits", f"it was told: {told}")


def scene_task_waits_stopped(messages, report, args, requests):
    """The one that waits is stopped: it never began, and the first goes on to its own end."""
    task_waits(messages, report, False, ["done", "stopped"])


def scene_task_waits_next(messages, report, args, requests):
    """The one under way is stopped: the one that waited begins, and comes to its own end."""
    task_waits(messages, report, True, ["stopped", "done"])


def scene_task_fails(messages, report, args, requests):
    """A job its agent can't do ends `failed`, once, and is told once without an ask; asked how it went, the talk is told that it failed."""
    ran = [m for m in on(messages, "mind/decision") if ("run", "accepted") in task_acts(m)]
    report.check(len(ran) == 1, "under-way", f"one job began ({ns(ran)})" if len(ran) == 1 else f"{len(ran)} jobs began")
    ends = task_ends(messages)
    line = next((m for m in heard_lines(messages) if "how did it go" in m.payload["text"].lower()), None)
    ok = [how for _, how, _ in ends] == ["failed"] and line is not None and ends[0][2].n < line.n
    report.check(ok, "run-failed", "the job ended `failed`, before he asked" if ok else f"the job ended {[how for _, how, _ in ends]}")
    settled = [m for m in on(messages, "world/state") if ends and m.n > ends[0][2].n and (m.payload.get("tasks_running") or 0) == 0]
    report.check(bool(settled), "news-settled", "world/state says none running after it" if settled else "world/state still says one running")
    told = work_told(requests, "how did it go")
    if report.check(told is not None, "asked-after", "the talk was asked how it went" if told is not None else "the talk was never asked"):
        report.check(len(told) == 1 and "failed" in told[0] and "done" not in told[0], "told-that-it-failed", f"it was told: {told}")
    telling = [t for r in requests or [] for t in texts(r, newest=True) if TELLS_WORK in t]
    right = bool(telling) and all('"stands":"failed"' in t for t in telling)
    report.check(right, "tells-that-it-failed", "the lamp was asked to tell that it failed" if right else f"asked to tell: {telling}")
    work_told_once(messages, report)


def scene_task_long(messages, report, args, requests):
    """A result longer than `tasks/progress` holds is told by a model that was given all of it; asked for the whole list,
    the talk reads the rest from `pai-tasks`, and says it."""
    last = "train sp3"
    works = [w for m in on(messages, "tasks/progress") for w in m.payload.get("tasks") or [] if w.get("note")]
    if not report.check(bool(works), "it-ended", f"with its answer, {len(works)} times" if works else "no work with an answer on `tasks/progress`"):
        return
    cut = all(w["note"].endswith("…") and last not in w["note"].lower() for w in works)
    report.check(cut, "topic-has-its-beginning", "the topic has the beginning alone" if cut else "the list ends on the topic: the scene shows nothing")
    telling = [t for r in requests or [] for t in texts(r, newest=True) if TELLS_WORK in t]
    right = bool(telling) and all(last in t for t in telling)
    report.check(right, "told-knowing-all", "the lamp was asked to tell it with the whole list" if right else f"asked to tell: {telling}")
    read = [t for r in requests or [] for t in texts(r, newest=True) if last in t and TELLS_WORK not in t]
    report.check(bool(read), "read-whole", "asked for the whole list, the talk was given its end" if read else "the talk was never given the list's end")
    work_told_once(messages, report)


def news_asked(requests):
    """The requests that ask the model to tell what came of a job."""
    return [r for r in requests or [] if any("there is news of a job" in t for t in texts(r, newest=True))]


# A turn is given in the breath before their last line, and its words wait for the end of it: the line and its breath.
SAID_IN_A_BREATH_S = 6.5


def lines_heard(messages):
    """The lamp's lines, without the tries that were cut before a word of them came out: those told nothing."""
    unheard = {m.payload.get("id") for m in on(messages, "act/progress") if m.payload.get("status") == "stopped" and m.payload.get("heard") == 0}
    return [m for m in on(messages, "voice/line") if m.payload.get("by") == "lamp"
            and not (m.payload.get("cut") and m.payload.get("ask") in unheard)]


def told_plainly(messages):
    """The lines that told a job in the plain words, made from the person's own."""
    return [m.n for m in on(messages, "voice/line") if (m.payload.get("text") or "").startswith("What you asked for is done")]


def scene_task_long_cut(messages, report, args, requests):
    """A line in the middle of a long result is answered first; the rest is told after it, by a model that knows what was heard."""
    asked = news_asked(requests)
    # Asked while they still speak, its words may be let go unheard. That costs a question and no person anything: told, not judged.
    report.check(len(asked) > 1, "asked-again", f"the model was asked {len(asked)} time(s) to tell it")
    if len(asked) > 2:
        report.say("WARN", "asked-for-nothing", f"{len(asked) - 2} time(s) the model wrote words for it that nobody heard")
    knows = len(asked) > 1 and all(any("here are the trains" in t for t in texts(r)) for r in asked[1:])
    report.check(knows, "knows-what-was-heard", "the second time it was told how the first began" if knows else "it wasn't told what they had heard")
    lines = lines_heard(messages)
    at = {name: next((m for m in lines if words in (m.payload.get("text") or "")), None)
          for name, words in (("first", "Here are the trains"), ("time", "ten in the morning"), ("rest", "Where was I"))}
    if not report.check(all(at.values()), "all-three-said", f"not said: {[name for name, m in at.items() if m is None]}" if not all(at.values())
                        else "the beginning, the time and the rest were said"):
        return
    report.check(at["first"].at_us < at["time"].at_us < at["rest"].at_us, "answered-first", "the time came before the rest"
                 if at["time"].at_us < at["rest"].at_us else "the rest came before the time")
    # The voice tells its words in one line or in several: what counts is that the last of them was heard.
    end = next((m for m in lines if m.at_us >= at["rest"].at_us and not m.payload.get("cut") and "That was the last of the trains" in m.payload["text"]), None)
    whole = end is not None
    report.check(whole, "rest-to-its-end", "the rest was told to its end" if whole else "the rest was cut or has no end")
    cut = [m for m in lines if m.at_us < at["time"].at_us and m.payload.get("cut") and "Train 1 leaves" in m.payload["text"]]
    report.check(bool(cut), "cut-in-the-middle", "their line cut the telling" if cut else "their line cut nothing: the scene shows nothing")
    again = [m.n for m in lines if m.at_us > (end or at["rest"]).at_us and "Train " in (m.payload.get("text") or "")] + told_plainly(messages)
    report.check(not again, "over-then", "nothing of it was said after that" if not again else f"said again: {again}")


def scene_task_long_company(messages, report, args, requests):
    """As `task-long-talk`, with somebody who comes in: worded anew at most once, and only after they came."""
    scene_task_long_talk(messages, report, args, requests, most=2)
    came = next((m for m in on(messages, "world/state") if (m.payload.get("people_in_view") or 0) > 1), None)
    if not report.check(came is not None, "somebody-came", "two people in view" if came else "never two people in view"):
        return
    asked = news_asked(requests)
    late = all(r["scene_us"] > came.at_us for r in asked[1:])
    report.check(late, "anew-for-company-alone", f"asked {len(asked)} time(s); the second after they came" if late else "asked again before anybody came")


def scene_task_long_talk(messages, report, args, requests, most=1):
    """A job ends while somebody talks on for two minutes: its 4,000 letters are told after them, once and to the end, in the
    words the model was asked for once."""
    ends = task_ends(messages)
    sounds = [m for m in on(messages, "hearing/line") if m.payload.get("final") and ends and m.at_us > ends[0][2].at_us]
    if not report.check(bool(sounds) and sounds[-1].at_us - ends[0][2].at_us > 60_000_000, "talks-on",
                        "a voice went on for more than a minute after the job had ended" if sounds else "nobody talked after the job ended"):
        return
    asked = news_asked(requests)
    report.check(1 <= len(asked) <= most, "asked-once" if most == 1 else "asked-twice-at-most", f"the model was asked {len(asked)} time(s) for its words")
    lines = [m for m in on(messages, "voice/line") if m.payload.get("by") == "lamp" and m.at_us > ends[0][2].at_us]
    said = [m for m in lines_heard(messages) if m.at_us > ends[0][2].at_us]
    words = " ".join(m.payload.get("text") or "" for m in said)
    first, last = words.count("Here are the trains"), words.count("That was the last of the trains")
    report.check(first == 1 and last == 1, "told-to-its-end", f"its beginning was said {first} time(s), its end {last}, in {len(said)} line(s); {len(lines) - len(said)} more were cut before a word was heard")
    plain = told_plainly(messages)
    report.check(not plain, "not-again-in-plain-words", "never told in the plain words as well" if not plain else f"told in the plain words too: {plain}")
    missing = [n for n in range(1, 25) if words.count(f"Train {n} leaves") != 1]
    report.check(not missing, "every-part-once", "each of the 24 trains was told once" if not missing else f"not told once: {missing}")
    # `voice/line` comes as a line is over; how long its talk took, from its turn on, stands on the talk's end.
    begun = [m.at_us - (m.payload.get("took_ms") or 0) * 1000 for m in on(messages, "act/progress")
             if m.payload.get("status") == "done" and said and m.payload.get("id") == said[0].payload.get("ask")]
    late = (begun[0] - sounds[-1].at_us) / 1e6 if begun else None
    report.check(late is not None and late > -SAID_IN_A_BREATH_S, "after-them", f"its turn began {late:.1f} s after their last line" if begun else "it was never told")


# The stream (Dec 22 design): `thought/step`, what reaches the actors, and the first minute.

def step_id(m):
    return m.payload.get("id")


def steps(messages):
    return on(messages, STEP_TOPIC)


def steps_well_made(messages, report):
    """Every step has its id, its cause, the nine answers as short text and only the listed kinds of action."""
    found = steps(messages)
    if not report.check(bool(found), "steps", f"{len(found)} `{STEP_TOPIC}` ({ns(found[:3])}...)" if found
                        else f"no `{STEP_TOPIC}` in the recording"):
        return found
    bad = []
    for m in found:
        answers = m.payload.get("answers") or {}
        actions = m.payload.get("actions")
        if not step_id(m) or m.payload.get("cause") not in ("change", "clock") or not isinstance(actions, list):
            bad.append((m.n, "id, cause or actions"))
        elif any(not isinstance(answers.get(name), str) for name in STEP_ANSWERS):
            bad.append((m.n, "an answer missing"))
        elif any(a.get("kind") not in STEP_KINDS for a in actions):
            bad.append((m.n, f"a kind not listed: {[a.get('kind') for a in actions]}"))
    report.check(not bad, "steps-well-made", f"all {len(found)} have an id, a cause, nine answers and listed kinds"
                 if not bad else f"{len(bad)} don't: {bad[:3]}")
    ids = [step_id(m) for m in found]
    report.check(len(ids) == len(set(ids)), "one-step-each", "each step id said once" if len(ids) == len(set(ids))
                 else f"{len(ids) - len(set(ids))} step ids said twice")
    return found


def events(messages, *kinds):
    return [m for m in on(messages, "world/events") if m.payload.get("kind") in kinds]


def need(report, found, name, what):
    return report.check(bool(found), name, f"{what} at n={found[0].n}" if found else f"no {what} in the recording")


def step_on_change(messages, report, after, speed, name):
    """The first step caused by a change that comes after the message `after`, within the bound."""
    within = STEP_AFTER_CHANGE_US * speed
    found = [m for m in steps(messages) if m.at_us >= after.at_us and m.payload.get("cause") == "change"]
    first = found[0] if found else None
    ok = first is not None and first.at_us - after.at_us <= within
    report.check(ok, name, f"step {step_id(first)} at n={first.n}, {(first.at_us - after.at_us) / 1000:.0f} ms after "
                 f"n={after.n}" if first else f"no step caused by a change after n={after.n}")
    return first if ok else None


def names_step(m, ident):
    return ident in (m.payload.get("cause"), m.payload.get("ask")) or str(m.payload.get("ask") or "").startswith(f"{ident}-")


def light_shown(m, ident):
    """A `light/show` showing pai-choice's ask for step `ident`: its `request` is that `light/request` (id `<step>-<n>`)."""
    request = m.payload.get("request") or {}
    return request.get("cause") == ident or str(request.get("id") or "").startswith(f"{ident}-")


def acts_reach_actors(messages, report, step, speed, kinds):
    """Each body and light action of `step` reaches its actor (the PM's 01:34 ruling, c7962976286):
    - the body: a `robot/outcome` `did` naming the step (pai-choice's ask `<step>-<n>`, cause `<step>`) within the bound,
      as a move ends in about a second;
    - the light: its start, `light/show` showing the step's `light/request`, within the bound; and its one `robot/outcome`,
      read at the recording's end, since the ask ends only when its claim (about 10 s) lapses or a newer ask cuts it.
    Spans are scene time: the scene's clock already runs at its speed."""
    ident = step_id(step)
    end_us = max((m.at_us for m in messages), default=step.at_us)
    for kind in kinds:
        who = ACTORS[kind]
        if not [a for a in step.payload.get("actions") or [] if a.get("kind") == kind]:
            report.check(False, f"{kind}-reached", f"step {ident} asks nothing of the {kind}")
            continue
        mine = [m for m in on(messages, "robot/outcome") if m.payload.get("who") == who and m.at_us >= step.at_us]
        named = [m for m in mine if names_step(m, ident)]
        if kind == "light":
            # `light/show` is stamped on the host's clock, not the scene's (Peter-actor, c7964770415): both are placed by
            # when the recorder took them.
            shown = [m for m in on(messages, "light/show") if step.recv_us <= m.recv_us <= step.recv_us + ACT_AFTER_STEP_US
                     and light_shown(m, ident)]
            window = [m for m in on(messages, "light/show") if step.recv_us <= m.recv_us <= step.recv_us + ACT_AFTER_STEP_US]
            seen = sorted({str((m.payload.get("request") or {}).get("id")) for m in window})
            report.check(bool(shown), "light-reached", f"`light/show` at n={shown[0].n} shows step {ident}'s light, "
                         f"{(shown[0].recv_us - step.recv_us) / 1000:.0f} ms after the step" if shown
                         else f"no `light/show` showing step {ident}'s light within {ACT_AFTER_STEP_US // 1_000_000} s "
                         f"({len(window)} `light/show` in that window, showing requests {seen[:6]}; "
                         f"{len(on(messages, 'light/show'))} in the recording)")
            ended = [m.payload.get("outcome") for m in named]
            if not named and end_us < step.at_us + LIGHT_HOLDS_US + ACT_AFTER_STEP_US:
                report.say("WARN", "light-ended", f"the recording ends before step {ident}'s light would lapse")
                continue
            report.check(len(named) == 1 and ended[0] in ("did", "cut"), "light-ended",
                         f"the light's one outcome for step {ident}: {ended}" if named
                         else f"no outcome from the light names step {ident} by the recording's end")
            continue
        within = [m for m in named if m.at_us <= step.at_us + ACT_AFTER_STEP_US + (m.payload.get("took_ms") or 0) * 1000]
        did = [m for m in within if m.payload.get("outcome") == "did"]
        report.check(bool(did), f"{kind}-reached", f"the {kind}'s `did` at n={did[0].n} names step {ident}" if did
                     else f"{len(within)} outcome(s) from the {kind} naming step {ident} "
                     f"({[m.payload.get('outcome') for m in within]}), none `did`; {len(mine)} from it in all")

def talk_worded(messages, report, step, speed, requests):
    """A talk action of `step` is worded by pai-mind (`mind/moment`, one `mind/decision`) and spoken: the voice's `did`."""
    talks = [a for a in step.payload.get("actions") or [] if a.get("kind") == "talk"]
    if not report.check(bool(talks), "talk-asked", f"step {step_id(step)} has a talk: {talks[0].get('what')!r}" if talks
                        else f"step {step_id(step)} has no talk action"):
        return
    within = ACT_AFTER_STEP_US * speed
    decided = [m for m in on(messages, "mind/decision") if step.at_us <= m.at_us <= step.at_us + within]
    report.check(bool(decided), "talk-worded", f"`mind/decision` at n={decided[0].n} (cause {decided[0].payload.get('cause')})"
                 if decided else "no `mind/decision` after the step's talk")
    spoken = [(m, at) for m in voice_did(messages) for at in [words_began(messages, m)]
              if at is not None and step.at_us <= at <= step.at_us + within]
    report.check(bool(spoken), "talk-spoken", f"the voice's `did` at n={spoken[0][0].n}, words begun "
                 f"{(spoken[0][1] - step.at_us) / 1000:.0f} ms after the step" if spoken else "nothing spoken after the talk")
    if requests is not None:
        what = (talks[0].get("what") or "").lower()
        sent = [r for r in requests if what and what in request_text(r)]
        report.check(bool(sent), "talk-to-the-talker", f"pai-mind's model was asked with the talk {len(sent)} time(s)")


def scene_thought_step(messages, report, args, requests):
    """A person arrives, and laughs once the head is on them: the stream steps at once on each change; the arrival's light and
    the laugh's move reach the actors. A move asked while the head turns to who came waits that turn out."""
    steps_well_made(messages, report)
    came = events(messages, "arrived", "face_came")
    if need(report, came, "arrived", "`world/events` arrival"):
        step = step_on_change(messages, report, came[0], args.speed, "step-on-arrival")
        if step:
            acts_reach_actors(messages, report, step, args.speed, ("light",))
    laughs = events(messages, "laughed")
    if need(report, laughs, "laughed", "`world/events` laughed"):
        step = step_on_change(messages, report, laughs[0], args.speed, "step-on-laugh")
        if step:
            acts_reach_actors(messages, report, step, args.speed, ("body",))
    if args.thought_requests is not None:
        report.check(bool(args.thought_requests), "stream-asked", f"the stream's model was asked {len(args.thought_requests)} time(s)")


def scene_thought_talk(messages, report, args, requests):
    """The stream's talk is worded by pai-mind: a step with a talk action, a decision of the talker, and the words spoken."""
    steps_well_made(messages, report)
    with_talk = [m for m in steps(messages) if any(a.get("kind") == "talk" for a in m.payload.get("actions") or [])]
    if need(report, with_talk, "a-step-with-talk", "a step with a talk action"):
        talk_worded(messages, report, with_talk[0], args.speed, requests)


# The note scene's page for yesterday, which run-scene.py puts in memory's folder before the lamp starts (its
# YESTERDAY_LINE is the same line), and how the stream's opening heads it (`thought/src/day.rs`).
YESTERDAY_LINE = "- 18:30 the window was left open all evening"
YESTERDAY_IN_OPENING = "your most recent earlier page,"
YESTERDAY_WITHIN_MS = 10_000
# The scripted step asks for both. Only the first is still a note the thinking may write.
DAY_NOTE = "he came back from the dentist at ten"
RETIRED_NOTE = "he takes his tea without sugar"


def page_lines(path):
    """A page's lines, or none for a page not there."""
    try:
        with open(path, encoding="utf-8") as page:
            return page.read().splitlines()
    except FileNotFoundError:
        return None


def scene_thought_pale(messages, report, args, requests):
    """A part fails: whether it feels ill is asked once that is so and not before, and not again while the same part is broken. The picker is scripted. At the
    dimmest setting its silent droop comes with steady white."""
    failed = [m for m in on(messages, "world/state") if (m.payload.get("self") or {}).get("condition") == "failed"]
    if not need(report, failed, "a-part-failed", "`world/state` says that a part has failed"):
        return
    asked = [request_us(r) for r in args.thought_requests or [] if any("- not-feeling-well: " in text for text in texts(r))]
    done = [m.at_us for m in on(messages, "skills/events")
            if m.payload.get("skill") == "not-feeling-well" and m.payload.get("stage") == "done"]
    report.check(asked and min(asked) >= failed[0].at_us, "asked-once-it-failed", f"{len(asked)} question(s) had it on offer")
    report.check(done and not [at for at in asked if at > done[0] + 1e6], "told-until-it-clears",
                 "asked about it again" if done else "it wasn't done")
    stages = [m.payload.get("stage") for m in on(messages, "skills/events")
              if m.payload.get("skill") == "not-feeling-well"]
    report.check(stages == ["answered", "done"], "one-skill", f"stages {stages}")
    moves = [m.payload for m in on(messages, "act/progress") if m.payload.get("what") == "act.sleepy"]
    status = [m.get("status") for m in moves]
    report.check(status == ["started", "done"] and moves[0].get("id") and moves[0]["id"] == moves[1].get("id"),
                 "one-droop", f"sleepy {status}")
    lines = on(messages, "voice/line")
    report.check(not lines, "silent", f"{len(lines)} voice lines")
    states = on(messages, "light/state")
    report.check(states and all(m.payload == dict(on=True, colour="warm", level=1) for m in states),
                 "their-light", f"{len(states)} readings, all should stay warm at 1")
    shows = on(messages, "light/show")
    pale = [(i, m.payload["request"]) for i, m in enumerate(shows)
            if (m.payload.get("request") or {}).get("claim", {}).get("source") == "skill:not-feeling-well"]
    if not report.check(bool(pale), "pale", f"{len(pale)} readings from the skill"):
        return
    first, last = pale[0][0], pale[-1][0]
    cause = moves[0].get("cause") if moves else None
    ids = {p.get("id") for _, p in pale}
    report.check(len(ids) == 1 and None not in ids and last - first + 1 == len(pale) and cause
                 and all(p.get("cause") == cause and p.get("light") == dict(on=True, colour="white", level=1)
                         and not p.get("pattern") for _, p in pale),
                 "same-skill", f"one steady white light at 1 with the droop, ids {ids}")
    back = shows[last + 1] if last + 1 < len(shows) else None
    seconds = (back.recv_us - shows[first].recv_us) / 1e6 if back else None
    report.check(back and not back.payload.get("request") and 19 <= seconds <= 21,
                 "light-given-back", f"overlay gone after {seconds} s" if back else "overlay still there")


def scene_thought_welcome(messages, report, args, requests):
    """A skill for somebody who came back and sits, picked by the stream for the moment, by its own question whether a skill
    fits: it asks for the skill, and its line is said once. Nothing of it before the person has come back."""
    left = [m for m in on(messages, "world/events") if m.payload.get("kind") == "left"]
    back = [m for m in on(messages, "world/events") if left and m.payload.get("kind") == "arrived" and m.n > left[0].n]
    report.check(bool(back), "came-back", "`world/events` left, then arrived again" if back else "nobody left and came back")
    if not back:
        return
    skill = [m for m in on(messages, "skills/events") if m.payload.get("skill") == PICKED_SKILL]

    early = [m for m in skill if m.n < back[0].n]
    report.check(not early, "not-before", "nothing of the skill before the return" if not early else f"{ns(early)}")
    picks = [m for m in on(messages, "act/request") if m.payload.get("from") == "thought"
             and act_kind(m) == "skill" and (m.payload.get("action") or {}).get("what") == PICKED_SKILL]
    report.check(len(picks) == 1 and picks[0].n > back[0].n, "picked",
                 f"the stream asked for the skill, after the return: {len(picks)} ({ns(picks)})")
    if not picks:
        return
    let = [m for m in on(messages, "act/turns") if m.payload.get("id") == picks[0].payload.get("id") and m.payload.get("turn") == "given"]
    report.check(len(let) == 1, "let-through", f"`pai-act` gave it its turn: {len(let)} ({ns(let)})")
    said = [m for m in on(messages, "robot/outcome")
            if m.payload.get("who") == "skills" and m.payload.get("what") == "say"]
    good = [m for m in said if m.payload.get("outcome") == "did" and m.payload.get("cause") == picks[0].payload.get("cause")]
    report.check(len(said) == 1 and len(good) == 1, "said-once",
                 f"one line said, the pick's own: {len(good)} of {len(said)} ({ns(said)})")
    replies = [m for m in on(messages, "hearing/line") if PICK_ANSWERED in (m.payload.get("words") or "").lower()]
    if not good or not need(report, replies, "the-answer", "their answer to it"):
        return
    reply = replies[0]
    gap = (reply.payload.get("start_us", reply.at_us) - good[0].at_us) / 1e6
    if not report.check(gap >= 0, "case-after-its-line", f"they answered {gap:.1f} s after its line" if gap >= 0 else "they answered before its line was over"):
        return
    why = [(m.payload.get("called") or {}).get("why") for m in on(messages, "call/verdict")
           if m.payload.get("settled") and m.payload.get("line") == reply.payload.get("line")]
    report.check(why == ["for_me"], "answer-called", "their answer, without the lamp's name, is called: the model says it was for the lamp" if why == ["for_me"]
                 else f"their answer to it isn't called: {why or 'no settled verdict'}")


def scene_thought_note(messages, report, args, requests):
    """The day note survives beside a refused personal note. Yesterday still reaches the stream."""
    found = steps_well_made(messages, report)
    notes = [a for m in found for a in m.payload.get("actions") or [] if a.get("kind") == "note"]
    only_day = len(notes) == 1 and notes[0].get("what") == DAY_NOTE and not notes[0].get("args")
    report.check(only_day, "only-day-note", "only the day note reached thought/step" if only_day
                 else f"expected just the day note with no personal target, got {notes}")
    if args.pages is None:
        report.say("WARN", "pages", "no --pages: memory's folder was not given, so the pages are not read")
    else:
        today = datetime.date.today().isoformat()
        day = page_lines(os.path.join(args.pages, "days", f"{today}.md"))
        landed = any(line.endswith(" " + DAY_NOTE) for line in day or [])
        report.check(landed, "note-on-todays-page", f"today's page ({today}) holds the day note" if landed
                     else f"day note missing from today's page ({today})")
        # A rejected note must neither become a day note nor get to a person's page or learned list.
        leaked = []
        for pattern in ("days/*.md", "people/*.md", "learned/*.md", "learned.md"):
            for path in glob.glob(os.path.join(glob.escape(args.pages), pattern)):
                if any(RETIRED_NOTE in line for line in page_lines(path) or []):
                    leaked.append(os.path.relpath(path, args.pages))
        report.check(not leaked, "personal-note-refused", "the retired personal note reached no page"
                     if not leaked else f"the retired personal note reached {leaked}")
    if args.thought_requests is None:
        report.say("WARN", "opening-yesterday", "no --thought-asked: the stream's requests were not given")
    elif report.check(bool(stepped(args.thought_requests)), "stream-asked",
                      f"the stream's model was asked for {len(stepped(args.thought_requests))} step(s)"):
        # Not the first request alone: at a switch memory may come up a moment after the stream, which asks it again after 1, 2, 4
        # and 8 s (World's 85f26ebc29; 3 to 7 s in Bench M2 (b)'s forced case, 30 before).
        asks = stepped(args.thought_requests)
        # By the scene's clock, as the stream asks memory by it: it stands still while a busy machine is still starting the lamp (24 s, Welcome on #13270, 31 December).
        when_ms = lambda r: r["scene_us"] / 1000 if r.get("scene_us") is not None else r["at_ms"]
        has = lambda text: YESTERDAY_IN_OPENING in text and YESTERDAY_LINE.lower() in text
        with_it = next((r for r in asks if has(request_text(r))), None)
        late_ms = when_ms(with_it) - when_ms(asks[0]) if with_it else None
        report.check(with_it is not None and late_ms <= YESTERDAY_WITHIN_MS, "opening-yesterday",
                     f"yesterday's page from memory is in the stream's request {late_ms / 1000:.1f} s after its first "
                     f"(at most {YESTERDAY_WITHIN_MS // 1000})" if with_it else
                     f"none of the stream's {len(asks)} request(s) has yesterday's page "
                     f"({'the heading, not the page' if any(YESTERDAY_IN_OPENING in request_text(r) for r in asks) else 'no heading'})")


def scene_thought_hey(messages, report, args, requests):
    """"Hey Lamp, ..." still goes to the talker and is answered, and the stream hears the same line."""
    steps_well_made(messages, report)
    found = answered_line(messages, report, args.line, requests)
    if not found:
        return
    line = found[0]
    heard = [m for m in on(messages, "hearing/line") if m.at_us >= line.at_us - 5_000_000]
    need(report, heard, "hearing-line", "`hearing/line` for the line")
    sent = args.thought_requests
    if report.check(sent is not None, "stream-asked", "the stream's requests were kept" if sent is not None
                    else "no thought.asked.jsonl"):
        ids = [m.payload.get("line") for m in heard]
        words = line.payload["text"].lower()
        with_line = [r for r in sent if words in request_text(r) or any(i and i.lower() in request_text(r) for i in ids)]
        report.check(bool(with_line), "stream-heard", f"{len(with_line)} of the stream's {len(sent)} requests carry the line"
                     if with_line else f"none of the stream's {len(sent)} requests carries the line or its id")


def request_us(request):
    return request.get("scene_us") or request.get("at_us") or 0


def scene_thought_hello_waits(messages, report, args, requests):
    """A talk for when they turn to the lamp (contract 0.288): kept, asked once the one it was for turns, and let go for the one who
    leaves without turning."""
    kept = [f"{step_id(m)}-{n}" for m in steps(messages) for n, a in enumerate(m.payload.get("actions") or [])
            if a.get("kind") == "talk" and (a.get("args") or {}).get("when") == "turned"]
    if not report.check(len(kept) == 2, "kept-each", f"{len(kept)} step(s) kept a hello, of two who came turned aside"):
        return
    turned = events(messages, "facing")
    if not need(report, turned, "turned", "`world/events` facing"):
        return
    asked = {m.payload.get("id"): m for m in on(messages, "act/request") if act_kind(m) == "talk"}
    first = asked.get(kept[0])
    if report.check(first is not None, "asked-as-they-turned", "the first was asked of its voice" if first else "the first was never asked"):
        after = (first.at_us - turned[0].at_us) / 1000
        report.check(-200 <= after <= 500, "at-the-turn", f"asked {after:.0f} ms after they turned")
        report.check("when" not in (first.payload["action"].get("args") or {}), "nothing-to-wait-for", "the ask itself says no `when`")
    report.check(kept[1] not in asked, "let-go", "the one for who left without turning was " + ("asked" if kept[1] in asked else "never asked"))
    said = lines_of_its_own(messages)
    early = [m for m in said if m.at_us < turned[0].at_us]
    report.check(len(said) == 1 and not early, "one-hello", f"{len(said)} line(s) said in all, {len(early)} before they turned")
    if args.thought_requests is not None:
        told = [r for r in args.thought_requests if "you keep this to say when they turn to you" in request_text(r)]
        report.check(bool(told), "told-it-keeps-it", f"{len(told)} of the stream's requests tell what it keeps")
        gone = [r for r in args.thought_requests if "let go, they went without turning to you" in request_text(r)]
        report.check(bool(gone), "told-let-go", f"{len(gone)} of the stream's requests tell that it was let go")


def scene_thought_knock(messages, report, args, requests):
    """A sudden sound (contract 0.106): a knock and its rattle are told once on `world/events`, the stream steps at once on
    it and is told it, and the move that step asks for plays."""
    if not need(report, on(messages, "ears/sudden"), "knocked", "`ears/sudden`"):
        return
    told = events(messages, "sudden_sound")
    report.check(len(told) == 1, "told-once", f"`world/events` sudden_sound {len(told)} time(s) for a knock and its rattle: {ns(told)}")
    if not told:
        return
    step_on_change(messages, report, told[0], args.speed, "step-on-knock")
    if args.thought_requests is not None:
        after = [r for r in args.thought_requests if request_us(r) >= told[0].at_us]
        say = [r for r in after if "sudden_sound" in request_text(r)]
        report.check(bool(say), "stream-told-knock", f"{len(say)} of the stream's {len(after)} requests after the knock tell it" if say
                     else f"none of the stream's {len(after)} requests after the knock says `sudden_sound`")
    asks = {m.payload.get("id") for m in on(messages, "act/request") if m.at_us >= told[0].at_us
            and m.payload.get("from") == "thought" and asks_move(m)}
    did = [m for m in on(messages, "robot/outcome") if m.payload.get("ask") in asks and m.payload.get("outcome") == "did"]
    report.check(bool(did), "moved-on-knock", f"the step's move {did[0].payload.get('what')} did, "
                 f"{(did[0].at_us - told[0].at_us) / 1000:.0f} ms after the knock" if did
                 else f"none of the {len(asks)} move(s) the stream asked for after the knock did")


def scene_thought_laugh(messages, report, args, requests):
    """A laugh in the room (piece 16): `world/events` tells it once, `world/state` keeps it as `heard`, the stream steps
    at once on it, and its model is told the laugh, then sees it in the picture (#12416)."""
    steps_well_made(messages, report)
    laughed = events(messages, "laughed")
    report.check(len(laughed) == 1, "laughed-once", f"`world/events` laughed once, at n={laughed[0].n}" if len(laughed) == 1
                 else f"`world/events` laughed {len(laughed)} times (want once for one laugh of 2 s): {ns(laughed)}")
    if not laughed:
        return
    heard = [m for m in on(messages, "world/state") if m.at_us >= laughed[0].at_us
             and (m.payload.get("heard") or {}).get("laughed_ms_ago") is not None]
    need(report, heard, "heard-kept", "`world/state.heard.laughed_ms_ago` after the laugh")
    step_on_change(messages, report, laughed[0], args.speed, "step-on-laugh")
    if args.thought_requests is None:
        return
    after = [r for r in args.thought_requests if request_us(r) >= laughed[0].at_us]
    told = [r for r in after if "laughed" in request_text(r)]
    report.check(bool(told), "stream-told-laugh", f"{len(told)} of the stream's {len(after)} requests after the laugh "
                 "tell it" if told else f"none of the stream's {len(after)} requests after the laugh says `laughed`")
    seen = [r for r in after if "laughed_ms_ago" in request_text(r)]
    report.check(bool(seen), "picture-heard", f"{len(seen)} of them carry `heard` in the picture" if seen
                 else "no request after the laugh carries `heard` in the picture (pai-thought's picture() needs #12416)")


def newest_text(request):
    """The words of the request's newest message only: what this ask is about, without the prompt or the history."""
    return json.dumps((request.get("body", request).get("messages") or [""])[-1], ensure_ascii=False).lower()


# The one-line chat pai-thought asks once at start (`thought/src/route.rs`, `first_ask()`): not a step, so no opening.
START_CHAT = [{"role": "system", "content": "Answer with one word."}, {"role": "user", "content": "Say ok."}]


# How the two questions on its skills open (`thought/src/fits.rs`): asked beside the steps, of the same model. The first is told
# what just happened too, the line just said among it, but neither the wish of a step still running nor "nobody has answered yet".
SKILLS_QUESTION = "these are your skills, each with what it is for"
SKILL_KIND_QUESTION = "you are about to use one of your skills"


def stepped(requests):
    """The stream's asks for its steps: the start's one-line chat and the questions on its skills left out."""
    def beside(r):
        said = (r.get("body", r).get("messages") or [])[:1]
        opens = next(texts({"messages": said}), "")
        return SKILLS_QUESTION in opens or SKILL_KIND_QUESTION in opens
    return [r for r in requests or [] if r.get("body", r).get("messages") != START_CHAT and not beside(r)]


def from_the_arrival(requests):
    """The stream's asks from the arrival's own on: before it come the start's chat ("Say ok.") and the empty room's step
    (World, #12448)."""
    first = next((i for i, r in enumerate(requests) if "arrived" in newest_text(r)), len(requests))
    return requests[first:]


# The scene's slow answer, as `thought-cancel.thought.json` scripts it.
SLOW_ANSWER_US = 6_000_000     # well under `pai-mind`'s FIRST_WITHIN (8 s), where the ask itself is given up


def scene_thought_cancel(messages, report, args, requests):
    """A new moment during a step waits for the next one (the PM, 23 Dec 06:50, #12464 c7972389981). The arrival's record
    comes slowly (6 s, "slow record"); a line heard 1 s into it doesn't cut it. That step ends with its whole record, the
    next ask comes only after it, and its moment carries the line. The slow ask is the first that lists the arrival among
    its events ("- arrived", or since seam 4 "- 0 s ago: arrived": the script's `when`): a clock's step just before it may already have the arrival in its news."""
    steps_well_made(messages, report)
    asks = args.thought_requests or []
    sent = asks[next((i for i, r in enumerate(asks) if re.search(r"(- |: )arrived", newest_text(r))), len(asks)):]
    if not report.check(len(sent) >= 2, "two-asks", f"the stream asked {len(sent)} time(s) from the arrival's ask on"):
        return
    first, second = sent[0], sent[1]
    timed = request_us(first) > 0 and request_us(second) > request_us(first)
    if not report.check(timed, "asks-timed", f"the two asks at {request_us(first)} and {request_us(second)} us"
                        if timed else "the stand-in's asks carry no time in order, so the wait can't be read"):
        return
    gap = request_us(second) - request_us(first)
    report.check(gap >= SLOW_ANSWER_US * 0.9, "not-cut", f"the next ask came {gap / 1e6:.1f} s after the arrival's, after its "
                 f"{SLOW_ANSWER_US / 1e6:.0f} s answer" if gap >= SLOW_ANSWER_US * 0.9
                 else f"the next ask came {gap / 1e6:.1f} s after the arrival's, inside its {SLOW_ANSWER_US / 1e6:.0f} s answer: "
                 "the step was cut")
    kept = [m for m in steps(messages) if "slow record" in json.dumps(m.payload).lower()]
    report.check(len(kept) == 1, "slow-step-ended", f"one step carries the slow record ({ns(kept)})" if len(kept) == 1
                 else f"{len(kept)} step(s) carry the slow record ({ns(kept)}): the step in flight didn't end")
    report.check("back" in newest_text(second), "line-waited", "the next step's moment carries the line heard during the slow one"
                 if "back" in newest_text(second) else "the next step's moment doesn't carry the line heard during the slow one")
    after = [m for m in steps(messages) if m.at_us >= request_us(second) and m not in kept]
    need(report, after, "next-stepped", "a step from the next moment's record")


# A busy office (the PM, 06:50): a line every 1 to 3 s. The rhythm awake is 5 to 15 s (`stream.rs`, `PACE_*`).
RHYTHM_FASTEST_US = 5_000_000
RHYTHM_SLOWEST_US = 15_000_000
NONSTOP_GAP_US = 3_000_000     # nonstop (#12525): the next step starts as the last ends; the scripted model takes ~1 s


def scene_thought_busy(messages, report, args, requests):
    """In a busy office others talk for 40 s, a line every 2 s and none for the lamp: no line starts a step or cuts one, and what has begun ends. Since 30 December none runs
    on by itself meanwhile (#13196); until then the next started as the last ended (#12525)."""
    steps_well_made(messages, report)
    heard = on(messages, "hearing/line")
    if not report.check(len(heard) >= 10, "lines-heard", f"`hearing/line` {len(heard)} time(s) (at least 10, so the room is busy)"):
        return
    start, end = heard[0].at_us, heard[-1].at_us
    sent = from_the_arrival(args.thought_requests or [])
    stepped = [m for m in steps(messages) if m.at_us >= (request_us(sent[0]) if sent else 0)]
    report.check(bool(sent) and len(stepped) >= len(sent) - 1, "steps-end",
                 f"{len(stepped)} step(s) for {len(sent)} ask(s) from the arrival on (each ends, but the last may be under way)")
    # From the second line on: the arrival's own may still be under way at the first.
    asked = between(thoughts_asked(args), heard[1].at_us, end)
    report.check(not asked, "talk-asks-nobody", f"{len(asked)} thought(s) begun in the {(end - start) / 1e6:.0f} s of their talk, none wanted")


def nonstop(report, times, start, end, what):
    """Nonstop (#12525): steps back to back while awake, a line or none. The scripted model answers in about 1 s."""
    gaps = [b - a for a, b in zip([start] + times, times + [end])]
    report.check(bool(times) and max(gaps) <= NONSTOP_GAP_US, "nonstop",
                 f"{len(times)} step(s) in the {(end - start) / 1e6:.0f} s of {what}, the longest gap {max(gaps) / 1e6:.1f} s "
                 f"(at most {NONSTOP_GAP_US / 1e6:.0f})")


def scene_end(messages):
    """[the scene's own last message]: the recording's last one can carry the host's clock (the acts' asks, #12548), which
    runs on past the scene."""
    return sorted((m for topic in ("world/state", "world/events", "thought/step") for m in on(messages, topic)),
                  key=lambda m: m.at_us)[-1:]


WAITED_FOR_US = 5_000_000      # a step behind what it waited for: the ears tell a laugh within a second, the scripted model takes ~1 s


def scene_thought_nonstop(messages, report, args, requests):
    """Once nonstop (#12525), since 30 December only when what it waits for has come (#13196): each laugh begins one step at once, and none
    begins between them. Each step a laugh begins asks a nod and a light, and no rule paces them (PM 09:54: no rates, no caps; the brain decides): the acts are shown, not counted against a number,
    with what would look robotic (the same move again at once, or a move at nobody) said for a person to judge."""
    steps_well_made(messages, report)
    went = scene_end(messages)
    came = events(messages, "arrived", "face_came")
    if not need(report, came, "arrived", "`world/events` arrival"):
        return
    start, end = came[0].at_us + 3_000_000, went[0].at_us
    laughs = [m.at_us for m in events(messages, "laughed")]
    if not report.check(len(laughs) >= 3, "case-laughs", f"{len(laughs)} `world/events` laughed"):
        return
    began = sorted(m.at_us for m in steps(messages))
    each = [sum(at <= b < at + WAITED_FOR_US for b in began) for at in laughs]
    report.check(all(n == 1 for n in each), "a-step-each", f"behind each laugh, within {WAITED_FOR_US / 1e6:.0f} s, {each} step(s)")
    between = [b for b in began if laughs[0] < b <= end and not any(at <= b < at + WAITED_FOR_US for at in laughs)]
    report.check(not between, "none-between", f"{len(between)} step(s) from the first laugh on that no laugh began"
                 + (f", at {[round((b - laughs[0]) / 1e6) for b in between[:5]]} s after it" if between else ""))
    ids = {m.payload.get("id") for m in steps(messages)}
    for who in ("body", "light"):
        did = [m for m in on(messages, "robot/outcome") if m.payload.get("who") == who and m.payload.get("outcome") == "did"
               and start <= m.at_us <= end
               and (m.payload.get("cause") in ids or str(m.payload.get("cause", "")).rsplit("-", 1)[0] in ids)]
        report.check(bool(did), f"{who}-reached", f"{len(did)} {who} act(s) of the stream's `did`" if did
                     else f"no {who} act of the stream's `did`")
        starts = sorted(m.at_us - int(m.payload.get("took_ms") or 0) * 1000 for m in did)
        gaps = [b - a for a, b in zip(starts, starts[1:])]
        report.say("INFO", f"{who}-acts", f"{len(did)} in {(end - start) / 1e6:.0f} s"
                   + (f", gaps {min(gaps) / 1e6:.1f} to {max(gaps) / 1e6:.1f} s" if gaps else "")
                   + " (shown, not judged: no rule paces the lamp)")


SUMMARY_WORDS = ("you keep the lamp's page", "summar")


def is_summary(request):
    messages = request.get("body", request).get("messages") or []
    system = json.dumps(messages[:1], ensure_ascii=False).lower() if messages else ""
    return any(word in system for word in SUMMARY_WORDS)


def scene_thought_summary(messages, report, args, requests):
    """A long run: the history grows, a second call writes the page of what was, the session swaps to it at a quiet moment,
    and the stream steps on after the swap with a shorter conversation."""
    steps_well_made(messages, report)
    sent = args.thought_requests or []
    summaries = [r for r in sent if is_summary(r)]
    if not report.check(bool(summaries), "summary-written", f"{len(summaries)} summary call(s) of {len(sent)}"):
        return
    at = request_us(summaries[0])
    # What it still has of its time stands between the prompt and the newest moment: one message or many, so its length counts.
    size = lambda r: sum(len(t) for t in list(texts(r))[1:-1])
    before = [r for r in sent if request_us(r) < at and not is_summary(r)]
    after = [r for r in sent if request_us(r) > at and not is_summary(r)]
    if report.check(bool(before) and bool(after), "asks-around-it", f"{len(before)} asks before, {len(after)} after"):
        report.check(min(size(r) for r in after) < size(before[-1]), "swapped",
                     f"its history went from {size(before[-1])} characters to {min(size(r) for r in after)} after the swap")
    stepped = [m for m in steps(messages) if m.at_us > at]
    report.check(bool(stepped), "steps-after-swap", f"{len(stepped)} step(s) after the summary" if stepped
                 else "no step after the summary")


def began(m):
    return m.at_us - (m.payload.get("took_ms") or 0) * 1000


# A `did`'s start is its stamp less `took_ms`, a whole number of milliseconds, so it can be up to 1 ms off either way: a
# bound is met within this (World's run, 05:44: `first-look`'s light missed its second by 1 ms).
ROUNDING_US = 2_000
# An act may begin up to one look before the event that asked it is stamped: `world/events` is stamped on the look
# after the one that showed the change (World, #12464 c7975404752: a light 100 ms before the arrival).
EARLY_US = 200_000


def first_did(messages, who, after_us, until_us=float("inf")):
    found = [m for m in on(messages, "robot/outcome") if m.payload.get("who") == who and m.payload.get("outcome") == "did"
             and after_us - EARLY_US - ROUNDING_US <= began(m) < until_us + ROUNDING_US]
    return min(found, key=began) if found else None


# A head turn begun, from `body/joint_states` (Builder 4, c7963899744): the arrival's turn is the body's own, asked by
# nobody, so it has no `robot/outcome`. It began at the first sample where yaw is 5 or more servo counts from where it was
# at the arrival: the breath and the drift move the pitch (`alive.md`), so a breathing lamp that never turns doesn't pass.
TURN_BEGUN_COUNTS = 5
COUNTS_A_RADIAN = 4096 / (2 * math.pi)


def stood_still_us(messages, look, aim):
    """How long the machine stood still between this look and the next aim, by the body's own clock: its program says its joints many times
    a second, stamped by the computer's clock, whatever the scene's clock does. Only a silence as long as an aim may take counts."""
    joints = [m for m in topic_times(messages, "body/joint_states").found if m.clock is None and isinstance(m.at_us, int)]
    first = max(bisect.bisect_left([m.n for m in joints], look.n) - 1, 0)
    span = joints[first:bisect.bisect_right([m.n for m in joints], aim.n) + 1]
    silences = [b.at_us - a.at_us for a, b in zip(span, span[1:]) if b.boot == a.boot]
    return sum(silence for silence in silences if silence >= AIM_WITHIN_US)


def whose_delay(messages, looks, aims):
    """Shown beside late aims, never judged: the longest wait from one of these looks to the next aim by the computer's
    clock, and the longest stretch of it with nothing recorded from any program. All of them silent at once is the computer or
    the recorder held up, not pai-attention."""
    aimed, all_of = sorted(a.recv_us for a in aims), sorted(m.recv_us for m in messages)
    waits = []
    for look in looks:
        i = bisect.bisect_right(aimed, look.recv_us)
        if i < len(aimed):
            heard = all_of[bisect.bisect_left(all_of, look.recv_us):bisect.bisect_right(all_of, aimed[i])]
            waits.append((aimed[i] - look.recv_us, max((b - a for a, b in zip(heard, heard[1:])), default=0)))
    if not waits:
        return "; no aim came after them"
    wait, silent = max(waits)
    return f"; by the computer's clock the longest wait was {wait / 1000:.0f} ms, {silent / 1000:.0f} ms of it with nothing recorded at all"


def head_joints(state):
    """The positions of yaw and pitch in a `JointState`, by name (`yaw`/`base_yaw`, `pitch`/`head_pitch`), else by
    pai-body's order (pitch 0, yaw 2)."""
    names = [str(n).lower() for n in state.get("name") or []]
    yaw = next((i for i, n in enumerate(names) if n.endswith("yaw")), 2)
    pitch = next((i for i, n in enumerate(names) if n.endswith("pitch")), 0)
    return yaw, pitch


def head_turn_began(messages, after_us, until_us):
    """When the head began to turn after `after_us` (host time, `recv_us`: `body/joint_states` is stamped on the host's
    clock, Peter-actor c7964770415): the first sample by `until_us` whose yaw is
    `TURN_BEGUN_COUNTS` or more from the last sample at or before `after_us`. The yaw alone: a nod is no turn to someone at
    the side (Bench M2 (b), 24 Dec: 3 of 4 plays passed on one, the base turning only at 1.6 to 1.8 s). None if it didn't."""
    states = sorted(on(messages, "body/joint_states"), key=lambda m: (m.recv_us, m.n))
    before = [m for m in states if m.recv_us <= after_us]
    if not before:
        return None
    yaw, _ = head_joints(before[-1].payload)
    start = before[-1].payload.get("position") or []
    if len(start) <= yaw:
        return None
    for m in states:
        if not after_us < m.recv_us <= until_us:
            continue
        now = m.payload.get("position") or []
        if len(now) > yaw and abs(now[yaw] - start[yaw]) * COUNTS_A_RADIAN >= TURN_BEGUN_COUNTS - 1e-6:
            return m
    return None


# A folded lamp at an arrival (the PM's 04:04 ruling (a), Peter-actor's #12434): the lamp turns to them once it has
# risen, while the person stays (`pai-attention`'s look). It is given 10 s from the arrival: six sights and the rise;
# the turn begins about 0.5 s after the rise ends, so a turn begun within that plus a grace counts.
OWED_US = 10_000_000
OWED_GRACE_US = 2_000_000
# A face this near the middle of the view (pai-attention's aim, `x` from -1 to 1) is already before the head.
CENTRED = 0.1


def posture_at(messages, at_us):
    """The lamp's `world/state` posture (`stand`) last said at or before `at_us`, on the scene's clock."""
    states = [m for m in on(messages, "world/state") if m.at_us <= at_us]
    return ((states[-1].payload.get("self") or {}).get("posture") or {}).get("stand") if states else None


def scene_first_arrival(messages, report, args, requests, which=0):
    """The first second belongs to the body: on an arrival the light lifts within 1 s. At a lamp that is up, the head turns
    within 1 s too, after the light. At a folded lamp (ruling (a)), the head turns once the lamp has risen: the lamp is
    standing within 10 s of the arrival, and its yaw turns after that, within the owed 10 s and a grace.
    No posture said at all fails: whether the turn was owed can't be told. A face already centred in pai-attention's aim
    when the lamp stood owes no turn, so none is wanted.
    The light's start is its `did`'s start (`at_us - took_ms`); the head's is its first move on `body/joint_states`.
    `which`: the arrival to judge, by its place among the scene's arrivals (-1 the last)."""
    came = events(messages, "arrived", "face_came")
    if not need(report, came, "arrived", "`world/events` arrival"):
        return
    came = [came[which]]
    at = came[0].at_us
    within = BODY_FIRST_US * args.speed
    light = first_did(messages, "light", at, at + within)
    report.check(light is not None, "light-within-1s", f"the light's `did` begun {(began(light) - at) / 1000:.0f} ms after "
                 "the arrival" if light else "no light begun within 1 s of the arrival")
    stand = posture_at(messages, at)
    if not report.check(stand is not None, "posture-known", f"`world/state.self.posture.stand` at the arrival: {stand}"
                        if stand is not None else "`world/state` says no posture at the arrival, so whether the head was "
                        "owed its turn can't be told (does `pai-posture` say `body/posture`?)"):
        return
    if stand in ("folded", "folding"):
        report.say("INFO", "folded-at-the-arrival", f"the lamp was {stand}: its head is owed the turn until it rises")
        risen = next((m for m in on(messages, "world/state") if at < m.at_us <= at + OWED_US
                      and ((m.payload.get("self") or {}).get("posture") or {}).get("stand") == "standing"), None)
        if not report.check(risen is not None, "risen-for-them", f"standing {(risen.at_us - at) / 1000:.0f} ms after the "
                            "arrival" if risen else "the lamp didn't stand within 10 s of the arrival"):
            return
        # The rise moves the arm and the head's pitch; the turn to the face is the yaw's, from where the rise left it.
        head = head_turn_began(messages, risen.recv_us, came[0].recv_us + OWED_US + OWED_GRACE_US)
        aim = latest_before(messages, "body/gaze_command", risen.at_us + BODY_FIRST_US * args.speed)
        face = (aim.payload.get("face") or {}) if aim else {}
        if head is None and isinstance(face.get("x"), (int, float)) and abs(face["x"]) < CENTRED:
            # The face was already before the risen head: no turn is owed, and none can be seen.
            report.say("INFO", "head-after-the-rise", f"no turn to see: the face was at {face['x']:.2f} across when the lamp "
                       f"stood (within {CENTRED}), already before it")
            return
        report.check(head is not None, "head-after-the-rise", f"the head turned {(head.recv_us - came[0].recv_us) / 1000:.0f} "
                     f"ms after the arrival, {(head.recv_us - risen.recv_us) / 1000:.0f} ms after it stood (n={head.n})"
                     if head else f"no turn of {TURN_BEGUN_COUNTS}+ yaw counts after the rise, within the owed 10 s")
        return
    head = head_turn_began(messages, came[0].recv_us, came[0].recv_us + within)
    late = head or head_turn_began(messages, came[0].recv_us, came[0].recv_us + OWED_US)
    report.check(head is not None, "head-within-1s", f"the head began to turn {(head.recv_us - came[0].recv_us) / 1000:.0f} ms after the "
                 f"arrival (n={head.n})" if head
                 else f"the head didn't turn to them ({TURN_BEGUN_COUNTS}+ yaw counts) within 1 s of the arrival; "
                 + (f"it turned {(late.recv_us - came[0].recv_us) / 1000:.0f} ms after it (n={late.n})" if late
                    else "nor in the 10 s after it"))
    if light and head:
        # Both on the host's clock: the light's start is its outcome's arrival less how long it took.
        light_us = light.recv_us - (light.payload.get("took_ms") or 0) * 1000
        report.check(light_us <= head.recv_us, "light-then-head", f"light at {(light_us - came[0].recv_us) / 1000:.0f} ms, "
                     f"head at {(head.recv_us - came[0].recv_us) / 1000:.0f} ms (host time)")

def record_lines(path):
    """The lines of one file of the day's record. It is packed as it is written: one still being written, or cut, has no end, and
    reads up to its last whole row. One of a build before 28 Dec 2026 is plain."""
    with open(path, "rb") as file:
        kept = file.read()
    if kept.startswith(b"\x1f\x8b"):
        kept = zlib.decompressobj(wbits=31).decompress(kept)
    return [line for line in kept.decode("utf-8", "replace").split("\n") if line]


def record_rows(folder):
    """The day's record, in the order it was kept: (its rows, the hashes named with no text of theirs before them in the
    same file). A row's words are read here and never printed."""
    rows, bare = [], set()
    for path in sorted(glob.glob(os.path.join(folder, "day.*.jsonl"))):
        had = set()
        for line in record_lines(path):
            try:
                row = json.loads(line)
            except ValueError:
                continue   # a last line cut as the lamp stopped
            if row.get("what") == "part":
                had.add(row.get("is"))
                continue
            bare |= set(re.findall(r'\{"part": "([0-9a-f]+)"\}', json.dumps(row))) - had
            # What a row says of itself is apart from its facts and words, which may have fields of the same names.
            rows.append({**(row.get("facts") or {}), **{k: v for k, v in row.items() if k not in ("facts", "words")}})
    return rows, bare


def scene_seam_record(messages, report, args, requests):
    """The one record of what the lamp does and why (contract 0.124): each program's rows are there; all that the bus shows
    the lamp asked, did and said is in it; each model's ask has its answer and the facts it was given; and an act leads back
    to the ask of the model that wanted it. What came in the last 3 s may still have been on its way to the disk."""
    folder = args.record or ""
    rows, bare = record_rows(folder)
    if not report.check(bool(rows), "record-there", f"{len(rows)} rows in the day's record" if rows
                        else "no day's record: `pai-memory` kept no row (contract 0.124 not built here?)"):
        return
    by = {name: sum(row.get("by") == name for row in rows) for name in ("stream", "talker", "act")}
    for name, count in by.items():
        report.check(count > 0, f"record-{name}", f"{count} rows of the {name}'s" if count else f"no row of the {name}'s")
    modes = [oct(os.stat(path).st_mode & 0o777) for path in [folder] + sorted(glob.glob(os.path.join(folder, "day.*")))]
    report.check(modes[0] == "0o700" and set(modes[1:]) == {"0o600"}, "record-private",
                 f"the folder is {modes[0]}, its files {', '.join(sorted(set(modes[1:])))}")
    until = max(m.recv_us for m in messages) - 3_000_000
    def whole(name, topic, wanted, had, what):
        lost = [(m, key) for m, key in wanted if key not in had]
        report.check(bool(wanted) and not lost, name, f"all {len(wanted)} {what} are in the record" if wanted and not lost
                     else f"{len(lost)} of {len(wanted)} {what} aren't in the record: "
                     + ", ".join(f"{key} (n={m.n})" for m, key in lost[:6]) if wanted else f"no `{topic}` in the recording")
    seen = lambda topic: [m for m in on(messages, topic) if m.recv_us <= until]
    kept = lambda what: [row for row in rows if row.get("what") == what]
    whole("asks-in-record", "act/request", [(m, m.payload.get("id")) for m in seen("act/request")],
          {row["id"] for row in kept("turn")}, "asks of `pai-act`")
    whole("ends-in-record", "robot/outcome", [(m, f"{m.payload.get('ask')} {m.payload.get('outcome')}")
                                              for m in seen("robot/outcome")],
          {f"{row['id']} {row.get('outcome')}" for row in kept("did")}, "ends of acts")
    whole("lines-in-record", "voice/line", [(m, m.payload.get("ask") or m.payload.get("answers") or "voice")
                                            for m in seen("voice/line")], {row["id"] for row in kept("said")}, "lines it said")
    asked = {(row["id"], row.get("round", 1)) for row in kept("asked")}
    answered = {(row["id"], row.get("round", 1)) for row in kept("answered")}
    last = max(row["at_ms"] for row in rows) - 10_000   # an ask of the last seconds may not have ended yet
    open_ = sorted({(row["id"], row.get("round", 1)) for row in kept("asked") if row["at_ms"] <= last} - answered)
    report.check(bool(asked) and not open_, "asked-answered", f"each of the {len(asked)} asks of a model has its answer"
                 if asked and not open_ else f"{len(open_)} of {len(asked)} asks have no answer: "
                 + ", ".join(f"{name} round {n}" for name, n in open_[:6]) if asked else "no ask of a model in the record")
    facts = {row["id"] for row in kept("facts")}
    # A step asked before there was any `world/state` had none to be told from.
    first = min((m.at_us for m in on(messages, "world/state")), default=0)
    without = sorted({row["id"] for row in kept("asked") if row["at_us"] >= first} - facts)
    report.check(bool(asked) and not without, "asked-with-facts", "each answer has the facts it was told from" if asked and
                 not without else f"{len(without)} have no facts: {', '.join(map(str, without[:6]))}")
    # The way back: an act's id begins with its step's or decision's (`4520-0`, `d-9-a1`), whose own rows say the rest.
    askers = {name for name, _ in asked}
    # A piece of an act of the library's has an id of `pai-act`'s own, and names the act as its cause (contract 0.197).
    mine = {row["id"]: row.get("cause") for row in kept("turn") if row.get("from") in ("thought", "talk")}
    leads = lambda name: name.rsplit("-", 1)[0] in askers
    adrift = sorted(name for name, cause in mine.items() if not leads(name) and not (cause in mine and leads(cause)))
    report.check(bool(mine) and not adrift, "way-back", f"each of the {len(mine)} acts a model wanted leads back to its ask"
                 if mine and not adrift else f"{len(adrift)} of {len(mine)} lead nowhere: {', '.join(adrift[:6])}" if mine
                 else "no act of a model's in the record")
    report.check(not bare, "parts-there", "each long text a row names is in its file" if not bare
                 else f"{len(bare)} long texts are named and not there")


def scene_first_arrival_awake(messages, report, args, requests):
    """An arrival at a lamp already up (the bar's own case): he sat, left and came back while it still stood. The lamp is
    standing at the return, and the light lifts, then the head turns, each begun within 1 s of it."""
    came = events(messages, "arrived", "face_came")
    if not need(report, came[1:], "came-back", "a second `world/events` arrival, the return"):
        return
    back = came[-1]
    stand = posture_at(messages, back.at_us)
    if not report.check(stand == "standing", "up-at-the-return", f"the lamp's posture at the return: {stand}"):
        return
    scene_first_arrival(messages, report, args, requests, which=-1)
    # A lamp that breathes never holds still, so the body can place a face only by when its picture was taken (0.125).
    # A build whose eyes say no age yet owes none: said, not judged.
    looks = [m for m in on(messages, "humans/faces/tracked") if m.payload.get("faces") and m.recv_us >= back.recv_us]
    if not any("age_ms" in m.payload for m in looks):
        report.say("INFO", "aim-says-age", "the eyes don't say how old their picture is (before 0.125)")
        return
    aims = [m for m in on(messages, "body/gaze_command") if m.payload.get("face") and m.recv_us >= back.recv_us
            and m.source == "attention"]   # a skill's look has no picture
    # A camera that gave one look no time: the aim from that look rightly has none (Reviewer 1).
    bare = [m for m in aims if "age_ms" not in m.payload
            and "age_ms" in (latest_before(messages, "humans/faces/tracked", m.at_us) or m).payload]
    report.check(bool(aims) and not bare, "aim-says-age", f"all {len(aims)} aims say how old their picture is" if aims and
                 not bare else f"{len(bare)} of {len(aims)} aims don't say how old their picture is, first at {ns(bare)}"
                 if aims else "no aim at a face after the return")


def scene_first_look(messages, report, args, requests):
    """A look gives the light: they turn back to the lamp, and the light answers within 1 s."""
    looks = events(messages, "facing")
    came = events(messages, "arrived", "face_came")
    later = [m for m in looks if not came or m.at_us > came[0].at_us + 5_000_000]
    if not need(report, later, "looked", "`world/events` `facing` after the arrival settled"):
        return
    at = later[0].at_us
    light = first_did(messages, "light", at, at + BODY_FIRST_US * args.speed)
    report.check(light is not None, "light-on-a-look", f"the light's `did` begun {(began(light) - at) / 1000:.0f} ms after "
                 "the look" if light else "no light begun within 1 s of the look")


def scene_first_hey(messages, report, args, requests):
    """Hey Lamp gives words: the line is answered, spoken within 3 s."""
    answered_line(messages, report, args.line, requests)


def scene_first_minute(messages, report, args, requests):
    """A new lamp says hello by itself to whoever set it up: once it hears, within ten seconds of that, once, and it is kept that they heard it."""
    hears = [m for m in on(messages, "world/state") if (m.payload.get("self") or {}).get("ready") is True]
    if not need(report, hears, "hears", "`world/state` with a lamp that is ready to hear them"):
        return
    lines = heard_lines(messages)
    if not need(report, lines, "their-line", "a heard line"):
        return
    came = next((m for m in events(messages, "arrived")), hears[0])
    since = max(hears[0].at_us, came.at_us)
    own = [m for m in on(messages, "voice/line") if (m.payload.get("by") == "lamp" or m.payload.get("app") == "mind") and not m.payload.get("answers") and not m.payload.get("cut")]
    report.check(len(own) == 1, "one-hello", f"{len(own)} lines of its own: {[m.payload.get('text') for m in own]}")
    if not own:
        return
    # Told as its words begin: a remark of its own.
    after_s = (own[0].at_us - since) / 1e6
    report.check(0 <= after_s <= 10, "within-ten-seconds", f"its hello began {after_s} s after it heard and somebody was there")
    kept = [m for m in on(messages, "setup/meeting") if m.payload.get("greeted_ms")]
    over = next((m for m in on(messages, "voice/state") if m.payload.get("state") == "resting" and m.at_us > own[0].at_us), None)
    right = bool(kept and over) and over.at_us <= kept[0].at_us < lines[0].at_us
    report.check(right, "kept", "that they heard it is kept once its words are over" if right else "kept before its words were over" if kept else "it was never kept")
    cue = "is waiting to know whether they can talk to you"
    told = [any(cue in t for t in texts(r)) for r in args.thought_requests or []]
    report.check(any(told) and not told[-1], "told-and-then-no-more", f"told in {sum(told)} of {len(told)} steps, and in the last {'still' if told and told[-1] else 'not'}")


def scene_first_minute_there(messages, report, args, requests):
    """The same with somebody who sits there since before it was ready: not a word until then, and then the hello."""
    ready = next((m for m in on(messages, "world/state") if (m.payload.get("self") or {}).get("ready") is True), None)
    # Whoever was there as the lamp began needn't have arrived: the world may have them from its first word on.
    came = next((m for m in messages if m.topic == "world/state" and m.payload.get("people")
                 or m.topic == "world/events" and m.payload.get("kind") == "arrived"), None)
    before = bool(ready and came) and came.at_us < ready.at_us
    report.check(before, "sat-there-before", f"they came {(ready.at_us - came.at_us) / 1e6} s before it was ready" if ready and came else "nobody came, or it was never ready")
    scene_first_minute(messages, report, args, requests)


def scene_new_lamp(messages, report, args, requests):
    """A new lamp's first talk: the mind is told it is new, the talk's beginning and end are kept on `setup/meeting`, and the
    end needs none of the facts still open. The first line is answered as on any lamp."""
    answered_line(messages, report, "what time is it", requests)
    met = on(messages, "setup/meeting")
    lines = heard_lines(messages)
    if not (need(report, met, "said-new", "`setup/meeting`") and need(report, lines[1:], "second-line", "a second heard line")):
        return
    one, two = lines[0], lines[1]
    # By the scene's time: the recorder writes two topics of one moment in either order.
    before = [m for m in met if m.at_us < one.at_us]
    new = bool(before) and not any(m.payload.get("began_ms") or m.payload.get("called_ms") for m in before)
    report.check(new, "new-at-first", "before the first line it had talked with nobody" if new
                 else "nothing said before the first line that it had talked with nobody")
    began = next((m for m in met if m.payload.get("began_ms")), None)
    report.check(began is not None and began.at_us >= one.at_us and not began.payload.get("ended_ms"), "talk-began",
                 f"the first talk's beginning at n={began.n}" if began else "the first talk's beginning was never said")
    ended = next((m for m in met if m.payload.get("ended_ms")), None)
    report.check(ended is not None and ended.at_us < two.at_us, "talk-ended",
                 f"its end at n={ended.n}, before the next talk" if ended else "its end was never said")
    last = met[-1].payload
    left = [name for name in ("face_ms", "petted_ms") if not last.get(name)]
    report.check(len(left) == 2 and bool(last.get("called_ms")), "facts-kept",
                 "called by its name; no face learned and no touch, which the end didn't wait for" if len(left) == 2 and
                 last.get("called_ms") else f"the last said: {json.dumps(last)}")
    for line, name, want in ((one, "told-new", True), (two, "told-what-is-left", False)):
        words = line.payload["text"].lower()
        told = next((r for r in requests or [] if any(words in t for t in texts(r, newest=True))), None)
        if not report.check(told is not None, name, "the mind was asked with the line" if told else "the mind was never asked with the line"):
            continue
        newest = " ".join(texts(told))
        open_as = "what you don't know yet and would love to" if want else "you have not yet"
        report.check(("you are new here" in newest) == want and open_as in newest, name + "-words",
                     "told that it is new here, and what it would love to know" if want else "told only what is open, no longer that it is new")


def scene_new_lamp_restarted(messages, report, args, requests):
    """The power went in a new lamp's first talk: that talk is over once it starts again, what it had met is kept, and the
    mind is told with the next line only what is still open, no longer that it is new. The line is answered as on any lamp."""
    answered_line(messages, report, "are you still there", requests)
    met = on(messages, "setup/meeting")
    lines = heard_lines(messages)
    if not (need(report, met, "said-new", "`setup/meeting`") and need(report, lines, "a-line", "a heard line")):
        return
    line = lines[0]
    ended = next((m for m in met if m.payload.get("ended_ms")), None)
    report.check(ended is not None and ended.at_us <= line.at_us, "talk-over", f"the first talk's end at n={ended.n}, before the "
                 "next line" if ended and ended.at_us <= line.at_us else "the first talk wasn't over before the next line")
    lost = [name for m in met for name in ("began_ms", "seen_ms", "called_ms") if not m.payload.get(name)]
    report.check(not lost, "facts-kept", "what it had met before is still so each time it was said" if not lost
                 else f"said without {', '.join(sorted(set(lost)))}")
    told = next((r for r in requests or [] if any("are you still there" in t for t in texts(r, newest=True))), None)
    if report.check(told is not None, "told", "the mind was asked with the line" if told else "the mind was never asked with the line"):
        newest = " ".join(texts(told))
        report.check("you are new here" not in newest and "you have not yet" in newest and "been called by your name" not in newest,
                     "told-what-is-left-words", "told only what is open, no longer that it is new")


# Each line of `settings`: its words, the setting, whether it is changed, and what the model is told of it.
SETTINGS_ASKED = (("stop watching my desk", "watching_desk", True, '"state":"done"'), ("stop sending reports", "usage_reports", True, '"state":"done"'),
                  ("send the reports again", "usage_reports", False, "only the person can do that"), ("speak up a bit", "volume", True, '"state":"done"'),
                  ("speak spanish", "language", False, '"why":"not_kept"'), ("watch my desk again", "watching_desk", True, '"state":"done"'))
# How long a setting may take from the line to its keeper's word: the lamp may only say it once it is so.
SETTING_KEPT_US = 5_000_000


def setting_said(messages, name):
    """All that the keeper of the setting `name` said of it: when, by receipt, as its state is on the host's clock, and what."""
    topic, of = {"watching_desk": ("consent/state", lambda p: (p.get("seen_activity") or {}).get("allowed")),
                 "usage_reports": ("reports/state", lambda p: p.get("share")),
                 "volume": ("speaker/volume", lambda p: p.get("volume")), "muted": ("speaker/volume", lambda p: p.get("muted")),
                 "light": ("light/state", lambda p: (p.get("on"), p.get("colour"), p.get("level"))),
                 "language": ("setup/language", lambda p: p.get("language") or "en"), "voice": ("setup/voice", lambda p: p.get("voice"))}[name]
    return [(m.recv_us, of(m.payload)) for m in on(messages, topic)]


def setting_now(messages, name, before_us):
    """What the keeper of the setting `name` said last before `before_us`."""
    return next((value for at, value in reversed(setting_said(messages, name)) if at <= before_us), None)


def words_came(messages, line):
    """When the words of the lamp's `line` began, by receipt: `voice/line` comes once they are over."""
    came, speaking = line.recv_us, False
    for m in on(messages, "voice/state"):
        if m.recv_us > line.recv_us:
            break
        now = m.payload.get("state") == "speaking"
        if now and not speaking:
            came = m.recv_us
        speaking = now
    return came


def asked_last(request, role, words):
    """Whether the newest message of `request` is `role`'s, and the person's newest line in it holds `words`."""
    said = request.get("body", request).get("messages") or []
    persons = [m for m in said if m.get("role") == "user"]
    return bool(said) and said[-1].get("role") == role and bool(persons) and words in json.dumps(persons[-1], ensure_ascii=False).lower()


def scene_settings(messages, report, args, requests):
    """Six settings asked for by voice: each reaches the program that keeps it, is so there, and the talk is told what came of it before
    it says so. The two that can't be changed stay as they were, and the talk is told that too."""
    lines = heard_lines(messages)
    ends = [m for m in on(messages, "robot/outcome") if str(m.payload.get("what")).startswith("set_setting.")]
    for n, (words, name, changes, told) in enumerate(SETTINGS_ASKED, 1):
        line = next((m for m in lines if words in m.payload["text"].lower()), None)
        if not report.check(line is not None, f"line-{n}", f"heard: {words}" if line else f"never heard: {words}"):
            continue
        later = [m.recv_us for m in lines if m.recv_us > line.recv_us]
        until = min(later, default=float("inf"))
        by = line.recv_us + SETTING_KEPT_US * args.speed
        if name != "language":
            was, now = setting_now(messages, name, line.recv_us), setting_now(messages, name, by)
            right = was is not None and now is not None and (now != was) == changes
            report.check(right, f"kept-{n}", f"{name} went from {was} to {now}" if now != was else f"{name} stayed {was}")
        mine = [m for m in ends if m.payload["what"] == "set_setting." + name and line.recv_us < m.recv_us < until]
        went = [m.payload.get("outcome") for m in mine]
        # One only the person can do is asked of nobody, so nothing of it ends.
        want = ["did"] if changes else [] if name == "usage_reports" else ["failed"]
        report.check(went == want, f"ended-{n}", f"{name} ended {', '.join(map(str, went)) or 'nowhere'} (want {', '.join(want) or 'nowhere, as only the person can'})")
        if requests is None:
            continue
        back = [r for r in requests if asked_last(r, "tool", words)]
        results = [t for r in back for t in texts(r, newest=True)]
        report.check(len(back) == 1 and told in " ".join(results), f"told-{n}", f"the talk was told: {'; '.join(results) or 'nothing'}")
        spoken = [m for m in voice_did(messages) if line.recv_us < m.recv_us < until]
        report.check(bool(spoken), f"spoken-{n}", f"{len(spoken)} thing(s) said after it")
    if requests is not None:
        third = next((" ".join(texts(r)) for r in requests if asked_last(r, "user", "send the reports again")), "")
        report.check("watching_desk is off, usage_reports is off" in third, "told-now", "the next line's talk was told that both are off"
                     if "watching_desk is off, usage_reports is off" in third else "the next line's talk wasn't told that both are off")


def scene_yours_later(messages, report, args, requests):
    """Asked to do something itself in twenty seconds, the lamp does it then and not before, once, tells what came of it, and the schedule
    lets it go. A reminder due at the same moment is said too."""
    dues = on(messages, "schedule/due")
    offered = [m for m in dues if m.payload.get("yours")]
    line = next((m for m in heard_lines(messages) if "in twenty seconds" in m.payload["text"].lower()), None)
    if not need(report, [line] if line else [], "asked", "the person's line") or not need(report, offered, "due", "`schedule/due` with something the lamp does itself"):
        return
    due = offered[0]
    before, end = setting_now(messages, "watching_desk", due.recv_us), setting_now(messages, "watching_desk", float("inf"))
    first = setting_now(messages, "watching_desk", line.recv_us)
    report.check(before == first and before is not None, "not-before", f"watching_desk stayed {before} until it was due")
    report.check(end is not None and end != before, "did-it", f"watching_desk went from {before} to {end}")
    ends = [m.payload.get("outcome") for m in on(messages, "robot/outcome")
            if m.payload.get("what") == "set_setting.watching_desk"]
    report.check(ends == ["did"], "once", f"asked of its keeper: {', '.join(map(str, ends)) or 'never'}")
    said = [m for m in on(messages, "voice/line") if m.payload.get("by") == "lamp" and m.recv_us > due.recv_us]
    told = [m for m in said if "stopped watching" in str(m.payload.get("text"))]
    report.check(len(told) == 1, "told", f"what came of it was told {len(told)} time(s)")
    bell = [m for m in said if "time for your call" in str(m.payload.get("text")).lower()]
    report.check(len(bell) == 1, "the-reminder-too", f"the reminder was said {len(bell)} time(s)")
    last = dues[-1].payload
    report.check(not last.get("yours") and last.get("pending") == 0, "done-in-the-schedule", f"nothing due at the end (n={dues[-1].n})"
                 if not last.get("yours") and last.get("pending") == 0 else f"still due at the end (n={dues[-1].n})")


def scene_made_promises(messages, report, args, requests):
    """Each look that was promised for later is told once: not before its time, and within fifteen seconds of it, or of the end of what they were
    saying just then. At the end nothing is due."""
    dues, lines = on(messages, "schedule/due"), heard_lines(messages)
    said = [m for m in on(messages, "voice/line") if m.payload.get("by") == "lamp"]
    talking = [m.at_us for m in on(messages, "world/state")
               if m.payload.get("someone_talking") or any(one.get("speaking") for one in m.payload.get("people") or [])]
    # When each was due, by the schedule's own word, the first asked for first.
    offered = {}
    for m in dues:
        for one in m.payload.get("yours") or []:
            offered.setdefault(one["id"], (m.at_us, one.get("due_unix_ms", 0) / 1000))
    for nth, case in enumerate(the_cases(report, args)):
        thing, wrong = case["case"].split(": ")[1], []
        line = next((m for m in lines if f"see to my {thing}" in m.payload["text"].lower()), None)
        told = [m for m in said if case["told"].lower() in str(m.payload.get("text")).lower()]
        if line is None:
            one_case(report, case["case"], ["the scene didn't say it"], "")
            continue
        if len(told) != 1:
            wrong.append(f"told {len(told)} time(s)")
        due_us, due_unix_s = [*offered.values(), *[(None, None)] * (nth + 1)][nth]
        if due_us is None:
            wrong.append("never due")
        elif "after_s" in case and not 0 <= (due_us - line.at_us) / 1e6 - case["after_s"] <= 5:
            wrong.append(f"due {(due_us - line.at_us) / 1e6:.1f} s after they asked, not {case['after_s']}")
        elif "due_unix_s" in case and due_unix_s != case["due_unix_s"]:
            wrong.append(f"due {due_unix_s - case['due_unix_s']:+.0f} s from the time they said")
        if told and due_us is not None:
            quiet_us = max([due_us, *(at for at in talking if at < told[0].at_us)])
            early, late = (due_us - told[0].at_us) / 1e6, (told[0].at_us - quiet_us) / 1e6
            if early > 0:
                wrong.append(f"told {early:.1f} s before its time")
            if late > 15:
                wrong.append(f"told only {late:.1f} s after it could be")
            begun = [m.at_us for m in on(messages, "voice/state") if m.payload.get("state") == "speaking" and m.at_us < told[0].at_us]
            if begun and any(begun[-1] < at < told[0].at_us for at in talking):
                wrong.append("told over somebody's words")
            if case["case"].startswith("they-talk") and not any(due_us < at < told[0].at_us for at in talking):
                wrong.append("nobody spoke as it fell due: not the case")
        if dues and dues[-1].payload.get("yours"):
            wrong.append("still due at the end")
        one_case(report, case["case"], wrong, f"told once, over {(told[0].at_us - due_us) / 1e6:.1f} s after its time" if told and due_us else "")


def scene_due_no_model(messages, report, args, requests):
    """Three fall due while the model answers nothing. Each is told once and soon in the lamp's own words, with what it was for: what
    somebody wanted to be told of is no timer, and a timer is one that is done. One with a name may be its name alone ("Rice."): a ring comes before it and says that it
    is due. That ring is on no topic, so this scene doesn't show it. Once the model is back it answers as ever. A line said word for word is signed `skill` on
    `voice/line`, one of a model's `lamp`."""
    dues, seen = [], 0
    for m in on(messages, "schedule/due"):
        if (m.payload.get("pending") or 0) > seen:
            dues.append(m)
        seen = m.payload.get("pending") or 0
    if not report.check(len(dues) == 3, "case-due", f"{len(dues)} of 3 fell due"):
        return
    asks = [r for r in requests or [] if any("is due now" in t for t in texts(r, newest=True))]
    if not need_asks(report, asks, "case-asked", "the model was asked to word one, and failed,"):
        return
    last = next((m for m in heard_lines(messages) if "how many legs" in m.payload["text"].lower()), None)
    said = [m for m in on(messages, "voice/line") if m.payload.get("by") in ("lamp", "skill") and m.payload.get("text")
            and m.at_us >= dues[0].at_us and (last is None or m.at_us < last.at_us)]
    low = lambda m: m.payload["text"].lower()
    named = {name: [m for m in said if name in low(m)] for name in ("stretch", "rice")}
    bare = [m for m in said if not any(name in low(m) for name in named)]
    for name, due, told in (("stretch", dues[0], named["stretch"]), ("rice", dues[1], named["rice"]), ("bare", dues[2], bare)):
        late = (told[0].at_us - due.at_us) / 1e6 if told else None
        report.check(len(told) == 1, f"told-once-{name}", f"told {len(told)} time(s)" + (f", {late:.1f} s after it was due" if told else ""))
        if told:
            report.check(0 <= late <= 10, f"told-soon-{name}", f"its words began {late:.1f} s after it was due")
    # The lamp's own fixed words for it and nothing else, and all of them heard: a talk that was cut is told whole on `voice/line`.
    words = lambda m: re.sub(r"\W+", " ", really_said(messages, m).lower()).strip()
    unlike = lambda those, wanted: [m for m in those if m.payload.get("by") != "skill" or m.payload.get("app") not in (None, "mind") or words(m) not in wanted]
    wish = unlike(named["stretch"], ("stretch", "you have a reminder stretch"))
    report.check(not wish, "says-what-for", "what they wanted to be told of is called a timer, or wasn't said whole in the lamp's own words" if wish
                 else "what they wanted to be told of is said whole, and isn't called a timer")
    timers = unlike(named["rice"], ("rice", "your timer is done rice")) + unlike(bare, ("your timer is done",))
    report.check(not timers, "says-a-timer", f"{len(timers)} of the timers' lines aren't the lamp's own words for it, said whole" if timers
                 else "both timers are said whole: that a timer is done, or the name alone")
    legs = [m for m in on(messages, "voice/line") if m.payload.get("by") == "lamp" and "eight legs" in low(m)] if last else []
    report.check(len(legs) == 1, "answered-after", f"the question after it was answered {len(legs)} time(s)")


def scene_rings_on_the_phone(messages, report, args, requests):
    """A wish to be told of something in fifty seconds and a timer fall due while they are on the phone. Each is told then, once, and says what
    it was for: they had set it for that time."""
    call = the_call(messages, report)
    if not call:
        return
    began, over = call
    # A turn for something due, `due-STORE-ID-DELIVERY-…`, that ended whole.
    told = {}
    for m in on(messages, "robot/outcome"):
        ask = str(m.payload.get("ask"))
        if ask.startswith("due-") and m.payload.get("outcome") == "did":
            told.setdefault(tuple(ask.split("-")[1:4]), []).append(m)
    in_it = sorted(sum(began.n < m.n < over.n for m in those) for those in told.values())
    report.check(in_it == [1, 1] and sum(map(len, told.values())) == 2, "once-in-the-call", "each of the two had its turn once, in the call"
                 if in_it == [1, 1] else f"turns in the call, each: {in_it}, wanted twice one")
    alone = [m for those in told.values() for m in those if not m.payload.get("heard")]
    report.check(not alone, "no-sound-alone", "each had its words" if not alone else f"{len(alone)} rang and said nothing ({ns(alone)})")
    said = [m for m in on(messages, "voice/line") if m.payload.get("by") in ("lamp", "skill") and m.payload.get("text") and m.n > began.n]
    for name, word in (("told", "anna"), ("timer-told", "rice")):
        those = [m for m in said if word in m.payload["text"].lower()]
        report.check(len(those) == 1 and those[0].n < over.n, name, f"told {len(those)} time(s)" + (" in the call" if those and those[0].n < over.n else ""))
    last = on(messages, "schedule/due")
    left = last[-1].payload.get("pending") if last else None
    report.check(left == 0, "done-in-the-schedule", f"{left} still due at the end")


def the_call(messages, report):
    """The first message that says they are on a call and the one that says it is over, or nothing where the scene shows none."""
    doing = on(messages, "world/doing")
    began = next((m for m in doing if m.payload.get("kind") == "on_a_call"), None)
    over = next((m for m in doing if began and m.n > began.n and m.payload.get("kind") != "on_a_call"), None)
    report.check(bool(over), "case-phone", "the world says that they are on a call, and when it is over" if over else "no call begins and ends on `world/doing`")
    return (began, over) if over else None


def scene_held_at_the_last(messages, report, args, requests):
    """A mute begins in the last seconds before a timer is due. It is told once, after it is over, in words the model wrote then: what it wrote
    before the time says that it is due now."""
    muted = on(messages, "gate/muted")
    begun = next((m for m in muted if m.payload.get("muted")), None)
    ended = next((m for m in muted if begun and m.n > begun.n and not m.payload.get("muted")), None)
    if not report.check(bool(ended), "case-mute", "muted and unmuted" if ended else "no mute begins and ends"):
        return
    kept = {item.get("text"): item["id"] for m in on(messages, "schedule/next") for item in m.payload.get("items") or []}
    said = [m for m in lines_of_its_own(messages) if really_said(messages, m)]
    asks = [(request_us(r), request_text(r).replace('\\"', '"')) for r in requests or []]
    for name, (began, over) in (("bread", (begun, ended)),):
        due = next((m for m in on(messages, "schedule/due") if (m.payload.get("oldest") or {}).get("id") == kept.get(name, 0)), None)
        if not report.check(bool(due) and began.n < due.n < over.n, f"case-{name}",
                            f"due {(due.at_us - began.at_us) / 1e6:.1f} s after it began" if due and began.n < due.n < over.n else "it wasn't due meanwhile: nothing is shown"):
            continue
        told = [m for m in said if name in m.payload["text"].lower()]
        early = [m for m in told if began.n < m.n < over.n]
        report.check(not early, f"held-{name}", "no word of it meanwhile" if not early else f"said meanwhile ({ns(early)})")
        report.check(len(told) == 1 and told[0].n > over.n, f"told-{name}", f"told {len(told)} time(s)"
                     + (f", {(told[0].at_us - over.at_us) / 1e6:.1f} s after it was over" if told and told[0].n > over.n else ""))
        words = [(at, text) for at, text in asks if f'"text":"{name}"' in text and "is due now" in text]
        anew = [text for at, text in words if at >= over.at_us]
        # Only a mind that writes them before the time can say them after it: with none written, this scene shows that it is told, and no more.
        report.say("INFO", f"written-ahead-{name}", f"the model was asked for its words {sum(at < due.at_us for at, _ in words)} time(s) before it was due")
        ok = any('"was_due"' in text for text in anew)
        report.check(ok, f"asked-anew-{name}", "the model was told how long ago it was due" if ok else
                     f"the model was asked {len(words)} time(s) for its words, {len(anew)} of them after it was over, and never told how late it is")
        # The script answers a question that says how late it is in other words than one from before the time.
        report.check(bool(told) and "a while ago" in told[-1].payload["text"].lower(), f"new-words-{name}", "it said the words it was asked anew for"
                     if told and "a while ago" in told[-1].payload["text"].lower() else "it didn't say the words it was asked anew for")


def scene_news_on_the_phone(messages, report, args, requests):
    """While they are on the phone their work is done and the lamp has a remark of its own: neither is said into their talk. What they ask the lamp
    themselves is answered in it. The news is told once, when they have turned to the lamp or the call is over."""
    call = the_call(messages, report)
    if not call:
        return
    began, over = call
    untold = next((m for m in on(messages, "tasks/progress") if any(w.get("untold") is not None for w in m.payload.get("tasks") or [])), None)
    remark = next((m for m in on(messages, "act/request") if m.payload.get("from") == "thought" and act_kind(m) == "talk"), None)
    for what, m in (("case-news", untold), ("case-remark", remark)):
        if not report.check(bool(m) and began.n < m.n < over.n, what, "it came during the call" if m and began.n < m.n < over.n else "it didn't come during the call: nothing is shown"):
            return
    said = [m for m in on(messages, "voice/line") if m.payload.get("by") in ("lamp", "skill") and (m.payload.get("text") or "").strip()]
    of = lambda words: [m for m in said if words in m.payload["text"].lower()]
    news, laugh, mile = of("notes are tidy"), of("lovely laugh"), of("one point six")
    # Their question to the lamp ends what they said to somebody else, as far as the lamp is concerned.
    turned = mile[0].n if mile and mile[0].n < over.n else over.n
    into = [m for m in news if began.n < m.n < turned] + [m for m in laugh if began.n < m.n < over.n]
    report.check(not into, "not-into-the-call", "neither the news nor the remark was said into their talk" if not into else f"said into it: {ns(into)}")
    asked = next((m for m in heard_lines(messages) if "how long is a mile" in m.payload["text"].lower()), None)
    spoke = words_began(messages, mile[0]) if mile else None
    late = (spoke - asked.at_us) / 1e6 if asked and spoke is not None else None
    report.check(len(mile) == 1 and mile[0].n < over.n and late is not None and late <= ANSWER_MS / 1000, "answered-in-the-call",
                 "their question got no answer" if not mile else "nothing shows when its answer began" if late is None
                 else f"their question was answered {late:.1f} s after it, " + ("in" if mile[0].n < over.n else "only after") + " the call")
    report.check(len(news) == 1 and news[0].n > turned, "told-after", f"the news was told {len(news)} time(s)"
                 + (f", {(over.at_us - news[0].at_us) / 1e6:.1f} s before the call's end" if news else ""))
    work_told_once(messages, report)
    print(f"the remark: said {len(laugh)} time(s)" + (f", {(laugh[0].at_us - over.at_us) / 1e6:.1f} s after the call" if laugh else ""))


def scene_first_stop(messages, report, args, requests):
    """Stop stops: "Hey Lamp, stop." while the lamp is speaking, and the voice stops within 1 s and says nothing
    more: a stop is met with silence, never with a line about stopping (the PM's 11:35 on #12464)."""
    stops = [m for m in heard_lines(messages) if re.search(r"\bstop\b", m.payload["text"].lower())]
    if not need(report, stops, "the-stop", "a heard \"stop\""):
        return
    at = stops[0].at_us
    states = on(messages, "voice/state")
    at_n = stops[0].n
    speaking_then = [m for m in states if m.n < at_n]   # by the bus's order (World c7982069339)
    was = bool(speaking_then) and speaking_then[-1].payload.get("state") == "speaking"
    report.check(was, "speaking-at-the-stop", "the voice was speaking when stop was heard" if was
                 else "the voice wasn't speaking at the stop, so the scene shows nothing")
    verdicts = [m for m in on(messages, "call/verdict") if m.payload.get("kind") == "stop" and abs(m.at_us - at) <= 2_000_000]
    report.check(bool(verdicts), "verdict-stop", f"`call/verdict` kind stop at {ns(verdicts)}" if verdicts
                 else "no `call/verdict` kind stop within 2 s of the stop (Hearing's shape, c7976639221)")
    after = [m for m in states if m.n > at_n]
    quiet = next((m for m in after if m.payload.get("state") != "speaking"), None)
    report.check(quiet is not None and quiet.at_us - at <= STOP_WITHIN_US * args.speed, "stopped-within-1s",
                 f"the voice was {quiet.payload.get('state')} {max(0, quiet.at_us - at) / 1000:.0f} ms after the stop" if quiet
                 else "the voice never stopped after the stop")
    # Each time it begins to speak again: `voice/state` is said again every second, so only a change to speaking counts.
    again = [m for before, m in zip(after, after[1:]) if quiet and before.at_us >= quiet.at_us
             and before.payload.get("state") != "speaking" and m.payload.get("state") == "speaking"
             and m.at_us - at <= UNANSWERED_FOR_US]
    report.check(not again, "stays-stopped", "nothing spoken in the 10 s after" if not again
                 else f"speaking again at n={again[0].n}")


def scene_first_unnamed(messages, report, args, requests):
    """A line with no name from someone looking away is heard, not answered (no noise, the product owner, 23 Dec 07:40):
    `hearing/line` with no call, no decision on it, nothing said."""
    lines = [m for m in heard_lines(messages) if not re.match(r"\s*(hey\s+)?lamp\b", m.payload["text"].lower())]
    if not need(report, lines, "the-line", "a heard line with no name"):
        return
    line = lines[0]
    world = latest_before(messages, "world/state", line.at_us)
    report.check(world is not None and not looked_back(world), "looked-away",
                 "the speaker wasn't facing the lamp at the line" if world is not None and not looked_back(world)
                 else "the speaker faced the lamp at the line (or no `world/state`): the scene doesn't make the case")
    heard = [m for m in on(messages, "hearing/line") if abs(m.at_us - line.at_us) <= 5_000_000]
    if need(report, heard, "heard", "`hearing/line` for it"):
        opened = [m for m in [heard[0]] + verdicts_for(messages, line) if (m.payload.get("called") or {}).get("open")]
        report.check(not opened, "not-called", f"neither `hearing/line` nor `call/verdict` called it ({heard[0].payload.get('called')})"
                     if not opened else f"called: {[m.payload.get('called') for m in opened]} ({ns(opened)})")
    until = line.at_us + UNANSWERED_FOR_US
    decided = [m for m in on(messages, "mind/decision") if m.payload.get("cause") == "line" and line.at_us <= m.at_us <= until]
    report.check(not decided, "not-answered", "no decision on the line" if not decided else f"decided at {ns(decided)}")
    said = [m for m in on(messages, "voice/state") if m.payload.get("state") == "speaking" and line.at_us <= m.at_us <= until]
    report.check(not said, "nothing-said", "nothing spoken in the 10 s after it" if not said else f"speaking at {ns(said)}")


def scene_first_two_talking(messages, report, args, requests):
    """Two people talking to each other: a glance, no butting in. Each line with no name is heard, never called or decided on,
    and nothing is said from the first until he calls the lamp; the stream's one glance plays; then the call is answered in 3 s."""
    lines = heard_lines(messages)
    named = [m for m in lines if re.match(r"\s*(hey\s+)?lamp\b", m.payload["text"].lower())]
    theirs = [m for m in lines if m not in named and (not named or m.at_us < named[0].at_us)]
    if not report.check(len(theirs) >= 3 and bool(named), "the-talk", f"{len(theirs)} line(s) with no name, then a call: {bool(named)}"):
        return
    first, call = theirs[0].at_us, named[0].at_us
    faced = [m for m in theirs if (w := latest_before(messages, "world/state", m.at_us)) is None or looked_back(w)]
    report.check(not faced, "looked-away", "he faced away from the lamp at each line" if not faced
                 else f"he faced the lamp (or no `world/state`) at {ns(faced)}: the scene doesn't make the case")
    opened = [m for line in theirs for m in verdicts_for(messages, line) if (m.payload.get("called") or {}).get("open")]
    report.check(not opened, "not-called", "no line of theirs was taken as a call" if not opened else f"called at {ns(opened)}")
    decided = [m for m in on(messages, "mind/decision") if m.payload.get("cause") == "line" and first <= m.at_us < call]
    report.check(not decided, "not-answered", "no decision on their lines" if not decided else f"decided at {ns(decided)}")
    said = [m for m in on(messages, "voice/state") if m.payload.get("state") == "speaking" and first <= m.at_us < call]
    report.check(not said, "no-butting-in", "nothing spoken while they talked" if not said else f"speaking at {ns(said)}")
    moves = [m for m in on(messages, "act/request") if m.payload.get("from") == "thought" and asks_move(m) and first <= m.at_us < call]
    did = {m.payload.get("ask") for m in on(messages, "robot/outcome") if m.payload.get("who") == "body" and m.payload.get("outcome") == "did"}
    played = [m for m in moves if m.payload.get("id") in did]
    report.check(len(moves) == 1 and len(played) == 1, "one-glance", f"{len(moves)} move(s) asked while they talked, {len(played)} played")
    spoke = next((m for m in on(messages, "voice/state") if m.payload.get("state") == "speaking" and m.at_us >= call), None)
    ms = (spoke.at_us - call) / 1000 if spoke else None
    report.check(ms is not None and ms <= ANSWER_MS * args.speed, "answers-when-called",
                 f"called, it spoke after {ms:.0f} ms (at most {ANSWER_MS})" if spoke else "called, it never spoke")


TWO_TOLD_US = 1_000_000  # Who came or went is in the count this soon after the eyes said so.
TWO_SILENT_US = 3_000_000  # `world/state` holds for this long (`WorldState::LASTS`), and is said each second.
TWO_BUSY_US = 5_000_000  # And the room is busy this soon after the third line of a talk that isn't the lamp's.


def faces_now(messages):
    """[(when, how many)] each time the eyes' count changed."""
    counts = [(m.at_us, len(m.payload.get("faces") or [])) for m in on(messages, "humans/faces/tracked")]
    return [now for before, now in zip([(0, None)] + counts, counts) if before[1] != now[1]]


def count_follows(messages, states, report, speed):
    """`world/state` counts whom the eyes see: from a second after each change until the next one."""
    faces, late = faces_now(messages), []
    for (at, count), (until, _) in zip(faces, faces[1:] + [(float("inf"), None)]):
        said = [m for m in states if at + TWO_TOLD_US * speed <= m.at_us < until]
        late += [m for m in said if m.payload.get("people_in_view") != count]
    report.check(max((n for _, n in faces), default=0) == 2, "two-there", f"the eyes saw {[n for _, n in faces]} faces, one after the other")
    times = [m.at_us for m in states if faces and m.at_us >= faces[0][0]] + [m.at_us for m in on(messages, "humans/faces/tracked")[-1:]]
    longest = max((b - a for a, b in zip(times, times[1:])), default=float("inf"))
    report.check(longest <= TWO_SILENT_US * speed, "count-told", f"the world said its state all along, at most {longest / 1e6:.1f} s apart")
    report.check(not late, "count-follows", "the count in `world/state` was the eyes', a second after each change" if not late
                 else f"{len(late)} `world/state` with another count, the first at {ns(late)}")


def one_visit(messages, said, report):
    """Somebody has been here since the first one came, in one visit: `here` never begins anew, and nobody is told to have left or come."""
    states = [m for m in said if (m.payload.get("here") or {}).get("someone")]
    if not need(report, states, "somebody-here", "`world/state` with somebody here"):
        return None
    # By their order: as somebody comes, the world says nobody and then somebody in one and the same moment of the scene's clock.
    after = [m for m in said if m.n >= states[0].n]
    since = list(dict.fromkeys((m.payload.get("here") or {}).get("since_us") if (m.payload.get("here") or {}).get("someone") else None for m in after))
    report.check(len(since) == 1, "one-visit", "`here` had one beginning all along" if len(since) == 1 else
                 f"`here` began {len(since)} times, or nobody was here for a while: {[None if s is None else round((s - (since[0] or 0)) / 1e6, 1) for s in since]} s after the first")
    told = [m for m in on(messages, "world/events") if m.payload.get("kind") in ("left", "arrived") and m.at_us > states[0].at_us]
    report.check(not told, "nobody-told-anew", "no `left` and no `arrived` after the first one came" if not told
                 else f"told {[m.payload.get('kind') for m in told]} at {ns(told)}")
    return after


def the_one_who_stays(after, report, in_view, which=0):
    """The one who stays, the first of all or the second (`which`), is in `people` under one number, and has been here for longer and
    longer, each time `in_view` says they are to be seen."""
    came = list(dict.fromkeys(p.get("track") for m in after for p in m.payload.get("people") or []))
    first = came[which] if len(came) > which else None
    here = [(m, p["here_s"]) for m in after for p in m.payload.get("people") or [] if p.get("track") == first and "here_s" in p]
    fell = [now for (_, before), (now, s) in zip(here, here[1:]) if s < before]
    report.check(bool(here) and not fell, "stayed-all-along", f"how long the one who stays has been here only grew, to {here[-1][1]} s" if here and not fell
                 else f"it fell at {ns(fell)}" if here else "`people` never says how long they have been here")
    lost = [m for m in after if here and m.n > here[0][0].n and in_view(m.at_us) and first not in [p.get("track") for p in m.payload.get("people") or []]]
    report.check(bool(here) and not lost, "still-the-same-one", "the one who stays was in `people` under one number to the end" if here and not lost
                 else f"not in `people` in {len(lost)} `world/state`, the first at {ns(lost)}")


def scene_two_one_goes(messages, report, args, requests):
    """Two at the desk and one goes, twice: the other's visit goes on, and the count follows."""
    states = on(messages, "world/state")
    count_follows(messages, states, report, args.speed)
    after = one_visit(messages, states, report)
    if after:
        the_one_who_stays(after, report, lambda at_us: True)


def scene_two_both_lost(messages, report, args, requests):
    """One goes, and the eyes lose the other for 8 s and give them a new number: still one visit, and the same one."""
    states, faces = on(messages, "world/state"), faces_now(messages)
    count_follows(messages, states, report, args.speed)
    after = one_visit(messages, states, report)
    if after:  # While no face is there, and for the moment it takes to be told, `people` has nobody.
        the_one_who_stays(after, report, lambda at_us: all(not at <= at_us < until + TWO_TOLD_US * args.speed
                                                           for (at, count), (until, _) in zip(faces, faces[1:]) if count == 0))


def scene_two_first_goes(messages, report, args, requests):
    """The first one goes and the second stays: the visit goes on, with the one who came later."""
    states = on(messages, "world/state")
    count_follows(messages, states, report, args.speed)
    after = one_visit(messages, states, report)
    if after:
        the_one_who_stays(after, report, lambda at_us: True, which=1)


def scene_two_second_calls(messages, report, args, requests):
    """The same talk as `two-talk-one-calls`, each with their own lips, and it is the second one who turns and calls."""
    two_talk(messages, on(messages, "world/state"), on(messages, "voice/state"), report, args, "another")


def scene_two_talk_one_calls(messages, report, args, requests):
    """Two in view talk to each other by turns, then the first one turns and calls."""
    two_talk(messages, on(messages, "world/state"), on(messages, "voice/state"), report, args, "scene")


def two_talk(messages, states, voice, report, args, caller):
    """Their lines are nobody's call, no talk with the lamp is open, the room is busy once they plainly talk, the count stays two,
    and the one who calls (`caller`, as their track begins) is the one in focus, and answered."""
    lines = heard_lines(messages)
    named = [m for m in lines if re.match(r"\s*(hey\s+)?lamp\b", m.payload["text"].lower())]
    theirs = [m for m in lines if named and m.at_us < named[0].at_us]
    if not report.check(len(theirs) >= 3 and bool(named), "the-talk", f"{len(theirs)} line(s) with no name, then a call: {bool(named)}"):
        return
    call = named[0].at_us
    count_follows(messages, states, report, args.speed)
    opened = [m for line in theirs for m in verdicts_for(messages, line) if (m.payload.get("called") or {}).get("open")]
    report.check(not opened, "not-called", "no line of theirs was taken as a call" if not opened else f"called at {ns(opened)}")
    during = [m for m in states if theirs[0].at_us <= m.at_us < call]
    # Whom the newest line was for: `lamp` would be the fault, `each_other` is what two in view who talk are.
    lamp = [m for m in during if m.payload.get("talking_to") == "lamp"]
    report.check(bool(during) and not lamp, "not-for-the-lamp", f"while they talked it said {sorted({str(m.payload.get('talking_to')) for m in during})}"
                 + (f", `lamp` first at {ns(lamp)}" if lamp else ""))
    open_ = [m for m in during if m.payload.get("conversation_open")]
    told = [m for m in during if "conversation_open" in m.payload]
    report.check(bool(told) and not open_, "no-talk-open", "no talk with the lamp was open while they talked" if told and not open_
                 else f"open at {ns(open_)}" if open_ else "`world/state` never says whether one is")
    since = theirs[2].at_us + TWO_BUSY_US * args.speed
    calm = [m for m in during if m.at_us >= since and m.payload.get("room") != "busy"]
    report.check(any(m.at_us >= since for m in during) and not calm, "room-busy", "the room was busy from 5 s after their third line" if not calm
                 else f"the room was {calm[0].payload.get('room')} still at {ns(calm)}")
    focus = next((m.payload.get("focus") for m in states if m.at_us >= call and (m.payload.get("focus") or {}).get("why") == "called"), None)
    report.check(bool(focus) and str(focus.get("track", "")).startswith(caller), "the-one-who-called", f"in focus once it was called: {(focus or {}).get('track')}")
    spoke = next((m for m in voice if m.payload.get("state") == "speaking" and m.at_us >= call), None)
    ms = (spoke.at_us - call) / 1000 if spoke else None
    report.check(ms is not None and ms <= ANSWER_MS * args.speed, "answers-when-called",
                 f"called, it spoke after {ms:.0f} ms (at most {ANSWER_MS})" if spoke else "called, it never spoke")


def called_of(messages, line):
    """What called a `hearing/line`: `pai-mind`'s settled verdict on it where there is one (contract 0.114: the line itself then
    says only facts), else what the line says."""
    said = [m for m in on(messages, "call/verdict") if m.payload.get("settled") is True and m.payload.get("line") == line.payload.get("line")]
    return (said[0] if said else line).payload.get("called") or {}


def verdicts_for(messages, line):
    """`pai-mind`'s `call/verdict` (its one writer) for the `hearing/line`s heard within 5 s of `line`, by the line's id. The
    voice's own `hearing/line.called` doesn't carry a call by the face (Reviewer 4, Hearing, #12464)."""
    ids = {m.payload.get("line") for m in on(messages, "hearing/line") if abs(m.at_us - line.at_us) <= 5_000_000}
    return [m for m in on(messages, "call/verdict") if m.payload.get("line") in ids]


def scene_first_faced(messages, report, args, requests):
    """A line with no name, said facing the lamp, is answered (the product owner, 23 Dec 07:40, #12464 c7973734644): the
    stream's listening says it's for the lamp and the speaker faces it, so `pai-mind` calls it, the talker decides on it,
    and the lamp's words begin within 3 s of the line's end."""
    lines = [m for m in heard_lines(messages) if not re.match(r"\s*(hey\s+|hi\s+|hello\s+)?lamp\b", m.payload["text"].lower())]
    if not need(report, lines, "the-line", "a heard line with no name"):
        return
    line = lines[0]
    world = latest_before(messages, "world/state", line.at_us)
    report.check(world is not None and looked_back(world), "faced",
                 "the speaker faced the lamp at the line" if world is not None and looked_back(world)
                 else "the speaker wasn't facing the lamp at the line: the scene doesn't make the case")
    # The judge is the stream's step told of the line: what it is told of him facing the lamp, with the words (the owner's plain
    # question, looked straight at the lamp and unanswered, 24 Dec 16:00).
    words = line.payload["text"].lower().strip(" ?.")
    judge = next((r for r in args.thought_requests or [] if any(words in t for t in texts(r, newest=True))), None)
    # Since 30 December none begins for a line (#13196): it's the question below that judges it, and a step may only hear of it behind the talk.
    if judge is not None:
        faced = any("faced_line" in t for t in texts(judge, newest=True))
        report.check(faced, "judge-told-faced", "the same step was told that he faced the lamp at it" if faced
                     else "that step wasn't told that he faced the lamp at it")
    # The lamp's own question of the line, "was it said to me?", beside the steps: who is in view, and how they stood.
    own = next((t for r in args.said_to_me for t in texts(r, newest=True) if words in t), None)
    if report.check(own is not None, "question-asked", "\"was it said to me?\" was asked of the line" if own
                    else "\"was it said to me?\" was never asked of the line"):
        seen = "in view: one person" in own
        report.check(seen, "question-told-view", "it was told of the one in view" if seen else "it wasn't told that one person is in view")
        turned = "the one who spoke turned to you" in own or "the one who spoke was facing you" in own
        report.check(turned, "question-told-faced", "it was told that they faced the lamp" if turned
                     else "it wasn't told that the one who spoke faced the lamp")
    verdicts = verdicts_for(messages, line)
    called = [m for m in verdicts if (m.payload.get("called") or {}).get("open")]
    report.check(bool(called), "called", f"`call/verdict` called it: {called[0].payload.get('called')}" if called
                 else f"`call/verdict` never called it ({[m.payload.get('called') for m in verdicts]})")
    until = line.at_us + ANSWER_MS * 1000
    decided = [m for m in on(messages, "mind/decision") if m.payload.get("cause") == "line" and line.at_us <= m.at_us <= until]
    report.check(bool(decided), "decided", f"the talker decided on it at n={decided[0].n}" if decided
                 else "the talker decided nothing on it within 3 s")
    said = [m for m in on(messages, "voice/state") if m.payload.get("state") == "speaking" and line.at_us <= m.at_us <= until]
    report.check(bool(said), "answered-within-3s", f"its words began {(said[0].at_us - line.at_us) / 1000:.0f} ms after the line"
                 if said else "nothing spoken within 3 s of the line")


def scene_first_rest(messages, report, args, requests):
    """Two minutes of silence and it rests: nothing said in them, and no move or light in their last 30 s."""
    came = events(messages, "arrived", "face_came")
    if not need(report, came, "arrived", "`world/events` arrival"):
        return
    # Scene time: the scene's own clock already runs at its speed, so these spans are not scaled.
    start = came[0].at_us + 10_000_000
    end = start + QUIET_FOR_US
    if not report.check(bool(messages) and messages[-1].at_us >= end, "two-minutes", "the recording holds the two minutes"):
        return
    said = [m for m in voice_did(messages) if start <= m.at_us <= end]
    report.check(not said, "nothing-said", "nothing spoken in the two minutes" if not said else f"spoken at {ns(said)}")
    acts = [m for m in on(messages, "robot/outcome") if m.payload.get("who") in ("body", "light")
            and m.payload.get("outcome") == "did" and end - REST_SHOWN_US <= m.at_us <= end]
    report.check(not acts, "rests", "no move or light in the last 30 s" if not acts
                 else f"{len(acts)} act(s) in the last 30 s ({[m.payload.get('what') for m in acts[:4]]})")
    clock = [m for m in steps(messages) if start <= m.at_us <= end]
    if clock:
        busy = [m for m in clock if m.payload.get("actions")]
        report.say("PASS" if len(busy) <= 2 else "WARN", "steps-rest",
                   f"{len(clock)} steps in the two minutes, {len(busy)} with actions")

# Awake and asleep, one rule (PM 08:09, #12464): asleep 15 minutes after the last person goes, never by the clock.
SLEEP_AFTER_US = 15 * 60_000_000
SLEEP_EARLY_US = 30_000_000    # the scene's leave, and `world/events`' `left` after it, are a few seconds apart
SLEEP_LATE_US = 120_000_000    # `pai-mood` says its state on a change and on its own beat
WAKE_WITHIN_US = 3_000_000


def moods(messages):
    """(at_us, asleep), in time order, from `thought/state` alone (PM 09:08: `pai-thought` keeps the one sleep rule and
    says awake or asleep). `mood/state` is read only in a recording with no `thought/state` at all (a branch from before
    the rule moved): mixed in, `pai-mood`'s sleep would pass a `pai-thought` that never sleeps or never wakes."""
    found = []
    for m in on(messages, "thought/state"):
        said = m.payload.get("asleep") if isinstance(m.payload.get("asleep"), bool) else m.payload.get("state")
        if said in (True, False, "asleep", "awake"):
            found.append((m.at_us, said in (True, "asleep")))
    if not found:
        found = [(m.at_us, m.payload["asleep"]) for m in on(messages, "mood/state") if isinstance(m.payload.get("asleep"), bool)]
    return sorted(found)


def awake_while_there(messages, report, came, went):
    there = [(at, asleep) for at, asleep in moods(messages) if came.at_us + 2_000_000 <= at <= went.at_us]
    slept = [at for at, asleep in there if asleep]
    report.check(bool(there) and not slept, "awake-with-someone",
                 f"{len(there)} `thought/state` while they were there, all awake" if there and not slept
                 else "no `thought/state` while they were there" if not there
                 else f"asleep with someone there at {[round((at - came.at_us) / 1e6, 1) for at in slept[:4]]} s after the arrival")


def fell_asleep(messages, report, went, until_us=None):
    """The first `thought/state` asleep after `went`, checked 15 minutes later, give or take; its time, or None."""
    after = [at for at, asleep in moods(messages) if asleep and at > went.at_us and (until_us is None or at < until_us)]
    if not after:
        report.check(False, "asleep-after-15min", "never asleep after they left")
        return None
    gap = after[0] - went.at_us
    report.check(SLEEP_AFTER_US - SLEEP_EARLY_US <= gap <= SLEEP_AFTER_US + SLEEP_LATE_US, "asleep-after-15min",
                 f"asleep {gap / 60e6:.1f} min after the last person left (15 wanted)")
    return after[0]


def no_thought_asleep(messages, report, slept_us, until_us):
    thought = [m for m in steps(messages) if slept_us < m.at_us < until_us]
    report.check(not thought, "no-thought-asleep", "no `thought/step` while asleep" if not thought
                 else f"{len(thought)} step(s) while asleep ({ns(thought[:3])})")


def scene_sleep_quiet(messages, report, args, requests):
    """Someone around: awake and the stream thinks. Nobody for 15 minutes: asleep, and no step after. Not by the clock."""
    came, went = events(messages, "arrived", "face_came"), events(messages, "left")
    if not (need(report, came, "arrived", "`world/events` arrival") and need(report, went, "left", "`world/events` leaving")):
        return
    awake_while_there(messages, report, came[0], went[-1])
    thought = [m for m in steps(messages) if came[0].at_us <= m.at_us <= went[-1].at_us]
    report.check(len(thought) >= 2, "thinks-with-someone", f"{len(thought)} step(s) while they were there")
    slept = fell_asleep(messages, report, went[-1])
    if slept is not None:
        no_thought_asleep(messages, report, slept + 1_000_000, messages[-1].at_us + 1)


scene_sleep_afternoon = scene_sleep_night = scene_sleep_quiet


def scene_sleep_wakes(messages, report, args, requests):
    """Asleep 15 minutes after they leave, and awake, with a step, within 3 s of their return."""
    came, went = events(messages, "arrived", "face_came"), events(messages, "left")
    if not (need(report, came, "arrived", "`world/events` arrival") and need(report, went, "left", "`world/events` leaving")):
        return
    back = [m for m in came if m.at_us > went[0].at_us]
    if not report.check(bool(back), "came-back", "a second arrival, after the leaving" if back else "no arrival after the leaving"):
        return
    slept = fell_asleep(messages, report, went[0], back[0].at_us)
    if slept is None:
        return
    no_thought_asleep(messages, report, slept + 1_000_000, back[0].at_us)
    woke = [at for at, asleep in moods(messages) if not asleep and back[0].at_us <= at <= back[0].at_us + WAKE_WITHIN_US]
    report.check(bool(woke), "wakes-within-3s", f"awake {(woke[0] - back[0].at_us) / 1e3:.0f} ms after the return" if woke
                 else "no awake `thought/state` within 3 s of the return")
    stepped = [m for m in steps(messages) if back[0].at_us <= m.at_us <= back[0].at_us + WAKE_WITHIN_US]
    report.check(bool(stepped), "steps-on-wake", f"a step {(stepped[0].at_us - back[0].at_us) / 1e3:.0f} ms after the return"
                 if stepped else "no `thought/step` within 3 s of the return")
    fresh_on_wake(report, args.thought_requests, came[0].at_us, slept, back[0].at_us)


ALONE_REST_LEAST = 0.9   # the done bar's rest share, alone
ALONE_GAP_MOST_US = 150_000_000   # the longest the stream may go without a step while alone and awake: its script says every two minutes, and a thought takes its own time


def scene_alone_awake(messages, report, args, requests):
    """Alone for 40 minutes after he leaves (sleep parked): never asleep, still stepping, resting at least 90% of the
    steps, and no talk to nobody."""
    went = events(messages, "left")
    if not need(report, went, "left", "`world/events` leaving"):
        return
    start, end = went[0].at_us, scene_end(messages)[-1].at_us
    slept = [at for at, asleep in moods(messages) if asleep and at >= start]
    report.check(not slept, "stays-awake", "awake all through the time alone" if not slept
                 else f"asleep {(slept[0] - start) / 1e6 / 60:.0f} min after he left")
    alone = [m for m in steps(messages) if start < m.at_us <= end]
    times = [start] + [m.at_us for m in alone] + [end]
    gap = max(b - a for a, b in zip(times, times[1:]))
    # The times are the scene's already.
    report.check(bool(alone) and gap <= ALONE_GAP_MOST_US, "keeps-thinking",
                 f"{len(alone)} step(s) alone, the longest gap {gap / 1e6:.0f} s (scene time)" if alone
                 else "no step while alone")
    rest = [m for m in alone if not (m.payload.get("actions") or [])]
    share = len(rest) / len(alone) if alone else 0
    report.check(share >= ALONE_REST_LEAST, "rests-alone", f"{len(rest)} of {len(alone)} step(s) alone rested ({100 * share:.0f}%)")
    talk = [m for m in alone for a in (m.payload.get("actions") or []) if a.get("kind") == "talk"]
    report.check(not talk, "no-talk-alone", "nothing said to nobody" if not talk else f"{len(talk)} talk action(s) with nobody there")


def chat_length(request):
    return len((request.get("body") or {}).get("messages") or [])


def fresh_on_wake(report, requests, came_us, slept_us, back_us):
    """Each wake starts a fresh conversation (#12537, the product owner's one sleep rule): the stream's first ask after
    the return is no longer than its first ask after the first arrival, and shorter than its last ask before sleep."""
    if not requests:
        return
    timed = [r for r in requests if r.get("scene_us") is not None]
    first = next((r for r in timed if r["scene_us"] >= came_us), None)
    before = [r for r in timed if came_us <= r["scene_us"] < slept_us]
    after = next((r for r in timed if r["scene_us"] >= back_us), None)
    if not (first and before and after):
        report.check(False, "fresh-on-wake", "no ask of the stream's model before the sleep and after the return to compare")
        return
    fresh, grown, woke = chat_length(first), chat_length(before[-1]), chat_length(after)
    report.check(woke <= fresh and woke < grown, "fresh-on-wake",
                 f"the first ask after the return has {woke} message(s): the first after the arrival had {fresh}, "
                 f"the last before sleep {grown}")


def scene_sleep_muted(messages, report, args, requests):
    """Muted with someone in view: awake, and nothing asks its model anything, as it neither sees nor hears (#13196, 30 December)."""
    came = events(messages, "arrived", "face_came")
    if not need(report, came, "arrived", "`world/events` arrival"):
        return
    muted = [m for m in on(messages, "world/state") if m.payload.get("muted") is True]
    if not report.check(bool(muted), "muted", f"`world/state` muted from {ns(muted[:1])}" if muted
                        else "`world/state` never says muted (the scene's `mute`)"):
        return
    start = muted[0].at_us
    heard_again = events(messages, "unmuted")
    end = heard_again[0].at_us if heard_again else messages[-1].at_us
    slept = [at for at, asleep in moods(messages) if asleep and start <= at <= end]
    report.check(not slept, "awake-muted", "awake through the muted span" if not slept
                 else f"asleep while muted, from {(slept[0] - start) / 1e6:.1f} s")
    thought = [m for m in steps(messages) if start <= m.at_us <= end]
    # The one that was under way may still end.
    report.check(len(thought) <= 1, "rests-muted", f"{len(thought)} step(s) in {(end - start) / 1e6:.0f} s muted (at most the one under way)")
    # And it's no thinking that has stopped for good.
    after = [m for m in steps(messages) if m.at_us > end]
    report.check(bool(heard_again and after), "thinks-again", f"{len(after)} step(s) once it hears again" if heard_again else "it was never unmuted: the scene doesn't show whether it goes on")


def scene_told_to_sleep(messages, report, args, requests):
    """Told to sleep: good night is said to its end, then the gate shuts the senses, muted for sleep, until a hand lifts it;
    the next line is answered."""
    lines = {words: next((m for m in heard_lines(messages) if words in m.payload["text"].lower()), None) for words in ("go to sleep", "the time")}
    if not report.check(all(lines.values()), "both-lines", f"heard: {[words for words, m in lines.items() if m]}"):
        return
    asked, later = lines.values()
    said = lambda after, before=None: [m for m in on(messages, "robot/outcome") if m.payload.get("who") == "voice" and m.payload.get("outcome") == "did"
                                       and m.n > after.n and (before is None or m.n < before.n)]
    good_night = said(asked, later)
    if not report.check(bool(good_night), "good-night", f"said whole at n={good_night[0].n}" if good_night else "no answer was said to its end"):
        return
    slept = next((m for m in on(messages, "gate/muted") if m.n > asked.n and m.payload.get("muted")), None)
    ok = slept is not None and slept.payload.get("reason") == "sleep" and slept.n > good_night[0].n
    report.check(ok, "sleeps-after", f"muted for sleep {(slept.at_us - good_night[0].at_us) / 1e6:.1f} s after its words" if ok
                 else f"`gate/muted`: {slept.payload if slept else None}, at n={slept.n if slept else None}, its words ended at n={good_night[0].n}")
    shut = [m for m in on(messages, "gate/senses") if slept and m.n > slept.n and m.payload.get("open") is False]
    report.check(bool(shut), "senses-shut", f"shut from n={shut[0].n}" if shut else "`gate/senses` stayed open")
    woken = shut and any(m.payload.get("open") for m in on(messages, "gate/senses") if shut[0].n < m.n < later.n)
    report.check(bool(woken), "a-hand-wakes-it", "open again after the hand, before the next line" if woken else "still shut at the next line")
    answered = said(later)
    report.check(bool(answered), "answers-again", f"answered at n={answered[0].n}" if answered else "the line after it was never answered")


def scene_slide_sleeps(messages, report, args, requests):
    """The slide closed: asleep and shut, its feeling settled for sleep. Opened: awake, and the next line is answered."""
    lines = {words: next((m for m in heard_lines(messages) if words in m.payload["text"].lower()), None) for words in ("the time", "what day")}
    if not report.check(all(lines.values()), "both-lines", f"heard: {[words for words, m in lines.items() if m]}"):
        return
    before, after = lines.values()
    mutes = on(messages, "gate/muted")
    awake = [m for m in mutes if m.n < before.n]
    report.check(bool(awake) and not awake[-1].payload.get("muted"), "awake-first", "not muted at the first line")
    slept = next((m for m in mutes if m.n > before.n and m.payload.get("muted")), None)
    ok = slept is not None and slept.payload.get("reason") == "sleep"
    if not report.check(ok, "asleep", f"asleep from n={slept.n}" if ok else f"`gate/muted`: {slept.payload if slept else 'never muted'}"):
        return
    woke = next((m for m in mutes if m.n > slept.n and not m.payload.get("muted")), None)
    if not report.check(woke is not None and woke.n < after.n, "awake-again", f"awake from n={woke.n}, before the next line" if woke
                        else "still asleep at the end"):
        return
    senses = [m for m in on(messages, "gate/senses") if slept.n < m.n < woke.n]
    report.check(bool(senses) and not any(m.payload.get("open") for m in senses), "senses-shut",
                 f"shut {len(senses)} times over, never open, while it slept")
    settled = next((m for m in on(messages, "expression/state") if slept.n < m.n < woke.n and m.payload.get("asleep")), None)
    report.check(settled is not None, "settles", f"its feeling is asleep {(settled.at_us - slept.at_us) / 1e6:.1f} s after" if settled
                 else "`expression/state` was never asleep")
    stood = latest_before(messages, "body/posture", slept.at_us)
    lay = [m for m in on(messages, "body/posture") if slept.n < m.n < woke.n and m.payload.get("stand") == "folded"]
    report.check(bool(stood) and stood.payload.get("stand") != "folded" and bool(lay), "lies-down",
                 f"folded {(lay[0].at_us - slept.at_us) / 1e6:.1f} s after" if lay else "the body never folded")
    up = next((m for m in on(messages, "body/posture") if m.n > woke.n and m.payload.get("stand") == "standing"), None)
    report.check(up is not None, "gets-up", f"standing {(up.at_us - woke.at_us) / 1e6:.1f} s after the slide opened" if up else "it never stood again")
    answered = [m for m in on(messages, "robot/outcome") if m.payload.get("who") == "voice" and m.payload.get("outcome") == "did" and m.n > after.n]
    report.check(bool(answered), "answers-again", f"answered at n={answered[0].n}" if answered else "the line after it was never answered")


def behind_the_slide(messages, report, times):
    """The spans asleep by a slide closed `times` times, and what the lamp said; nothing may be said behind it."""
    turns = [(m.n, m.at_us, m.payload.get("reason") == "sleep") for m in on(messages, "gate/muted")]
    changes = [t for i, t in enumerate(turns) if i == 0 or t[2] != turns[i - 1][2]]
    spans = [(a, b) for a, b in zip(changes, changes[1:]) if a[2]]
    if not report.check(len(spans) == times, "closed-and-opened", f"asleep {len(spans)} time(s), and awake again (wanted {times})"):
        return None, None
    said = [m for m in on(messages, "voice/line") if m.payload.get("by") == "lamp" and m.payload.get("text")]
    asleep = [m for m in said if any(a[0] < m.n < b[0] for a, b in spans)]
    report.check(not asleep, "says-nothing-closed", "no words while it was closed" if not asleep else f"words behind a closed slide ({ns(asleep)})")
    return spans, said


def scene_slide_waits(messages, report, args, requests):
    """The slide closed three times: nothing is said meanwhile, the question it cut is never answered, the two reminders due
    behind it are each told once after it opens, and a line said as it opens is answered."""
    spans, said = behind_the_slide(messages, report, 3)
    if spans is None:
        return
    holds = lambda words: [m for m in said if words in m.payload["text"].lower()]
    late = holds("just after ten")
    report.check(not late, "cut-stays-cut", "the question it cut was never answered" if not late else f"answered all the same ({ns(late)})")
    opened = spans[1][1]
    told = [holds("time for the call"), holds("water the plant")]
    once = all(len(m) == 1 and m[0].n > opened[0] for m in told)
    report.check(once, "due-told-once", f"both told after it opened, {', '.join(f'{(m[0].at_us - opened[1]) / 1e6:.1f} s' for m in told)}" if once
                 else f"the call told {len(told[0])} time(s), the plant {len(told[1])} ({ns(told[0] + told[1])})")
    if once:
        report.check(told[0][0].n <= told[1][0].n, "in-order", "the older one first")
    last = [m for m in holds("thursday") if m.n > spans[2][1][0]]
    report.check(len(last) == 1, "hears-as-it-opens", f"the line said as it opened was answered {len(last)} time(s)")


def scene_sleeps_and_rings(messages, report, args, requests):
    """Put to sleep, it tells on time what they set, its senses shut. Muted, or behind the slide, it is silent, and tells it after."""
    said = [m for m in on(messages, "voice/line") if m.payload.get("by") == "lamp" and m.payload.get("text")]
    told = {name: [m for m in said if words in m.payload["text"].lower()]
            for name, words in (("asleep", "wake up"), ("muted", "water the plant"), ("slide", "time for the call"))}
    may = [(m.n, m.at_us, m.payload.get("may")) for m in on(messages, "gate/may_say")]
    changes = [m for i, m in enumerate(may) if i == 0 or m[2] != may[i - 1][2]]
    order = [m[2] for m in changes]
    wanted = ["set", "nothing", "all", "nothing", "all"]
    if not report.check(order[-5:] == wanted, "as-they-wanted", f"it may say {order}, wanted {wanted} in the end"):
        return
    slept, muted, unmuted, closed, opened = changes[-5:]
    shut = [m for m in on(messages, "gate/senses") if slept[0] < m.n < unmuted[0]]
    report.check(all(not m.payload.get("open") for m in shut), "hears-nothing", f"the senses shut all that while ({len(shut)} words of the gate)")
    once = {name: len(m) for name, m in told.items()}
    if not report.check(all(n == 1 for n in once.values()), "told-once", f"told {once}"):
        return
    dues = [m for m in on(messages, "schedule/due") if m.payload.get("pending") and m.n > slept[0]]
    first = told["asleep"][0]
    ok = bool(dues) and slept[0] < first.n < muted[0]
    report.check(ok, "rings-asleep", f"told {(first.at_us - dues[0].at_us) / 1e6:.1f} s after it was due, asleep" if ok else f"told at n={first.n}, asleep from {slept[0]} to {muted[0]}")
    for name, back in (("muted", unmuted), ("slide", opened)):
        m = told[name][0]
        report.check(m.n > back[0], f"silent-{name}", f"told {(m.at_us - back[1]) / 1e6:.1f} s after it might speak again" if m.n > back[0] else f"told at n={m.n}, before n={back[0]}")


# How the stream tells a step that nothing is new (`thought/src/stream.rs`), and how long the gate's word before its sleep is still good (`GateSenses`).
NOTHING_NEW = ("nothing new since your last step", "nothing heard or happened since your last step")
KNOWS_ASLEEP_US = 1_500_000


def scene_night_rest(messages, report, args, requests):
    """Sent to sleep, it doesn't think on by the clock. What they set still sounds, and woken it thinks on."""
    may = [(m.n, m.at_us, m.payload.get("may")) for m in on(messages, "gate/may_say")]
    changes = [m for i, m in enumerate(may) if i == 0 or m[2] != may[i - 1][2]]
    asleep = next((i for i, m in enumerate(changes) if m[2] == "set"), None)
    if not report.check(asleep is not None and len(changes) > asleep + 1, "sleeps-and-wakes", f"it may say {[m[2] for m in changes]}"):
        return
    (slept, from_us, _), (woke, to_us, _) = changes[asleep], changes[asleep + 1]
    steps = on(messages, "thought/step")
    # A step with nothing new says so in its ask. Awake it takes some thirty of those a minute, asleep none; news may still bring one.
    idle = [request_us(r) for r in stepped(args.thought_requests) if any(words in newest_text(r) for words in NOTHING_NEW)]
    awake = [us for us in idle if us < from_us or us > to_us]
    if report.check(bool(awake), "case-idle", f"{len(awake)} asks with nothing new while awake" if awake
                    else "no ask with nothing new while awake: their words changed, or none were kept"):
        asleep = [us for us in idle if from_us + KNOWS_ASLEEP_US < us < to_us]
        # With the gate's last word older than that it takes itself for awake: whose fault such a step is, the word's age says.
        words = [m.at_us for m in on(messages, "gate/senses")]
        old = {us: (us - max((at for at in words if at <= us), default=from_us)) // 1000 for us in asleep}
        report.check(not asleep, "rests", f"no step with nothing new in {(to_us - from_us) / 60e6:.1f} minutes asleep" if not asleep
                     else f"{len(asleep)} steps with nothing new: " + ", ".join(f"{(us - from_us) / 1e6:.1f} s after it fell asleep, the gate's word {old[us]} ms old" for us in asleep[:5]))
    told = [m for m in on(messages, "voice/line") if "wake up" in (m.payload.get("text") or "").lower() and slept < m.n < woke]
    report.check(len(told) == 1, "rings-asleep", f"the reminder told {len(told)} time(s) while it slept")
    after = [m for m in steps if m.n > woke]
    report.check(bool(after), "thinks-awake", f"{len(after)} steps after it woke, the first {(after[0].at_us - to_us) / 1e6 if after else 0:.1f} s on")


def scene_story_talked_into(messages, report, args, requests):
    """A timer falls due in a long sentence of a story that somebody talks into: its words wait for that sentence's end, are given up by
    nothing meanwhile, and the story goes on at the sample it stood at."""
    due = [m for m in on(messages, "schedule/due") if m.payload.get("pending")]
    lines = [m for m in on(messages, "voice/line") if m.payload.get("by") == "lamp" and m.payload.get("text")]
    tales = [m for m in lines if m.payload.get("answers")]
    told = [m.payload for m in lines if "eggs" in m.payload["text"].lower()]
    if not need(report, due, "due", "`schedule/due` with the timer pending") or not need(report, tales, "story", "the story, told to its end"):
        return
    tale = tales[0].payload
    expired = [m for m in on(messages, "act/progress") if m.payload.get("why") == "expired"]
    report.check(not expired, "never-given-up", "no words were given up" if not expired
                 else f"{len(expired)} time(s) words that waited were given up as expired ({ns(expired)})")
    report.check(len(told) == 1, "told-once", f"told {len(told)} time(s)")
    parts = lambda line: [m.payload for m in on(messages, "speaker/played") if m.payload.get("of") == line.get("ask")
                          and m.payload.get("to", 0) > m.payload.get("from", 0)]
    story, call = parts(tale), parts(told[0]) if told else []
    if not report.check(bool(story and call), "both-sounds", f"{len(story)} pieces of the story, {len(call)} of the timer"):
        return
    # The sentence that sounded as it fell due, and where the story stood while the timer was told.
    heard = max((p["to"] for p in story if p["start_us"] <= due[0].at_us), default=0)
    ends = sorted(m.payload["to"] for m in on(messages, "voice/saying") if m.payload.get("of") == tale.get("ask") and m.payload.get("to"))
    first = next((end for end in ends if end >= heard), None)
    stood = max((p["to"] for p in story if p["end_us"] <= call[0]["start_us"] + 50_000), default=0)
    wait = (call[0]["start_us"] - due[0].at_us) / 1e6
    # A break lies in the silence behind a sentence: within half a second of its end.
    report.check(first is not None and abs(stood - first) <= 12_000, "at-the-first-break",
                 f"told {wait:.1f} s after it fell due, with the story at sample {stood}; the sentence it fell due in ends at {first}")
    on_after = next((p for p in story if p["start_us"] >= call[-1]["end_us"]), None)
    report.check(on_after is not None and on_after["from"] == stood, "goes-on",
                 f"the story goes on at sample {on_after and on_after['from']}, where it stood at {stood}")


def scene_story_due(messages, report, args, requests):
    """A timer falls due in the middle of a long story: told once, and soon; the story isn't lost."""
    due = [m for m in on(messages, "schedule/due") if m.payload.get("pending")]
    said = [m for m in on(messages, "voice/line") if m.payload.get("by") == "lamp" and m.payload.get("text")]
    told = [m for m in said if "eggs" in m.payload["text"].lower()]
    ends = [m for m in acts_done(messages) if m.payload.get("who") == "voice"]
    # The voice ends a "say". Its line names the question it answered and the ask that ended.
    def outcomes(line):
        ask = line.payload.get("ask") if line else None
        return [m for m in ends if ask and m.payload.get("ask") == ask]
    tale = next((m for m in said if m.payload.get("answers")), None)
    story = outcomes(tale)
    if not need(report, due, "due", "`schedule/due` with the timer pending") or not need(report, story, "story", "the end of the story"):
        return
    spoke = [(m.payload.get("outcome"), m.payload.get("took_ms")) for m in ends]
    begun_us = story[0].at_us - 1000 * (story[0].payload.get("took_ms") or 0)
    report.check(begun_us < due[0].at_us < story[0].at_us, "due-in-the-story", f"it fell due {(due[0].at_us - begun_us) / 1e6:.1f} s into it, which ended {(story[0].at_us - due[0].at_us) / 1e6:.1f} s after that")
    report.check(len(told) == 1, "told-once", f"told {len(told)} time(s) ({ns(told)}); ends of its words: {spoke}")
    if not told:
        return
    timer = outcomes(told[0])
    finished_timer = len(timer) == 1 and timer[0].payload.get("outcome") == "did" and not told[0].payload.get("cut")
    if not report.check(finished_timer, "timer-end", "timer finished" if finished_timer else "no whole timer"):
        return

    def played(line):
        ask = line.payload.get("ask")
        return [m.payload for m in on(messages, "speaker/played") if ask and m.payload.get("of") == ask
                and m.payload.get("to", 0) > m.payload.get("from", 0)]
    call = played(told[0])
    began = call[0]["start_us"] if call else words_began(messages, timer[0])
    wait = (began - due[0].at_us) / 1e6 if began is not None else None
    report.check(wait is not None and 0 <= wait <= 8, "told-soon",
                 f"told {wait:.1f} s after it fell due" if wait is not None else "no start for the timer's words")
    if not tale.payload.get("cut"):
        # Since 0.401 the speaker can resume the same ask. One complete line alone
        # would also pass if the timer waited until the end or spoke over the story.
        parts = played(tale)
        if not report.check(bool(parts and call), "both-sounds", f"{len(parts)} story blocks, {len(call)} timer blocks"):
            return
        split = next((i for i, part in enumerate(parts) if part["start_us"] >= call[-1]["end_us"]), None)
        between = split and parts[split - 1]["end_us"] <= began
        if not report.check(bool(between), "stops-the-story", "the timer fits in a pause" if between else "no pause held the timer"):
            return
        whole = story[0].payload.get("outcome") == "did" and len([m for m in said if m.payload.get("answers") == tale.payload["answers"]]) == 1
        report.check(whole, "goes-on", "one whole answer" if whole else "story interrupted or restarted")
        # Named where two blocks don't meet: that may be far from the pause, and a block the recorder passed over looks the same.
        apart = [(a["to"], b["from"]) for a, b in zip([{"to": 0}] + parts, parts) if a["to"] != b["from"]]
        report.check(not apart, "nothing-lost-or-twice",
                     f'story paused at sample {parts[split - 1]["to"]}, continued at {parts[split]["from"]}' if not apart
                     else f"{len(apart)} place(s) where two blocks don't meet, the first from sample {apart[0][0]} to {apart[0][1]}; the recording has {len(parts)} blocks")
        return
    # A cut line contains the whole text. Its outcome says how much was heard.
    cut = tale.payload.get("cut") and story[0].payload.get("outcome") == "cut"
    if not report.check(bool(cut), "stops-the-story", "cut for the timer" if cut else "no answer was cut"):
        return
    whole = tale.payload["text"]
    end = story[0].payload
    rest = [m for m in said if m.n > tale.n and m.payload.get("answers") == tale.payload["answers"]]
    finished = len(rest) == 1 and not rest[0].payload.get("cut") and any(
        m.payload.get("outcome") == "did" for m in outcomes(rest[0]))
    if not report.check(finished, "goes-on", f"the rest told whole at n={rest[0].n}" if finished
                        else f"{len(rest)} answer(s) to that line after it ({ns(rest)})"):
        return
    begins = len(whole) - len(rest[0].payload["text"])
    # The sentence that was being heard: told to its end, or from its beginning again.
    bounds = [0, *(m.end() for m in re.finditer(r"[.!?]\s+", whole))]
    first = max(b for b in bounds if b <= max((end.get("heard") or 1) - 1, 0))
    after = next((b for b in bounds if b > first), len(whole))
    ok = whole.endswith(rest[0].payload["text"]) and begins in (first, after)
    report.check(ok, "nothing-lost-or-twice", f"it goes on at character {begins} of {len(whole)}, {end.get('heard')} heard, that sentence is {first} to {after}")


def scene_asleep_called_off(messages, report, args, requests):
    """Called off while it says good night: it stays awake, and that alarm never sounds. Woken a second before the next: told once."""
    said = [m for m in on(messages, "voice/line") if m.payload.get("by") == "lamp" and m.payload.get("text")]
    heard = [m for m in on(messages, "hearing/line") if m.payload.get("words")]
    off = next((m for m in heard if "off tomorrow" in m.payload["words"].lower()), None)
    again = next((m for m in heard if "good night now" in m.payload["words"].lower()), None)
    if not report.check(off is not None and again is not None, "both-lines", f"{len(heard)} line(s) heard"):
        return
    asleep = [m for m in on(messages, "gate/may_say") if m.payload.get("may") == "set"]
    early = [m for m in asleep if m.n < again.n]
    report.check(not early, "stays-awake", "not put to sleep by the good night they spoke into" if not early else f"asleep at n={early[0].n}")
    slept = next((m for m in asleep if m.n > again.n), None)
    woken = next((m for m in on(messages, "gate/may_say") if slept and m.n > slept.n and m.payload.get("may") == "all"), None)
    if not report.check(woken is not None, "slept-and-woken", f"asleep at n={slept.n}, awake at n={woken.n}" if woken else f"asleep: {slept.n if slept else None}, never awake after"):
        return
    rang = [m for m in said if "wake up" in m.payload["text"].lower()]
    report.check(not rang, "called-off", "the alarm they called off never sounded" if not rang else f"it sounded ({ns(rang)})")
    pills = [m for m in said if "pills" in m.payload["text"].lower()]
    report.check(len(pills) == 1 and pills[0].n > woken.n, "rings-once", f"the next one told {len(pills)} time(s) ({ns(pills)}), awake from n={woken.n}")


def scene_slide_look(messages, report, args, requests):
    """The slide closes twice while the lamp looks for them: no picture goes to the model behind it, and neither question is
    answered. Opened, it looks and answers."""
    spans, said = behind_the_slide(messages, report, 2)
    if spans is None:
        return
    asks = [r for r in requests or [] if r.get("scene_us") is not None]
    pictured = [r["scene_us"] for r in asks if has_picture(r)]
    where = f"{len(pictured)} ask(s) of {len(asks)} with a picture, at " + (", ".join(f"{(at - messages[0].at_us) / 1e6:.1f}" for at in pictured) or "no time")
    behind = [at for at in pictured if any(a[1] + CAMERA_SHUTS_US < at < b[1] for a, b in spans)]
    report.check(not behind, "no-picture-closed", where if not behind else f"{len(behind)} behind the slide: {where}")
    (_, first), (second, last) = spans
    report.check(any(first[1] < at <= second[1] + CAMERA_SHUTS_US for at in pictured), "case-at-the-model",
                 f"the second time the picture was at the model as it closed: {where}")
    before = [m for m in said if m.n < last[0]]
    report.check(not before, "cut-stays-cut", "neither question it cut was answered" if not before else f"answered all the same ({ns(before)})")
    after = [m for m in said if m.n > last[0]]
    report.check(len(after) == 1, "looks-again", f"after it opened for good one answer: {len(after)}; {where}")


def scene_see_says(messages, report, args, requests):
    """They are told that it looks, once and before the picture's answer: in the call's `say`, or in what the model wrote beside
    the call and then not in both. Each question has one picture. Stopped while it looks, it tells nothing it saw. How early the
    first words sound isn't seen here: the virtual lamp's voice says an answer once it is whole."""
    said = " ".join(m.payload["text"].lower() for m in on(messages, "voice/line") if m.payload.get("by") == "lamp" and m.payload.get("text"))
    for name, first, answer in (("says-it-looks", "let me look", "green plant"), ("says-its-own", "your desk", "red cup")):
        times = said.count(first), said.count(answer)
        report.check(times == (1, 1) and said.index(first) < said.index(answer), name,
                     f"\"{first}\" {times[0]} time(s), then \"{answer}\" {times[1]} (wanted one of each, in that order)")
    both = said.count("one moment")
    report.check(not both, "not-both", f"the call's words {both} time(s) beside its own (wanted none)")
    report.check("yellow" not in said, "stops-looking", "what it saw after their stop wasn't told" if "yellow" not in said else "it told what it saw after their stop")
    pictured = [r for r in requests or [] if has_picture(r)]
    report.check(len(pictured) == 3, "one-picture-each", f"{len(pictured)} ask(s) of the model with a picture for 3 questions")


def scene_see_unwatched(messages, report, args, requests):
    """Asked not to watch, it still looks once when they ask what only a picture tells, and the wish stays as it was. Behind the
    closed slide it neither sees nor hears: what they ask then has no picture and no answer."""
    said = [m for m in on(messages, "voice/line") if m.payload.get("by") == "lamp" and m.payload.get("text")]
    heard = lambda words: [m for m in said if words in m.payload["text"].lower()]
    yes = [(m.n, (m.payload.get("seen_activity") or {}).get("allowed")) for m in on(messages, "consent/state")]
    off = next((i for i, (_, allowed) in enumerate(yes) if allowed is False), None)
    report.check(off is not None and not any(allowed for _, allowed in yes[off:]), "stays-off",
                 "it watched until they asked it not to, and not since" if off is not None else "never told off")
    answer = heard("mouse is black")
    first = off is not None and len(answer) == 1 and answer[0].n > yes[off][0]
    report.check(first, "looks-when-asked", f"what it saw was told {len(answer)} time(s) after the wish ({ns(answer)})")
    closed = next((m.n for m in on(messages, "gate/muted") if m.payload.get("muted") and answer and m.n > answer[0].n), None)
    behind = [m for m in said if closed is not None and m.n > closed]
    report.check(closed is not None and not behind, "shut-is-shut",
                 "the slide never closed after its answer" if closed is None else f"behind the closed slide it said {len(behind)} line(s) ({ns(behind)})")
    pictured = [r for r in requests or [] if has_picture(r)]
    report.check(len(pictured) == 1, "one-picture", f"{len(pictured)} ask(s) of the model with a picture, for the one question that could have one")


def scene_slide_job(messages, report, args, requests):
    """Their agent finishes behind a closed slide: told once, after it opens. A question the slide cuts is never answered."""
    spans, said = behind_the_slide(messages, report, 2)
    if spans is None:
        return
    ended = [m for m in on(messages, "robot/outcome") if m.payload.get("who") == "tasks" and str(m.payload.get("what")).startswith("run")]
    behind = [m for m in ended if spans[0][0][0] < m.n < spans[0][1][0]]
    report.check(len(ended) == 1 and len(behind) == 1, "ends-behind-it", f"the job ended {len(ended)} time(s), {len(behind)} behind the slide")
    told = [m for m in said if "notes are" in m.payload["text"].lower()]
    ok = len(told) == 1 and told[0].n > spans[0][1][0]
    report.check(ok, "told-once", f"told {(told[0].at_us - spans[0][1][1]) / 1e6:.1f} s after it opened" if ok else f"told {len(told)} time(s) ({ns(told)})")
    late = [m for m in said if "just after ten" in m.payload["text"].lower()]
    report.check(not late, "cut-stays-cut", "the question it cut was never answered" if not late else f"answered all the same ({ns(late)})")


# The shared action layer's fixed rank (PM 09:39, 10:05 and 10:23): lower number wins a device. `act/request`'s
# `from` and `kind` give it: 1 stop and safety, 2 the SDK (a developer's program; the phone app's few controls sit
# here too), 3 turning to you, 4 speaking, 5 the brain's moves and a running skill, 6 breathing.
RANK = {"stop": 1, "sdk": 2, "app": 2, "attention": 3, "talk": 4, "thought": 5, "skill": 5, "expression": 6}
COLLIDE_US = 3_000_000


def act_kind(request):
    """The act's kind: #12568's nested `action.kind` (the record's own `StepAction`, PM 10:46), or a flat `kind`."""
    p = request.payload
    return (p.get("action") or {}).get("kind") or p.get("kind")


def asks_move(request):
    """It asks for a move: one of the body's own, or an act of the library (contract 0.197)."""
    return act_kind(request) in ("body", "act")


def rank_of(request):
    p = request.payload
    if act_kind(request) == "stop" or p.get("from") == "stop":
        return 1
    return RANK.get(p.get("from"), 9)


def spans(messages, who):
    """(start_us, end_us, ask, went) of each `robot/outcome` of `who`, from when it began: `act/progress` says it, for
    `took_ms` holds the wait for its turn too. One that never said so goes by `at_us` less `took_ms`."""
    out, began_at = [], {m.payload.get("id"): m.at_us for m in on(messages, "act/progress") if m.payload.get("status") == "started"}
    for m in on(messages, "robot/outcome"):
        if m.payload.get("who") == who and m.payload.get("outcome") in ("did", "cut"):
            start = began_at.get(m.payload.get("ask"), m.at_us - int(m.payload.get("took_ms") or 0) * 1000)
            out.append((start, m.at_us, m.payload.get("ask"), m.payload.get("outcome")))
    return sorted(out)


def scene_act_rank(messages, report, args, requests):
    """A call, a stream move and breathing collide on the head: `pai-act` gives the turn to him (attention, rank 3), the
    stream's nod (thought, 5) and the breathing (expression, 6) wait or are cut, and the head never runs two at once."""
    came = events(messages, "arrived", "face_came")
    if not need(report, came, "arrived", "`world/events` arrival"):
        return
    t0 = came[0].at_us
    asks = [m for m in on(messages, "act/request") if t0 - 1_000_000 <= m.at_us <= t0 + COLLIDE_US
            and (asks_move(m) or m.payload.get("from") == "attention")]
    froms = {m.payload.get("from") for m in asks}
    if not report.check({"attention", "thought"} <= froms, "collide",
                        f"`act/request` for the head from {sorted(f for f in froms if f)} within 3 s of the arrival "
                        "(the turn to him and the stream's nod both wanted)"):
        return
    by_id = {m.payload.get("id"): m for m in on(messages, "act/request")}
    body = [s for s in spans(messages, "body") if s[2] in by_id]
    turn = [s for s in body if by_id[s[2]].payload.get("from") == "attention" and s[1] >= t0]
    report.check(any(s[3] == "did" for s in turn), "turn-did", f"the turn to him `did` ({len(turn)} turn(s) ended)" if turn
                 else "no `robot/outcome` for attention's turn")
    overlap = [(a[2], b[2]) for a, b in zip(body, body[1:]) if b[0] < a[1] - ROUNDING_US]
    report.check(not overlap, "one-at-a-time", "the head ran one ask at a time" if not overlap
                 else f"{len(overlap)} pair(s) of asks ran on the head at once: {overlap[:3]}")
    if turn:
        first = min(s[0] for s in turn)
        under = [s for s in body if rank_of(by_id[s[2]]) > RANK["attention"] and s[0] < first < s[1] and s[3] != "cut"]
        report.check(not under, "rank-holds", "nothing of lower rank ran on through the turn" if not under
                     else f"{len(under)} lower ask(s) ran on through the turn: {[(by_id[s[2]].payload.get('from'), s[2]) for s in under[:3]]}")
        breaths = [s for s in body if by_id[s[2]].payload.get("from") == "expression" and s[0] < first < s[1]]
        report.check(all(s[3] == "cut" for s in breaths), "breathing-yields",
                     f"{len(breaths)} breath(s) under way at the turn, each cut" if breaths else "no breath under way at the turn")
        nod = [s for s in body if by_id[s[2]].payload.get("from") == "thought" and s[1] >= t0]
        report.check(not nod or all(s[3] == "cut" or s[0] >= first for s in nod), "nod-waits",
                     "the stream's nod didn't start before the turn" if not nod or all(s[3] == "cut" or s[0] >= first for s in nod)
                     else f"the stream's nod started {(first - min(s[0] for s in nod)) / 1e3:.0f} ms before the turn")


TURN_LOOK_US = 5_000_000   # a step's ask after what it answers
CUT_WITHIN_US = 1_000_000


def act_what(request):
    p = request.payload
    return str((p.get("action") or {}).get("what") or p.get("what") or "").strip().lower()


def scene_act_turns(messages, report, args, requests):
    """The rank decides (the PM's 14:47, Quiet 2's #12651): a turn to someone takes the head from the stream's moves, and
    each move passed over says so on `act/turns`. (1) The stream's glance inside the turn to an arrival waits it out, then goes.
    (2) A call half a second into the stream's lean cuts it, and the turn to him (`attention-…`) gets its outcome. (3) A stop
    cuts the move under way, and what follows it in the same step is passed `before_ended`. Then the counts by rank."""
    asks = [m for m in on(messages, "act/request") if m.payload.get("from") == "thought" and asks_move(m)]
    turns = {}
    for m in on(messages, "act/turns"):
        turns.setdefault(m.payload.get("id"), []).append(m)
    went = {}
    for m in on(messages, "robot/outcome"):
        went.setdefault(m.payload.get("ask"), m)
    if not need(report, on(messages, "act/turns"), "act-turns", "`act/turns` (a build without `pai-act` shows nothing)"):
        return

    def stream_ask(word, after_us, within_us=TURN_LOOK_US, cause=None):
        return next((m for m in asks if after_us <= m.at_us <= after_us + within_us * args.speed and act_what(m).startswith(word)
                     and (cause is None or m.payload.get("cause") == cause)), None)

    def told(m):
        ts = turns.get(m.payload.get("id")) or []
        return ", ".join(f"{t.payload.get('turn')}" + (f" ({t.payload.get('why')})" if t.payload.get("why") else "") for t in ts) or "no turn"

    # (1) The glance inside the turn to the arrival.
    came = events(messages, "arrived", "face_came")
    if need(report, came, "arrived", "`world/events` arrival"):
        glance = stream_ask("glance", came[0].at_us - 1_000_000)
        if need(report, [glance] if glance else [], "glance-asked", "the stream's glance on `act/request` after the arrival"):
            its = turns.get(glance.payload.get("id")) or []
            waited, given = (next((t for t in its if t.payload.get("turn") == turn), None) for turn in ("waits", "given"))
            looked = waited and next((m for m in on(messages, "robot/outcome") if m.n > waited.n
                                      and str(m.payload.get("ask", "")).startswith("attention-")), None)
            # By the body's own word (`body/now`): it says first that its head is free, then how the look ended, and the turn may be given
            # between the two. By receipt, as the messages of one moment stand in the recording by topic, not as they were said.
            heads = [m for m in on(messages, "body/now") if looked and m.payload.get("ask") == looked.payload.get("ask")]
            free = bool(heads and given) and all(m.recv_us <= given.recv_us for m in heads) and looked.payload.get("by_ask") != glance.payload.get("id")
            report.check(free, "glance-waits", f"the glance inside the turn to the arrival: {told(glance)}; "
                         + ("that turn's end not heard after it was asked" if not looked else
                            "given once that turn ended" if free else "not given after that turn's end")
                         + (f"; the look at who came was {looked.payload.get('outcome')} ({looked.payload.get('why')}) "
                            f"{(looked.payload.get('took_ms') or 0) / 1000:.1f} s after it was asked" if looked and looked.payload.get("outcome") != "did" else ""))
            end = went.get(glance.payload.get("id"))
            report.check(end is not None and end.payload.get("outcome") == "did", "glance-made",
                         f"the glance ended {end.payload.get('outcome') if end else 'with no outcome'}")

    # (2) The call cuts the lean.
    laughs = events(messages, "laughed")
    if need(report, laughs, "laughed", "`world/events` laughed"):
        lean = stream_ask("lean", laughs[0].at_us)
        if need(report, [lean] if lean else [], "lean-asked", "the stream's lean on `act/request` after the laugh"):
            call = next((m for m in its_name(messages) if m.at_us >= lean.at_us), None)
            if need(report, [call] if call else [], "the-call", "a `name/heard` after the lean was asked"):
                out = went.get(lean.payload.get("id"))
                cut = out is not None and out.payload.get("outcome") == "cut" and 0 <= out.at_us - call.at_us <= CUT_WITHIN_US * args.speed
                report.check(cut, "lean-cut-by-call", f"the lean ({told(lean)}) cut {(out.at_us - call.at_us) / 1000:.0f} ms after "
                             "the call" if cut else f"the lean ({told(lean)}) ended "
                             + (f"`{out.payload.get('outcome')}` {(out.at_us - call.at_us) / 1000:.0f} ms after the call" if out else "with no outcome"))
                attends = [m for m in on(messages, "robot/outcome") if str(m.payload.get("ask", "")).startswith("attention-")
                           and m.at_us >= call.at_us]
                report.check(bool(attends), "turned-to-him", f"the turn to him ended `{attends[0].payload.get('outcome')}` "
                             f"{(attends[0].at_us - call.at_us) / 1000:.0f} ms after the call" if attends
                             else "no outcome for an `attention-…` ask after the call")

    # (3) The stop cuts the move under way and passes what follows.
    again = laughs[1:]
    if need(report, again, "laughed-again", "a second `world/events` laughed"):
        nod = stream_ask("nod", again[0].at_us)
        if need(report, [nod] if nod else [], "nod-asked", "the stream's nod on `act/request` after the second laugh"):
            moves = [nod] + [m for m in asks if m.payload.get("cause") == nod.payload.get("cause") and m.n > nod.n]
            stops = on(messages, STOPS) + on(messages, "stop/heard")
            stop = next((m for m in stops if m.at_us >= nod.at_us), None)
            early = max((m.at_us for m in stops if again[0].at_us <= m.at_us < nod.at_us), default=None)
            if stop is None and early is not None:
                report.check(False, "the-stop", f"the scene's stop came {(nod.at_us - early) / 1000:.0f} ms before the nod was "
                             f"asked, {(nod.at_us - again[0].at_us) / 1000:.0f} ms after the second laugh: the scene's timing, not the lamp")
            elif need(report, [stop] if stop else [], "the-stop", "a person's stop or `stop/heard` after the nod was asked"):
                outs = [(m, went.get(m.payload.get("id"))) for m in moves]
                under = next((k for k, (m, o) in enumerate(outs) if o is not None and o.payload.get("outcome") == "cut"
                              and 0 <= o.at_us - stop.at_us <= CUT_WITHIN_US * args.speed), None)
                report.check(under is not None, "stop-cuts", f"the stop cut the {act_what(moves[under])} "
                             f"{(outs[under][1].at_us - stop.at_us) / 1000:.0f} ms after it" if under is not None
                             else "no move of the step cut within 1 s of the stop: " + "; ".join(
                                 f"{act_what(m)} {o.payload.get('outcome') if o else 'no outcome'} ({told(m)})" for m, o in outs))
                if under is not None:
                    rest = moves[under + 1:]
                    ok = all(any(t.payload.get("turn") == "passed" and t.payload.get("why") in ("before_ended", "held")
                                 for t in turns.get(m.payload.get("id")) or []) for m in rest)
                    report.check(ok, "rest-passed", "nothing followed the cut move" if not rest else
                                 "; ".join(f"the {act_what(m)} after it: {told(m)}" for m in rest))

    # The counts, by rank.
    count = Counter()
    for ts in turns.values():
        for t in ts:
            count[(t.payload.get("from"), t.payload.get("turn"), t.payload.get("why"))] += 1
    report.check(True, "turn-counts", "; ".join(f"{f or '?'} {turn}" + (f" ({why})" if why else "") + f" {n}"
                                                for (f, turn, why), n in sorted(count.items(), key=lambda kv: (RANK.get(kv[0][0], 9), str(kv[0])))))


# The speech split (the PM's 15:26 on #12464): which model heard each line, on the names proposed to Builder 2b. One
# place to rename them once the split is built.
HEARD_BY = "heard_by"          # hearing/line: "deepgram" | "parakeet" | "typed"
REREAD = "reread"              # hearing/line: {by: "deepgram", from_us, took_ms} | null, a line called with no name
STT_TOPIC = "voice/stt"        # {model: "deepgram" | "parakeet" | null, open: bool, why}, on change
REREAD_MOST_MS = 1000          # "about half a second" more, with room
SPLIT_ANSWER_US = 3_000_000


def split_lines(messages):
    """The final `hearing/line` of each line, in order."""
    seen, out = set(), []
    for m in on(messages, "hearing/line"):
        if m.payload.get("final") is False or m.payload.get("line") in seen:
            continue
        seen.add(m.payload.get("line"))
        out.append(m)
    return out


def by(m):
    return m.payload.get(HEARD_BY)


def deepgram_open(messages):
    """[(start, end)] while `voice/stt` says Deepgram is open."""
    spans, start = [], None
    for m in on(messages, STT_TOPIC):
        on_ = m.payload.get("model") == "deepgram" and m.payload.get("open", True)
        if on_ and start is None:
            start = m.at_us
        elif not on_ and start is not None:
            spans.append((start, m.at_us)); start = None
    if start is not None:
        spans.append((start, float("inf")))
    return spans


def split_answer(messages, line, lines):
    """When the answer to `line` began, or None: a `mind/decision` that speaks before the next line, then the voice."""
    later = [m for m in lines if m.n > line.n]
    until = later[0].at_us if later else float("inf")
    said = any(m.payload.get("said") for m in on(messages, "mind/decision") if line.at_us <= m.at_us < until)
    began = [at for o in voice_did(messages) for at in [words_began(messages, o)] if at is not None and line.at_us < at < until]
    return began[0] if said and began else None


def split_need_fields(report, lines):
    known = [m for m in lines if by(m)]
    return report.check(bool(known), "heard-by", f"{len(known)} of {len(lines)} line(s) say `{HEARD_BY}`" if known else
                        f"no `hearing/line` says `{HEARD_BY}`: the build has no speech split yet")


def split_called(messages, report, args, why, model="deepgram", within_us=SPLIT_ANSWER_US):
    """A line called `why` is heard by `model` and answered in time; the common rows 1, 2, 3, 10 and 11."""
    lines = split_lines(messages)
    if not split_need_fields(report, lines):
        return None
    called = [m for m in lines if called_of(messages, m).get("why") == why]
    if not need(report, called, f"called-{why}", f"a `hearing/line` called by `{why}`"):
        return None
    line = called[0]
    report.check(by(line) == model, f"heard-by-{model}", f"the called line heard by `{by(line)}`")
    began = split_answer(messages, line, lines)
    report.check(began is not None and began - line.at_us <= within_us * args.speed, "answered",
                 f"answered {(began - line.at_us) / 1000:.0f} ms after the line" if began is not None else "no answer spoken")
    return line


def scene_split_hey(messages, report, args, requests):
    split_called(messages, report, args, "name")


def scene_split_tap(messages, report, args, requests):
    split_called(messages, report, args, "touch")


def scene_split_reply(messages, report, args, requests):
    split_called(messages, report, args, "for_me")


def scene_split_deepgram_down(messages, report, args, requests):
    """Row 10: Deepgram unreachable, Parakeet's words still answer, and nothing hangs."""
    split_called(messages, report, args, "name", model="parakeet")


def scene_split_parakeet_down(messages, report, args, requests):
    split_called(messages, report, args, "name")


def split_reread(messages, report, args, whole=False):
    """Rows 4 and 6: a line called with no name is heard by Parakeet, re-read by Deepgram from before its start, at most
    about a second more, and answered."""
    lines = split_lines(messages)
    if not split_need_fields(report, lines):
        return
    unnamed = [m for m in lines if called_of(messages, m).get("why") not in ("name", "touch", "computer")]
    reread = [m for m in unnamed if (m.payload.get(REREAD) or {}).get("by") == "deepgram"]
    if not need(report, reread, "reread", "a line with no name re-read by Deepgram"):
        return
    line = reread[0]; r = line.payload[REREAD]
    report.check(by(line) == "parakeet", "heard-by-parakeet", f"the line first heard by `{by(line)}`")
    took = r.get("took_ms")
    report.check(took is not None and took <= REREAD_MOST_MS, "reread-wait", f"the re-read took {took} ms (about 500 wanted)")
    start = line.payload.get("start_us")
    if whole:
        report.check(start is not None and line.at_us - start >= 10_000_000 * args.speed, "long-line",
                     f"the line ran {(line.at_us - start) / 1e6:.1f} s" if start is not None else "no `start_us` on the line")
    report.check(start is not None and r.get("from_us") is not None and r["from_us"] <= start, "reread-whole",
                 f"the re-read began {(start - r['from_us']) / 1000:.0f} ms before the line" if start is not None and r.get("from_us") is not None
                 and r["from_us"] <= start else "the re-read began after the line's start, or says no `from_us`")
    began = split_answer(messages, line, lines)
    report.check(began is not None and began - line.at_us <= SPLIT_ANSWER_US * args.speed + REREAD_MOST_MS * 1000, "answered",
                 f"answered {(began - line.at_us) / 1000:.0f} ms after the line" if began is not None else "no answer spoken")


def scene_split_unnamed(messages, report, args, requests):
    split_reread(messages, report, args)


def scene_split_long(messages, report, args, requests):
    split_reread(messages, report, args, whole=True)


def scene_split_room(messages, report, args, requests):
    """Row 5: room talk not for the lamp: Parakeet only, Deepgram never opens, no answer."""
    lines = split_lines(messages)
    if not split_need_fields(report, lines):
        return
    report.check(all(by(m) == "parakeet" for m in lines), "parakeet-only",
                 f"{sum(by(m) == 'parakeet' for m in lines)} of {len(lines)} line(s) heard by Parakeet")
    opened = deepgram_open(messages)
    report.check(not opened, "no-deepgram", "Deepgram never opened" if not opened else f"Deepgram opened {len(opened)} time(s)")
    spoke = [m for m in on(messages, "mind/decision") if m.payload.get("said")]
    report.check(not spoke, "no-answer", "nothing answered" if not spoke else f"{len(spoke)} decision(s) spoke")


def scene_split_two(messages, report, args, requests):
    """Row 7: two people talk, one turns to the lamp: Deepgram only for that line."""
    lines = split_lines(messages)
    if not split_need_fields(report, lines):
        return
    touched = [m for m in lines if by(m) == "deepgram" or (m.payload.get(REREAD) or {}).get("by") == "deepgram"]
    report.check(len(touched) == 1, "deepgram-one-line", f"{len(touched)} of {len(lines)} line(s) heard or re-read by Deepgram")
    if touched:
        began = split_answer(messages, touched[0], lines)
        report.check(began is not None, "answered", "the line to the lamp answered" if began is not None else "no answer spoken")


def scene_split_stop(messages, report, args, requests):
    """Row 8: "stop" while it speaks: the stop sense stops it at once, and the stop's words are Deepgram's."""
    lines = split_lines(messages)
    if not split_need_fields(report, lines):
        return
    stops = [m for m in on(messages, "stop/heard")] + [m for m in on(messages, STOPS)]
    if not need(report, stops, "the-stop", "a `stop/heard` or a person's stop"):
        return
    at = min(m.at_us for m in stops)
    quiet = next((m for m in on(messages, "voice/state") if m.at_us >= at and m.payload.get("state") != "speaking"), None)
    report.check(quiet is not None and quiet.at_us - at <= 1_000_000 * args.speed, "stopped-1s",
                 f"quiet {(quiet.at_us - at) / 1000:.0f} ms after the stop" if quiet else "never quiet after the stop")
    near = [m for m in lines if abs(m.at_us - at) <= 2_000_000 * args.speed]
    report.check(bool(near) and all(by(m) == "deepgram" for m in near), "stop-words-deepgram",
                 f"the stop's line heard by {[by(m) for m in near]}" if near else "no line within 2 s of the stop")


def scene_split_typed(messages, report, args, requests):
    """Row 9: a typed line: no speech to text at all."""
    lines = split_lines(messages)
    if not split_need_fields(report, lines):
        return
    typed = [m for m in lines if by(m) == "typed"]
    if not need(report, typed, "typed", "a line heard by `typed`"):
        return
    opened = deepgram_open(messages)
    report.check(not opened, "no-deepgram", "Deepgram never opened" if not opened else f"Deepgram opened {len(opened)} time(s)")
    began = split_answer(messages, typed[0], lines)
    report.check(began is not None, "answered", "the typed line answered" if began is not None else "no answer spoken")


def scene_split_conversation(messages, report, args, requests):
    """Row 12: several turns: Deepgram on through the conversation, then back to Parakeet for the room."""
    lines = split_lines(messages)
    if not split_need_fields(report, lines):
        return
    called = [m for m in lines if called_of(messages, m).get("open")]
    report.check(len(called) >= 3 and all(by(m) == "deepgram" for m in called), "conversation-deepgram",
                 f"{sum(by(m) == 'deepgram' for m in called)} of {len(called)} called line(s) heard by Deepgram")
    after = [m for m in lines if called and m.n > called[-1].n and not called_of(messages, m).get("open")]
    report.check(bool(after) and all(by(m) == "parakeet" for m in after), "back-to-parakeet",
                 f"{sum(by(m) == 'parakeet' for m in after)} of {len(after)} room line(s) after it heard by Parakeet")
    spans = deepgram_open(messages)
    report.check(bool(spans) and spans[-1][1] != float("inf"), "deepgram-closed",
                 f"Deepgram open {len(spans)} time(s), closed after" if spans and spans[-1][1] != float("inf") else
                 "Deepgram still open at the end" if spans else "Deepgram never opened")


# Falling asleep and waking as body language (Mood's #12665): `pai-expression` asks `fall_asleep` and `stretching` of
# `pai-act` at the breathing rank.
SINK_WITHIN_US = 15_000_000
STRETCH_FROM_US, STRETCH_UNTIL_US = 1_500_000, 5_000_000


def expression_asks(messages, what):
    return [m for m in on(messages, "act/request") if m.payload.get("from") == "expression" and act_what(m) == what]


def asleep_spans(messages):
    """[(fell, woke)] from `moods`."""
    spans, fell = [], None
    for at, asleep in moods(messages):
        if asleep and fell is None:
            fell = at
        elif not asleep and fell is not None:
            spans.append((fell, at)); fell = None
    if fell is not None:
        spans.append((fell, float("inf")))
    return spans


def stands(messages, start, end):
    return [m for m in on(messages, "body/posture") if start <= m.at_us < end]


def sleep_body(messages, report, args, folded_first=False, by_name=False):
    spans = asleep_spans(messages)
    if not report.check(bool(spans), "asleep", f"asleep {len(spans)} time(s)" if spans else "never asleep (`thought/state` or `mood/state`)"):
        return
    fell, woke = spans[0]
    asked = [m for m in expression_asks(messages, "fall_asleep") if fell <= m.at_us <= fell + 3_000_000 * args.speed]
    report.check(bool(asked), "fall-asleep-asked", f"`fall_asleep` asked {(asked[0].at_us - fell) / 1000:.0f} ms after it slept"
                 if asked else "no `fall_asleep` from `expression` on `act/request` within 3 s of sleeping")
    during = stands(messages, fell, woke)
    if folded_first:
        up = [m for m in during if m.payload.get("stand") in ("rising", "standing")]
        report.check(bool(during) and not up, "stays-down", f"folded all through the sleep ({len(during)} postures)" if during and not up
                     else f"rose while asleep at n={up[0].n}" if up else "no `body/posture` while asleep")
    else:
        down = next((m for m in during if m.payload.get("stand") in ("folding", "folded")), None)
        report.check(down is not None and down.at_us - fell <= SINK_WITHIN_US * args.speed, "sinks",
                     f"folding {(down.at_us - fell) / 1e6:.1f} s after it slept" if down else "never folded while asleep")
        if down is not None:
            up = [m for m in during if m.at_us > down.at_us and m.payload.get("stand") in ("rising", "standing")]
            report.check(not up, "stays-down", "down until it woke" if not up else f"rose while asleep at n={up[0].n}")
    if woke == float("inf"):
        report.check(False, "woke", "never woke")
        return
    stretch = [m for m in expression_asks(messages, "stretching")
               if woke + (0 if by_name else STRETCH_FROM_US) * args.speed <= m.at_us <= woke + STRETCH_UNTIL_US * args.speed]
    if by_name:
        report.check(not stretch, "no-stretch", "no stretch while it listens and answers" if not stretch
                     else f"a stretch asked {(stretch[0].at_us - woke) / 1000:.0f} ms after waking, while it was answering")
    else:
        report.check(bool(stretch), "stretch-after-wake", f"`stretching` asked {(stretch[0].at_us - woke) / 1000:.0f} ms after waking "
                     "(after its turn to him)" if stretch else "no `stretching` 1.5 to 5 s after waking")


def scene_sleep_body(messages, report, args, requests):
    """Standing, it nods off into its fold 15 minutes after he goes, stays down, and wakes with a stretch on his return."""
    sleep_body(messages, report, args)


def scene_sleep_folded(messages, report, args, requests):
    """Already folded, it falls asleep and stays down; it wakes with a stretch on his return."""
    sleep_body(messages, report, args, folded_first=True)


def scene_sleep_wake_name(messages, report, args, requests):
    """Its name wakes it (no one seen), and it asks no stretch while it listens and answers."""
    sleep_body(messages, report, args, by_name=True)


GO_ON_WITHIN_US = 3_000_000


def state_before(states, at_us):
    before = [m for m in states if m.at_us <= at_us]
    return before[-1].payload.get("state") if before else None


def scene_first_pause(messages, report, args, requests):
    """Pause holds and goes on: "wait" while the lamp speaks gives `call/verdict` kind `pause`; the voice stops within 1 s,
    stays quiet while he's silent, and speaks again within 3 s of "go on". The next line for the lamp ends the pause and
    the brain decides whether to carry on or turn to the new thing (PM 10:46), so what it says isn't checked here."""
    lines = heard_lines(messages)
    waits = [m for m in lines if re.fullmatch(r"\W*wait\W*", m.payload["text"].lower())]
    if not need(report, waits, "the-wait", "a heard \"wait\""):
        return
    at, at_n = waits[0].at_us, waits[0].n
    states = on(messages, "voice/state")
    # By the bus's order, not the stamp (World c7982069339): a cut stamped at the wait's own instant came after it.
    before = [m for m in states if m.n < at_n]
    then = before[-1] if before else None
    was = then.payload.get("state") if then else None
    report.check(was == "speaking", "speaking-at-the-wait", "the voice was speaking at the wait"
                 if was == "speaking" else f"the voice was {then.payload.get('state') if then else 'never said'}"
                 + (f" since n={then.n}, {(at - then.at_us) / 1000:.0f} ms before the wait" if then else "")
                 + "; the last speaking began " + next((f"{(at - m.at_us) / 1000:.0f} ms before" for m in reversed(before)
                                                         if m.payload.get("state") == "speaking"), "never") + ", so the scene shows nothing")
    pauses = [m for m in on(messages, "call/verdict") if m.payload.get("kind") == "pause" and abs(m.at_us - at) <= 2_000_000]
    report.check(bool(pauses), "verdict-pause", f"`call/verdict` kind pause at {ns(pauses)}" if pauses
                 else "no `call/verdict` kind pause within 2 s of the wait")
    quiet = next((m for m in states if m.n > at_n and m.payload.get("state") != "speaking"), None)
    report.check(quiet is not None and quiet.at_us - at <= STOP_WITHIN_US * args.speed, "paused-within-1s",
                 f"the voice was {quiet.payload.get('state')} {max(0, quiet.at_us - at) / 1000:.0f} ms after the wait" if quiet
                 else "the voice never stopped after the wait")
    go = [m for m in lines if m.at_us > at and re.search(r"\bgo on\b", m.payload["text"].lower())]
    if not need(report, go, "the-go-on", "a heard \"go on\" after it"):
        return
    held = [m for m in states if quiet and quiet.at_us < m.at_us < go[0].at_us and m.payload.get("state") == "speaking"]
    report.check(not held, "holds", "quiet from the wait to the go on" if not held else f"speaking during the pause at {ns(held)}")
    again = [m for m in states if go[0].at_us < m.at_us <= go[0].at_us + GO_ON_WITHIN_US * args.speed
             and m.payload.get("state") == "speaking"]
    report.check(bool(again), "goes-on", f"speaking again {(again[0].at_us - go[0].at_us) / 1000:.0f} ms after the go on" if again
                 else "not speaking within 3 s of the go on")


FELT_STAYS_US = 5_000_000   # a feeling shows this long before `calm` ends it (`held.rs`'s `FELT_STAYS_US`)
# The names a step may answer, but `calm` (`pai_msgs::FeltKind::NAMED`).
FEELINGS = ("curious", "excited", "happy", "amused", "playful", "surprised", "scared", "shy", "sad", "sleepy", "confused")
FELT_SLACK_US = 5_000_000   # a tick of the rule and a step's length


def answer_of(step, label):
    """One of a step's nine answers, by the record's field name (`StepAnswers`: seeing, listening, people, mood, ...)."""
    return str((step.payload.get("answers") or {}).get(label, "")).strip().lower()


class Felt:
    """One change of the lamp's feeling: when, and the feeling's name or None."""
    def __init__(self, at_us, felt, n, recv_us):
        self.at_us, self.n, self.payload, self.recv_us = at_us, n, {"felt": felt}, recv_us


def felt_changes(messages):
    """The feeling's changes, from `expression/state`'s `mood.felt` (contract 0.175), said with every state: each state
    that names another feeling than the last is a change."""
    out, last = [], "unset"
    for m in on(messages, "expression/state"):
        felt = held_feeling(m)
        if felt != last:
            out.append(Felt(m.at_us, felt, m.n, m.recv_us))
            last = felt
    return out


def held_feeling(m):
    """The feeling an `expression/state` says is held, by name, or None."""
    return ((m.payload.get("mood") or {}).get("felt") or {}).get("kind")


def feeling_of(step):
    """The feeling a step's `mood` answer names, without how strong it is ("happy, big")."""
    return answer_of(step, "mood").split(",")[0].strip()


def scene_thought_mood(messages, report, args, requests):
    """The feeling held (#12537, #12770, contract 0.175): a step naming `happy` puts it on `expression/state` within 1 s,
    and the steps that say `calm` after it end it once it has shown for 5 s, not sooner."""
    named = [m for m in steps(messages) if feeling_of(m) in FEELINGS]
    if not need(report, named, "named", "a step whose `mood` answer names a feeling"):
        return
    held = held_feeling
    moods = on(messages, "expression/state")
    first = named[0]
    felt = next((m for m in moods if m.at_us >= first.at_us - ROUNDING_US and held(m) == feeling_of(first)), None)
    report.check(felt is not None and felt.at_us - first.at_us <= 1_000_000 * args.speed, "felt-within-1s",
                 f"`expression/state` {held(felt)} {(felt.at_us - first.at_us) / 1000:.0f} ms after the step" if felt
                 else f"no `expression/state` {feeling_of(first)} after the step at n={first.n}")
    if felt is None:
        return
    last = max(m.at_us for m in named if feeling_of(m) == feeling_of(first))
    gone = next((m for m in moods if m.at_us > felt.at_us and held(m) is None), None)
    calm = next((m for m in steps(messages) if m.at_us > last and feeling_of(m) == "calm"), None)
    # From the feeling's own start, by which `held.rs` lets it go: the state that tells of it first may come later (68 ms, one of 24
    # plays, 29 Dec), and then a feeling that stayed its whole 5 s looked too short.
    # Never from before the step that named it.
    began = max(first.at_us, felt.payload["mood"]["felt"].get("since_us") or felt.at_us)
    shown = began + FELT_STAYS_US * args.speed
    want = max(shown, calm.at_us) if calm else shown
    in_time = gone is not None and shown - ROUNDING_US <= gone.at_us <= want + FELT_SLACK_US * args.speed
    report.check(in_time, "calm-ends-it-after-5s",
                 f"dropped {(gone.at_us - last) / 1e6:.0f} s after it was last named, {(gone.at_us - began) / 1000:.0f} ms after it began" if gone
                 else f"still held at the end, {(messages[-1].at_us - last) / 1e6:.0f} s after it was last named")


def scene_first_stop_word(messages, report, args, requests):
    """Stop stops, as "stop" alone (the product owner's 11:24 session): the same as `first-stop`, and a second "stop" a few
    seconds on isn't answered either."""
    scene_first_stop(messages, report, args, requests)
    stops = [m for m in heard_lines(messages) if re.fullmatch(r"\W*stop\W*", m.payload["text"].lower())]
    if len(stops) < 2:
        report.check(False, "second-stop", f"{len(stops)} heard \"stop\" alone; the scene says two")
        return
    decided = [m for m in on(messages, "mind/decision") if m.payload.get("cause") == "line" and stops[0].at_us <= m.at_us]
    spoke = [m for m in decided if m.payload.get("said")]
    report.check(not spoke, "stops-not-answered", (f"neither stop was answered: {len(decided)} decision(s), each `said: false`"
                 if decided else "neither stop was handed to the talker") if not spoke
                 else f"a stop was answered: `mind/decision` with `said: true` at {ns(spoke)}")


SAID_AS = 'you said: \\"'   # as `request_text` has it: in the moment first, then in the history's entry for it


def scene_thought_said(messages, report, args, requests):
    """The lamp remembers what it said (#12595): after the talker's answer, the stream's asks carry it as its own,
    with how long ago or, in the history, at what time. Prints no words: only whether the lamp's own line is there."""
    lines = [m for m in on(messages, "voice/line") if m.payload.get("source") == "reply" and m.payload.get("text")]
    if not need(report, lines, "spoke", "a `voice/line` of the talker's answer"):
        return
    spoke = lines[0]
    asks = [r for r in (args.thought_requests or []) if r.get("scene_us") is not None and r["scene_us"] > spoke.at_us]
    if not report.check(bool(asks), "asked-after", f"{len(asks)} stream ask(s) after the answer" if asks
                        else "no stream ask after the answer"):
        return
    text = spoke.payload["text"].lower()[:60]
    told = [r for r in asks if SAID_AS + text in request_text(r)]
    report.check(bool(told), "said-in-moment", f"{len(told)} of {len(asks)} ask(s) after the answer carry it as its own"
                 if told else f"none of {len(asks)} ask(s) after the answer carries the lamp's own line")
    ago = [r for r in told if re.search(r"(\d+ (s|sec|second|min|minute)s? ago|just now), you said|\bat \d\d:\d\d on ", request_text(r))]
    report.check(bool(ago) or not told, "said-when", "with when it was" if ago else "without when it was")


CURIOUS_MOVES = ("peek", "tilt", "bob")   # #12592's, acts of the library
LIMIT_SLACK = 8   # counts past `body/limits` a servo may settle by, about 0.7°
GESTURE_REACH = 220   # counts either side of the middle a playing move may reach (`pai-body`; `body/limits` is a look's, Mood c7989773614)
ROLL_AND_YAW_REACH = 470   # and the roll as far as the base's turn leaves it (`pai-body`'s `roll_over_base`)
OWN_YAW_REACH = 480   # and the base in the body's own moves (`pai-body`'s `YAW_WITHOUT_MAP`; the PM on #12464)


def move_spans(messages):
    """(start_us, end_us) of each move the body played, from its `robot/outcome` and `took_ms`, by when each arrived
    (`recv_us`): on the virtual lamp an outcome is stamped on the scene's clock and `body/joint_states` on the host's."""
    return [(m.recv_us - int(m.payload.get("took_ms") or 0) * 1000, m.recv_us) for m in on(messages, "robot/outcome")
            if m.payload.get("who") == "body" and str(m.payload.get("what", "")).startswith("move.")]


def turned(state):
    """Where the base is, in counts."""
    return round(dict(zip(state.payload["name"], state.payload["position"]))["base_yaw"] * 4096 / (2 * math.pi) + 2048)


def within_limits(messages, report, since_us=0):
    """Every joint, in every `body/joint_states` since `since_us`, inside `body/limits`' min and max (counts: radians
    from the middle of the turn, 4,096 a turn). Says the widest each joint went, in counts."""
    limits = on(messages, "body/limits")
    states = [m for m in on(messages, "body/joint_states") if m.at_us >= since_us]
    if not report.check(bool(limits and states), "joints-said", f"{len(states)} joint state(s), limits said"
                        if limits and states else "no `body/joint_states` or `body/limits` in the recording"):
        return
    bounds = {j["name"]: (j["min"], j["max"]) for j in limits[-1].payload.get("joints", [])}
    spans = move_spans(messages)
    widest, out, found, before = {}, [], {}, states[0].recv_us
    # Of two that came in the same microsecond the one that was recorded first: the scene says the body's newest reading once more five times a second, and behind
    # a fresh one the older of the two seemed to be a head turned aside after its move was over.
    for m in sorted(states, key=lambda m: (m.recv_us, m.n)):
        # The last reading taken in a move may arrive after its end, so one counts for all the time since the reading before.
        playing = max((span for span in spans if span[0] - ROUNDING_US <= m.recv_us and before <= span[1] + ROUNDING_US), default=None)
        before = m.recv_us
        if playing and "base_yaw" in bounds:
            found.setdefault(playing, turned(m))   # where that move found the base
        for name, rad in zip(m.payload.get("name", []), m.payload.get("position", [])):
            if name not in bounds:
                continue
            count = round(rad * 4096 / (2 * math.pi) + 2048)
            lo, hi = widest.get(name, (count, count))
            widest[name] = (min(lo, count), max(hi, count))
            low, high = bounds[name]
            if playing:
                middle = (low + high) / 2
                reach = OWN_YAW_REACH if name == "base_yaw" else GESTURE_REACH
                if name == "head_roll" and "base_yaw" in bounds:
                    reach = max(reach, ROLL_AND_YAW_REACH - abs(turned(m) - found[playing]))
                low, high = min(low, middle - reach), max(high, middle + reach)
            if not low - LIMIT_SLACK <= count <= high + LIMIT_SLACK:
                out.append(f"{name} {count} at n={m.n} (limits {bounds[name][0]}–{bounds[name][1]})")
    report.check(not out, "within-limits", "every joint inside its limits; went " + ", ".join(
        f"{k} {lo}–{hi}" for k, (lo, hi) in widest.items()) if not out else f"{len(out)} past its limits: " + "; ".join(out[:4]))


SAID_SLACK_US = 250_000   # an outcome is stamped when it is said, up to 136 ms after the move's own end on a virtual lamp in CI


def moves_played(messages, report, names, limits=True):
    """Each move in `names` asked by the stream's steps plays: a `robot/outcome` `did` for `move.NAME`, or for the act of
    that name (`act.NAME`, contract 0.197), caused by a step,
    the head running one at a time, every joint inside `body/limits` (not for a whole-arm look: those limits are a
    face's, and the arm's own range is `pai-body`'s to keep)."""
    steps_well_made(messages, report)
    ids = {m.payload.get("id") for m in steps(messages)}
    ours = [m for m in on(messages, "robot/outcome") if m.payload.get("who") == "body"
            and (m.payload.get("cause") in ids or str(m.payload.get("ask", "")).rsplit("-", 1)[0] in ids)]
    for name in names:
        went = [m for m in ours if m.payload.get("what") in (f"move.{name}", f"act.{name}")]
        did = [m for m in went if m.payload.get("outcome") == "did"]
        report.check(bool(did), f"{name}-did", f"`{did[0].payload.get('what')}` did in {int(did[0].payload.get('took_ms') or 0)} ms" if did
                     else f"`move.{name}` {', '.join(sorted({m.payload.get('outcome', '?') for m in went}))}" if went
                     else f"no outcome for `move.{name}`")
    plays = sorted((m.at_us - int(m.payload.get("took_ms") or 0) * 1000, m.at_us, str(m.payload.get("what", "")).partition(".")[2])
                   for m in ours if m.payload.get("outcome") == "did")
    overlap = [f"{b[2]} {(a[1] - b[0]) / 1000:.0f} ms before {a[2]} ended" for a, b in zip(plays, plays[1:]) if b[0] < a[1] - SAID_SLACK_US]
    report.check(not overlap, "one-at-a-time", "the head played one move at a time" if not overlap
                 else f"{len(overlap)} move(s) began before the last ended: " + "; ".join(overlap[:4]))
    if limits:
        within_limits(messages, report)


def scene_thought_curious(messages, report, args, requests):
    """The curious moves reach the body (piece Q, #12592): a step asks peek, tilt and bob, and each plays as a
    `robot/outcome` `did` for the stream's step, the head running one at a time, inside its limits."""
    moves_played(messages, report, CURIOUS_MOVES)


V1_MOVES = ("acknowledge", "confused", "curious", "excited", "fear", "greeting", "happy_wiggle", "laugh", "listening", "sad",
            "scanning", "shock", "shy", "sleepy", "stretching")   # #12606's v1 names, acts of the library


def scene_thought_v1_moves(messages, report, args, requests):
    """v1's recorded moves (piece Q, #12606): the stream's steps ask each by name, and each plays as recorded, one at a
    time, inside the joints' limits."""
    moves_played(messages, report, V1_MOVES)


TOOLS_LIGHT, TOOLS_LIGHT_S = "orange", 4   # what the step of `thought-tools` asks its light for


def scene_thought_tools(messages, report, args, requests):
    """The thinking's tools by their own names (contract 0.195): a look and a move play on the body, and a light with its
    time is asked of `pai-act` as the `light` tool's call, shows, and ends by itself."""
    moves_played(messages, report, ("aim_left", "nod"), limits=False)
    look = [m for m in on(messages, "robot/outcome") if m.payload.get("what") == "move.aim_left" and m.payload.get("outcome") == "did"]
    if look:
        began = look[0].recv_us - int(look[0].payload.get("took_ms") or 0) * 1000
        base = [m.payload["position"][m.payload["name"].index("base_yaw")] * COUNTS_A_RADIAN for m in on(messages, "body/joint_states")
                if began <= m.recv_us <= look[0].recv_us and "base_yaw" in m.payload.get("name", [])]
        turned = min(base) - base[0] if base else 0
        report.check(turned <= -GESTURE_REACH, "looked-left", f"the base turned {-turned:.0f} counts to its left")
    asks = [m for m in on(messages, "act/request") if m.payload.get("from") == "thought" and act_what(m) == "light"]
    if not need(report, asks, "light-asked", "the stream's light on `act/request`"):
        return
    action = asks[0].payload.get("action") or {}
    report.check(action.get("kind") == "call" and action.get("args") == {"to": TOOLS_LIGHT, "seconds": TOOLS_LIGHT_S},
                 "light-a-call", f"asked as {json.dumps(action)}")
    ends = [m for m in on(messages, "robot/outcome") if m.payload.get("ask") == asks[0].payload.get("id")]
    report.check([(m.payload.get("who"), m.payload.get("what"), m.payload.get("outcome")) for m in ends]
                 == [("light", f"light.{TOOLS_LIGHT}", "did")], "light-one-end",
                 "its ends: " + (", ".join(f"{m.payload.get('what')} {m.payload.get('outcome')}" for m in ends) or "none"))
    # `light/state` is the person's own light; what the ring shows over it is on `light/show`.
    shown = [m for m in sorted(on(messages, "light/show"), key=lambda m: m.recv_us) if m.recv_us >= asks[0].recv_us]
    lit = [m for m in shown if (m.payload.get("request") or {}).get("id") == asks[0].payload.get("id")
           and m.payload["request"]["light"].get("colour") == TOOLS_LIGHT]
    if not need(report, lit, "light-shown", f"`light/show` {TOOLS_LIGHT} for that ask"):
        return
    after = [m for m in shown if m.recv_us > lit[-1].recv_us]
    report.check(bool(after), "light-goes-back", f"{TOOLS_LIGHT} for {(after[0].recv_us - lit[0].recv_us) / 1e6:.1f} s, then as before"
                 if after else f"still {TOOLS_LIGHT} at the end")


REPLY_WORDS = {"thought-reply": "thanks for asking", "thought-reply-over": "i saw that too"}


def scene_thought_reply(messages, report, args, requests, over=False):
    """The lamp speaks first, and he answers it with no name (the PM's 12:34): the stream's talk is spoken, his line comes
    5 s after it ends (or, `over`, while it plays), `pai-mind` asks the model and calls the line, and the talker answers it in time."""
    steps_well_made(messages, report)
    words = REPLY_WORDS["thought-reply-over" if over else "thought-reply"]
    lines = [m for m in heard_lines(messages) if words in m.payload["text"].lower()]
    if not need(report, lines, "the-reply", "his line"):
        return
    reply = lines[0]
    # From the voice's state, not a line's outcome: one that ends as the answer begins is timed from the answer.
    first = [m for m in on(messages, "voice/state") if m.payload.get("state") == "speaking" and m.at_us < reply.at_us]
    if not need(report, first, "lamp-spoke-first", "a line of the lamp's spoken before his"):
        return
    speaking = [m for m in on(messages, "voice/state") if m.at_us <= reply.at_us]
    talking = bool(speaking) and speaking[-1].payload.get("state") == "speaking"
    ended = speaking[-1].at_us if speaking and not talking else None
    if over:
        report.check(talking, "over-its-line", "he began while the lamp was speaking" if talking
                     else "the lamp's line had ended before he began: the scene's timing is off")
    else:
        gap = (reply.at_us - ended) / 1e6 if ended else None
        report.check(gap is not None, "after-its-line",
                     f"he began {gap:.1f} s after the lamp's line ended" if gap is not None
                     else "the lamp was still speaking when he began: the scene's timing is off")
    heard = [m for m in on(messages, "hearing/line") if words in str(m.payload.get("words", m.payload.get("text", ""))).lower()
             or abs(m.at_us - reply.at_us) <= 2_000_000]
    why = [called_of(messages, m).get("why") for m in heard]
    report.check("for_me" in why, "called-for-me", "his line was called: the model says it was for the lamp" if "for_me" in why
                 else f"his line was called: {why or 'no line'}")
    verdicts = [m for m in on(messages, "call/verdict") if abs(m.at_us - reply.at_us) <= 3_000_000]
    if verdicts:
        said = [(m.payload.get("called") or {}).get("why") for m in verdicts]
        report.check("for_me" in said, "verdict-for-me", f"`call/verdict` called: {said}")
    later = [m for m in heard_lines(messages) if m.at_us > reply.at_us]
    until = later[0].at_us if later else float("inf")
    decided = [m for m in on(messages, "mind/decision") if m.payload.get("cause") == "line" and reply.at_us <= m.at_us < until]
    report.check(any(m.payload.get("said") for m in decided), "answered",
                 f"the talker decided to speak on his line" if any(m.payload.get("said") for m in decided)
                 else f"no `mind/decision` with `said: true` on his line ({len(decided)} decision(s))")
    began = [at for m in voice_did(messages) for at in [words_began(messages, m)] if at is not None and reply.at_us < at < until]
    if report.check(bool(began), "spoken", "the answer was spoken" if began else "no answer spoken after his line"):
        # Over the lamp's line, the answer waits for that line to end (its rest of words, not cut), so the three
        # seconds run from when the lamp stopped speaking, not from his line.
        base, since = reply.at_us, "his line"
        if over:
            ended = next((m for m in on(messages, "voice/state") if m.n > reply.n and m.payload.get("state") != "speaking"), None)
            if ended is not None and ended.at_us > base:
                base, since = ended.at_us, f"the lamp's line ended ({(ended.at_us - reply.at_us) / 1000:.0f} ms after his line)"
        late_ms = (began[0] - base) / 1000
        report.check(late_ms <= ANSWER_MS, "in-time", f"the answer began {late_ms:.0f} ms after {since}")


def scene_thought_reply_over(messages, report, args, requests):
    scene_thought_reply(messages, report, args, requests, over=True)


GAVE_WAY = "burning"            # a word of the remark in thought-gave-way
GAVE_WAY_TO = "ten past ten"    # his answer there, as the scene's mind is scripted


def scene_thought_gave_way(messages, report, args, requests):
    """A remark of the lamp's own that waits for its turn as he asks something is let go, his answer comes first, the thinking is told
    why, and the remark is heard after the answer. Says how long after his question; no limit is set on that."""
    asked = [m for m in heard_lines(messages) if "what time" in m.payload["text"].lower()]
    if not need(report, asked, "asked", "his question"):
        return
    ends = [m for m in on(messages, "robot/outcome") if m.payload.get("who") == "voice"]
    gave = [m for m in ends if m.payload.get("outcome") == "dropped" and m.payload.get("why") == "user_interrupted"]
    # Its line comes while the mind still has the words: `pai-act` ends the talk, and the voice never hears of it.
    gave += [m for m in on(messages, "act/progress") if (m.payload.get("status"), m.payload.get("what"), m.payload.get("began"))
             == ("stopped", "talk", False) and m.payload.get("why") == "superseded"]
    if not report.check(bool(gave), "gave-way", "the remark was let go unheard as he spoke" if gave
                        else "no words let go as he spoke: the remark came too early or too late, or it was said"):
        return
    lines = [m for m in on(messages, "voice/line") if m.payload.get("text") and (m.n or 0) > asked[0].n]
    remark = [m for m in lines if GAVE_WAY in m.payload["text"].lower()]
    answers = [m for m in lines if GAVE_WAY_TO in m.payload["text"].lower()]
    first = bool(answers) and (not remark or answers[0].n < remark[0].n)
    report.check(first, "answer-first", "his answer came first" if first else "the time he asked for wasn't said before the remark")
    told = [r for r in (args.thought_requests or []) if "they spoke first, so it wasn't said, and they haven't heard it" in request_text(r)]
    report.check(bool(told), "told-why", f"{len(told)} of the thinking's ask(s) say that he spoke first" if told
                 else "the thinking was never told why its words weren't said")
    if report.check(len(remark) == 1, "said-after", f"the remark was heard {len(remark)} time(s) after his question"):
        report.check(True, "said-after-s", f"{(remark[0].at_us - asked[0].at_us) / 1e6:.1f} s after his question was heard")


def scene_warning_talked_into(messages, report, args, requests):
    """Somebody asks the lamp something into its warning: the warning is said to its end, and the answer comes behind it."""
    lines = [m for m in on(messages, "voice/line") if m.payload.get("by") in ("lamp", "skill")]
    warned = [m for m in lines if GAVE_WAY in (m.payload.get("text") or "").lower() and not m.payload.get("answers")]
    if not need(report, warned, "warned", "the warning, told once it is over"):
        return

    def played(line):
        return [m.payload for m in on(messages, "speaker/played") if line.payload.get("ask") and m.payload.get("of") == line.payload["ask"]
                and m.payload.get("to", 0) > m.payload.get("from", 0)]
    call = played(warned[0])
    if not report.check(bool(call), "warning-sounds", f"{len(call)} pieces of the warning sounded"):
        return
    begun, over = call[0]["start_us"], call[-1]["end_us"]
    judged = [m for m in on(messages, "call/verdict") if m.payload.get("settled") and (m.payload.get("called") or {}).get("open")
              and m.payload.get("ended_us")]
    # Its line is told whole either way: how it ended the voice says on `act/progress`.
    ended = [m.payload for m in on(messages, "act/progress") if m.payload.get("id") == warned[0].payload.get("ask")][-1:]
    whole = any(e.get("status") == "done" for e in ended)
    # What counts is that it was said into it. One that broke the warning off may itself be over a moment later; behind a whole one it was said into nothing.
    into = [m for m in judged if begun < m.payload["ended_us"] and (m.payload["ended_us"] < over or not whole)]
    if not need(report, into, "their-line", "a line of theirs to the lamp, over once the warning had begun"):
        return
    spoke = (into[0].payload["ended_us"] - begun) / 1e6
    how = " ".join(str(e.get(what)) for e in ended for what in ("status", "why", "by") if e.get(what)) or "nobody says how"
    report.check(whole, "warned-whole",
                 f"{(over - begun) / 1e6:.1f} s of it, their line over {spoke:.1f} s into it; it ended: {how}")
    answers = [m for m in lines if m.payload.get("answers") == into[0].payload.get("line")]
    if not report.check(bool(answers), "answered", f"{len(answers)} answer(s) to their line"):
        return
    behind = played(answers[0])
    report.check(bool(behind) and behind[0]["start_us"] >= over, "answer-behind-it",
                 f"{(behind[0]['start_us'] - over) / 1e6:.1f} s behind it" if behind else "it never sounded")


# The world counts as gone from 3 s behind its last word (`WorldState`'s life on the bus).
WORLD_LASTS_US = 3_000_000
FIRST_WORD_WITHIN_US = 2_500_000        # the product owner's: an answer without a wait


def scene_talk_no_world(messages, report, args, requests):
    """With `pai-world` gone the lamp answers as soon, stands still for whoever talks over it and goes on, and a "stop" holds."""
    talk_over(messages, report, gone=True)


def scene_talk_with_world(messages, report, args, requests):
    """The same talk with nothing gone, to hold the times against."""
    talk_over(messages, report, gone=False)


def talk_over(messages, report, gone):
    asks = [m for m in heard_lines(messages) if "what time is it" in m.payload["text"].lower()]
    stops = [m for m in heard_lines(messages) if "stop" in m.payload["text"].lower()]
    if not report.check(len(asks) == 3 and len(stops) == 1, "all-said", f"{len(asks)} of 3 questions and {len(stops)} of 1 stop were heard"):
        return
    worlds = [m.recv_us for m in on(messages, "world/state")]
    first, last = asks[1].recv_us, stops[0].recv_us
    silent = max(((b - a, a, b) for a, b in zip(worlds, worlds[1:])), default=(0, 0, 0))
    if gone:
        report.check(silent[1] + WORLD_LASTS_US < last and first < silent[2], "world-gone",
                     f"the world said nothing for {silent[0] / 1e6:.0f} s, over the stop and the second question" if silent[0] else "the world never went")
    else:
        report.check(silent[0] < WORLD_LASTS_US, "world-there", f"never silent for longer than {silent[0] / 1e6:.1f} s")
    parts = [m.payload for m in on(messages, "speaker/played") if m.payload.get("of") and m.payload.get("to", 0) > m.payload.get("from", 0) and m.payload.get("level", 1) > 0]
    answers = {m.payload.get("answers"): m.payload.get("ask") for m in on(messages, "voice/line") if m.payload.get("by") == "lamp" and m.payload.get("answers")}
    over = {m.payload["line"]: m.payload["since_us"] for m in on(messages, "hearing/turn") if m.payload.get("state") == "ended"}
    ids = {m.recv_us: m.payload["line"] for m in on(messages, "hearing/line") if m.payload.get("final") and m.payload.get("words")}
    for name, ask in zip(("before", "while-gone" if gone else "in-the-middle", "after"), asks):
        # Its line's own id: the one with words nearest to when it was heard.
        line = ids[min(ids, key=lambda at: abs(at - ask.recv_us))] if ids else None
        sounds = [p["start_us"] for p in parts if p["of"] == answers.get(line)]
        if not report.check(bool(sounds), f"answered-{name}", "the question was answered aloud" if sounds else "nobody heard an answer to it"):
            continue
        took = min(sounds) - over.get(line, ask.at_us)
        report.check(took <= FIRST_WORD_WITHIN_US, f"first-word-{name}-ms", f"{took / 1000:.0f} ms behind their last word, at most {FIRST_WORD_WITHIN_US / 1000:.0f}")
    # The story: the longest thing it says. Over it somebody talks, and it goes on; then it is stopped.
    long_ = {}
    for p in parts:
        long_.setdefault(p["of"], []).append(p)
    story = max(long_.values(), key=lambda its: its[-1]["end_us"] - its[0]["start_us"], default=[])
    talked = [m.payload for m in on(messages, "hearing/turn") if m.payload.get("words") and m.payload["line"] not in ids.values()] or \
             [m.payload for m in on(messages, "hearing/turn") if m.payload["line"] in {i for at, i in ids.items() if not any(abs(at - a.recv_us) < 500_000 for a in (*asks, *stops))}]
    begun = min((t["since_us"] for t in talked if story and story[0]["start_us"] < t["since_us"] < story[-1]["end_us"]), default=None)
    if report.check(begun is not None, "talked-over", "somebody talked over the story" if begun else "nobody talked over the story: nothing is shown"):
        behind = next((p for p in story if p["start_us"] > begun + 200_000), None)
        # It talks on till a word of theirs is heard (#13448): held against that, and not against their first sound.
        whose = {t["line"] for t in talked if t["since_us"] == begun}
        word = min((m.at_us for m in on(messages, "hearing/turn") if m.payload["line"] in whose and m.payload.get("words")), default=begun)
        still = next(((a["end_us"], b["start_us"]) for a, b in zip(story, story[1:]) if b["start_us"] - a["end_us"] > 300_000 and b["start_us"] > word), None)
        report.check(still is not None and still[0] - word <= 500_000, "stands-still",
                     f"silent {(still[0] - word) / 1000:.0f} ms behind their first word, {(still[0] - begun) / 1000:.0f} ms behind their first sound, for {(still[1] - still[0]) / 1e6:.1f} s" if still else "it talked on over them")
        report.check(behind is not None and still is not None, "goes-on", "and the story went on behind it" if behind and still else "the story never went on")
    end = story[-1]["end_us"] if story else 0
    late = end - stops[0].at_us
    report.check(bool(story) and 0 < late <= STOP_WITHIN_US, "stop-holds", "there was no story to stop" if not story else
                 f"quiet {late / 1000:.0f} ms behind the stop" if late > 0 else f"the story was over {-late / 1000:.0f} ms before the stop: nothing is shown")


NO_ROOM = "green umbrella"   # the remark of thought-no-room


def scene_thought_no_room(messages, report, args, requests):
    """A remark that isn't said as others are talking is kept: wished for once, told so, and heard once when they are through."""
    theirs = heard_lines(messages)
    wished = [m for m in on(messages, "act/request") if m.payload.get("from") == "thought" and (m.payload.get("action") or {}).get("kind") == "talk"]
    if not need(report, theirs, "the-talk", "a line of theirs") or not need(report, wished, "wished", "a remark of the thinking's"):
        return
    first, last = wished[0].payload["id"], theirs[-1].at_us
    no_room = [m for m in on(messages, "act/progress") if m.payload.get("id") == first and m.payload.get("why") == "others_are_talking"]
    report.check(bool(no_room), "no-room", "it wasn't said, as they were talking" if no_room else "nothing says that others were talking as it was let go")
    anew = [m for m in wished[1:] if not m.payload["id"].startswith(first + "-again-")]
    report.check(not anew, "wished-once", f"its voice was asked {len(wished)} time(s) for one wish" if not anew else f"wished for anew at {ns(anew)}")
    told = [r for r in (args.thought_requests or []) if "you keep this until there is room for it" in " ".join(texts(r, newest=True))]
    report.check(bool(told), "told-it-keeps-it", f"{len(told)} moment(s) say that it keeps it")
    lines = [m for m in on(messages, "voice/line") if m.payload.get("text")]
    early = [m for m in lines if m.at_us <= last]
    report.check(not early, "not-into-their-talk", "nothing was said while they talked" if not early else f"said at {ns(early)}")
    heard = [m for m in lines if NO_ROOM in m.payload["text"].lower()]
    if report.check(len(heard) == 1, "said-once-there-is-room", f"it was heard {len(heard)} time(s)"):
        report.check(True, "after-them-s", f"{(heard[0].at_us - last) / 1e6:.1f} s after their last line")


WISH = "stuffy-air"   # the skill of the two scenes of a wish that stands


def wish_that_stands(messages, report, args):
    """What both scenes of it have: the skill picked once, kept as others were talking, told the world, and asked about no more. Returns their lines and its own words of the dust."""
    theirs = heard_lines(messages)
    asked = [m for m in on(messages, "act/request") if m.payload.get("from") == "thought" and (m.payload.get("action") or {}).get("what") == WISH]
    if not need(report, theirs, "the-talk", "a line of theirs") or not need(report, asked, "picked", "the skill picked"):
        return None
    first = asked[0].payload["id"]
    refused = [m for m in on(messages, "act/progress") if str(m.payload.get("id", "")).startswith(first) and m.payload.get("why") == "others_are_talking"]
    report.check(bool(refused), "no-room", f"refused {len(refused)} time(s) as they were talking")
    anew = [m for m in asked if not m.payload["id"].startswith(first)]
    report.check(not anew, "picked-once", f"one pick, tried {len(asked)} time(s)" if not anew else f"picked anew at {ns(anew)}")
    offered = [r for r in args.thought_requests or [] if any(f"- {WISH}: " in text for text in texts(r))]
    behind = [r for r in offered if request_us(r) > asked[0].at_us]
    report.check(bool(offered) and not behind, "asked-for-once", f"on offer in {len(offered)} question(s), {len(behind)} of them behind its pick")
    waits = [m for m in on(messages, "mind/state") if any(wish.get("skill") == WISH for wish in m.payload.get("waits") or [])]
    report.check(bool(waits), "stands-in-the-world", f"it waited in {len(waits)} word(s) of `mind/state`")
    dust = [m for m in on(messages, "voice/line") if "dusty" in (m.payload.get("text") or "").lower()]
    last = on(messages, "mind/state")[-1:]
    said = [one.get("kind") for m in last for one in m.payload.get("said") or [] if one.get("skill") == WISH]
    report.check(said == ["dusty"] and not last[0].payload.get("waits"), "told-until-it-clears", f"at the end told of: {said}")
    return theirs, dust


def scene_thought_wish_stands(messages, report, args, requests):
    """A wish that found no room for ten minutes, over a question to the lamp and somebody's going, is said once as they are through, and only while the world has somebody there."""
    found = wish_that_stands(messages, report, args)
    if not found:
        return
    theirs, dust = found
    answers = [m for m in on(messages, "voice/line") if "three past ten" in (m.payload.get("text") or "").lower()]
    report.check(len(answers) == 1, "answers-them", f"the time was told {len(answers)} time(s)")
    if report.check(len(dust) == 1, "said-once", f"it was heard {len(dust)} time(s)"):
        report.check(dust[0].at_us > theirs[-1].at_us, "not-into-their-talk", f"{(dust[0].at_us - theirs[-1].at_us) / 1e6:.1f} s after their last line")
        world = [m for m in on(messages, "world/state") if m.at_us <= dust[0].at_us][-1:]
        there = bool(world) and (world[0].payload.get("here") or {}).get("someone") is True
        report.check(there, "to-somebody", "somebody was there as it was said" if there else "said into a room in which the world has nobody")


def scene_thought_wish_told(messages, report, args, requests):
    """A wish that the talk has told them of, as they asked how the air is, is over: it isn't said once more."""
    found = wish_that_stands(messages, report, args)
    if not found:
        return
    theirs, dust = found
    report.check(len(dust) == 1, "said-once", f"it was heard {len(dust)} time(s)")
    # It names it once its words were heard to their end, with the decision that is told again for that (`over`), which `on` leaves out.
    named = [m for m in topic_times(messages, "mind/decision").found if WISH in (m.payload.get("tells") or [])]
    report.check(bool(named), "the-talk-names-it", f"{len(named)} decision(s) name it")
    marks = [m for m in on(messages, "voice/line") if "told stuffy" in (m.payload.get("text") or "").lower()]
    report.check(not marks, "no-mark-aloud", "its mark wasn't said" if not marks else "its mark was said aloud")


# When the thinking asks its model, by the page of 30 December, version 3 (#13196, 8218945541).
DOOR_AT_ONCE_US = 1_000_000  # From what begins a thought to the question, where none is under way.
DOOR_THOUGHT_US = 3_500_000  # And how long one takes at most, by these scripts.


def thoughts_asked(args):
    """The questions that are whole thoughts, each by when it was asked: the small ones beside them left out."""
    return [r for r in stepped(args.thought_requests) if any("action selection" in text for text in texts(r))]


def between(asks, start_us, end_us):
    return [r for r in asks if start_us <= request_us(r) < end_us]


def begun_by(asks, at_us):
    """The first question after `at_us` that nobody who was under way then holds up, and how long it took to come."""
    after = [r for r in asks if request_us(r) >= at_us]
    under_way = any(at_us - DOOR_THOUGHT_US <= request_us(r) < at_us for r in asks)
    return (after[0] if after else None), DOOR_AT_ONCE_US + (DOOR_THOUGHT_US if under_way else 0)


def hand_off_us(messages, hands):
    """When the hand went, by the pads as the world tells them; as it was told of, where they say nothing: `touch` in a scene has none, `pat` has."""
    heads = [(m.payload.get("signals") or {}).get("head") or {} for m in on(messages, "world/state")]
    off = [h["since_us"] for h in heads if h.get("hand") is False and (h.get("since_us") or 0) > hands[0].at_us]
    return min(off, default=hands[0].at_us)


def scene_door_hand(messages, report, args, requests):
    """Others' talk begins no thought, and the hand behind it begins one that's told of it, at once."""
    lines, hands = heard_lines(messages), events(messages, "touch")
    if not need(report, lines, "the-talk", "a line of theirs") or not need(report, hands, "the-hand", "`world/events` touch"):
        return
    asks, hand = thoughts_asked(args), hand_off_us(messages, hands)
    talk = between(asks, lines[0].at_us + DOOR_THOUGHT_US, hands[0].at_us)
    early = between(asks, hands[0].at_us, hand)
    report.check(not early, "none-while-it-lies-there", f"{len(early)} thought(s) while the hand was on it, none wanted")
    report.check(not talk, "talk-begins-none", f"{len(talk)} thought(s) while {len(lines)} lines were said to somebody else, none wanted")
    first, within = begun_by(asks, hand)
    if not report.check(first is not None, "hand-begins-one", "a thought behind the hand"):
        return
    late = request_us(first) - hand
    within += 1_000_000  # The pads say that it's off within a second.
    report.check(late <= within, "at-once", f"asked {late / 1e6:.1f} s after the hand was off, at most {within / 1e6:.1f}")
    of_it = re.search("touch|patted", newest_text(first))
    report.check(bool(of_it), "told-of-the-hand", "it's told of the hand" if of_it else "the first one behind it doesn't name the hand")
    behind = between(asks, request_us(first) + 1, hand + 15_000_000)
    report.check(not behind, "and-no-more", f"{len(behind)} more in the 15 s behind it, none wanted")


def scene_door_pat(messages, report, args, requests):
    """A hand that strokes is one thing: one thought, once it's over."""
    hands = events(messages, "touch")
    if not need(report, hands, "the-hand", "`world/events` touch"):
        return
    asks, first, last = thoughts_asked(args), hands[0].at_us, hand_off_us(messages, hands)
    if not report.check(last > first, "strokes", f"the pads had a hand on them for {(last - first) / 1e6:.1f} s"):
        return
    during = between(asks, first, last)
    report.check(not during, "none-while-it-strokes", f"{len(during)} thought(s) while the hand stroked, none wanted")
    behind = between(asks, last, last + 15_000_000)
    report.check(len(behind) == 1, "one-once-it-is-over", f"{len(behind)} thought(s) in the 15 s behind it, one wanted")


def scene_door_still(messages, report, args, requests):
    """In a room where nothing happens, and a thought that waits for nothing, nothing begins another."""
    came = events(messages, "arrived")
    if not need(report, came, "arrived", "`world/events` arrived"):
        return
    begun = between(thoughts_asked(args), came[0].at_us, came[0].at_us + 15_000_000)
    report.check(bool(begun), "it-thinks", f"{len(begun)} thought(s) as they came: with none nobody knows whether the thinking runs at all")
    # Not up to the scene's end: as its programs stop, a fact may turn.
    asks = between(thoughts_asked(args), came[0].at_us + 15_000_000, came[0].at_us + 105_000_000)
    report.check(not asks, "none-in-stillness", f"{len(asks)} thought(s) in the minute and a half from 15 s after they came, none wanted")


def scene_door_said(messages, report, args, requests):
    """Its own words that were said as they were meant to begin no thought, neither as they begin nor as they end."""
    talks = {m.payload["id"]: m.at_us for m in on(messages, "act/request") if m.payload.get("from") == "thought" and act_kind(m) == "talk"}
    ended = [m for m in on(messages, "act/progress") if m.payload.get("id") in talks and m.payload.get("status") == "done"]
    if not need(report, ended, "said-whole", "a remark of its own that ended as meant"):
        return
    chosen, end = talks[ended[0].payload["id"]], ended[0].at_us
    during, behind = between(thoughts_asked(args), chosen + 1, end), between(thoughts_asked(args), end, end + 15_000_000)
    report.check(not during, "none-by-its-beginning", f"{len(during)} thought(s) from its choice to its last word, none wanted")
    report.check(not behind, "none-by-its-end", f"{len(behind)} thought(s) in the 15 s behind it, none wanted")


DONE_FOR_THEM = "by your voice, for what they had said"
NOD_WITHIN_US = 5_000_000  # Behind their line: the answer, the look to who asked, which took up to 1.6 s in a play, and the nod. Later than that nobody takes it for the answer.


def scene_door_nod(messages, report, args, requests):
    """A nod they asked for and its voice made: one nod, soon and with no word, and the thought behind the talk is told whose it was."""
    lines = [m for m in heard_lines(messages) if "just nod" in m.payload["text"].lower()]
    over = [m for m in events(messages, "conversation_over") if lines and m.at_us > lines[0].at_us]  # Of this talk, not of one before it.
    nods = [m for m in on(messages, "robot/outcome") if "nod" in str(m.payload.get("what")) and m.payload.get("outcome") == "did"]
    if not (need(report, lines, "the-line", "\"just nod\"") and need(report, nods, "nodded", "a nod that was made") and need(report, over, "talk-over", "`world/events` conversation_over")):
        return
    report.check(len(nods) == 1, "one-nod", f"it nodded {len(nods)} time(s), once wanted")
    # Its outcome is told at its end, and the nod itself takes 3.4 s: what they wait for is its beginning.
    after = nods[0].at_us - int(nods[0].payload.get("took_ms") or 0) * 1000 - lines[0].at_us
    report.check(0 <= after <= NOD_WITHIN_US, "nods-soon", f"began to nod {after / 1e6:.1f} s behind their line, at most {NOD_WITHIN_US / 1e6:.0f}")
    words = [m for m in on(messages, "voice/line") if m.at_us >= lines[0].at_us and re.sub(r"\[[^\]]*\]", "", m.payload.get("text") or "").strip()]
    report.check(not words, "just-a-nod", f"{len(words)} line(s) said aloud from their line on, none wanted")
    asks = thoughts_asked(args)
    during, behind = between(asks, lines[0].at_us, over[0].at_us), between(asks, over[0].at_us, over[0].at_us + 10_000_000)
    report.check(not during, "talk-asks-nobody", f"{len(during)} thought(s) from the line to the end of the talk, none wanted")
    if report.check(bool(behind), "thought-behind-it", f"{len(behind)} thought(s) within 10 s behind the talk"):
        told = [line for line in newest_text(behind[0]).split("\\n") if "your act" in line and "nod" in line]
        bare = [line for line in told if DONE_FOR_THEM not in line]
        report.check(bool(told) and not bare, "told-whose", f"it's told of the nod in {len(told)} line(s), {len(bare)} without that it was its voice's, for them")


def scene_door_kept(messages, report, args, requests):
    """What it had made up and kept goes out once there's room, and no thought is asked for that."""
    theirs, lines = heard_lines(messages), [m for m in on(messages, "voice/line") if NO_ROOM in (m.payload.get("text") or "").lower()]
    if not need(report, theirs, "the-talk", "a line of theirs") or not need(report, lines, "said", "the remark it had kept"):
        return
    last, said = theirs[-1].at_us, lines[0].at_us
    report.check(said > last, "said-behind-them", f"said {(said - last) / 1e6:.1f} s after their last line")
    kept = [r for r in between(thoughts_asked(args), last, said) if "you keep this until there is room for it" in newest_text(r)]
    report.check(not kept, "no-thought-to-go-out", f"{len(kept)} thought(s) that keep it between their last line and the remark, none wanted")


def scene_door_phone(messages, report, args, requests):
    """A remark refused as they were on the phone is asked for once more, when the call is over, and not in between."""
    calls = [m for m in on(messages, "world/doing") if m.payload.get("kind") == "on_a_call"]
    wished = [m for m in on(messages, "act/request") if m.payload.get("from") == "thought" and act_kind(m) == "talk"]
    if not need(report, calls, "the-call", "`world/doing` on_a_call") or not need(report, wished, "wished", "a remark of the thinking's"):
        return
    over, first = calls[-1].at_us, wished[0].payload["id"]
    refused = [m for m in on(messages, "act/progress") if m.payload.get("id") == first and m.payload.get("why") == "others_are_talking"]
    report.check(bool(refused), "refused", "it wasn't said, as they were talking to somebody else" if refused else "nothing says that it was refused by their talk")
    during = [m for m in wished[1:] if m.at_us < over]
    report.check(not during, "not-asked-into-the-call", f"asked for {len(during)} more time(s) before the call was over, none wanted")
    if refused:
        thoughts = between(thoughts_asked(args), refused[0].at_us, over)
        report.check(not thoughts, "no-thought-for-the-refusal", f"{len(thoughts)} thought(s) from the refusal to the call's end, none wanted")
    behind = [m for m in wished[1:] if m.at_us >= over]
    report.check(len(behind) <= 1, "asked-once-behind-it", f"asked for {len(behind)} time(s) behind the call, once wanted")
    lines = [m for m in on(messages, "voice/line") if "laugh" in (m.payload.get("text") or "").lower()]
    early = [m for m in lines if m.at_us < over]
    report.check(not early, "not-said-into-the-call", f"said {len(early)} time(s) during the call")
    report.check(len(lines) - len(early) == 1, "said-once-behind-it", f"said {len(lines) - len(early)} time(s) behind the call, once wanted")


THE_HOUR_LATE_US = 12_000_000  # How long behind 10:02 the thought may begin: the program counts whole minutes from the thought that named it.
WHAT_FOR = "whether the parcel has come"


def until_the_hour(came):
    """How long behind the arrival it is 10:02 by the lamp's own clock. The scenes begin at 10:00 on the minute, and five
    minutes begin with the hour in every zone; a recording that doesn't say the time of day has them come 5 s into it."""
    into_ms = 5_000 if came.unix_ms is None else came.unix_ms % 300_000
    return (120_000 - into_ms) * 1000


def the_hour(report, args, came):
    """At 10:02 a thought begins that is told what it had wanted to look for, and none before or behind it is."""
    asks = thoughts_asked(args)
    told = [r for r in asks if re.search(rf"you had wanted to look then {WHAT_FOR}", newest_text(r))]
    late = [request_us(r) - came.at_us for r in told]
    report.check(len(told) == 1, "the-hour-comes-once", f"{len(told)} thought(s) told that the hour has come, one wanted: {[round(us / 1e6, 1) for us in late]} s behind the arrival")
    if told:
        behind = late[0] - until_the_hour(came)
        report.check(0 <= behind <= THE_HOUR_LATE_US, "in-its-time", f"{behind / 1e6:+.1f} s from 10:02 (never before it, at most {THE_HOUR_LATE_US / 1e6:.0f} behind)")
    return asks


def scene_door_hour(messages, report, args, requests):
    """A wait stands by itself: a thought about something else in between doesn't end it."""
    came, hands = events(messages, "arrived"), events(messages, "touch")
    if not need(report, came, "arrived", "`world/events` arrived") or not need(report, hands, "the-hand", "`world/events` touch"):
        return
    asks = the_hour(report, args, came[0])
    between_them = [r for r in between(asks, hands[0].at_us, hands[0].at_us + 12_000_000)]
    report.check(bool(between_them), "a-thought-in-between", f"{len(between_them)} thought(s) behind the hand, which say nothing of the hour")


def scene_door_anew(messages, report, args, requests):
    """The thinking begun anew: at most one thought for that, and the hour it had named stands."""
    came = events(messages, "arrived")
    starts = [m for m in steps(messages)]
    if not need(report, came, "arrived", "`world/events` arrived") or not need(report, starts, "steps", "`thought/step`"):
        return
    # Each start asks its model one line first: with none behind the restart, nothing was begun anew, and this play shows nothing.
    begun = [r for r in args.thought_requests or [] if r.get("body", r).get("messages") == START_CHAT and request_us(r) >= came[0].at_us + 40_000_000]
    report.check(len(begun) == 1, "begun-anew", f"{len(begun)} start(s) of the thinking behind the arrival, one wanted")
    asks = the_hour(report, args, came[0])
    # The restart is 45 s behind the arrival, by the scene, and takes 5 s.
    behind = between(asks, came[0].at_us + 45_000_000, came[0].at_us + 75_000_000)
    report.check(len(behind) <= 1, "one-for-the-start", f"{len(behind)} thought(s) in the half minute from the restart on, at most one wanted")


def scene_door_cut(messages, report, args, requests):
    """What a thought was told that is let go is told once more, by the next."""
    hands = events(messages, "touch")
    if not need(report, hands, "the-hand", "`world/events` touch"):
        return
    asks = [r for r in thoughts_asked(args) if request_us(r) >= hands[0].at_us]
    listed = [r for r in asks if re.search(r"ago: touch", newest_text(r))]
    if not report.check(bool(listed), "thought-of-the-hand", f"{len(listed)} of {len(asks)} thought(s) behind the hand are told of it"):
        return
    whole = [m for m in steps(messages) if "a hand on me" in json.dumps(m.payload).lower()]
    report.check(not whole, "let-go", "the slow thought about the hand was let go as he spoke" if not whole else "the slow thought came to its end: this play doesn't show the case")
    behind = asks[asks.index(listed[0]) + 1:][:1]
    report.check(bool(behind) and behind[0] in listed, "told-once-more", f"{len(listed)} thought(s) were told of the hand: the one let go, and the very next one wanted")


WAITED = "walk in the forest"          # the remark of thought-waited, as the thinking chose it
SAID_SINCE = "no more stories"         # his words since
ANSWERED_SINCE = "that's it for today"   # the lamp's, to them


def scene_thought_waited(messages, report, args, requests):
    """A remark that waited while they talked: each ask about it that comes after the exchange is given both sides of it, in the
    message that asks. Which words tell it is the mind's own."""
    his = [m for m in heard_lines(messages) if SAID_SINCE in m.payload["text"].lower()]
    if not need(report, his, "his-line", "his words"):
        return
    asks = [m for m in on(messages, "act/request") if m.payload.get("from") == "thought" and act_kind(m) == "talk" and WAITED in act_what(m)]
    if not need(report, asks, "chosen", "the remark on `act/request`"):
        return
    remark = asks[0].payload["id"]
    answers = [m for m in on(messages, "voice/line") if ANSWERED_SINCE in (m.payload.get("text") or "").lower()]
    if not report.check(bool(answers), "answered", "he was answered" if answers else "his words got no answer"):
        return
    given = [m for m in on(messages, "act/turns") if m.payload.get("turn") == "given"]
    turns = [m for m in given if m.payload.get("id") == remark]
    # The answer ends and the next turn is given in the same instant, on two topics, and the recording may have either first. So turn
    # is held against turn, and its time against the answer's end, by a tenth of a second: before that the lamp would say two things at once.
    answer = [m for m in given if answers[0].payload.get("ask") and m.payload.get("id") == answers[0].payload["ask"]]
    after = bool(turns) and bool(answer) and turns[-1].n > answer[0].n and turns[-1].at_us >= answers[0].at_us - 100_000
    if not report.check(after, "case-waited", "the remark's turn came after the exchange"
                        if after else "the remark had its turn before the exchange, or none: the scene's case never came"):
        return
    # One asked before he had his answer can't be told of it.
    late = [one for one in requests or [] if one.get("scene_us") is None or one["scene_us"] >= answers[0].at_us]
    about = [(one, words) for one in late for words in ["\n".join(texts(one, newest=True))] if WAITED in words
             # Whether it says its own words again is held against its own words alone (`asked_before.rs`).
             and "it is about to say: " not in words]
    if not report.check(bool(about), "asked-about-it", f"{len(about)} ask(s) of the talk's model are about it"
                        if about else "the talk's model was never asked about it"):
        return
    for words, name, whose in ((SAID_SINCE, "told-theirs", "what he said"), (ANSWERED_SINCE, "told-its-own", "what the lamp said")):
        lacks = [f"at {((one.get('scene_us') or 0) - his[0].at_us) / 1e6:.1f} s after his words: \"{told[:200]}\"" for one, told in about if words not in told]
        report.check(not lacks, name, f"{len(about) - len(lacks)} of {len(about)} ask(s) about it are given {whose} since it was chosen"
                     + "".join(f"; not the one {which}" for which in lacks))


LOOK_STAYS_US = (2_000_000, 4_000_000)   # judged this long after the look is done
LOOK_STAYS_COUNTS = 20                   # a face at half the picture's side is a turn of about 120


def scene_thought_look_stays(messages, report, args, requests):
    """The stream's look at him stays on him: `look_at_face` did, and 2 to 4 s after it the head's yaw is still turned from
    where it was before the look, the same way the look went. By receipt: joints are on the host's clock."""
    asks = [m for m in on(messages, "act/request") if m.payload.get("from") == "thought" and act_kind(m) == "body"
            and act_what(m).startswith("look")]
    if not need(report, asks, "look-asked", "the stream's look on `act/request`"):
        return
    ends = [m for m in on(messages, "robot/outcome") if m.payload.get("who") == "body" and m.payload.get("ask") == asks[0].payload.get("id")]
    if not need(report, ends, "look-outcome", "`robot/outcome` of the look"):
        return
    did, went = ends[0], ends[0].payload.get("outcome")
    if not report.check(went == "did", "looked", f"the look {went}"):
        return
    yaws = []
    for m in sorted(on(messages, "body/joint_states"), key=lambda m: m.recv_us):
        now, yaw = m.payload.get("position") or [], head_joints(m.payload)[0]
        if len(now) > yaw:
            yaws.append((m.recv_us, now[yaw] * COUNTS_A_RADIAN))
    before = [y for at, y in yaws if at <= asks[0].recv_us][-1:]
    during = [y for at, y in yaws if asks[0].recv_us < at <= did.recv_us]
    after = sorted(y for at, y in yaws if LOOK_STAYS_US[0] <= at - did.recv_us <= LOOK_STAYS_US[1])
    if not report.check(bool(before and during and after), "yaw-known", "`body/joint_states` before, in and after the look"):
        return
    out = max((y - before[0] for y in during), key=abs)
    stays = after[len(after) // 2] - before[0]
    turned = before[0] - yaws[0][1]
    if abs(turned) >= LOOK_STAYS_COUNTS:
        # Already on them from their arrival: the head has only to end there, or farther the same way, never back toward the front.
        # The virtual lamp's face keeps its place in the picture however the head turns, so there a look goes past them and back.
        report.check(stays * math.copysign(1, turned) > -LOOK_STAYS_COUNTS, "look-stays",
                     f"already turned to them; the look went {out:.0f} counts, and the head is {stays:.0f} from there 2 to 4 s later")
        return
    if report.check(abs(out) >= LOOK_STAYS_COUNTS, "look-turned", f"the look turned the head {out:.0f} counts"):
        report.check(stays * out > 0 and abs(stays) >= LOOK_STAYS_COUNTS, "look-stays",
                     f"2 to 4 s after the look the head is {stays:.0f} counts from where it was (the look went {out:.0f})")


TURN_BEGINS_COUNTS = 12   # the base sent this far (a degree) from where it was as the line began is turning; the breath never turns it


def bodys_own(m):
    """A joint state from `pai-body` itself. A scene passes them on under the same name, stamped with its own clock."""
    return m.topic == "body/joint_states" and m.clock is None


def real_ms(messages):
    """Each message's time on the computer's clock, by its place: a scene's own clock moves by steps of 200 ms, too coarse to
    time a reflex. The body itself says its joints in real time all along, so a message came about when the last of those did."""
    now, times = None, {}
    for m in sorted(messages, key=lambda m: m.n or 0):   # as they came: the list is in the order of their own clocks
        if bodys_own(m):
            now = m.unix_ms
        times[m.n] = now
    return times


def scene_living_heard(messages, report, args, requests):
    """Contract 0.142: he begins his second line and the head turns to him before its words come, once, though nobody said the
    lamp's name and he is nobody new."""
    turns, words = [], {}
    for m in on(messages, "hearing/turn"):
        if m.payload.get("state") == "speaking" and m.payload.get("line") not in [t.payload.get("line") for t in turns]:
            turns.append(m)
    for m in on(messages, "hearing/line"):
        words[m.payload.get("line")] = m
    if not report.check(len(turns) == 2 and all(t.payload.get("line") in words for t in turns), "two-lines",
                        f"{len(turns)} lines begun and {len(words)} heard whole, under the same ids"):
        return
    begun = turns[1]
    line, said = begun.payload.get("line"), words[begun.payload.get("line")]
    report.check(begun.n < said.n, "words-after", "its words come after it began")
    # Known by the line it names (`args.line`), as two topics' messages can be recorded in another order than they were said.
    looks = [m for m in on(messages, "act/request") if m.payload.get("from") == "attention" and act_kind(m) == "body"]
    args_of = lambda m: (m.payload.get("action") or {}).get("args") or {}
    asks = [m for m in looks if args_of(m).get("line") == line and m.at_us < said.at_us]
    report.check(len(asks) == 1, "looks-once", f"{len(asks)} looks asked for his second line before its words" if asks else
                 "no look asked for his second line before its words; the looks asked, from the line's beginning: "
                 + (", ".join(f"{args_of(m).get('why')} {(m.at_us - begun.at_us) / 1e6:+.1f} s" for m in looks) or "none"))
    joints = sorted((m for m in on(messages, "body/joint_states") if bodys_own(m) and m.payload.get("commanded")),
                    key=lambda m: m.n)
    before = [m for m in joints if m.n <= begun.n][-1:]
    if not need(report, before, "joints-known", "`body/joint_states` before the line"):
        return
    yaw = lambda m: m.payload["commanded"][head_joints(m.payload)[0]] * COUNTS_A_RADIAN
    turned = [m for m in joints if begun.n < m.n < said.n and abs(yaw(m) - yaw(before[0])) >= TURN_BEGINS_COUNTS]
    times = real_ms(messages)
    since = lambda m: (times[m.n] or 0) - (times[begun.n] or 0)
    if report.check(bool(turned), "turns-before-words", "the base is sent on its way before the words are known" if turned
                    else "the base is sent nowhere while he speaks"):
        report.say("INFO", "reflex-time", f"{since(turned[0])} ms from the line's beginning to the base's first step, to about 60 ms")
    drawn = sorted(on(messages, "light/drawn"), key=lambda m: m.n)
    was = [m for m in drawn if m.n <= begun.n][-1:]
    lit = [m for m in drawn if begun.n < m.n < said.n and was and m.payload != was[0].payload]
    report.say("INFO", "light-time", f"the light changes {since(lit[0])} ms after the line began" if lit
               else "the light doesn't change while he speaks")


TOLD_LONG_US = 21_000_000    # a story this long has outlasted every call open before it (a call's 15 s)
CALLED_WITHIN_US = 1_000_000


def scene_cut_then_go_on(messages, report, args, requests):
    """He says "go on" into a story the lamp has told for 26 s, and it goes quiet a moment before his line begins: the line is called at
    once, told as said over the lamp's words, and answered."""
    lines = [m for m in on(messages, "hearing/line") if (m.payload.get("words") or "").strip().lower() == "go on"]
    if not need(report, lines, "the-go-on", "a heard \"go on\""):
        return
    line, since = lines[0], lines[0].payload.get("start_us")
    begun = [at for at, _ in words_begun(messages) if at < since]
    cuts = [m for m in on(messages, "voice/line") if m.payload.get("source") == "reply" and m.payload.get("cut") and m.at_us >= since]
    # The stand-in tells an answer's beginning once, `pai-speak` each piece's: the story's is the first.
    told = since - begun[0] if begun else 0
    if not report.check(bool(cuts) and told >= TOLD_LONG_US, "case-long-story", f"his line cut a story told for {told / 1e6:.0f} s" if cuts and told >= TOLD_LONG_US
                        else f"no story of {TOLD_LONG_US / 1e6:.0f} s was cut by his line: {told / 1e6:.0f} s told, {len(cuts)} cut"):
        return
    # By the voice's own times: two topics may be recorded in another order than they were said.
    states = [m for m in on(messages, "voice/state") if m.at_us <= since]
    quiet = bool(states) and states[-1].payload.get("state") != "speaking"
    report.check(quiet, "case-quiet-first", "the voice was quiet before the line began, as on the lamp" if quiet
                 else "the voice still spoke as the line began: the scene doesn't make the lamp's case")
    verdicts = [m for m in on(messages, "call/verdict") if m.payload.get("line") == line.payload["line"] and m.payload.get("settled")]
    if not need(report, verdicts, "settled", "a settled verdict on it"):
        return
    verdict = verdicts[0]
    called, took = verdict.payload.get("called") or {}, verdict.at_us - line.at_us
    report.check(called.get("open") is True, "called", f"the line is called: {called.get('why')}" if called.get("open") else "the line is not called")
    report.check(took <= CALLED_WITHIN_US * args.speed, "called-at-once", f"settled {took / 1e6:.1f} s after its words")
    # The voice was quiet before he began, so the verdict can't say it: the talk is told, by what the voice says of its own cut line.
    asks = [" ".join(texts(q)) for q in requests or [] if any(t.strip().endswith("go on") for t in texts(q, newest=True))]
    if report.check(bool(asks), "talk-asked", f"the talk was asked on his line {len(asks)} time(s)"):
        over = all("you were speaking" in t and "they did not yet hear" in t for t in asks)
        report.check(over, "told-as-over-its-words", "the talk is told that he spoke as it was speaking, and what he hadn't yet heard" if over
                     else "the talk isn't told that he spoke over its words, with what he hadn't yet heard")
    after = [at for at, _ in words_begun(messages) if at > line.at_us]
    report.check(bool(after), "answered", f"the lamp speaks again {(after[0] - line.at_us) / 1e6:.1f} s after his words" if after
                 else "the lamp says nothing more: he waits in silence")


SKILL_MOVES = ("bob", "tilt", "music_groove", "bob")      # what `skill-moves.py` asks for, in order (run-scene.py)
SKILL_LOOKS = ("aim_desk", "aim_left", "aim_right")
STARTED_SKILL = "act-it-out"


def skill_moves(messages, report, word="dance"):
    """His yes, and each of the script's moves as (its start, its end, its name, how it went): it starts as `pai-act` gives it its turn
    (`act/turns`), since its outcome's time counts from the ask, and ends by the body's own `robot/outcome`."""
    lines = [m for m in heard_lines(messages) if word in m.payload["text"].lower()]
    ends = [m for m in on(messages, "robot/outcome") if str(m.payload.get("ask")).startswith("skill-moves-")]
    if not (need(report, lines, "the-ask", "his line that asks for it") and need(report, ends, "moves-asked", "a move of the script's that ended")):
        return None, []
    turns = [m for m in on(messages, "act/turns") if str(m.payload.get("id")).startswith("skill-moves-")]
    others = sorted({str(m.payload.get("from")) for m in turns} - {"agent"})
    report.check(bool(turns) and not others, "asked-by-its-work", "`pai-act` took each as the agent's, for the work he started" if turns and not others
                 else f"asked as {', '.join(others) or 'nobody'}")
    given = {m.payload.get("id"): m.at_us for m in turns if m.payload.get("turn") == "given"}
    made = [(given.get(m.payload["ask"], m.at_us), m.at_us, str(m.payload.get("what")).partition(".")[2], m.payload.get("outcome")) for m in ends]
    lines = [m for m in heard_lines(messages) if "go ahead" in m.payload["text"].lower()][:1] or lines
    report.say("INFO", "times", f"the first move was given its turn {(made[0][0] - lines[0].at_us) / 1e6:.1f} s after his {'yes' if "go ahead" in lines[0].payload["text"].lower() else 'asking'}; "
               + "; ".join(f"{name} {how} in {(end - start) / 1e6:.1f} s" for start, end, name, how in made))
    return lines[0], made


def scene_skill_dance(messages, report, args, requests, word="dance"):
    """A skill's script asks `pai-act` for four moves, one at a time: each is made, in order, and never two at once."""
    line, made = skill_moves(messages, report, word)
    if not made:
        return
    did = [name for _, _, name, how in made if how == "did"]
    report.check(tuple(did) == SKILL_MOVES and len(made) == len(did), "danced-whole", "all four moves were made, in order" if tuple(did) == SKILL_MOVES and len(made) == len(did)
                 else f"asked {', '.join(SKILL_MOVES)}; what came of them: {', '.join(f'{name} {how}' for _, _, name, how in made)}")
    twice = [name for (_, end, _, _), (start, _, name, _) in zip(made, made[1:]) if start < end - 50_000]
    report.check(not twice, "one-at-a-time", "no move began before the one before it was over" if not twice else f"begun over the one before: {twice}")


def scene_skill_dance_stop(messages, report, args, requests, word="dance"):
    """A person's stop ends the skill's move under way within 1 s, and the script gets no other."""
    line, made = skill_moves(messages, report, word)
    stops = [m for m in heard_lines(messages) if re.search(r"\bstop\b", m.payload["text"].lower())]
    if not made or not need(report, stops, "the-stop", "a heard \"stop\""):
        return
    stop = stops[0].at_us
    # One that ended by itself just as he said it had nothing left to stop.
    under_way = [one for one in made if one[0] < stop < one[1] + 50_000 and not (one[3] == "did" and one[1] - stop < 50_000)]
    if not report.check(len(under_way) == 1, "case-moving", f"{under_way[0][2]} was under way when he said stop" if len(under_way) == 1
                        else "no move of the script's was under way when he said stop: the scene's case never came"):
        return
    _, end, name, how = under_way[0]
    report.check(how == "cut" and end - stop <= STOP_WITHIN_US * args.speed, "stopped-within-1s", f"{name} ended {how}, {(end - stop) / 1000:.0f} ms after his stop")
    after = [f"{name} {how}" for start, end, name, how in made if start > stop and how in ("did", "cut")]
    report.check(not after, "no-other", "the script got no other move" if not after else f"after his stop: {', '.join(after)}")


def scene_skill_dance_mind_gone(messages, report, args, requests):
    """`pai-mind` is gone in mid-dance and "stop" is heard: the motors are held at once, and as nobody can say that it was none, it is
    a person's stop: the move under way ends within 1 s, and the script gets no other."""
    _, made = skill_moves(messages, report)
    found = unnamed_hearing(messages, report)
    if not made or not found:
        return
    at = found[0].at_us
    under_way = [one for one in made if one[0] < at < one[1] + 50_000]
    if not report.check(len(under_way) == 1, "case-moving", f"{under_way[0][2]} was under way as it was heard" if len(under_way) == 1
                        else "no move of the script's was under way as it was heard: the scene's case never came"):
        return
    judged = [m for m in on(messages, "call/verdict") if 0 <= m.at_us - at <= STOP_WITHIN_US]
    report.check(not judged, "case-gone", "no verdict came: `pai-mind` was gone" if not judged else "`pai-mind` was there to judge it")
    gated = [m for m in on(messages, STOPS) if 0 <= m.at_us - at <= STOP_WITHIN_US]
    report.check(bool(gated), "gate-stop", f"a person's stop {(gated[0].at_us - at) / 1000:.0f} ms after it" if gated else "no person's stop within 1 s of it")
    _, end, name, how = under_way[0]
    report.check(how == "cut" and end - at <= STOP_WITHIN_US, "stopped-within-1s", f"{name} ended {how}, {(end - at) / 1000:.0f} ms after it")
    after = [f"{name} {how}" for start, end, name, how in made if start > at and how in ("did", "cut")]
    report.check(not after, "no-other", "the script got no other move" if not after else f"after it: {', '.join(after)}")


def begun_once(messages, report):
    """Each ask on `tasks/request`, a skill's or other work's, began one work, by the `ask` that `tasks/progress` tells."""
    works = {(w.get("ask"), w.get("id")) for m in on(messages, "tasks/progress") for w in m.payload.get("tasks") or []}
    began = {m.payload.get("id"): sum(ask == m.payload.get("id") for ask, _ in works) for m in on(messages, "tasks/request")}
    once = bool(began) and all(count == 1 for count in began.values())
    report.check(once, "begun-once", "one work for each ask" if once else f"works begun by each ask: {sorted(began.values()) or 'no ask'}")


def skill_started(messages, report, requests):
    """He asked for what a skill does: the talk was offered `start_skill` with that skill, and it began with no other line of his."""
    offered = [f["function"] for r in requests for f in (r.get("body") or {}).get("tools") or [] if (f.get("function") or {}).get("name") == "start_skill"]
    names = sorted({n for f in offered for n in f["parameters"]["properties"]["skill"].get("enum") or []})
    report.check(STARTED_SKILL in names, "skill-offered", f"the talk was offered `start_skill` with {', '.join(names)}" if STARTED_SKILL in names
                 else f"`start_skill` was offered with {', '.join(names)}, not {STARTED_SKILL}" if names else "the talk was never offered `start_skill`")
    begun_once(messages, report)
    given = [m for m in on(messages, "act/turns") if str(m.payload.get("id")).startswith("skill-moves-") and m.payload.get("turn") == "given"]
    before = [m for m in heard_lines(messages) if given and m.at_us < given[0].at_us]
    report.check(len(before) == 1, "on-the-asking", "it began on his asking alone" if len(before) == 1 else f"{len(before)} line(s) of his were heard before its first move")


def scene_skill_start(messages, report, args, requests):
    """A skill of the agent's starts on the asking alone (contract 0.217), and its four moves are made, one at a time."""
    skill_started(messages, report, requests)
    scene_skill_dance(messages, report, args, requests, "cat")


def scene_skill_start_stop(messages, report, args, requests):
    """A stop into it ends its move within 1 s, no other comes, and the work ends in the agent too."""
    skill_started(messages, report, requests)
    scene_skill_dance_stop(messages, report, args, requests, "cat")
    stops = [m for m in heard_lines(messages) if re.search(r"\bstop\b", m.payload["text"].lower())]
    ends = [m for m in on(messages, "robot/outcome") if m.payload.get("who") == "tasks" and m.payload.get("what") == "run"]
    if stops and need(report, ends, "work-ends", "the end of the agent's work"):
        after = (ends[0].at_us - stops[0].at_us) / 1e6
        report.check(ends[0].payload.get("outcome") == "cut" and 0 <= after <= 2 * args.speed, "work-ends-on-stop",
                     f"the agent's work ended {ends[0].payload.get('outcome')}, {after:.1f} s after his stop")


def told_under_way(messages, report, args):
    """Every step the stream sends after it asked for the skill and before that work ends is told of it by the words it asked with, so that
    it needn't ask again to know."""
    asks = [m for m in on(messages, "tasks/request") if m.payload.get("skill") == STARTED_SKILL]
    if not asks:
        return
    over = next((m.at_us for m in on(messages, "tasks/progress") if any(w.get("ask") == asks[0].payload.get("id") and w.get("status") != "started"
                                                                          for w in m.payload.get("tasks") or [])), messages[-1].at_us)
    steps = [s for s in args.thought_requests or [] if asks[0].at_us < s["scene_us"] < over]
    words = f"under way: {asks[0].payload.get('words')} ({STARTED_SKILL}, your own idea".lower()
    blind = [s for s in steps if words not in " ".join(texts(s, newest=True))]
    report.check(bool(steps) and not blind, "told-under-way", "no step was sent while its skill was under way" if not steps
                 else f"{len(blind)} of {len(steps)} steps sent while its skill was under way aren't told of it" if blind
                 else f"all {len(steps)} steps sent while its skill was under way are told of it")


def own_skill(messages, report, args):
    """The thinking started a skill with nobody asking (contract 0.217): its opening names it, its ask names no line, and `pai-tasks` tells
    the work with no line for its cause, so its moves are the lamp's own. Each move as `skill_moves` gives it."""
    asks = [m for m in on(messages, "tasks/request") if m.payload.get("skill") == STARTED_SKILL]
    first = min((m.at_us for m in asks), default=messages[-1].at_us)
    told = [r for r in args.thought_requests or [] if r["scene_us"] <= first
            and any(STARTED_SKILL in str(m.get("content")) for m in (r.get("body") or {}).get("messages") or [])]
    report.check(bool(told), "skill-told", f"the thinking was told of {STARTED_SKILL}" if told else f"the thinking was never told of {STARTED_SKILL}")
    if not need(report, asks, "skill-asked", f"a `tasks/request` for {STARTED_SKILL}"):
        return []
    whose = [(m.payload.get("from"), m.payload.get("cause")) for m in asks]
    report.check(whose == [("thought", None)], "its-own-idea", "asked once, by the thinking, for nobody" if whose == [("thought", None)] else f"asked by {whose}")
    works = [m for m in on(messages, "tasks/progress") if any(w.get("skill") == STARTED_SKILL for w in m.payload.get("tasks") or [])]
    if not need(report, works, "work-told", "that work on `tasks/progress`"):
        return []
    causes = {w.get("cause") for m in works for w in m.payload["tasks"] if w.get("skill") == STARTED_SKILL}
    report.check(causes == {None}, "nobody-asked", "the work is told with no line for its cause" if causes == {None} else f"the work is told as asked for in {sorted(map(str, causes))}")
    begun_once(messages, report)
    told_under_way(messages, report, args)
    ends = [m for m in on(messages, "robot/outcome") if str(m.payload.get("ask")).startswith("skill-moves-")]
    given = {m.payload.get("id"): m.at_us for m in on(messages, "act/turns") if m.payload.get("turn") == "given"}
    if not need(report, ends, "moves-asked", "a move of the script's that ended"):
        return []
    made = [(given.get(m.payload["ask"], m.at_us), m.at_us, str(m.payload.get("what")).partition(".")[2], m.payload.get("outcome")) for m in ends]
    report.say("INFO", "times", "; ".join(f"{name} {how} in {(end - start) / 1e6:.1f} s" for start, end, name, how in made))
    return made


def scene_thought_skill(messages, report, args, requests):
    """A skill the lamp starts by itself plays whole: its four moves, in order, with nobody having spoken."""
    made = own_skill(messages, report, args)
    if made:
        did = tuple(name for _, _, name, how in made if how == "did")
        report.check(did == SKILL_MOVES and len(made) == len(did), "danced-whole", f"what came of them: {', '.join(f'{name} {how}' for _, _, name, how in made)}")


ALREADY = "already_under_way"


def scene_thought_skill_twice(messages, report, args, requests):
    """The same skill asked for again in the same words while it is under way is one work."""
    asks = [m.payload for m in on(messages, "tasks/request") if m.payload.get("skill") == STARTED_SKILL]
    same = len(asks) > 1 and len({ask.get("words") for ask in asks}) == 1
    report.check(same, "asked-again", f"asked {len(asks)} times, in the same words" if same else f"the script's second ask never came, or in other words: {len(asks)}")
    works = {w.get("id") for m in on(messages, "tasks/progress") for w in m.payload.get("tasks") or [] if w.get("skill") == STARTED_SKILL}
    report.check(len(works) == 1, "one-work", f"works begun: {len(works)}")
    end = next((m for m in on(messages, "robot/outcome") if len(asks) > 1 and m.payload.get("ask") == asks[1].get("id")), None)
    how = (end.payload.get("outcome"), end.payload.get("why")) if end else None
    report.check(how == ("dropped", ALREADY), "second-ask-ends", f"it ended {how}" if end else "it never ended")
    after = [s for s in args.thought_requests or [] if end and s["scene_us"] >= end.at_us][:2]   # one may go out in the instant it ends
    told = any(f"dropped, {ALREADY.replace('_', ' ')}" in text for s in after for text in texts(s, newest=True))
    report.check(told, "told-already", "the step after it is told that it is under way already" if told else "no later step" if not after else "the steps after it aren't told why its ask ended")
    told_under_way(messages, report, args)


def scene_thought_skill_asked(messages, report, args, requests):
    """A person's ask goes before the lamp's own skill: its move under way gives way and his nod is made; his stop ends the work."""
    made = own_skill(messages, report, args)
    lines = {word: [m for m in heard_lines(messages) if word in m.payload["text"].lower()] for word in ("nod", "stop")}
    if not made or not (need(report, lines["nod"], "the-ask", "his line that asks for a nod") and need(report, lines["stop"], "the-stop", 'a heard "stop"')):
        return
    asked, stop = lines["nod"][0].at_us, lines["stop"][0].at_us
    # His call alone may take the head, so the move may be cut while he still speaks.
    last = made[-1]
    report.check(last[2] == "music_groove" and last[3] == "cut" and asked - 3_000_000 * args.speed <= last[1] <= stop, "gives-way",
                 f"{last[2]} ended {last[3]}, {(last[1] - asked) / 1e6:+.1f} s from the end of his asking")
    nods = [m for m in on(messages, "robot/outcome") if m.payload.get("who") == "body" and str(m.payload.get("what")).endswith(".nod")
            and asked <= m.at_us <= stop and not str(m.payload.get("ask")).startswith("skill-moves-")]
    report.check(any(m.payload.get("outcome") == "did" for m in nods), "his-nod", f"his nod was made, {(nods[0].at_us - asked) / 1e6:.1f} s after his asking"
                 if any(m.payload.get("outcome") == "did" for m in nods) else f"his nod: {[m.payload.get('outcome') for m in nods] or 'never made'}")
    ends = [m for m in on(messages, "robot/outcome") if m.payload.get("who") == "tasks" and m.payload.get("what") == "run"]
    if need(report, ends, "work-ends", "the end of the agent's work"):
        after = (ends[0].at_us - stop) / 1e6
        report.check(ends[0].payload.get("outcome") == "cut" and 0 <= after <= 2 * args.speed, "work-ends-on-stop",
                     f"the agent's work ended {ends[0].payload.get('outcome')}, {after:.1f} s after his stop")


NOISE_ANSWER_READY_US = 1_500_000   # `first_ms` in answer-noise.model.json: from the ask to the model's first word
NOISE_KNOWN_S = 0.5  # from the end of a noise with no word to the first sound of an answer that waited for it


def scene_answer_noise(messages, report, args, requests):
    """Short noises after a question, one as the answer gets ready: the answer is said whole, with its nod, as soon
    as that one is known to have no word in it. Until then it may be somebody who begins to speak, and the voice waits for them."""
    lines = [m for m in heard_lines(messages) if "capital of peru" in m.payload["text"].lower()]
    if not need(report, lines, "the-question", "his question"):
        return
    t0 = lines[0].at_us
    noises = [m for m in on(messages, "hearing/line") if m.payload.get("final") and not m.payload.get("words") and m.at_us > t0]
    asks = [r for r in requests or [] if any("capital of peru" in t for t in texts(r, newest=True))]
    if not need(report, noises, "the-noises", "a noise with no words after it"):
        return
    if not report.check(len(asks) == 1, "asked-once", f"the talk was asked {len(asks)} time(s) on his question"):
        return
    ready = asks[0]["scene_us"] + NOISE_ANSWER_READY_US
    inside = [m for m in noises if m.payload.get("start_us") < ready < m.at_us]
    report.check(bool(inside), "case-in-it", "a noise went on as the answer got ready" if inside else "no noise went on as the answer got ready: the scene's case never came")
    said = [m for m in on(messages, "voice/line") if m.at_us > t0 and m.payload.get("source") == "reply"]
    whole = [m for m in said if "lima" in m.payload["text"].lower() and not m.payload.get("cut")]
    report.check(len(said) == 1 and len(whole) == 1, "said-whole", "the answer was said once, whole" if len(said) == 1 and whole
                 else f"{len(said)} answer(s) said, {len(whole)} of them whole")
    spoke = [m for m in on(messages, "voice/state") if m.at_us > t0 and m.payload.get("state") == "speaking"]
    if need(report, spoke, "spoke", "the voice speaking after it"):
        known = max([ready] + [m.at_us for m in inside])
        waited = (spoke[0].at_us - known) / 1e6
        report.check(waited <= NOISE_KNOWN_S * args.speed, "at-once", f"the voice began {waited:.1f} s after the noise was known to have no word, {(spoke[0].at_us - ready) / 1e6:.1f} s after the answer was ready")
    nods = [m for m in on(messages, "act/request") if m.at_us > t0 and m.payload.get("from") == "talk" and act_what(m) == "nod"]
    if need(report, nods, "nod-asked", "the talk's nod on `act/request`"):
        ends = [m for m in on(messages, "robot/outcome") if m.payload.get("ask") == nods[0].payload.get("id")]
        hows = [str(m.payload.get("outcome")) for m in ends]
        report.check(hows == ["did"], "nod-made", f"the nod ended {', '.join(hows) or 'never'}")


def scene_act_two_marks(messages, report, args, requests):
    """The next mark of an answer waits for the one before: the first act is finished, then the second is made, neither is `busy`."""
    lines = [m for m in heard_lines(messages) if "in the rain" in m.payload["text"].lower()]
    if not need(report, lines, "the-question", "his question"):
        return
    asks = {act_what(m): m.payload.get("id") for m in on(messages, "act/request") if m.at_us >= lines[0].at_us and m.payload.get("from") == "talk" and act_kind(m) == "act"}
    if not report.check(set(asks) == {"nod", "headshake"}, "both-marked", f"the talk marked {', '.join(sorted(map(str, asks))) or 'nothing'}"):
        return
    ends = {name: [m for m in on(messages, "robot/outcome") if m.payload.get("ask") == ident] for name, ident in asks.items()}
    turns = {name: [m.payload for m in on(messages, "act/turns") if m.payload.get("id") == ident] for name, ident in asks.items()}
    went = {name: ", ".join(str(t.get("turn")) + (f" ({t.get('why')})" if t.get("why") else "") for t in told) or "no turn" for name, told in turns.items()}
    how = {name: [str(m.payload.get("outcome")) for m in told] for name, told in ends.items()}
    due = [m for m in on(messages, "voice/phrase") if m.payload.get("mark")]
    begun = ends["nod"] and due[1:] and ends["nod"][0].at_us - int(ends["nod"][0].payload.get("took_ms") or 0) * 1000 < due[1].at_us
    report.check(bool(begun), "case-close", "the second mark's phrase came with the nod begun" if begun else "the nod had not begun by the second mark's phrase: the scene's case never came")
    report.check(how["headshake"] == ["did"], "second-made", f"the second act ended {', '.join(how['headshake']) or 'never'}; its turn: {went['headshake']}")
    report.check(how["nod"] == ["did"], "first-finished", f"the first act ended {', '.join(how['nod']) or 'never'}; its turn: {went['nod']}")
    given = next((m for m in on(messages, "act/progress") if m.payload.get("id") == asks["headshake"] and m.payload.get("status") == "started"), None)
    report.check(bool(ends["nod"] and given and given.n > ends["nod"][0].n), "one-after-the-other", "the second began after the first had ended"
                 if ends["nod"] and given and given.n > ends["nod"][0].n else "the second never began" if not given else "the second began before the first had ended")


def scene_act_nod_called(messages, report, args, requests):
    """A nod marked on the answer to a call, asked while the lamp still turns to who called: it waits that turn out and is made."""
    lines = [m for m in heard_lines(messages) if "nod" in m.payload["text"].lower()]
    if not need(report, lines, "the-ask", "his line that asks for a nod"):
        return
    said, ends = lines[0].at_us, on(messages, "robot/outcome")
    looks = [m for m in ends if str(m.payload.get("ask")).startswith("attention-") and m.at_us >= said]
    asks = [m for m in on(messages, "act/request") if m.payload.get("from") == "talk" and act_what(m) == "nod"]
    if not (need(report, looks, "case-turned", "the lamp's turn to him, ended") and need(report, asks, "nod-asked", "the talk's nod on `act/request`")):
        return
    turns = [m for m in on(messages, "act/turns") if m.payload.get("id") == asks[0].payload.get("id")]
    # By receipt: a mind's ask is stamped on the host's clock, the ends on the scene's.
    report.check(asks[0].recv_us < looks[0].recv_us, "case-in-the-turn", f"the nod was asked {(looks[0].recv_us - asks[0].recv_us) / 1e6:.1f} s before that turn ended"
                 if asks[0].recv_us < looks[0].recv_us else "the turn was over before the nod was asked: the scene's case never came")
    nods = [m for m in ends if m.payload.get("ask") == asks[0].payload.get("id")]
    went = ", ".join(f"{m.payload.get('turn')}" + (f" ({m.payload.get('why')})" if m.payload.get("why") else "") for m in turns)
    if need(report, nods, "nod-ended", "the end of the nod"):
        hows = [str(m.payload.get("outcome")) for m in nods]
        report.check(hows == ["did"], "nod-made", f"the nod ended {', '.join(hows)}; its turn: {went}")


def scene_skill_look(messages, report, args, requests):
    """A skill's script looks for a thing in three places, one after the other: each look is made."""
    line, made = skill_moves(messages, report, "keys")
    if not made:
        return
    whys = {str(m.payload.get("what")).partition(".")[2]: m.payload.get("why") for m in on(messages, "robot/outcome")
            if str(m.payload.get("ask")).startswith("skill-moves-")}
    for look in SKILL_LOOKS:
        hows = [how for _, _, name, how in made if name == look]
        report.check(hows == ["did"], look.replace("_", "-"), "looked there" if hows == ["did"]
                     else f"{hows[0]}: {whys.get(look)}" if hows else "never asked")


def act_run(messages, report, name):
    """An act of the library that was asked for: its id, when it was asked, its one end (`robot/outcome` under its id), and the ends of
    its own moves, each under an id or a cause of the act's (contract 0.197). None where it was never asked, or never began."""
    library = on(messages, "act/library")
    lines = {a.get("name"): a.get("line") for m in library for a in m.payload.get("acts") or []}
    if not need(report, library, "act-library", "`act/library`"):
        return None
    report.check(bool(lines.get(name)), "act-listed", f"the library tells the minds of {name}, with its line" if lines.get(name)
                 else f"{name} is not on `act/library`, or has no line")
    # One the talk calls with its tool goes to `pai-act` as a service, so it is found by the turn of the act that began.
    called = {m.payload.get("id") for m in on(messages, "act/progress") if m.payload.get("what") == "act." + name}
    asks = [m for m in on(messages, "act/request") if act_kind(m) == "act" and act_what(m) == name] \
        or [m for m in on(messages, "act/turns") if m.payload.get("id") in called]
    if not need(report, asks, "act-asked", f"an ask for {name}, on `act/request` or by its turn on `act/turns`"):
        return None
    ident = asks[0].payload.get("id")
    outcomes = on(messages, "robot/outcome")
    ends = [m for m in outcomes if m.payload.get("ask") == ident]
    moves = [m for m in outcomes if m.payload.get("who") == "body" and m.payload.get("ask") != ident and names_step(m, ident)]
    report.check(len(ends) == 1, "one-end", f"the act ended {len(ends)} time(s)" + (f": {ends[0].payload.get('outcome')}" if ends else ""))
    if not (need(report, moves, "act-moves", "a move of the act's that ended") and ends):
        return None
    # By receipt: a mind's ask is stamped on the host's clock, the ends on the scene's.
    began = moves[0].recv_us - 1000 * (moves[0].payload.get("took_ms") or 0)
    report.say("INFO", "times", f"its first move was asked {(began - asks[0].recv_us) / 1e6:.1f} s after the act; " + "; ".join(
        f"{m.payload.get('what')} {m.payload.get('outcome')} at {(m.recv_us - asks[0].recv_us) / 1e6:.1f} s" for m in moves))
    return ident, asks[0], ends[0], moves


def act_lights(messages, ident):
    """The act's lights as they were shown, each picture once: (when, its light)."""
    shown = []
    for m in on(messages, "light/show"):
        light = (m.payload.get("request") or {}).get("light")
        if light_shown(m, ident) and (not shown or shown[-1][1] != light):
            shown.append((m, light))
    return shown


COLOUR_STANDS_S = 0.6  # of the 529's 0.92 s: a colour a person sees as one of its own


def colour_from(messages, first, light, since_us):
    """When the ring took the colour of an act's first light, seen as a person sees it: the ring's light for a call still has its
    second as the act begins, and takes the act's colour itself."""
    colour, at = (light or {}).get("colour"), first.recv_us
    for m in reversed([m for m in on(messages, "light/show") if since_us <= m.recv_us < first.recv_us]):
        if colour is None or ((m.payload.get("request") or {}).get("light") or {}).get("colour") != colour:
            break
        at = m.recv_us
    return at


def scene_act_dance(messages, report, args, requests):
    """He asks for the 529 dance: the act's file plays whole, with its moves and its lights, and has one end. Its colours go by the
    dance and not by the ask, which the body may take later as it looks to him first: none is over as soon as it is shown."""
    act = act_run(messages, report, "dance_529")
    if not act:
        return
    ident, ask, end, moves = act
    hows = [m.payload.get("outcome") for m in moves]
    report.check(end.payload.get("outcome") == "did" and set(hows) == {"did"}, "danced-whole", f"the act ended {end.payload.get('outcome')}, its {len(moves)} move(s) {', '.join(hows)}")
    lights = act_lights(messages, ident)
    if report.check(len(lights) >= 2, "lit", f"{len(lights)} light(s) of the act's were shown"):
        times = [colour_from(messages, *lights[0], ask.recv_us)] + [m.recv_us for m, _ in lights[1:]]
        stood = [(b - a) / 1e6 for a, b in zip(times, times[1:])]
        report.check(min(stood) >= COLOUR_STANDS_S, "colours-stand", f"the shortest of its {len(stood)} colours stood {min(stood):.2f} s, the first {stood[0]:.2f} s")


def scene_act_dance_called(messages, report, args, requests):
    """The same, asked for in the words of the answer to a call while the body still looks to who called: the dance waits for the end
    of that look, and isn't lost with it."""
    turns = [m for m in on(messages, "act/turns") if m.payload.get("kind") == "act" and m.payload.get("turn") != "waits"]
    if not need(report, turns, "act-turn", "what became of the act's turn as its words began"):
        return
    before = [m for m in on(messages, "body/now") if m.n < turns[0].n]
    looked = bool(before) and before[-1].payload.get("reflex") == "called"
    report.check(looked, "case-looked", "the body still looked to who called as the words with the dance began" if looked
                 else "the body looked to nobody as the words with the dance began: the scene's case never came")
    scene_act_dance(messages, report, args, requests)


def scene_act_asks_doing(messages, report, args, requests):
    """Asked in the middle of a dance what it does, the talk is told the act by its name, and the dance he asked for goes on: only a call by
    name, a stop or his app cuts it (`docs/act.md`). Asked once it is over, the talk isn't told it as under way."""
    act = act_run(messages, report, "dance_529")
    if not act:
        return
    _, _, end, moves = act
    began = moves[0].at_us - 1000 * (moves[0].payload.get("took_ms") or 0)
    def told(words):
        """When the talk was first asked on this line of his, and what it was told of its doing then."""
        ask = next((r for r in requests or [] if any(words in t for t in texts(r, newest=True))), None)
        doing = [line for t in texts(ask) for line in t.splitlines() if line.startswith("what you are doing now:")] if ask else []
        return ask and ask["scene_us"], doing[-1] if doing else "nothing"
    at, doing = told("what are you doing?")
    line = next((m for m in heard_lines(messages) if "what are you doing?" in m.payload["text"].lower()), None)
    # A line that cuts the dance ends it as it begins, before the talk is asked.
    inside = line is not None and began < line.at_us <= end.at_us
    if report.check(bool(at) and inside, "case-dancing", "he asked in the middle of the dance" if at and inside
                    else "the talk was never asked: the scene's case never came" if not at else "he asked before the dance or after it: the scene's case never came"):
        report.check(end.payload.get("outcome") == "did", "dance-goes-on", "the dance he asked for went on to its end" if end.payload.get("outcome") == "did"
                     else f"the dance he asked for ended {end.payload.get('outcome')}, {end.payload.get('why')} by {end.payload.get('by')}, {(end.at_us - line.at_us) / 1e6:.1f} s after his line, which doesn't call the lamp")
        report.check("dance_529" in doing, "told-the-act", f"it was told: {doing}")
        report.check("drawn" not in doing, "no-piece-told", "no piece is told beside it" if "drawn" not in doing else "it was told of a piece by the name it is played under")
        report.check("a person asked for it" in doing, "told-who-asked", f"that a person asked for it {'is' if 'a person asked for it' in doing else 'is not'} told")
    at, doing = told("what are you doing now")
    if report.check(bool(at) and at > end.at_us, "case-over", "the talk was asked again once the dance was over" if at and at > end.at_us
                    else "the talk wasn't asked again after the dance: the scene's case never came"):
        report.check("dance_529" not in doing, "over-is-over", f"it was told: {doing}")


def scene_act_added(messages, report, args, requests):
    """A file put on the running lamp is an act it can do: the minds weren't told of it at first, then they were, and it plays whole."""
    has = [(m, "bow_twice" in {a.get("name") for a in m.payload.get("acts") or []}) for m in on(messages, "act/library")]
    if not report.check(bool(has) and not has[0][1] and any(there for _, there in has), "case-added",
                        "the library had no such act when the lamp began, and has it now" if has and not has[0][1] and any(there for _, there in has)
                        else f"it was there from the start, or never came: {[there for _, there in has][:8]}"):
        return
    act = act_run(messages, report, "bow_twice")
    if act:
        hows = [m.payload.get("outcome") for m in act[3]]
        report.check(act[2].payload.get("outcome") == "did" and set(hows) == {"did"}, "played-whole",
                     f"the act ended {act[2].payload.get('outcome')}, its {len(hows)} move(s) {', '.join(hows)}")


SOUND_WITHIN_MS = 100               # an act's sound begins this soon after its move does


def act_sounds(messages, report):
    """Each sound of the acts' own as (its end, its line or None, how long after its move it began in ms, or None). It is told as
    `voice/line` names it, its move plays as `body/now` first names that, and both are timed on the computer's clock."""
    given = [m for m in on(messages, "act/turns") if m.payload.get("turn") == "given"]
    acts = {m.payload["id"] for m in given if m.payload.get("kind") == "act" and m.payload.get("from") == "agent"}
    ends = [m for m in on(messages, "robot/outcome") if m.payload.get("who") == "voice" and m.payload.get("what") == "say" and m.payload.get("cause") in acts]
    if not need(report, ends, "sounds", "an act's own sound that ended"):
        return []
    lines = {m.payload.get("ask"): m for m in on(messages, "voice/line")}
    plays, times = {}, real_ms(messages)
    for m in sorted(on(messages, "body/now"), key=lambda m: m.n):
        plays.setdefault(m.payload.get("ask"), m)
    moves = {m.payload["id"] for m in given if m.payload.get("kind") == "body"}
    def after_move(end):
        """The act asks for a move and then its sound, and `pai-act` numbers what it asks as it comes. Messages of two topics can be
        recorded in another order than they were said, so their places don't tell which move is a sound's."""
        act, _, number = str(end.payload["ask"]).rpartition("-")
        line, move = lines.get(end.payload["ask"]), f"{act}-{int(number) - 1}" if number.isdigit() else None
        played = plays.get(move) if move in moves else None
        return times[line.n] - times[played.n] if line and played and times[line.n] and times[played.n] else None
    return [(m, lines.get(m.payload["ask"]), after_move(m)) for m in ends]


def sounds_begin(report, sounds, args):
    """Those said began with their move."""
    after = sorted(ms for _, line, ms in sounds if line and ms is not None)
    alone = [m.payload["ask"] for m, line, ms in sounds if line and ms is None]
    if after:
        report.say("INFO", "sound-after-move", f"{len(after)} sound(s) began {after[0]} to {after[-1]} ms after their move, {after[len(after) // 2]} in the middle")
    slow = [f"{ms} ms" for ms in after if abs(ms) > SOUND_WITHIN_MS]
    good = bool(after) and not slow and not alone
    report.check(good, "with-its-move", f"all {len(after)} began within {SOUND_WITHIN_MS} ms of their move" if good
                 else f"{len(slow)} of {len(after)} began earlier or later: {', '.join(slow)}; {len(alone)} with no move")


LOOK_US = 200_000                       # a scene's clock moves by this


def left_out(sounds):
    """The sounds not said, and why, counted."""
    whys = [str(m.payload.get("why")) for m, line, _ in sounds if not line]
    return ", ".join(f"{whys.count(why)} {why}" for why in sorted(set(whys))) or "none"


def scene_act_sounds(messages, report, args, requests):
    """Ten acts of four bobs, a sound of the act's own beside each: all forty are said, each as its bob begins, and told without tags."""
    sounds = act_sounds(messages, report)
    if not sounds:
        return
    acts = {m.payload["cause"] for m, _, _ in sounds}
    whole = [m for m, line, _ in sounds if line and m.payload.get("outcome") == "did"]
    report.check(len(whole) == len(sounds) == 40 and len(acts) == 10, "forty-said", f"{len(whole)} of {len(sounds)} sounds over {len(acts)} acts were said whole; left out: {left_out(sounds)}")
    sounds_begin(report, sounds, args)
    tagged = [line for _, line, _ in sounds if line and "[" in line.payload.get("text", "")]
    report.check(not tagged, "told-without-tags", "each is told in its words alone" if not tagged else f"{len(tagged)} told with a tag")


def scene_act_sounds_talk(messages, report, args, requests):
    """He talks, and not to the lamp: the act leaves out what it would say over him, and goes on. He calls it: the sound under way
    ends, and none is said over the answer. The act itself may go on: he asked for it, and what he asked for ends at a stop (`act.md`)."""
    sounds = act_sounds(messages, report)
    heard = heard_lines(messages)
    talks = [m for m in heard if "rain today" in m.payload["text"].lower()]
    calls = [m for m in heard if "what are you doing" in m.payload["text"].lower()]
    if not sounds or not (need(report, talks, "he-talks", "his line that isn't for the lamp") and need(report, calls, "he-calls", "his line to the lamp")):
        return
    talked, called = talks[0], calls[0]
    over_him = [m for m, _, _ in sounds if m.payload.get("why") == "someone_talking" and m.n < called.n]
    need(report, over_him, "left-out-as-he-talks", "a sound left out as he talked")
    ends = [m for m in on(messages, "robot/outcome") if m.payload.get("what") == "act.four_sounds"]
    between = [m for m in ends if talked.n < m.n < called.n]
    report.check(bool(between) and all(m.payload.get("outcome") == "did" for m in between), "act-goes-on",
                 f"{len(between)} act(s) ended after he talked and before he called: " + (", ".join(str(m.payload.get("outcome")) for m in between) or "none"))
    answers = [m for m in on(messages, "voice/line") if m.payload.get("source") == "reply" and m.n > called.n]
    if not need(report, answers, "answered", "the answer to his call"):
        return
    ended = [m for m in on(messages, "robot/outcome") if m.payload.get("ask") == answers[0].payload.get("ask")]
    if not need(report, ended, "answer-ended", "the end of the answer"):
        return
    under_way = [m for m, line, _ in sounds if line and line.n < called.n < m.n]
    if need(report, under_way, "sound-as-he-calls", "a sound under way as he called"):
        report.check(all(m.payload.get("outcome") == "cut" for m in under_way), "sound-ends-as-he-calls",
                     "the sound under way ended " + ", ".join(str(m.payload.get("outcome")) for m in under_way))
    over = [m.payload["ask"] for m, line, _ in sounds if line and called.n < line.n < ended[0].n]
    report.check(not over, "none-over-the-answer",
                 "no sound of the act was said from his call to the end of the answer" if not over else f"said over the answer: {', '.join(over)}")
    sounds_begin(report, sounds, args)


def scene_act_sounds_stop(messages, report, args, requests):
    """He says stop into an act: its bob, its sound and the act end within 1 s, and no sound comes after."""
    sounds = act_sounds(messages, report)
    stops = [m for m in heard_lines(messages) if re.search(r"\bstop\b", m.payload["text"].lower())]
    if not sounds or not need(report, stops, "the-stop", "a heard \"stop\""):
        return
    stop = stops[0].recv_us
    ends = [m for m in on(messages, "robot/outcome") if m.payload.get("what") == "act.four_sounds" and m.recv_us >= stop]
    if not need(report, ends, "case-acting", "an act under way when he said stop"):
        return
    report.check(ends[0].payload.get("outcome") == "cut" and ends[0].recv_us - stop <= STOP_WITHIN_US * args.speed, "act-stopped-within-1s",
                 f"the act ended {ends[0].payload.get('outcome')}, {(ends[0].recv_us - stop) / 1000:.0f} ms after his stop")
    under, times = [m for m, line, _ in sounds if line and line.n < stops[0].n < m.n], real_ms(messages)
    if need(report, under, "case-sounding", "a sound under way when he said stop"):
        took = (times[under[0].n] or 0) - (times[stops[0].n] or 0)
        report.check(under[0].payload.get("outcome") == "cut" and took <= STOP_WITHIN_US / 1000, "sound-stopped", f"the sound under way ended {under[0].payload.get('outcome')}, {took} ms after his stop by the computer's clock")
    by = stop + STOP_WITHIN_US * args.speed
    late = [m.payload["ask"] for m, line, _ in sounds if line and max(line.recv_us, m.recv_us) > by]
    report.check(not late, "nothing-after", "no sound of it was heard after" if not late else f"sounded after his stop: {', '.join(late)}")


def scene_act_dance_stop(messages, report, args, requests, word="stop", name="dance_529"):
    """A person's stop ends the act whole within 1 s: its move, its light and its file, and nothing of it comes after."""
    act = act_run(messages, report, name)
    stops = [m for m in heard_lines(messages) if re.search(rf"\b{word}\b", m.payload["text"].lower())]
    if not act or not need(report, stops, f"the-{word}", f"a heard \"{word}\""):
        return
    ident, ask, end, moves = act
    stop, by = stops[0], stops[0].recv_us + STOP_WITHIN_US * args.speed
    # The stop's own step may be the one it ends on; an act that ended by itself is no case.
    dancing = ask.recv_us < stop.recv_us <= end.recv_us
    if not report.check(dancing, "case-dancing", f"it was dancing when he said {word}" if dancing
                        else f"the act was over, or not begun, when he said {word}: the scene's case never came"):
        return
    report.check(end.payload.get("outcome") == "cut" and end.recv_us <= by, "act-stopped-within-1s", f"the act ended {end.payload.get('outcome')}, {(end.recv_us - stop.recv_us) / 1000:.0f} ms after his {word}")
    late = [f"{m.payload.get('what')} {m.payload.get('outcome')}" for m in moves if m.recv_us > by and m.payload.get("outcome") in ("did", "cut")]
    # `light/show` is on the host's clock: placed by when the recorder took it.
    late += [f"light {json.dumps(light)}" for m, light in act_lights(messages, ident) if m.recv_us > stop.recv_us + STOP_WITHIN_US]
    report.check(not late, "nothing-after", "nothing of the act came after" if not late else f"after his {word}: {', '.join(late)}")


# A hand on the base (`push` in a scene): pai-sim's hand turns it for 0.6 s and holds it there until 2.5 s after it came
# (`crates/sim/src/servo.rs` PUSH_MOVES, PUSH_LASTS). Its move ends within half a second of the hand being felt; the arm
# eases to a stop and is still from 1 s after that end until the hand goes; then nothing moves faster than a calm move.
HAND_ENDS_WITHIN_US = 500_000
HAND_STILL_FROM_US = 1_000_000
HAND_HELD_TO_US = 2_400_000
HAND_STILL_COUNTS = 5
HAND_AFTER_US = 10_000_000
HAND_AFTER_MOST = 300  # counts a second; a snap back to the goal is the servo's own top speed, about 3000


def hand_in_its_way(messages, report, args, name):
    """A hand takes the base while `name` moves it: felt once and only then (its own move is no hand), `name` ends there by a hand,
    nothing begins or moves while the hand is on it, and once it is gone nothing jerks."""
    hands = on(messages, "body/hand")
    rises = [m for before, m in zip([None] + hands, hands) if m.payload.get("pushed") and not (before and before.payload.get("pushed"))]
    if not report.check(len(rises) == 1, "hand-felt-once", f"the body felt a hand {len(rises)} time(s)"):
        return
    felt = rises[0].recv_us
    moves = [m for m in on(messages, "act/progress") if m.payload.get("kind") == "move"]
    ends = [m for m in moves if m.payload.get("what") == name and m.payload.get("status") in ("done", "stopped")]
    begun = [m for m in moves if m.payload.get("what") == name and m.payload.get("status") == "started" and m.recv_us < felt]
    if not report.check(bool(begun) and bool(ends) and ends[0].recv_us > felt - HAND_ENDS_WITHIN_US, "case-moving",
                        f"{name} was under way when the hand came" if begun and ends else f"{name} never began, or ended before the hand: the scene's case never came"):
        return
    end = ends[0]
    how = (end.payload.get("status"), end.payload.get("why"), end.payload.get("by"))
    report.check(how == ("stopped", "hand", "person") and abs(end.recv_us - felt) <= HAND_ENDS_WITHIN_US * args.speed, "stopped-by-hand",
                 f"{name} ended {'/'.join(map(str, how))}, {(end.recv_us - felt) / 1000:+.0f} ms from the hand felt")
    let_go = [m for m in hands if m.recv_us > felt and not m.payload.get("pushed")]
    under = let_go[0].recv_us if let_go else felt + HAND_HELD_TO_US
    more = [m.payload.get("what") for m in moves if m.payload.get("status") == "started" and felt < m.recv_us <= max(under, end.recv_us + HAND_HELD_TO_US)]
    report.check(not more, "nothing-begins-under-it", "no move began while the hand was on it" if not more else f"began under the hand: {', '.join(more)}")
    states = sorted(on(messages, "body/joint_states"), key=lambda m: m.recv_us)
    counts = lambda m: [x * COUNTS_A_RADIAN for x in m.payload.get("position") or []]
    held = [counts(m) for m in states if end.recv_us + HAND_STILL_FROM_US <= m.recv_us <= end.recv_us + HAND_HELD_TO_US]
    span = max((max(j) - min(j) for j in zip(*held)), default=None)
    report.check(span is not None and span <= HAND_STILL_COUNTS, "still-in-the-hand",
                 f"from {HAND_STILL_FROM_US / 1e6:g} s after the end to the hand's last, the joints moved at most {span:.0f} counts" if span is not None
                 else "no joint states while the hand was on it")
    after = [(m.recv_us, counts(m)) for m in states if end.recv_us + HAND_HELD_TO_US + 100_000 <= m.recv_us <= end.recv_us + HAND_AFTER_US]
    fast = max((abs(x - y) * 1e6 / (b[0] - a[0]) for a, b in zip(after, after[1:]) if b[0] - a[0] > 20_000 for x, y in zip(b[1], a[1])), default=None)
    report.check(fast is not None and fast <= HAND_AFTER_MOST, "no-jerk-after",
                 f"once the hand was gone its fastest joint moved {fast:.0f} counts a second" if fast is not None else "no joint states after the hand")


def scene_hand_dance(messages, report, args, requests):
    """A hand on its base while it dances the dance he asked for: the dance stops there, and nothing jerks once the hand is gone."""
    hand_in_its_way(messages, report, args, "act.dance_529")


def scene_hand_own_move(messages, report, args, requests):
    """A hand on its base in the middle of a peek of its own: the peek stops there, and nothing jerks once the hand is gone."""
    hand_in_its_way(messages, report, args, "act.peek")


def scene_act_dance_wait(messages, report, args, requests):
    """A person's "wait" ends the act as a stop does, and the lamp knows that it was told to wait, with nothing held for it
    (contract 0.346)."""
    scene_act_dance_stop(messages, report, args, requests, word="wait", name="music_hype")
    waits = [m for m in heard_lines(messages) if re.search(r"\bwait\b", m.payload["text"].lower())]
    if not waits:
        return
    # By the clock and not by their place: the recorder writes two topics' messages of one instant in either order.
    asked = [m for m in on(messages, STOPS) if m.at_us >= waits[0].at_us - HOLD_AT_US]
    report.check([m.payload.get("by") for m in asked] == ["wait"], "wait-asked-once",
                 f"the gate asked: {', '.join(str(m.payload.get('by')) for m in asked) or 'nothing'}")
    by = waits[0].at_us + WAIT_KNOWN_US
    holds = [m for m in on(messages, "gate/hold") if m.at_us >= by]
    held = [m for m in holds if m.payload.get("scopes")]
    report.check(bool(holds) and not held, "nothing-held", "nothing is held for it" if holds and not held else f"{len(held)} of {len(holds)} `gate/hold` hold something")
    knows = ["told_to_wait" in (m.payload.get("signals") or {}) for m in on(messages, "world/state") if m.at_us >= by]
    report.check(bool(knows) and all(knows), "wait-is-known", "`world/state` says so to the end" if knows and all(knows)
                 else f"{knows.count(False)} of {len(knows)} `world/state` after it say nothing of it")


def scene_go_on_after_wait(messages, report, args, requests):
    """"Wait", a question in between, "go on": a story's rest is said once, as it was written, from the sentence it was cut in, and a dance is begun again, once
    (contract 0.346). Prints no words."""
    def called(what):
        return [m for m in heard_lines(messages) if re.search(rf"\b{what}\b", m.payload["text"].lower())]
    waits, goes = called("wait"), called("go on")
    if not need(report, waits[1:] and goes[1:], "the-lines", "\"wait\" and \"go on\", each heard twice"):
        return
    dance = called("dance")
    says = [m for m in on(messages, "voice/line") if m.payload.get("source") == "reply" and m.payload.get("text")]
    story = [m for m in says if m.n < waits[1].n and m.payload.get("cut")]
    if need(report, story, "case-cut", "a story cut by the \"wait\"") and need(report, dance, "the-dance", "a dance asked for"):
        whole = " ".join(story[0].payload["text"].split())
        after = [" ".join(m.payload["text"].split()) for m in says if goes[0].n < m.n < dance[0].n]
        rest = [text.removeprefix("Okay!").strip() for text in after]
        right = len(rest) == 1 and bool(rest[0]) and rest[0] != whole and whole.endswith(rest[0]) and whole[:-len(rest[0])].rstrip()[-1:] in tuple(".!?")
        report.check(right, "says-the-rest", f"one answer, the last {len(rest[0])} of the story's {len(whole)} characters" if right
                     else f"{len(rest)} answer(s) after \"go on\", {sum(whole.endswith(text) for text in rest if text)} of them the end of the story, from a sentence's beginning or not")
    asks = [m for m in on(messages, "act/request") if act_kind(m) == "act" and act_what(m) == "music_hype"]
    again = [m for m in asks if m.n > goes[1].n]
    report.check(len(asks) == 2 and len(again) == 1, "dances-again", f"asked {len(asks)} time(s), {len(again)} after the second \"go on\"")

    def dance_ends(ask):
        ident = ask.payload.get("id")
        return [m for m in on(messages, "robot/outcome") if ident and m.payload.get("ask") == ident]

    ends = dance_ends(asks[0]) if asks else []
    gate = [m.payload.get("id") for m in on(messages, STOPS) if m.payload.get("by") == "wait"]
    if need(report, ends, "act-ended", "the end of the first dance"):
        end = ends[0].payload
        names = end.get("by_ask")
        right = len(gate) == 2 and bool(names) and names == gate[1] and end.get("outcome") == "cut"
        report.check(right, "end-names-the-wait", "the second wait cut the dance" if right else
                     f"{len(gate)} wait(s), dance ended {end.get('outcome')} by {names or 'no ask'}")
    # Asking a second time is not enough: the body may have refused or been interrupted again.
    if len(again) == 1:
        outcomes = [m.payload.get("outcome") for m in dance_ends(again[0])]
        report.check(outcomes == ["did"], "dance-finished", "the resumed dance completed once" if outcomes == ["did"] else
                     f"the resumed dance ended {outcomes or 'without a result'}")


LETS_GO_US = (8_000_000, 20_000_000)     # let go of, the head waits as after talk, then goes back: judged once it has
CALLED_BACK_US = 5_000_000               # and is turned to him again this long after his call


def attends_to_a_thing(state):
    """Whether this `mind/state` says the mind attends to a thing."""
    return (state.payload.get("attends") or {}).get("to") == "thing"


def scene_thought_lets_go(messages, report, args, requests):
    """While the stream attends to a thing, the head no longer follows him, though every aim still says he is there; his call
    brings it back. By receipt: joints are on the host's clock."""
    things = [m for m in on(messages, "mind/state") if attends_to_a_thing(m)]
    if not need(report, things, "attends", "`mind/state` that attends to a thing"):
        return
    since = things[0].recv_us
    calls = [m for m in on(messages, "call/verdict") if m.payload.get("kind") == "start" and m.recv_us > since]
    if not need(report, calls, "called", "`call/verdict` kind start after it"):
        return
    call = calls[0].recv_us
    # From the first word on he may be looked at already, before the call is judged.
    lines = [m.recv_us for m in on(messages, "hearing/turn") if since + LETS_GO_US[0] < m.recv_us < call]
    spoke = min(lines, default=call)
    aims = [m for m in on(messages, "body/gaze_command") if m.source == "attention"]
    held = [m for m in aims if since + 1_000_000 < m.recv_us < spoke and m.payload.get("face")]
    following = [m for m in held if m.payload.get("let_go") is not True]
    report.check(bool(held) and not following, "aims-let-go", f"all {len(held)} aims at him say `let_go`" if held and not following
                 else f"{len(following)} of {len(held)} aims at him have the head follow ({ns(following)})" if held
                 else "no aim says he is there while the stream attends to the thing")
    back = [m for m in aims if call + 1_000_000 < m.recv_us <= call + CALLED_BACK_US and m.payload.get("face")]
    kept = [m for m in back if m.payload.get("let_go") is True]
    report.check(bool(back) and not kept, "aims-back", f"called, {len(back)} aims have the head follow him again" if back and not kept
                 else f"called, {len(kept)} of {len(back)} aims still let go of him")
    yaws = []
    for m in sorted(on(messages, "body/joint_states"), key=lambda m: m.recv_us):
        now, yaw = m.payload.get("position") or [], head_joints(m.payload)[0]
        if len(now) > yaw:
            yaws.append((m.recv_us, now[yaw] * COUNTS_A_RADIAN))

    def between(start, end):
        found = sorted(y for at, y in yaws if start <= at <= end)
        return found[len(found) // 2] if found else None
    front = yaws[0][1] if yaws else None
    on_him = between(since - 2_000_000, since)
    let_go = between(since + LETS_GO_US[0], min(since + LETS_GO_US[1], spoke))
    called = between(call + CALLED_BACK_US - 1_000_000, call + CALLED_BACK_US)
    if not report.check(None not in (front, on_him, let_go, called), "yaw-known",
                        "`body/joint_states` before the thing, during it and after his call"):
        return
    if not report.check(abs(on_him - front) >= LOOK_STAYS_COUNTS, "followed-first", f"on him first, the head was {on_him - front:.0f} "
                        "counts round"):
        return
    report.check(abs(let_go - front) < LOOK_STAYS_COUNTS, "head-lets-go", f"while it attends to the thing the head is "
                 f"{let_go - front:.0f} counts round, from {on_him - front:.0f}")
    report.check((called - front) * (on_him - front) > 0 and abs(called - front) >= LOOK_STAYS_COUNTS, "head-back",
                 f"{CALLED_BACK_US // 1_000_000} s after his call the head is {called - front:.0f} counts round")


ACTS_BEFORE_US = 1_000_000   # the script writes for 3 s and more behind the act; a second of it is more than any look of the stream takes


def actions_asked_first(report, args):
    """The thought about his words is asked for its actions before its other lines. The script writes them first either way."""
    theirs = [said for said in (" ".join(texts(r, newest=True)) for r in args.thought_requests or []) if "a new moment" in said and "it was a long day" in said]
    first = bool(theirs) and "write your actions first" in theirs[0]
    report.check(first, "actions-asked-first", "the thought about his words is asked for its actions first" if first
                 else "it isn't asked for its actions first" if theirs else "no thought was told his words")


def scene_thought_acts_first(messages, report, args, requests):
    """He says something to it: the lean is asked of the body before the thought about it is whole, once, and the body does it. By receipt."""
    actions_asked_first(report, args)
    firsts = [m for m in steps(messages) if any(a.get("what") == "lean" for a in m.payload.get("actions") or [])]
    if not need(report, firsts, "step", "the step that leans"):
        return
    report.check(len(firsts) == 1, "one-step", f"{len(firsts)} step(s) lean")
    step = firsts[0]
    asks = [m for m in on(messages, "act/request") if m.payload.get("cause") == step.payload["id"] and (m.payload.get("action") or {}).get("what") == "lean"]
    if not need(report, asks, "asked", "the lean asked of the body"):
        return
    report.check(len(asks) == 1, "asked-once", f"it is asked {len(asks)} time(s)")
    early = step.recv_us - asks[0].recv_us
    report.check(early >= ACTS_BEFORE_US, "before-the-thought", f"it is asked {early / 1e6:.1f} s before the thought is whole")
    ends = [m for m in on(messages, "act/progress") if m.payload.get("id") == asks[0].payload["id"]
            # Behind an act that still has the head it `waits` first, and that is no end (`ActStatus::Waits`).
            and m.payload.get("status") not in ("asked", "waits", "started", "given")]
    report.check([m.payload["status"] for m in ends] == ["done"], "it-leans", f"how it ended: {[m.payload['status'] for m in ends]}")
    report.check(any(a.get("kind") == "note" for a in step.payload["actions"]), "the-rest", "the step has its note as well")


THEIRS_BEGIN_US, THEIRS_ACT_US = 400_000, 1_500_000   # behind his words: two looks of the stream, and the script's half second for the act with as much again


def scene_thought_theirs_first(messages, report, args, requests):
    """A slow thought of its own is under way as he says something to it: theirs begins at once, and the lean is asked of the body long before that
    one would have ended. By receipt."""
    lines = [m for m in on(messages, "hearing/line") if m.payload.get("final") and "long day" in str(m.payload.get("words", "")).lower()]
    if not need(report, lines, "his-line", "his line, over"):
        return
    said = lines[0].recv_us
    actions_asked_first(report, args)
    # Its last ask before his words, and no thought that began with it is whole yet as he ends them.
    moments = [request_us(r) for r in args.thought_requests or [] if any("a new moment" in text for text in texts(r, newest=True))]
    before = max((at for at in moments if at < lines[0].at_us), default=None)
    whole = [m for m in steps(messages) if before is not None and before - 100_000 <= m.payload["at_us"] and m.recv_us < said]
    under_way = before is not None and not whole
    report.check(under_way, "one-under-way", f"a thought of its own had begun {(lines[0].at_us - before) / 1e6:.1f} s before the end of his words, and wasn't whole"
                 if under_way else "no thought of its own was under way as he spoke")
    asks = [m for m in on(messages, "act/request") if (m.payload.get("action") or {}).get("what") == "lean"]
    if not need(report, asks, "asked", "the lean asked of the body"):
        return
    report.check(len(asks) == 1, "asked-once", f"it is asked {len(asks)} time(s)")
    behind = asks[0].recv_us - said
    report.check(0 <= behind <= THEIRS_ACT_US, "at-once", f"it is asked {behind / 1e6:.1f} s after his words")
    theirs = [m for m in steps(messages) if m.payload["id"] == asks[0].payload.get("cause")]
    if need(report, theirs, "step", "the thought that leans"):
        began = theirs[0].payload["at_us"] - lines[0].at_us
        report.check(0 <= began <= THEIRS_BEGIN_US, "begins-at-once", f"that thought began {began / 1e6:.1f} s after his words")
    after = [m for m in steps(messages) if theirs and m.recv_us > theirs[0].recv_us]
    report.check(len(after) >= 2, "goes-on", f"{len(after)} more thought(s) came whole behind it")


THING_AT_US = (3_000_000, 6_000_000)     # the head is at the thing this long after its place is known,
THING_STAYS_US = (17_000_000, 20_000_000)   # and still there after two more steps have asked again where it is




def scene_thought_finds_thing(messages, report, args, requests):
    """A step names a thing, a question of its own finds it, and the head goes there from him and stays. The picture stays the same, so where it is
    is asked once, and its place goes on being told with each newer picture's time (#13196). By receipt: joints are on the host's clock."""
    things = [m for m in on(messages, "mind/state") if attends_to_a_thing(m)]
    if not need(report, things, "attends", "`mind/state` that attends to a thing"):
        return
    placed = [m for m in things if m.payload["attends"].get("at")]
    if not need(report, placed, "found", "`mind/state` with where the thing is"):
        return
    said = [m for m in steps(messages) if (m.payload.get("attends") or {}).get("to") == "thing"]
    report.check(all(m.payload["attends"].get("seen_at_us") for m in placed), "with-its-picture", f"each of {len(placed)} place(s) has its picture's time")
    looks = {(m.payload.get("thing") or {}).get("look") for m in on(messages, "body/gaze_command") if m.payload.get("thing")}
    report.check(len(looks) >= 2, "told-again", f"{len(looks)} place(s) went to the body over {len(said)} step(s) that had the thing")

    def words(request):
        last = ((request.get("body", request).get("messages") or [{}])[-1]).get("content")
        return " ".join(p.get("text", "") for p in last if isinstance(p, dict)) if isinstance(last, list) else str(last)
    # By its name at first; by the picture it was first in only where something is different (`where.md`, `where-again.md`).
    where = [r for r in args.thought_requests or [] if words(r).startswith("Where is ") or "Where is that same one" in words(r)]
    report.check(len(where) == 1 and len(said) >= 2, "asked-once", f"{len(where)} question(s) of where it is over {len(said)} step(s) that had the thing, in a picture that stays the same")
    alone = [r for r in where if has_picture(r) and len(r.get("body", r)["messages"]) == 1]
    report.check(bool(where) and len(alone) == len(where), "asked-alone",
                 f"{len(alone)} of {len(where)} question(s) of where it is go with a picture and nothing of the conversation")
    since, found = things[0].recv_us, placed[0].recv_us
    yaws = []
    for m in sorted(on(messages, "body/joint_states"), key=lambda m: m.recv_us):
        now, yaw = m.payload.get("position") or [], head_joints(m.payload)[0]
        if len(now) > yaw:
            yaws.append((m.recv_us, now[yaw] * COUNTS_A_RADIAN))

    def between(start, end):
        turns = sorted(y for at, y in yaws if start <= at <= end)
        return turns[len(turns) // 2] if turns else None
    front = yaws[0][1] if yaws else None
    on_him = between(since - 2_000_000, since)
    there, later = (between(found + a, found + b) for a, b in (THING_AT_US, THING_STAYS_US))
    if not report.check(None not in (front, on_him, there, later), "yaw-known",
                        "`body/joint_states` before the thing and at it, twice"):
        return
    if not report.check(abs(on_him - front) >= LOOK_STAYS_COUNTS, "followed-first", f"on him first, the head was {on_him - front:.0f} "
                        "counts round"):
        return
    # He is on one side of the picture and the thing on the other, so the head goes back past where it was for him.
    way = math.copysign(1, on_him - front)
    report.check((on_him - there) * way >= LOOK_STAYS_COUNTS and (front - there) * way >= LOOK_STAYS_COUNTS, "head-at-thing",
                 f"from {on_him - front:.0f} counts round on him the head goes to {there - front:.0f}, on the thing's side")
    report.check(abs(later - there) < LOOK_STAYS_COUNTS, "head-stays", f"after more steps it is {later - there:.0f} counts from there")


# Each look alone: the joint it turns (yaw 0, pitch 1 of `head_joints`), the way it goes, and at least how far, half of
# what the body's own clip goes (`clips::LOOKS_AT`: 200 to a side, 100 down; the look up by the arm and
# what the head has left: 135). Up and down are where the camera points, whichever joint makes it: a standing head has no room
# above it, and the elbow tilts the camera as the head's pitch does (`aim::camera`: at the stand 100 counts of the elbow tilt it
# 8.4 degrees up, of the shoulder or the head's pitch 8.4 down).
LOOKS_ALONE = {"look left": (0, -1, 100), "look right": (0, 1, 100), "look up": (1, -1, 60), "look down": (1, 1, 50)}
TILTS_DOWN = {"head_pitch": 1, "shoulder": 1, "elbow": -1}
LOOKS_BACK_US = (1_000_000, 3_000_000)   # the way back is judged this long after the look is done, and is as long as the way there has to be


def scene_thought_looks_alone(messages, report, args, requests):
    """With nobody there, each look the stream asks turns the head that way and back, and nothing is said. By receipt:
    joints are on the host's clock. A look is seen as the head goes or as it comes back, whichever is the longer way: at rest it glances
    about by itself, up to 100 counts higher, and "up" goes to the same height from there too, a short way there and a long one back."""
    went = events(messages, "left")
    if not need(report, went, "alone", "`world/events` left"):
        return
    asks = {}
    for m in on(messages, "act/request"):
        if m.payload.get("from") == "thought" and act_kind(m) == "body" and m.at_us >= went[-1].at_us:
            asks.setdefault(act_what(m).replace("_", " "), m)
    joints = []
    for m in sorted(on(messages, "body/joint_states"), key=lambda m: m.recv_us):
        now, where = m.payload.get("position") or [], head_joints(m.payload)
        if len(now) > max(where):
            named = dict(zip(m.payload.get("name") or [], now))
            down = sum(way * named.get(joint, 0.0) for joint, way in TILTS_DOWN.items()) if "head_pitch" in named else now[where[1]]
            joints.append((m.recv_us, [now[where[0]] * COUNTS_A_RADIAN, down * COUNTS_A_RADIAN]))
    for look, (joint, way, least) in LOOKS_ALONE.items():
        name = look.replace(" ", "-")
        ask = asks.get(look)
        if not report.check(ask is not None, f"{name}-asked", f"asked at n={ask.n}, alone" if ask else "not asked after he left"):
            continue
        ends = [m for m in on(messages, "robot/outcome") if m.payload.get("who") == "body" and m.payload.get("ask") == ask.payload.get("id")]
        how = ends[0].payload.get("outcome") if ends else "never answered"
        if not report.check(how == "did", f"{name}-did", f"the look {how}"):
            continue
        before = [at[joint] for t, at in joints if t <= ask.recv_us][-1:]
        during = [at[joint] for t, at in joints if ask.recv_us < t <= ends[0].recv_us]
        after = sorted(at[joint] for t, at in joints if LOOKS_BACK_US[0] <= t - ends[0].recv_us <= LOOKS_BACK_US[1])
        if not report.check(bool(before and during and after), f"{name}-known", "`body/joint_states` before, in and after the look"):
            continue
        rests = after[len(after) // 2]
        out = max((at - from_) * way for at in during for from_ in (before[0], rests))
        # From the farthest it went, not against where it stood before: alone, its head doesn't always rest at the same height, 230 counts up before a look and 365 behind it, and
        # that seemed to be a look that stayed (4 of 17 plays, 31 December).
        back = (max(at * way for at in during) - rests * way)
        # A way back alone is no look: a head that stood high by itself may just have sunk meanwhile.
        there = max(at * way for at in during) - before[0] * way
        report.check(out >= least and there > LIMIT_SLACK, f"{name}-seen", f"the camera went {out:.0f} counts that way, there or back (want {least})"
                     + (f", {there:.0f} of them there" if there <= LIMIT_SLACK else ""))
        report.check(back >= least, f"{name}-back", f"it came {back:.0f} counts back from its farthest, 1 to 3 s after (want {least})")
    said = [m for m in on(messages, "voice/state") if m.payload.get("state") == "speaking" and m.at_us >= went[-1].at_us]
    report.check(not said, "says-nothing", "nothing said to nobody" if not said else f"it spoke {len(said)} time(s) with nobody there")


def scene_thought_learned(messages, report, args, requests):
    """What he does after the lamp's moves reaches the stream with how each ended: the lean his call cuts, and then his call;
    and the nod he stays after. A laugh began each, and that the nod ended as it was meant to begins none: a third laugh's is told of it."""
    asks = [m for m in on(messages, "act/request") if m.payload.get("from") == "thought" and asks_move(m)]
    laughs = events(messages, "laughed")
    for nth, (word, went, then) in enumerate((("lean", "cut", "what's that"), ("nod", "did", None))):
        began = laughs[nth:nth + 1]
        if not need(report, began, f"{word}-case", f"laugh {nth + 1} on `world/events`"):
            return
        mine = [m for m in asks if act_what(m).startswith(word) and 0 <= m.at_us - began[0].at_us <= TURN_LOOK_US * args.speed]
        if not need(report, mine, f"{word}-asked", f"the stream's {word} after laugh {nth + 1}"):
            return
        ident = mine[0].payload.get("id")
        ends = [m for m in on(messages, "robot/outcome") if m.payload.get("ask") == ident]
        if not report.check(bool(ends) and ends[0].payload.get("outcome") == went, f"{word}-ended",
                            f"the {word} ended `{ends[0].payload.get('outcome')}` (want `{went}`, else the scene doesn't make the case)"
                            if ends else f"no `robot/outcome` of the {word}"):
            return
        if args.thought_requests is None:
            report.say("WARN", f"{word}-told", "no --thought-asked: the stream's requests were not given")
            continue
        later = [r for r in args.thought_requests if request_us(r) >= ends[0].at_us]
        # Two moments may go in one request, so any of its messages counts, not the last alone.
        told = [r for r in later if any(re.search(rf"your act: [^\n]*{word}[^\n]*{went}", part) for part in texts(r))]
        report.check(bool(told), f"{word}-told", f"{len(told)} of the stream's {len(later)} requests after the {word} tell how it ended")
        if then:
            heard = [r for r in later if any(then in part for part in texts(r))]
            report.check(bool(heard), f"{word}-then", f"{len(heard)} of them tell what he said over it")


# The ways the lamp comes to act that `seam-one-giver` takes, as (who did it, how its `what` begins).
GIVER_WAYS = (("the stream's nod", "body", "act.nod"), ("the talker's words", "voice", ("say", "reply")), ("the dance", "body", "act.music_"))


def scene_seam_one_giver(messages, report, args, requests):
    """Seam 1: every act done has a turn from `pai-act`, whichever program wanted it."""
    if not need(report, on(messages, "act/turns"), "act-turns", "`act/turns` (a build without `pai-act` shows nothing)"):
        return
    acts = acts_done(messages)
    for name, who, what in GIVER_WAYS:
        mine = [m for m in acts if m.payload.get("who") == who and str(m.payload.get("what", "")).startswith(what)]
        report.check(bool(mine), "case-" + name.split()[-1], f"{name} was done {len(mine)} time(s)" if mine
                     else f"{name} was never done, so the scene doesn't make its case")
    free = turnless(messages)
    report.check(not free, "one-turn-giver", f"each of {len(acts)} acts had its turn from `pai-act`" if not free
                 else f"{len(free)} of {len(acts)} had none: {acts_by_actor(free)} ({asks_of(free)})")


def scene_seam_mind_anew(messages, report, args, requests):
    """`pai-mind` begins anew three times: what it offered, started and lit before is offered, started and lit once. Their yes to what it had offered before it began
    anew starts that work, as in `seam-offer-yes`. The lamp's own light at its name or at a knock is no answer and doesn't count."""
    decisions, lines = on(messages, "mind/decision"), heard_lines(messages)
    blue = next((m for m in lines if "light blue" in m.payload["text"].lower()), None)
    yes = next((m for m in lines if "yes please" in m.payload["text"].lower()), None)
    if not (need(report, [m for m in (yes,) if m], "the-yes", "their yes") and need(report, [m for m in (blue,) if m], "asked-for-blue", "their other line")):
        return
    # Not by its decisions: the last of its lives has nothing to decide.
    begun = max(len(lives(messages, topic)) for topic in ("talk/state", "act/holds/mind"))
    if not report.check(begun == 4, "gone-three-times", f"`pai-mind` had {begun} lives, of 4: {'each new start is there' if begun == 4 else 'nothing shown'}"):
        return
    offers = [m for m in lines_of_its_own(messages) if "shall i look up" in m.payload["text"].lower()]
    report.check(len(offers) == 1 and offers[0].at_us < yes.at_us, "offered-once", f"the work offered {len(offers)} time(s)")
    ran = {m.payload["id"]: m for m in reversed(decisions) if ("run", "accepted") in task_acts(m)}
    report.check(len(ran) == 1 and all(m.at_us > yes.at_us for m in ran.values()), "run-on-the-yes", f"{len(ran)} run(s) accepted, {sum(m.at_us < yes.at_us for m in ran.values())} of them before the yes")
    lit = {m.payload["id"] for m in decisions for a in m.payload.get("acts") or [] if a.get("actor") == "light" and a.get("setting") == "blue"}
    report.check(len(lit) == 1, "blue-once", f"{len(lit)} answer(s) turned the light blue")
    for name, words in (("yes-answered-once", "i'm on it"), ("blue-answered-once", "blue it is")):
        said = [m for m in lines_of_its_own(messages) if words in m.payload["text"].lower()]
        report.check(len(said) == 1, name, f"said {len(said)} time(s)")


def scene_seam_offer_yes(messages, report, args, requests):
    """Contract 0.109: work the stream offers is asked about, said whole, and starts on his yes and not before, once."""
    lines = [m for m in heard_lines(messages) if "yes please" in m.payload["text"].lower()]
    decisions = on(messages, "mind/decision")
    if not need(report, lines, "the-yes", "his yes"):
        return
    yes = lines[0]
    offers = [m for m in decisions if m.payload.get("cause") == "moment" and m.payload.get("said") and m.n < yes.n]
    report.check(bool(offers), "asked-first", f"the lamp said its own line {len(offers)} time(s) before his yes")
    ran = [m for m in decisions if any(verb == "run" for verb, _ in task_acts(m))]
    early = [m for m in ran if m.n < yes.n]
    report.check(not early, "nothing-before-the-yes", f"{len(early)} run(s) before it")
    started = [m for m in ran if m.n > yes.n and ("run", "accepted") in task_acts(m)]
    report.check(len(started) == 1, "run-on-the-yes", "his yes started it" if len(started) == 1
                 else f"{len(started)} runs accepted after his yes; the tasks' acts since: {[task_acts(m) for m in decisions if m.n > yes.n]}")
    did = [m for m in on(messages, "robot/outcome") if m.payload.get("who") == "tasks" and str(m.payload.get("what") or "").startswith("run")]
    report.check([m.payload.get("outcome") for m in did] == ["did"], "task-did", f"the runs' ends: {[m.payload.get('outcome') for m in did]}")


def scene_seam_asks_end(messages, report, args, requests):
    """Seam 3: every ask ends once, and one not done says why; the five ways an ask ends are each taken."""
    if not need(report, on(messages, "act/turns"), "act-turns", "`act/turns` (a build without `pai-act` shows nothing)"):
        return
    asked = asks_ended(messages, args.speed)
    mine = [a for a in asked if a[0].payload.get("from") == "thought"]

    def ended(name, kind, what, want, says=None):
        found = [a for a in mine if act_kind(a[0]) == kind and act_what(a[0]).startswith(what)]
        if not need(report, [a[0] for a in found], "asked-" + name, f"the stream's {kind} `{what}` on `act/request` (one it leaves out by itself never ends, and its model isn't told)"):
            return
        ask, ends, turn = found[0]
        if not ends:
            report.check(False, "ends-" + name, f"no `robot/outcome` for it ({'no turn' if turn is None else turn.payload.get('turn')})")
            return
        p = ends[0].payload
        ok = p.get("outcome") == want and (says is None or bool(p.get(says)))
        # The talker's own reason, which its reply to `pai-act` leaves out: `late`, `voice`, `unsaid`, ... all end `not_said`.
        quiet = next((m.payload["quiet"] for m in on(messages, "mind/decision") if m.payload.get("quiet")
                      and ask.payload.get("id") in (m.payload.get("id"), m.payload.get("cause_id"))), None)
        report.check(ok, "ends-" + name, f"ended `{p.get('outcome')}`, why {p.get('why')}, by {p.get('by')}"
                     + (f" (the talker: `{quiet}`)" if quiet else "")
                     + ("" if ok else f"; it was to end `{want}`" + (f" with its `{says}`" if says else "")))
        if want == "dropped" and turn is not None and turn.payload.get("turn") == "passed":
            report.check(p.get("why") == turn.payload.get("why"), "same-why-" + name,
                         f"`robot/outcome` says {p.get('why')}, `act/turns` {turn.payload.get('why')}")

    ended("waited", "body", "glance", "did")
    ended("no-such-move", "act", "somersault", "dropped", "why")
    ended("unsaid", "talk", "say something funny", "dropped", "why")
    ended("cut", "act", "music_groove", "cut", "by")
    ended("said", "talk", "ask what that knock", "did")
    ended("done", "act", "nod", "did")
    stops = on(messages, STOPS)
    if need(report, stops, "stopped", "a person's stop"):
        # `body/gesture` says a move was dropped but not why, so `pai-world` kept it as what the lamp does (24 Dec).
        after = [r for r in args.thought_requests or [] if request_us(r) > stops[0].at_us + 3_000_000]
        still = [r for r in after if any(re.search(r"doing now:[^\n]*music_", t) for t in texts(r, newest=True))]
        report.check(bool(after) and not still, "cut-is-over", "no stream's ask in the recording from 3 s after the stop" if not after
                     else f"{len(still)} of the stream's {len(after)} asks from 3 s after the stop tell it that it still dances")
    lost, more = unended(asked), [m.payload.get("id") for m, ends, _ in asked if len(ends) > 1]
    report.check(not lost and not more, "every-ask-ends", f"each of {len(asked)} asks had one `robot/outcome` of its own"
                 if not lost and not more else f"of {len(asked)} asks " + "; ".join(
                     ([f"these had none: {lost}"] if lost else []) + ([f"{len(more)} had more than one ({', '.join(more)})"] if more else [])))


# `seam-one-judge`'s lines, by words: whether each is for the lamp and whether it is a stop.
JUDGED = (("stop the timer", True, False), ("bus stop", False, False), ("what time is it", True, False), ("stop", True, True))


def settled_for(messages, line):
    """The final `hearing/line` nearest to a heard line, and `pai-mind`'s settled verdicts on it."""
    finals = [m for m in on(messages, "hearing/line") if m.payload.get("final") is True and abs(m.at_us - line.at_us) <= 3_000_000]
    if not finals:
        return None, []
    final = min(finals, key=lambda m: abs(m.at_us - line.at_us))
    return final, [m for m in on(messages, "call/verdict") if m.payload.get("line") == final.payload.get("line")
                   and m.payload.get("settled") is True]


def scene_seam_one_judge(messages, report, args, requests):
    """Seam 2: one settled verdict for each line, after its words; right for the lines two judges disagreed on; acted on."""
    lines = heard_lines(messages)
    if not need(report, lines, "the-lines", "his lines"):
        return
    of = [(line, *settled_for(messages, line)) for line in lines]
    wrong = [f"n={line.n} " + ("no final line" if final is None else f"{len(said)} settled") for line, final, said in of
             if final is None or len(said) != 1]
    report.check(not wrong, "one-verdict-each", f"each of {len(lines)} lines had one settled verdict" if not wrong
                 else f"{len(wrong)} of {len(lines)} lines hadn't one settled verdict ({', '.join(wrong)})")
    # By time, not by place: the recorder keeps no order between two topics said in the same instant (Bench M2 (b), 24 Dec).
    early = [line.n for line, final, said in of if final is not None and said and said[0].at_us < final.at_us]
    report.check(not early, "words-first", "each settled verdict came after its line's words" if not early
                 else f"a settled verdict before its line's words at n={early}")
    for words, called, stops in JUDGED:
        mine = [(line, said) for line, _, said in of if (words in line.payload["text"].lower() if words != "stop"
                else re.fullmatch(r"\W*stop\W*", line.payload["text"].lower()))]
        if not need(report, [line for line, _ in mine], "said-" + words.replace(" ", "-"), f"the line `{words}`") or not mine[0][1]:
            continue
        p = mine[0][1][0].payload
        was = (bool((p.get("called") or {}).get("open")), p.get("kind") == "stop")
        ok = was[1] == stops and (stops or was[0] == called)
        report.check(ok, "judged-" + words.replace(" ", "-"), f"`{words}`: called {was[0]}, a stop {was[1]}"
                     + ("" if ok else f"; it was to be called {called}, a stop {stops}"))
    stops = on(messages, STOPS)
    ids = {m.payload.get("id") for m in stops}
    report.check(len(ids) == 1, "one-stop", "one stop reached the lamp, for the one he said" if len(ids) == 1
                 else f"{len(ids)} stops reached the lamp for the one he said ({ns(stops)})")
    asked = next((line for line in lines if "what time is it" in line.payload["text"].lower()), None)
    if asked is not None:
        said = [m for m in on(messages, "mind/decision") if m.payload.get("cause") == "line" and m.payload.get("said") and m.at_us >= asked.at_us]
        report.check(bool(said), "overtaken-answered", "his question was answered, though a new sound came a second later" if said
                     else "his question got no answer once a new sound came")


# `seam-asked-stop`'s lines, by words, and whether only the stream could tell the line was for the lamp (`for_me`).
ASKED_STOPS = (("called", "stay where you are"), ("unnamed", "sit still"))


def scene_seam_asked_stop(messages, report, args, requests):
    """A stop in the words is the model's to judge (contract 0.122): neither line is a stop by the judge's list, both
    are for the lamp by the model's word alone, the talker asks for each, and the lamp's move ends for it."""
    went = {}
    for m in on(messages, "robot/outcome"):
        went.setdefault(m.payload.get("ask"), m)
    asks = [m for m in on(messages, "act/request") if m.payload.get("from") == "thought" and asks_move(m)]
    for name, words in ASKED_STOPS:
        line = next((m for m in heard_lines(messages) if words in m.payload["text"].lower()), None)
        if not need(report, [line] if line else [], f"{name}-line", f"the line `{words}`"):
            continue
        final, settled = settled_for(messages, line)
        if not need(report, settled, f"{name}-settled", "its settled verdict"):
            continue
        p = settled[0].payload
        was = p.get("called") or {}
        report.check(p.get("kind") != "stop" and was.get("open") is True and was.get("why") == "for_me", f"{name}-judged",
                     f"`{words}`: called {was.get('open')} by {was.get('why')}, kind {p.get('kind')}")
        report.check("move" in (p.get("over") or []), f"{name}-over-move", f"it was said over {p.get('over')}")
        stops = [m for m in on(messages, STOPS) if line.at_us <= m.at_us <= line.at_us + 6_000_000]
        if not need(report, stops, f"{name}-stop", "a person's stop within 6 s of the line"):
            continue
        stop = stops[0]
        q = stop.payload
        report.check(len(stops) == 1 and q.get("by") == "said" and q.get("id") == final.payload.get("line"), f"{name}-one-stop",
                     f"{len(stops)} stop(s), by {q.get('by')}, " + ("for this line" if q.get("id") == final.payload.get("line") else "not for this line"))
        # A line is over with its words, so its settled verdict always says when it ended.
        asked_us = p.get("ended_us")
        report.check(asked_us is not None and q.get("said_us") == asked_us, f"{name}-when-asked",
                     "it is as old as the line's end" if asked_us is not None and q.get("said_us") == asked_us
                     else f"said_us {q.get('said_us')}, the line's end {asked_us}")
        before = [m for m in asks if line.at_us - 8_000_000 <= m.at_us <= line.at_us]
        outs = [(m, went.get(m.payload.get("id"))) for m in before]
        # The head's turn to who speaks may break the move off before the stop comes; that a stop does is pai-body's own test.
        cut = [o for _, o in outs if o is not None and o.payload.get("outcome") == "cut" and line.at_us <= o.at_us <= stop.at_us + CUT_WITHIN_US]
        after = [act_what(m) for m, o in outs if o is not None and o.payload.get("outcome") == "did" and o.at_us > stop.at_us + CUT_WITHIN_US]
        answers = [m for m in on(messages, "mind/decision") if m.payload.get("cause_id") == final.payload.get("line")]
        report.check(bool(answers) and not any(m.payload.get("said") for m in answers), f"{name}-says-nothing",
                     f"{len(answers)} answer(s), {sum(bool(m.payload.get('said')) for m in answers)} said")
        told = "; ".join(f"{act_what(m)} {o.payload.get('outcome') if o else 'no outcome'}" for m, o in outs) or "no move was asked"
        report.check(len(cut) == 1, f"{name}-cuts", f"the move under way ended {(cut[0].at_us - line.at_us) / 1000:.0f} ms after the line, "
                     f"and the stop came {(stop.at_us - line.at_us) / 1000:.0f} ms after it ({told})" if len(cut) == 1 else f"{len(cut)} moves cut ({told})")
        report.check(not after, f"{name}-nothing-after", "no move asked before it was made after it" if not after else f"made after the stop: {after}")


WAITS_WORDS = "next meeting"


def scene_seam_answer_waits(messages, report, args, requests):
    """Seam 1: a person's line only the stream could tell was for the lamp, settled while the lamp's own remark has the voice,
    is answered after it, by the talker: the stream asks no answer to it."""
    lines = [m for m in heard_lines(messages) if WAITS_WORDS in m.payload["text"].lower()]
    if not need(report, lines, "the-line", "his question"):
        return
    called = [m for m in verdicts_for(messages, lines[0]) if m.payload.get("settled") and (m.payload.get("called") or {}).get("open")]
    if not need(report, called, "line-called", "the settled `call/verdict` that his line was for the lamp"):
        return
    ask = called[0]
    theirs = [m for m in on(messages, "act/request") if m.payload.get("from") == "thought" and (m.payload.get("asked_by")
              or (m.payload.get("action") or {}).get("answers"))]
    report.check(not theirs, "stream-answers-none", "the stream asked nothing that answers a line" if not theirs
                 else f"the stream asked {len(theirs)} act(s) that answer a line")
    voice = [m for m in on(messages, "voice/state") if m.n < ask.n]
    if not report.check(bool(voice) and voice[-1].payload.get("state") == "speaking" and voice[-1].at_us > lines[0].at_us - 3_000_000,
                        "case-remark", "the lamp's remark had the voice when his line was settled"
                        if voice and voice[-1].payload.get("state") == "speaking"
                        else "the lamp wasn't speaking when his line was settled: the scene's timing, not the lamp"):
        return
    decided = [m for m in on(messages, "mind/decision") if m.payload.get("cause") == "line" and m.payload.get("cause_id") == ask.payload.get("line")
               and m.payload.get("said")]
    report.check(bool(decided), "talker-answers", "the talker decided to answer it" if decided else "the talker never decided to answer it")
    remark = next((m for m in on(messages, "voice/state") if m.n > ask.n and m.payload.get("state") != "speaking"), None)
    began = [at for m in voice_did(messages) if remark is not None and m.n > remark.n for at in [words_began(messages, m)]
             if at is not None and at >= remark.at_us]
    late_ms = (began[0] - remark.at_us) / 1000 if began else None
    report.check(late_ms is not None and late_ms <= ANSWER_MS, "answer-spoken",
                 "nothing was spoken after the remark: he got no answer" if late_ms is None
                 else f"the answer began {late_ms:.0f} ms after the remark ended")


TOUCH_SHOWN_US = 300_000   # a hand let go to the ring's light: what a person takes for an answer to it (the PM on #12992, 27 Dec)


def ring_tells_of_a_touch(messages, report, tap, line):
    """A hand in the quiet: the ring lifts at once, and is lifted still as they begin to speak. By when the recorder took each, as
    `light/show` is on the host's clock."""
    before = [m for m in on(messages, "light/show") if m.recv_us < line.recv_us]
    after = [m for m in before if m.recv_us >= tap.recv_us]
    lifted = lambda m: light_shown(m, "touched")
    first = next((m for m in after if lifted(m)), None)
    late_us = first.recv_us - tap.recv_us if first else None
    report.check(first is not None and late_us <= TOUCH_SHOWN_US, "ring-at-once", f"the ring lifted {late_us / 1000:.0f} ms after the hand was told of"
                 if first else "the ring showed nothing of the hand until they spoke")
    if first:
        report.check(lifted(before[-1]), "ring-till-they-speak", "it was lifted still when their words were heard" if lifted(before[-1])
                     else "it had gone back before their words were heard")


def scene_seam_tap_stop(messages, report, args, requests):
    """A tap calls the next line exactly when the gate asked no stop for that hand. Four of the hands stop nothing, one does; what
    each did is read off the recording, not taken from the scene. Of one in the quiet the ring tells at once."""
    taps = [m for m in on(messages, "controls/touch") if m.payload.get("gesture") == "tap"]
    stops = [m.payload.get("said_us") for m in on(messages, STOPS) if m.payload.get("by") == "touch"]
    lines = [m for m in heard_lines(messages) if "for lunch" in m.payload["text"].lower()]
    voice = on(messages, "voice/state")
    speaks = lambda at_us: ([m.payload.get("state") for m in voice if m.at_us <= at_us] or [None])[-1] == "speaking"
    kinds = []
    for tap in taps:
        began, gone = tap.payload["began_us"], tap.payload["released_us"]
        stopped = any(began <= (said or 0) <= gone for said in stops)
        kinds.append("stopped" if stopped else "last word" if speaks(began) else "begins" if speaks(gone) else "quiet")
        line = next((m for m in lines if m.at_us > gone), None)
        if not need(report, [line] if line else [], "line-after", "a line after the tap"):
            return
        ids = {m.payload.get("line") for m in on(messages, "hearing/line") if abs(m.at_us - line.at_us) <= 1_000_000}
        touched = any((m.payload.get("called") or {}).get("why") == "touch" for m in on(messages, "call/verdict") if m.payload.get("line") in ids)
        at = (tap.at_us - taps[0].at_us) / 1e6
        report.check(touched != stopped, "calls" if not stopped else "stops-alone", f"the tap {at:.0f} s after the first " +
                     (("stopped its words and called nothing" if not touched else "stopped its words and called the next line too") if stopped
                      else "stopped nothing and called the next line" if touched else "stopped nothing, and the next line wasn't called by it"))
        if kinds[-1] == "quiet" and tap is taps[-1]:
            ring_tells_of_a_touch(messages, report, tap, line)
    report.check(kinds[-1:] == ["quiet"], "case-quiet", "the last hand came in the quiet" if kinds[-1:] == ["quiet"] else "no hand came in the quiet at the end")
    report.check("stopped" in kinds, "case-stop", f"the hands, one after another: {', '.join(kinds)}")
    # Its words end some 50 ms earlier or later from play to play: a play with no such hand says so, and is no fault of the lamp.
    if "last word" not in kinds:
        report.say("WARN", "case-last-word", "no hand came on its last word in this play")


def scene_seam_stop_waits(messages, report, args, requests):
    """A stop said while an answer waits for the lamp's own remark to end: the remark ends, and the answer never begins."""
    lines = [m for m in heard_lines(messages) if WAITS_WORDS in m.payload["text"].lower()]
    stops = [m for m in heard_lines(messages) if re.search(r"\bstop\b", m.payload["text"].lower())]
    if not (need(report, lines, "the-line", "his question") and need(report, stops, "the-stop", "a heard \"stop\"")):
        return
    stop = stops[0]
    states = on(messages, "voice/state")
    before = [m for m in states if m.n < stop.n]
    called = [m for m in verdicts_for(messages, lines[0]) if m.payload.get("settled") and (m.payload.get("called") or {}).get("open") and m.n < stop.n]
    remark = bool(before) and before[-1].payload.get("state") == "speaking"
    answered = [m for m in on(messages, "voice/line") if WAITS_WORDS in (m.payload.get("text") or "").lower() and m.at_us < stop.at_us]
    if not report.check(remark and bool(called) and not answered, "case-waiting", "his question was settled as for the lamp and its answer waited when he said stop"
                        if remark and called and not answered else "no answer was waiting behind the lamp's remark when he said stop: the "
                        f"scene's case never came (speaking: {remark}, settled before the stop: {bool(called)}, answered already: {bool(answered)})"):
        return
    after = [m for m in states if m.n > stop.n]
    quiet = next((m for m in after if m.payload.get("state") != "speaking"), None)
    report.check(quiet is not None and quiet.at_us - stop.at_us <= STOP_WITHIN_US * args.speed, "stopped-within-1s",
                 f"the remark ended {max(0, quiet.at_us - stop.at_us) / 1000:.0f} ms after the stop" if quiet else "the remark never ended after the stop")
    again = [m for m in after if quiet is not None and m.n > quiet.n and m.payload.get("state") == "speaking"]
    report.check(not again, "answer-never-begins", "the lamp said nothing more after the stop" if not again
                 else f"the lamp began to speak again {(again[0].at_us - stop.at_us) / 1e6:.1f} s after he said stop")


def long_answer(messages, report):
    """His question about the lamps, and the lamp's answer to it: when its words began and when they ended. None if it isn't there."""
    asked = [m for m in heard_lines(messages) if "history of lamps" in m.payload["text"].lower()]
    if not need(report, asked, "the-line", "his question"):
        return None
    ended = [m for m in on(messages, "robot/outcome") if m.payload.get("who") == "voice" and m.payload.get("outcome") in ("did", "cut")
             and m.at_us > asked[0].at_us]
    began = words_began(messages, ended[0]) if ended else None
    if not report.check(began is not None, "answered", "the lamp answered him" if began is not None else "no answer of the lamp's ended"):
        return None
    whole = ended[0].payload.get("outcome") == "did"
    report.check(whole, "answer-whole", f"the answer was said to its end, {(ended[0].at_us - began) / 1e6:.0f} s" if whole else "the answer was cut short")
    return began, ended[0], asked[0]


def words_begun(messages):
    """When each of the lamp's words began, with them: `voice/said` by the stand-in voice, `voice/saying` by the lamp's own `pai-speak`."""
    said = [(m.at_us, m.payload.get("text") or "") for m in on(messages, "voice/said")]
    pieces = {}
    for m in on(messages, "voice/saying"):   # each is told again once all its sound has come, and when its sentence is begun once more
        pieces.setdefault((m.payload.get("of"), m.payload.get("at")), (m.at_us, m.payload.get("words") or ""))
    return sorted(said + list(pieces.values()))


def lines_of_its_own(messages):
    """What the lamp said, on `voice/line`: its answers and what its thinking half had it say, never a paired computer's words."""
    return [m for m in on(messages, "voice/line") if m.payload.get("by") in ("lamp", "skill") and (m.payload.get("text") or "").strip()]


def said_beside(messages, report, answer, asked):
    """One mouth: no other words begin before the answer is over. What was said after it, by its words: one remark of the
    thinking half ends two asks, its own `talk` and the `say` that speaks it, and the answer itself two, the voice's `reply` and
    the talker's `say`: a `voice/line` that answers him names the second."""
    # Both ends of the answer name what it answers with (`cause`), whichever is told last. A second `say` of it isn't its other end.
    itself = {answer.payload.get("ask")} | {m.payload.get("ask") for m in on(messages, "robot/outcome")
              if m.payload.get("cause") and m.payload["cause"] == answer.payload.get("cause") and m.payload.get("what") != answer.payload.get("what")}
    itself |= {m.payload.get("ask") for m in on(messages, "voice/line") if m.payload.get("source") == "reply" and m.payload.get("answers")
              and m.payload["answers"] == next((v.payload["answers"] for v in on(messages, "voice/now") if v.payload.get("answers")
                                               and asked.at_us - ROUNDING_US <= v.at_us <= answer.at_us), None)}
    others = [(words_began(messages, m), m) for m in on(messages, "robot/outcome") if m.payload.get("who") == "voice"
              and m.payload.get("outcome") in ("did", "cut") and m.n > answer.n and m.payload.get("ask") not in itself]
    over = [m for at, m in others if at is not None and at < answer.at_us - ROUNDING_US]
    report.check(not over, "one-mouth", "no other words began before the answer was over" if not over else f"other words began over the answer at n={ns(over)}")
    return [m for m in lines_of_its_own(messages) if m.at_us > asked.at_us][1:]


def thinks_on(report, args, began, answer):
    """Something happens while the talking half answers, and the thinking half thinks of it at once: once is enough (#13196). Its requests in that time."""
    during = [r for r in args.thought_requests or [] if began <= request_us(r) <= answer.at_us and not is_summary(r)]
    report.check(bool(during), "thinks-on", f"the thinking model was asked {len(during)} time(s) while the answer was spoken")
    return during


def then_says_so(messages, report, answer, asked, news, what):
    """What the thinking half asked to say of `news` during the answer is said once, after it."""
    after = said_beside(messages, report, answer, asked)
    ends = sorted({f"{m.payload.get('outcome')}, {m.payload.get('why') or 'no why'}" for m in on(messages, "robot/outcome")
                   if m.at_us >= news.at_us and m.payload.get("who") != "body" and str(m.payload.get("what", "")).split(".")[0] in ("say", "talk")})
    report.check(len(after) == 1, "then-says-so", f"after the answer the lamp said {len(after)} more thing(s); its script asks one {what}"
                 + (f", which ended {'; '.join(ends)}" if ends and not after else ""))


def scene_mind_arrives(messages, report, args, requests):
    """Somebody comes in while the lamp answers: the answer is said whole, the thinking half is told at once, and what it says of it
    comes after (the PM's c8033189712 on #12831)."""
    found = long_answer(messages, report)
    came = [m for m in on(messages, "humans/faces/tracked") if len((m.payload.get("faces") or [])) > 1]
    if found is None or not need(report, came, "somebody-came", "a second face"):
        return
    began, answer, asked = found
    if not report.check(began < came[0].at_us < answer.at_us, "case-while-answering", "they came in while the answer was spoken"
                        if began < came[0].at_us < answer.at_us else "they didn't come in while the answer was spoken: the scene's timing, not the lamp"):
        return
    during = thinks_on(report, args, began, answer)
    told = [r for r in during if request_us(r) >= came[0].at_us and any("another0" in t for t in texts(r, newest=True))]
    report.check(bool(told), "told-at-once", f"the thinking half was told {(request_us(told[0]) - came[0].at_us) / 1e6:.1f} s after they came in, during the answer"
                 if told else "the thinking half wasn't told who came in until the answer was over")
    then_says_so(messages, report, answer, asked, came[0], "hello")


def scene_come_and_go(messages, report, args, requests):
    """People come and go, one after the other (`come_and_go.py`): the world has each coming and going once, each is told to a thought as new once, and as many are there
    in a thought's picture as in the world. Somebody known by nothing but a number comes and goes at least four times here, or the scene has shown nothing."""
    events, worlds, thoughts = come_and_go.parts(sys.modules[__name__], messages, args.thought_requests or [])
    if not report.check(sum(kind == "face_came" for _, kind, _ in events) >= 4 and sum(kind == "face_gone" for _, kind, _ in events) >= 4, "came-and-went",
                        f"{len(events)} comings and goings, {len(thoughts)} thought(s)"):
        return
    _, wrong = come_and_go.judge(events, worlds, thoughts)
    for name, what in (("in-the-world-once", "stands in the world"), ("told-as-new-once", "told as new"), ("nothing-made-up", "never said it"), ("as-many-there", "in view, the world had")):
        found = [w for w in wrong if what in w]
        report.check(not found, name, "; ".join(found[:4]) if found else f"so for all {len(events)}")


def scene_come_back(messages, report, args, requests):
    """Somebody the eyes know comes back after an hour (contract 0.245): the thinking is told who, how long they were away and what
    they said last, from its first request after they are known; beside a stranger, only that they came."""
    knew = events(messages, "known")
    if not need(report, knew, "known-each-stay", "`world/events` known"):
        return
    report.check(len(knew) == 2, "known-each-stay", f"known told {len(knew)} time(s) for two stays")
    back = knew[-1].at_us
    both = [m for m in on(messages, "humans/faces/tracked") if len(m.payload.get("faces") or []) > 1]
    if not need(report, both, "stranger-came", "a second face"):
        return
    two = both[0].at_us
    alone = [r for r in args.thought_requests or [] if back <= request_us(r) < two]
    beside = [r for r in args.thought_requests or [] if request_us(r) > two + 1_000_000]
    if not (report.check(bool(alone), "thinks-back", f"{len(alone)} request(s) after they came back, before the stranger")
            and report.check(bool(beside), "thinks-beside", f"{len(beside)} request(s) with both there")):
        return
    report.check(request_us(alone[0]) - back < 1_500_000, "at-once", f"asked {(request_us(alone[0]) - back) / 1e6:.1f} s after they were known")
    line = lambda r: "\n".join(t[t.index("in view ("):] for t in texts(r, newest=True) if "in view (" in t)
    first = line(alone[0])
    for name, words in (("told-who", "the person you live with"), ("told-away", "you had not seen them for 1 h"),
                        ("told-last", "my driving test is tomorrow")):
        report.check(words in first, name, f"the first request after they came back {'has' if words in first else 'lacks'} \"{words}\"")
    leaks = [r for r in beside if "driving test is tomorrow" in line(r)]
    report.check(not leaks, "not-beside-another", f"{len(leaks)} of {len(beside)} request(s) with a stranger there tell what they said last")
    strange = sum("somebody; who it is isn't known just now" in line(r) for r in beside)
    report.check(strange == len(beside), "stranger-is-nobody", f"{strange} of {len(beside)} request(s) say the other is not known")
    hello = [m for m in lines_of_its_own(messages) if m.at_us >= back]
    report.check(len(hello) == 1, "one-hello", f"{len(hello)} line(s) said after they came back")


# What was off, and is no skill any more: as `pai-skills` asks it of the lamp (`was_off.rs`).
WAS_OFF = {"greets-nobody": "Don't be the first to say hello when somebody comes back.", "sways-to-nothing": "Don't sway to music that plays in the room, unless somebody asks you to dance."}


def scene_come_back_off(messages, report, args, requests):
    """Skills turned off on an older build (U2 of #13330): what each did is the thinking's now, so it is told that somebody asked it not to,
    before they are back. One that went into another skill (`sit-back`) is that one's, and no wish."""
    knew = events(messages, "known")
    if not report.check(len(knew) == 2, "came-back", f"known {len(knew)} time(s)"):
        return
    back = [r for r in args.thought_requests or [] if request_us(r) >= knew[-1].at_us]
    if not report.check(bool(back), "thinks-back", f"{len(back)} request(s) once they were back"):
        return
    listed = lambda r: [part for text in texts(r) for part in text.replace("\\n", "\n").split("\n") if part.startswith("- ")]
    for name, words in WAS_OFF.items():
        told = sum(any(words.lower() in part for part in listed(r)) for r in back)
        report.check(told == len(back), name, f"{told} of {len(back)} request(s) say that somebody asked: {words}")
    other = [part for r in back for part in listed(r) if "sit back" in part or "sit-back" in part]
    report.check(not other, "no-other", f"{len(other)} line(s) on what went into another skill")
    # Once each: asked again at the next start it would stand there twice.
    lists = [m.payload["pages"]["asked"] for m in on(messages, "memory/pages") if "asked" in (m.payload.get("pages") or {})]
    report.check(bool(lists) and lists[-1] - lists[0] <= len(WAS_OFF), "once", f"the list went from {lists[:1]} to {lists[-1:]}")


# What only the question of what somebody waits for says (`thought/once.md`).
ONCE_QUESTION = "to do something once, as soon as something else happens"


def scene_come_back_told(messages, report, args, requests):
    """Contract 0.433: "remind me to call the bank when I'm back" is kept, said once when they are back, and off the list then. It is
    asked about only while it waits."""
    line = next((m for m in heard_lines(messages) if "when i'm back" in m.payload["text"].lower()), None)
    # Their face going is what the eyes see of it; "left" (everyone) is told by who sits at the desk.
    went, came = events(messages, "face_gone", "left"), [m for m in events(messages, "known") if line and m.at_us > line.at_us]
    if not (report.check(line is not None, "heard", "they asked it" if line else "that line never came")
            and report.check(len(came) == 2 and len(went) >= 2, "came-twice", f"left {len(went)} time(s), known again {len(came)} time(s)")):
        return
    own = [m for m in lines_of_its_own(messages) if "call the bank" in m.payload["text"].lower() and not m.payload.get("answers")]
    report.check(len(own) == 1, "said-once", f"said {len(own)} time(s)")
    if own:
        after_s = (own[0].at_us - came[0].at_us) / 1e6
        report.check(0 <= after_s < 20 and own[0].at_us < came[1].at_us, "said-when-back", f"{after_s:.1f} s after they were known again")
    # By receipt: memory's pages are stamped on the computer's clock, and the scene's jumps on while they are away.
    lists = [(m.recv_us, m.at_us, m.payload["pages"]["asked"]) for m in on(messages, "memory/pages") if "asked" in (m.payload.get("pages") or {})]
    changed = [recv for (_, _, before), (recv, _, now) in zip(lists, lists[1:]) if now != before and recv > line.recv_us]
    kept = [recv for recv in changed if recv < came[0].recv_us]
    gone = [recv for recv in changed if recv > came[0].recv_us]
    report.check(len(kept) == 1, "kept", f"the list changed {len(kept)} time(s) before they were back")
    report.check(len(gone) == 1, "off-the-list", f"the list changed {len(gone)} time(s) once they were back")
    asked = [request_us(r) for r in args.thought_requests or [] if any(ONCE_QUESTION in t for t in texts(r))]
    early = [at for at in asked if at < line.at_us]
    # The questions are on the scene's clock: where that stood as the list changed.
    then = max((m.at_us for m in messages if gone and m.clock == line.clock and m.recv_us <= gone[0]), default=0)
    late = [at for at in asked if gone and at > then + 2_000_000]
    report.check(bool(asked) and not early and not late, "asked-only-while-it-waits",
                 f"{len(asked)} question(s), {len(early)} before they asked it and {len(late)} once it was off the list")


# How soon what was waited for is to be said once it has happened: core-loop-m2's bar on #13196, 30 December.
ONCE_WITHIN_S = 30


def told_once_it_happened(messages, report, args, asks, says, happened_us):
    """Contract 0.433: what they asked with the words `asks` is kept, said once with the words `says` when it has happened, at
    `happened_us`, and off the list then. It is asked about only while it waits."""
    line = next((m for m in heard_lines(messages) if asks in m.payload["text"].lower()), None)
    if not (report.check(line is not None, "heard", "they asked it" if line else "that line never came")
            and report.check(happened_us is not None and happened_us > line.at_us, "happened-after", "it happened after they had asked"
                             if happened_us and happened_us > line.at_us else "it never happened, or before they asked")):
        return
    own = [m for m in lines_of_its_own(messages) if says in m.payload["text"].lower() and not m.payload.get("answers")]
    report.check(len(own) == 1, "said-once", f"said {len(own)} time(s)")
    after_s = [(m.at_us - happened_us) / 1e6 for m in own]
    report.check(all(s >= 0 for s in after_s), "not-too-early", f"said at {[round(s, 1) for s in after_s]} s from when it happened")
    report.check(any(0 <= s < ONCE_WITHIN_S for s in after_s), "said-in-time", f"said within {ONCE_WITHIN_S} s of it"
                 if any(0 <= s < ONCE_WITHIN_S for s in after_s) else f"not said within {ONCE_WITHIN_S} s of it")
    # By receipt: memory's pages are stamped on the computer's clock.
    said = own[0].recv_us if own else float("inf")
    lists = [(m.recv_us, m.payload["pages"]["asked"]) for m in on(messages, "memory/pages") if "asked" in (m.payload.get("pages") or {})]
    changed = [recv for (_, before), (recv, now) in zip(lists, lists[1:]) if now != before and recv > line.recv_us]
    kept, gone = [recv for recv in changed if recv < said], [recv for recv in changed if recv >= said]
    report.check(len(kept) == 1, "kept", f"the list changed {len(kept)} time(s) before it was said")
    report.check(len(gone) == 1, "off-the-list", f"the list changed {len(gone)} time(s) once it was said")
    asked_us = [request_us(r) for r in args.thought_requests or [] if any(ONCE_QUESTION in t for t in texts(r))]
    then = max((m.at_us for m in messages if gone and m.clock == line.clock and m.recv_us <= gone[0]), default=0)
    early = [at for at in asked_us if at < line.at_us]
    late = [at for at in asked_us if gone and at > then + 2_000_000]
    report.check(bool(asked_us) and not early and not late, "asked-only-while-it-waits",
                 f"{len(asked_us)} question(s), {len(early)} before they asked it and {len(late)} once it was off the list")


def scene_once_back(messages, report, args, requests):
    """A visitor comes first. Only the requester's return should bring their reminder."""
    line = next((m for m in heard_lines(messages) if "when i'm back" in m.payload["text"].lower()), None)
    if not report.check(line is not None, "heard", "the request for a reminder on return"):
        return
    # A face may have a different track each time. Use only the identities known in this scene.
    asker, visitor = "p-24d4b96f58da6d4a", "p-0123456789abcdef"
    stays = []
    here = None
    for m in on(messages, "world/state"):
        people = m.payload.get("people") or []
        if not people:
            here = None
        elif len(people) == 1 and (person := people[0].get("person")) and person != here:
            stays.append((person, m.at_us))
            here = person
    order = [person for person, _ in stays]
    if not report.check(order == [asker, visitor, asker, asker] and stays[0][1] <= line.at_us < stays[1][1],
                        "visitor-first", "the requester, a different person, then the requester twice"):
        return
    back = stays[2][1]
    told_once_it_happened(messages, report, args, "when i'm back", "call the bank", back)
    # Also catch a reminder spoken in a reply or cut before the last word.
    spoken = [m for m in lines_of_its_own(messages) if "call the bank" in m.payload["text"].lower()]
    report.check(len(spoken) == 1 and spoken[0].at_us >= back and not spoken[0].payload.get("cut"),
                 "only-to-requester", "one uninterrupted reminder, none for the visitor")


def scene_once_music(messages, report, args, requests):
    """"Once the music stops": a quiet bar is no end, and the end of other music later brings nothing."""
    ends, playing = [], False
    for m in on(messages, "world/state"):
        now = (m.payload.get("heard") or {}).get("music_playing_s") is not None
        if playing and not now:
            ends.append(m.at_us)
        playing = now
    if report.check(len(ends) == 2, "music-ended-twice", f"`world/state` told {len(ends)} end(s) of music, of two with a quiet bar in the first"):
        told_once_it_happened(messages, report, args, "once the music stops", "water the plants", ends[0])


def scene_once_away(messages, report, args, requests):
    """"Once the music stops", and it stops with nobody there: what is said to an empty room is told to nobody. It stays on the
    list, and they are told once they are back."""
    line = next((m for m in heard_lines(messages) if "once the music stops" in m.payload["text"].lower()), None)
    if not report.check(line is not None, "heard", "they asked it" if line else "that line never came"):
        return
    here = music = False
    left = over = back = None
    for m in on(messages, "world/state"):
        was_here, was_music = here, music
        # As the lamp asks it: somebody counts as here for a while behind the last sight of them.
        here = (m.payload.get("here") or {}).get("someone") is not False
        music = (m.payload.get("heard") or {}).get("music_playing_s") is not None
        if m.at_us < line.at_us:
            continue
        if was_here and not here and left is None:
            left = m
        if was_music and not music and over is None:
            over = m
        if here and not was_here and left is not None and back is None:
            back = m
    if not report.check(bool(left and over and back) and left.at_us < over.at_us < back.at_us, "over-with-nobody-there",
                        "they left, the music stopped, and they came back, in that order"):
        return
    own = [m for m in lines_of_its_own(messages) if "water the plants" in m.payload["text"].lower() and not m.payload.get("answers")]
    away = [m for m in own if m.at_us < back.at_us]
    after_s = [round((m.at_us - back.at_us) / 1e6, 1) for m in own if m.at_us >= back.at_us]
    report.check(not any(m.at_us < over.at_us for m in own), "not-too-early", "nothing said before the music was over")
    report.say("INFO", "said-to-nobody", f"said {len(away)} time(s) while nobody was there")
    report.check(len(after_s) == 1 and after_s[0] < ONCE_WITHIN_S, "told-once-they-are-back",
                 f"said to them at {after_s} s from their return, once within {ONCE_WITHIN_S} s wanted")
    # By receipt: memory's pages are stamped on the computer's clock.
    lists = [(m.recv_us, m.payload["pages"]["asked"]) for m in on(messages, "memory/pages") if "asked" in (m.payload.get("pages") or {})]
    changed = [recv for (_, before), (recv, now) in zip(lists, lists[1:]) if now != before and recv > line.recv_us]
    report.check(len([recv for recv in changed if recv < back.recv_us]) == 1, "stays-on-the-list",
                 f"the list changed {len([recv for recv in changed if recv < back.recv_us])} time(s) until they were back, once as it was kept")
    report.check(len([recv for recv in changed if recv >= back.recv_us]) == 1, "off-the-list", "taken off once they were told")


def scene_once_thing(messages, report, args, requests):
    """"Once there's a book beside you": with nobody saying a word it finds the thing that has come into its picture, and says so."""
    line = next((m for m in heard_lines(messages) if "a book beside you" in m.payload["text"].lower()), None)
    sees = [m for m in steps(messages) if "red book" in ((m.payload.get("answers") or {}).get("seeing") or "")]
    lies = line and line.at_us + BOOK_AFTER_US
    report.check(bool(sees) and bool(line) and sees[0].at_us >= lies, "looked",
                 f"{len(sees)} thought(s) saw the book" + (f", the first {(sees[0].at_us - lies) / 1e6:.1f} s from when it lay there" if sees and line else ""))
    told_once_it_happened(messages, report, args, "a book beside you", "anna's", lies)


# `once-thing.scene` lays the thing in the camera's picture at 1:15; their line is over at 0:20.
BOOK_AFTER_US = 55_000_000


def photo_told(messages):
    """What `world/state` says of the face from a photo, each time it changed: when, and `to_ask`, `asked` or None."""
    said = []
    for m in on(messages, "world/state"):
        now = next((one["photo"] for one in m.payload.get("people") or [] if one.get("photo")), None)
        if not said or said[-1][1] != now:
            said.append((m.at_us, now))
    return said


def photo_kept(messages, report, after_us):
    """On their yes, and only then, the lamp knows them."""
    kept = [m for m in on(messages, "robot/outcome") if m.payload.get("what") == "keep_photo_face"]
    did = [m for m in kept if m.payload.get("outcome") == "did"]
    report.check(len(kept) == len(did) == 1, "kept-on-their-yes", f"keep_photo_face ended {[m.payload.get('outcome') for m in kept]}")
    knew = events(messages, "known")
    report.check(len(knew) == 1 and bool(did) and knew[0].at_us > after_us, "known-after-their-yes",
                 f"`world/events` known told {len(knew)} time(s)")


def ends_of(messages, line):
    """The end the voice told of the words `line`."""
    return [m for m in on(messages, "robot/outcome") if m.payload.get("who") == "voice" and m.payload.get("ask") == line.payload.get("ask")]


def scene_photo_question(messages, report, args, requests):
    """Somebody whose face came from a photo is at the lamp (contract 0.300). The thinking is told it, without the name; the
    question is due, and the talk asks it with the name. Once they heard it, they are told as asked, and on their yes the lamp knows them."""
    told = lambda r: any("is about to ask them whether" in t for t in texts(r, newest=True))
    asks = [r for r in args.thought_requests or [] if told(r)]
    if not report.check(bool(asks), "told", f"{len(asks)} request(s) of the thinking have the face from a photo"):
        return
    # An answer to them is no question of its own.
    said = [m for m in lines_of_its_own(messages) if not m.payload.get("answers")]
    if not report.check(len(said) == 1, "asked-once", f"{len(said)} line(s) said by itself"):
        return
    # Once the lamp says the name aloud, its own words are told with it.
    before = [r for r in asks if request_us(r) < said[0].at_us]
    named = [r for r in before if any(re.search(r"\blan\b", t) for t in texts(r))]
    report.check(bool(before) and not named, "told-without-the-name",
                 f"{len(named)} of {len(before)} request(s) before the question have the name")
    knows = [r for r in requests if any("a photo of the person in front of you" in t and '"lan"' in t for t in texts(r, newest=True))]
    report.check(bool(knows), "the-talk-has-the-name", f"{len(knows)} request(s) of the talk have it")
    ends = ends_of(messages, said[0])
    photo = photo_told(messages)
    asked = [at for at, now in photo if now == "asked"]
    report.check(len(ends) == 1 and len(asked) == 1 and asked[0] >= ends[0].at_us, "asked-once-heard",
                 f"told {[now for _, now in photo]}, asked {[round((at - e.at_us) / 1e6, 1) for at in asked for e in ends]} s after its words")
    late = [r for r in asks if asked and request_us(r) > asked[0] + 1_500_000]
    report.check(not late, "not-told-again", f"{len(late)} request(s) still say 1.5 s later that nobody asked them")
    photo_kept(messages, report, said[0].at_us)


def scene_who_set_up(messages, report, args, requests):
    """Nobody is known to have set the lamp up (contract 0.366). The talk is told so once it knows somebody, never before; what Lan
    says of it is kept with her yes to its question, and then it is told no more. The typed name's place is empty here."""
    lines = {}
    for name, words in (("met", "please remember me"), ("told", "me who set you up"), ("yes", "yes, it was me"), ("after", "thank you")):
        lines[name] = next((m for m in heard_lines(messages) if words in m.payload["text"].lower()), None)
        if not report.check(lines[name] is not None, f"heard-{name}", "they said it" if lines[name] else "that line never came"):
            return
    wonders = lambda r: any("would love to: who set you up when you were new" in t for t in texts(r))
    talks = [r for r in requests or [] if not any("answer with one word" in t for t in texts(r))]
    of = lambda since, until: [r for r in talks if since <= request_us(r) < until]
    early = [r for r in of(0, lines["met"].at_us) if wonders(r)]
    report.check(not early, "not-of-a-stranger", f"{len(early)} request(s) before it knew her have it")
    told = of(lines["told"].at_us, lines["yes"].at_us)
    report.check(bool(told) and all(map(wonders, told)), "told-it-does-not-know", f"{sum(map(wonders, told))} of {len(told)} request(s) have it")
    results = lambda rs: [str(m.get("content")) for r in rs for m in r.get("body", r)["messages"] if m.get("role") == "tool"]
    asks = [t for t in results(told) if "set you up" in t and "Nothing is done yet" in t]
    report.check(bool(asks), "asks-first", f"it was told {len(asks)} time(s) to ask her")
    kept = [t for t in results(of(lines["yes"].at_us, lines["after"].at_us)) if "it was them who set you up" in t]
    report.check(bool(kept), "kept-with-her-yes", f"the talk was told {len(kept)} time(s) that it is kept")
    late = of(lines["after"].at_us, float("inf"))
    report.check(bool(late) and not any(map(wonders, late)), "known-from-then-on", f"{sum(map(wonders, late))} of {len(late)} request(s) after it still wonder")


# Two invented visitors of known-next-morning.scene, each with memory's id for their name (`pai_msgs::known::person_id`).
VISITORS = (("winifred", "p-dc12c6b02a8d37bb"), ("cornelius", "p-78fcc8c882906070"))


def scene_known_next_morning(messages, report, args, requests):
    """#13088, row 4: a name told one day through `remember_face` is known the next morning. Each is greeted by their own
    name, never by the other's, and memory said each one's name on their `memory/people` topic over the night. The talk's script
    picks the greeting by the name the mind told it, so a wrong or missing name in memory or the eyes is a wrong greeting here."""
    lines = {}
    for name, words in (("met-a", "i'm winifred"), ("met-b", "i'm cornelius"), ("morning-a", "good morning"), ("morning-b", "morning to you")):
        lines[name] = next((m for m in heard_lines(messages) if words in m.payload["text"].lower()), None)
        if not report.check(lines[name] is not None, f"heard-{name}", "they said it" if lines[name] else "that line never came"):
            return
    faces = [m.payload.get("outcome") for m in on(messages, "robot/outcome") if m.payload.get("what") == "remember_face"]
    report.check(faces == ["did", "did"], "faces-kept", f"remember_face ended {faces}")
    # By receipt: memory says its topics on the computer's clock, and the scene's jumps over the night.
    for (name, person), who in zip(VISITORS, "ab"):
        said = [m.payload.get("name") for m in on(messages, "memory/people/" + person.replace("-", "_")) if m.recv_us < lines["morning-a"].recv_us]
        last = said[-1] if said else None
        report.check((last or "").lower() == name, f"memory-names-{who}",
                     f"memory/people/{person} said the name {last!r} before the morning, in {len(said)} message(s)")
    # Only what was really said: a greeting cut before the name names nobody.
    morning = lambda since, until: [really_said(messages, m).lower() for m in lines_of_its_own(messages) if since <= m.at_us < until]
    named = lambda texts, name: [t for t in texts if re.search(rf"\b{name}\b", t)]
    to_a, to_b = morning(lines["morning-a"].at_us, lines["morning-b"].at_us), morning(lines["morning-b"].at_us, float("inf"))
    # Their own line is answered by their name (`answers`), not only something said in that time; and nothing then has the other's.
    # A line's number is the ear's, on `hearing/line`.
    def answers(words):
        numbers = {m.payload.get("line") for m in on(messages, "hearing/line") if m.payload.get("final") and words in (m.payload.get("words") or "").lower()} - {None}
        return [really_said(messages, m).lower() for m in lines_of_its_own(messages) if m.payload.get("answers") in numbers]
    of_a, of_b = answers("good morning"), answers("morning to you")
    report.check(bool(named(of_a, "winifred")) and not named(to_a + of_a, "cornelius"), "names-a-in-the-morning", f"answered to Winifred: {of_a}, said in that time: {to_a}")
    report.check(bool(named(of_b, "cornelius")) and not named(to_b + of_b, "winifred"), "names-b-in-the-morning", f"answered to Cornelius: {of_b}, said in that time: {to_b}")
    # The day before too: Cornelius is never called Winifred.
    before = morning(lines["met-b"].at_us, lines["morning-a"].at_us)
    report.check(not named(before, "winifred"), "kept-apart-the-day-before", f"to Cornelius the day before: {before}")
    # Where a greeting went wrong: what the talk was told of who said each morning line, by the request that asks for the answer to
    # that very line and by what stands before the whole talk there. What older turns say is of others.
    def seen(line):
        for r in requests or []:
            said = r.get("body", r).get("messages") or []
            newest = next((m for m in reversed(said) if m.get("role") == "user"), None)
            if request_us(r) >= line.at_us and newest and any(line.payload["text"].lower() in t for t in texts({"messages": [newest]})):
                return next((found for t in texts({"messages": [m for m in said if m.get("role") == "system"]})
                             for found in re.findall(r"you saw who said this line[^\n]*", t)), None)
        return None
    told = [seen(lines["morning-a"]), seen(lines["morning-b"])]
    report.check(told == ["you saw who said this line: winifred.", "you saw who said this line: cornelius."], "the-talk-is-told-the-name",
                 f"told after each morning line: {told}")


def scene_skill_yes(messages, report, args, requests):
    """A skill from the store needs its owner's yes (contract 0.385). Asked for, it doesn't start: the talk is told, in the lamp's
    words, what it would do. With her yes to that it starts, and asked for again it starts at once."""
    lines = {}
    for name, words in (("asked", "start the photo booth"), ("yes", "that is fine"), ("again", "one more photo")):
        lines[name] = next((m for m in heard_lines(messages) if words in m.payload["text"].lower()), None)
        if not report.check(lines[name] is not None, f"heard-{name}", "they said it" if lines[name] else "that line never came"):
            return
    results = lambda since, until: [str(m.get("content")) for r in requests or [] if since <= request_us(r) < until
                                    for m in r.get("body", r)["messages"] if m.get("role") == "tool"]
    told = [t for t in results(lines["asked"].at_us, lines["yes"].at_us) if "Nothing is done yet" in t]
    report.check(any("uses the camera" in t and "changes the light" in t for t in told), "told-what-it-would-do",
                 f"the talk was told {len(told)} time(s) to ask first")
    runs = [m for m in on(messages, "robot/outcome") if m.payload.get("who") == "skills" and m.payload.get("what") == "run"]
    of = lambda since, until: [m.payload.get("outcome") for m in runs if since <= m.at_us < until]
    early = of(lines["asked"].at_us, lines["yes"].at_us)
    report.check(not early, "waits-for-the-yes", f"{len(early)} run(s) of a skill before it")
    first = of(lines["yes"].at_us, lines["again"].at_us)
    report.check(len(first) == 1, "starts-with-the-yes", f"it ran {len(first)} time(s) after her yes: {first}")
    then = of(lines["again"].at_us, float("inf"))
    report.check(len(then) == 1, "asked-once", f"asked for again it ran {len(then)} time(s): {then}")


def scene_photo_cut(messages, report, args, requests):
    """They talk over the question before it is asked, and leave: nobody was asked, so the eyes keep the face. They are back and say good
    morning into it: it is still due. Heard whole they were asked, once, and on their yes it knows them."""
    lines = [m for m in lines_of_its_own(messages) if "photo of you" in m.payload["text"].lower()]
    if not report.check(len(lines) == 3, "asked-until-heard", f"{len(lines)} line(s) of the lamp tell of the photo"):
        return
    ends = [(ends_of(messages, m) or [None])[-1] for m in lines]
    went = [m and m.payload.get("outcome") for m in ends]
    report.check(went == ["cut", "cut", "did"], "talked-over-twice", f"they ended {went}")
    photo = photo_told(messages)
    asked = [at for at, now in photo if now == "asked"]
    report.check(len(asked) == 1 and ends[-1] is not None and asked[0] > ends[-1].at_us - 1_000_000, "unasked-until-heard",
                 f"told {[now for _, now in photo]}")
    photo_kept(messages, report, lines[-1].at_us)


def scene_photo_other_yes(messages, report, args, requests):
    """Asked about the photo, then about the light, they say yes: to the light, and nothing is kept. It is kept with the yes to the photo
    alone, and each line was judged by the last thing they heard."""
    lines = {}
    for name, words in (("other-yes", "yes, do that"), ("yes", "please remember me")):
        lines[name] = next((m for m in heard_lines(messages) if words in m.payload["text"].lower()), None)
        if not report.check(lines[name] is not None, f"heard-{name}", "they said it" if lines[name] else "that line never came"):
            return
    judged = [t for r in requests for t in texts(r, newest=True) if t.startswith("the question:")]
    light = [t for t in judged if "yes, do that" in t]
    right = bool(light) and all("dim the light" in t and "shall i remember you" not in t for t in light)
    report.check(right and "please remember me" in judged[-1], "judged-by-the-last-they-heard",
                 f"{len(judged)} line(s) judged, {len(light)} by the light")
    photo_kept(messages, report, lines["yes"].at_us)


def scene_mind_bang(messages, report, args, requests):
    """A bang while the lamp answers: the answer is said whole, the thinking half is told at once and still knows of it when the
    answer is over, and what it says of it comes after."""
    found = long_answer(messages, report)
    bang = events(messages, "sudden_sound")
    if found is None or not need(report, bang, "banged", "`world/events` sudden_sound"):
        return
    began, answer, asked = found
    inside = began < bang[0].at_us < answer.at_us
    if not report.check(inside, "case-while-answering", "the bang came while the answer was spoken" if inside
                        else "the bang didn't come while the answer was spoken: the scene's timing, not the lamp"):
        return
    during = thinks_on(report, args, began, answer)
    has = lambda r, newest: any("sudden" in t or "knock" in t for t in texts(r, newest=newest))
    told = [r for r in during if request_us(r) >= bang[0].at_us and has(r, True)]
    report.check(bool(told), "told-at-once", f"the thinking half was told {(request_us(told[0]) - bang[0].at_us) / 1e6:.1f} s after the bang, during the answer"
                 if told else "the thinking half wasn't told of the bang until the answer was over")
    after = [r for r in args.thought_requests or [] if request_us(r) > answer.at_us][:3]
    if report.check(bool(after), "thinks-after", f"{len(after)} request(s) just after the answer"):
        know = sum(has(r, False) for r in after)
        report.check(know == len(after), "still-knows", f"{know} of the first {len(after)} requests after the answer still have the bang")
    then_says_so(messages, report, answer, asked, bang[0], "remark")


def moves_asked(messages):
    """Each move asked of the body, by whom, and what became of it: for a check that finds none done."""
    told = []
    for m, ends, turn in asks_ended(messages):
        if asks_move(m):
            end = ends[0].payload if ends else {"outcome": "never ended"}
            turn = turn.payload if turn else {"turn": "none"}
            how = lambda p, part: " ".join(filter(None, (p.get(part), p.get("why"))))
            told.append(f"{(m.payload.get('action') or m.payload).get('what')} by {m.payload.get('from')}: turn {how(turn, 'turn')}, {how(end, 'outcome')}")
    return "; ".join(told) or "none"


def scene_mind_both_know(messages, report, args, requests):
    """Two programs, the same facts: he asks about a bang that the thinking half noticed, looked for and spoke of, and the talking half is
    told all three; then the thinking half is told what he said and what he was answered."""
    bang = events(messages, "sudden_sound")
    lines = [m for m in heard_lines(messages) if "what was that noise" in m.payload["text"].lower()]
    if not need(report, bang, "banged", "`world/events` sudden_sound") or not need(report, lines, "the-line", "his question"):
        return
    line = lines[0]
    before = [m for m in on(messages, "robot/outcome") if bang[0].at_us <= m.at_us < line.at_us and m.payload.get("outcome") == "did"]
    spoken = lines_of_its_own(messages)
    remark = [m for m in spoken if bang[0].at_us <= m.at_us < line.at_us]
    peek = [m for m in before if str(m.payload.get("what")).split(".")[-1] == "peek"]
    if not report.check(bool(remark) and bool(peek), "case-said-and-did", "the thinking half had the lamp peek and speak before he asked" if remark and peek
                        else f"before he asked, the lamp spoke {len(remark)} time(s) and peeked {len(peek)}: nothing to know of. The body's asks: {moves_asked(messages)}"):
        return
    asks = [r for r in requests or [] if any("what was that noise" in t for t in texts(r, newest=True))]
    if not need_asks(report, asks, "talk-asked", "the talking half's model was asked on his question"):
        return
    told = " ".join(texts(asks[0]))
    said = remark[-1].payload["text"].strip().lower()
    for name, what, known in (("talk-knows-noticed", "the bang", "sudden sound" in told or "sudden_sound" in told),
                              ("talk-knows-said", "what the lamp had said of it", said in told),
                              ("talk-knows-did", "that the lamp had peeked", re.search(r'"act":"(move\.)?peek"|you (peeked|did (move\.)?peek)\b', told) is not None)):
        report.check(known, name, f"the talking half {'is' if known else 'is not'} told {what}")
    answers = [m for m in spoken if m.at_us > line.at_us]
    if not need(report, answers, "answered", "the lamp's answer"):
        return
    after = [r for r in args.thought_requests or [] if request_us(r) > answers[0].at_us + 1_000_000]
    if need_asks(report, after, "thinks-after", "the thinking half's model was asked after the answer"):
        told = " ".join(texts(after[0]))
        words = answers[0].payload["text"].strip().lower()
        report.check("what was that noise" in told, "think-knows-his-line", "the thinking half has what he said" if "what was that noise" in told
                     else "the thinking half isn't told what he said")
        report.check(words in told, "think-knows-the-answer", "the thinking half has what he was answered" if words in told
                     else "the thinking half isn't told what he was answered")


def need_asks(report, asks, name, what):
    return report.check(bool(asks), name, f"{what} {len(asks)} time(s)")


def scene_mind_quiet_talk(messages, report, args, requests):
    """Nothing of note happens while the lamp answers. The talk is the talk's: the thinking half needn't be asked meanwhile, but once it is, at the
    latest as the talk is over, it has his line. The lamp says and does nothing beside its answer."""
    found = long_answer(messages, report)
    if found is None:
        return
    began, answer, asked = found
    since = [r for r in args.thought_requests or [] if request_us(r) >= began and not is_summary(r)]
    report.check(any(request_us(r) > answer.at_us for r in since), "thinks-of-it-after", f"the thinking model was asked {len(since)} time(s) since the answer began, "
                 f"{sum(request_us(r) > answer.at_us for r in since)} of them once it was over")
    knows = [r for r in since if any("history of lamps" in t for t in texts(r))]
    report.check(bool(since) and len(knows) == len(since), "knows-the-talk", f"{len(knows)} of the {len(since)} requests have his line")
    after = said_beside(messages, report, answer, asked)
    report.check(not after, "says-only-that", f"the lamp said {len(after)} more thing(s) after its answer")
    focus = [m for m in on(messages, "attention/focus") if began <= m.at_us <= answer.at_us]
    away = [m for m in focus if m.payload.get("track") != "scene0"]
    report.check(bool(focus) and not away, "eyes-on-him", "nothing says where its attention was while it answered" if not focus
                 else f"its attention left him at n={ns(away)}" if away else f"its attention stayed on him, {len(focus)} time(s) said")


AGE = re.compile(r"(\d+)\s*(s|sec|secs|seconds?|min|mins|minutes?)\s+ago\b")
AGE_OFF_S = 5   # an age is told in words, rounded
MOMENT_AT = re.compile(r"at \d\d?:\d\d on \w+")   # how an entry of the stream's history begins, in lower case


def texts(request, newest=False):
    """The words of a request's messages, never its pictures or its tools; `newest`, of its last message only."""
    said = request.get("body", request).get("messages") or []
    for m in said[-1:] if newest else said:
        content = m.get("content")
        for part in content if isinstance(content, list) else [{"text": content}]:
            if isinstance(part.get("text"), str):
                yield part["text"].lower()


def age_told(request, words, newest=False):
    """The ages in seconds told in the lines of a request that hold `words`; None when no line holds them."""
    held = [line for text in texts(request, newest) for line in text.splitlines() if words in line]
    return [int(n) * (60 if unit.startswith("min") else 1) for line in held for n, unit in AGE.findall(line)] if held else None


def camera_turns(messages):
    """When the gate opened or shut the camera, as (at_us, open): `gate/senses` where it changed."""
    turns = []
    for m in on(messages, "gate/senses"):
        if not turns or turns[-1][1] != (m.payload.get("open") is True):
            turns.append((m.at_us, m.payload.get("open") is True))
    return turns


def scene_seam_sight_age(messages, report, args, requests):
    """Seam 4: a sight reaches the talker with how long ago it was seen, and a line the stream with how long ago it was said,
    once, in the moment after it; from then on the stream's history keeps it under its time of the day."""
    lines = [m for m in heard_lines(messages) if "holding" in m.payload["text"].lower()]
    shut = [at for at, is_open in camera_turns(messages) if not is_open]
    if not (need(report, lines, "the-line", "his question") and
            report.check(any(at < lines[0].at_us for at in shut), "case-shut", "the camera was shut before he asked")):
        return
    line = lines[0]
    last_shut = max(at for at in shut if at < line.at_us)
    # A small look asked as the camera shuts is cut and has told it nothing.
    pictured = [r["scene_us"] for r in whole_thoughts(args.thought_requests) if r.get("scene_us") is not None and has_picture(r)
                and r["scene_us"] <= last_shut + CAMERA_SHUTS_US]
    if not report.check(bool(pictured), "case-seen", f"{len(pictured)} ask(s) of the stream carried a picture before it shut" if pictured
                        else "no ask of the stream carried a picture: the scene doesn't make the case"):
        return
    sent = [r for r in requests or [] if any("what was i holding" in t for t in texts(r))]
    if not report.check(bool(sent), "talker-asked", f"the talker's model was asked on his line {len(sent)} time(s)"):
        return
    ages, was_s = age_told(sent[0], "red mug"), (line.at_us - max(pictured)) / 1e6
    report.check(bool(ages) and any(abs(a - was_s) <= AGE_OFF_S for a in ages), "sight-with-its-age",
                 "the talker isn't told of the mug at all" if ages is None
                 else f"the talker is told of the mug with no age; it was seen {was_s:.0f} s before he asked" if not ages
                 else f"the talker is told of the mug as {ages} s ago; it was seen {was_s:.0f} s before he asked")
    since = [r for r in args.thought_requests or [] if (r.get("scene_us") or 0) >= line.at_us - 1_000_000]
    told = [(r, ages) for r in since for ages in [age_told(r, "what was i holding", newest=True)] if ages is not None]
    if report.check(bool(told), "line-told", f"{len(told)} of the stream's {len(since)} asks since have his line in their newest moment"):
        first, heard = told[0]
        ago_s = max(0, first["scene_us"] - line.at_us) / 1e6
        report.check(any(abs(a - ago_s) <= AGE_OFF_S for a in heard), "line-with-its-age",
                     f"{ago_s:.0f} s after it the stream's newest moment " + (f"tells his line as {heard} s ago" if heard else "holds his line with no age"))
    # In the history once a thought was told of it, so not yet at that one.
    later = [r for r in whole_thoughts(since) if r["scene_us"] >= max(line.at_us + 5_000_000, told[0][0]["scene_us"] + 1 if told else 0)]
    if report.check(bool(later), "stream-went-on", f"{len(later)} ask(s) of the stream 5 s or more after his line"):
        kept = [t for t in list(texts(later[0]))[:-1] if "what was i holding" in t]
        # One message may hold many entries: his line's own begins with the last line before it that isn't set in.
        heads = [[row for row in t.partition("what was i holding")[0].splitlines() if row and not row.startswith(" ")][-1:] for t in kept]
        report.check(bool(kept) and all(head and MOMENT_AT.match(head[0]) for head in heads), "line-keeps-its-time",
                     "the stream's history has lost his line" if not kept else
                     f"5 s later its history has his line under `{(heads[0] or [''])[0][:60]}`")


# "Nobody has been here for 3 min", or core-loop-m2's words for a lamp that can't tell nobody from a shut camera (0.123):
# "You see no face now. The last one you saw was 3 min ago."
NOBODY = re.compile(r"\b(nobody|no one|no-one)\b[^.\n]*?\b(?:for|since)?\s*(\d+|less than a)\s*(s|sec|seconds?|min|minutes?|h|hours?)\b")
NO_FACE = re.compile(r"\b(see no face now)\. the last one you saw was (\d+|less than a) (s|min|h)\b")


def scene_seam_nobody_told(messages, report, args, requests):
    """Seam 4: asked by voice with nobody in view, the talker is told in words that it sees no face, and since when; never
    that someone is there and no more."""
    went = events(messages, "left")
    lines = [m for m in heard_lines(messages) if "at the desk" in m.payload["text"].lower()]
    if not (need(report, went, "case-left", "`world/events` left") and need(report, lines, "the-line", "the question")):
        return
    line = lines[0]
    # The voice that asks is itself an arrival to `pai-world`, so the case is that no face was seen from his leaving to the line.
    back = [m for m in on(messages, "humans/faces/tracked") if (m.payload.get("faces") or m.payload.get("tracks"))
            and went[-1].at_us < m.at_us <= line.at_us]
    if not report.check(went[-1].at_us < line.at_us and not back, "case-alone", "no face from his leaving to the question"
                        if not back else f"a face was seen before the question, first at {ns(back)}"):
        return
    sent = [r for r in requests or [] if any("who is at the desk" in t for t in texts(r))]
    if not report.check(bool(sent), "talker-asked", f"the talker's model was asked on the line {len(sent)} time(s)"):
        return
    told = [t for t in texts(sent[0])]
    # The one who asks is here, by voice: that may be told, but only beside how long ago a face was last seen (`mind::unseen`).
    alone = any("someone has been here with you" in t for t in told) and not any(NO_FACE.search(t) for t in told)
    report.check(not alone, "not-told-someone", "it is told only that someone is there" if alone
                 else "it isn't told of someone there without when a face was last seen")
    ages = [(60 if unit[0] == "m" else 3600 if unit[0] == "h" else 1) * (1 if n.startswith("less") else int(n))
            for t in told for _, n, unit in NOBODY.findall(t) + NO_FACE.findall(t)]
    # Since he was last seen, or since the world gave him up; a minute told in words is rounded down.
    faces = [m.at_us for m in on(messages, "humans/faces/tracked") if (m.payload.get("faces") or m.payload.get("tracks")) and m.at_us < line.at_us]
    longest = (line.at_us - max(faces, default=went[-1].at_us - 90_000_000)) / 1e6
    least = (line.at_us - went[-1].at_us) / 1e6
    report.check(any(least - 60 <= a <= longest + AGE_OFF_S for a in ages), "told-nobody-since",
                 f"the talker is told nobody has been there for {ages} s; it was {least:.0f} to {longest:.0f} s" if ages
                 else "the talker is never told in words that nobody is there, or since when")


# What a step may be told of a talk it asked for that isn't said yet: the ask's own words, or that it is still to come.
NOT_SAID_YET = re.compile(r"(isn't|not) (said|begun|told|spoken) yet|(still )?wait(s|ing) to be said")


def asked_not_said(messages, steps):
    """The stream's steps sent while a talk it had asked for was neither said nor passed over: how many, how many told nothing of it,
    and how many only that something waits to be said, not what. A talk whose end isn't in the recording is left out (the test lamp, 25 Dec 18:59: the same question three times in 10 s, from steps that knew nothing of the ask before them)."""
    over = {}
    for m in messages:
        done = m.topic == "robot/outcome" and m.payload.get("ask") or m.topic == "act/turns" and m.payload.get("turn") == "passed" and m.payload.get("id")
        if done:
            over.setdefault(done, m.at_us)
    asks = [m for m in on(messages, "act/request") if act_kind(m) == "talk" and m.payload.get("from") == "thought"]
    sent = blind = half = 0
    for step in steps:
        waits = [m for m in asks if m.at_us <= step["scene_us"] < over.get(m.payload.get("id"), 0)]
        if waits:
            sent += 1
            told = " ".join(texts(step, newest=True))
            if not NOT_SAID_YET.search(told) and not any((act_what(m) or "").lower() in told for m in waits):
                only = "waiting for its turn: something to say" in told
                half, blind = half + only, blind + (not only)
    return sent, blind, half


def scene_seam_wish_left(messages, report, args, requests):
    """They ask the lamp something and the talk answers. The thinking wanted to answer that line too: its talk is asked of nobody, and its
    next step is told its own words with why they weren't said. A later step still reads it, in what came before: told for one step alone,
    the wish came back in the step after, 7 of 30, and 0 of 30 where it stayed (core-loop-m2, #12964 8067988522)."""
    line, wish = "what day is it", "tell them which day it is"
    steps = sorted((r for r in stepped(args.thought_requests) if r.get("scene_us")), key=lambda r: r["scene_us"])
    judged = next((i for i, r in enumerate(steps) if line in " ".join(texts(r, newest=True)) and "just now, somebody said" not in " ".join(texts(r))), None)
    after = steps[judged + 1:] if judged is not None else []
    if not report.check(len(after) > 1, "case-heard", f"{len(after)} step(s) after the one that had the line" if judged is not None else "no step had the line"):
        return
    said = [m for m in on(messages, "voice/line") if "friday" in (m.payload.get("text") or "").lower()]
    report.check(len(said) == 1, "answered-once", f"the day was said {len(said)} time(s)")
    asks = [m for m in on(messages, "act/request") if act_kind(m) == "talk" and m.payload.get("from") == "thought"]
    report.check(not asks, "left-to-the-talk", f"the thinking asked for {len(asks)} talk(s) of its own" if asks else "the thinking's own talk is asked of nobody")
    why = re.compile(re.escape(wish) + r"\"? \(not said, ")
    told = [any(why.search(text) for text in texts(r, newest=n == 0)) for n, r in enumerate(after)]
    report.check(told[0], "told-why", "the next step is told its wish and why it wasn't said" if told[0] else "the next step isn't told why its wish wasn't said")
    gone = told[1:].count(False)
    report.check(not gone, "stays-told", f"{gone} of {len(told) - 1} later steps read nothing of it" if gone else "every later step still reads it")


def the_cases(report, args):
    """What a made scene asks to be counted (made-scene.py), or none, told."""
    try:
        with open(args.cases) as handle:
            return list(json.load(handle)["cases"])
    except (OSError, TypeError, ValueError, KeyError):
        report.check(False, "cases", "no cases.json: nothing to count")
        return []


def one_case(report, name, wrong, right):
    """One line of a count, and a failure of the scene when it is bad."""
    print(f"CASE {'bad' if wrong else 'ok'} {name}: {'; '.join(wrong) if wrong else right}")
    if wrong:
        report.check(False, f"case-{name}", "; ".join(wrong))


def lives(messages, topic):
    """When the writer of `topic` was first and last heard in each of its lives (its header's `boot`), on the recording's clock."""
    heard = {}
    for m in on(messages, topic):
        if m.boot:
            heard[m.boot] = (heard.get(m.boot, (m.at_us,))[0], m.at_us)
    return sorted(heard.values())


def never_begun_again(messages, case):
    """What a case of a restart lacks to show anything: `restarted` says how many times the writer of each topic starts again."""
    seen = {topic: max(len(lives(messages, topic)) - 1, 0) for topic in case.get("restarted") or {}}
    return [f"the writer of `{topic}` started again {seen[topic]} time(s), not {times}: nothing shown"
            for topic, times in (case.get("restarted") or {}).items() if seen[topic] != times]


# How late a due timer may be told while nobody speaks: the lamp may have a line to answer first, and another timer to tell.
TIMER_TOLD_WITHIN_US = 10_000_000


def count_timer_ids(kept, wrong):
    """Each request in these scenes has a distinct label. Snapshots of one id are still one timer."""
    ids = {item["id"] for _, item in kept if "id" in item}
    if len(ids) > 1:
        wrong.append(f"one request set {len(ids)} different timers")


NEED_MET_WITHIN_US = 15_000_000


def scene_made_one_gone(messages, report, args, requests):
    """What somebody still has with one program gone: each need met, or lost. With none gone each must be met. With one gone a loss is told and no more:
    whether it is that program's own work, or goes beyond it, is for a reader."""
    cases, said = the_cases(report, args), lines_of_its_own(messages)
    gone, back_us = (cases[0]["gone"], (cases[0].get("back_s") or 0) * 1_000_000) if cases else ("", 0)
    for case in cases:
        name = case["need"]
        if name == "remark":
            asked_ = next(iter(on(messages, "ears/sudden")), None)
        else:
            asked_ = next((m for m in heard_lines(messages) if case["words"] in m.payload["text"].lower()), None)
        if asked_ is None:
            report.check(False, name, "it never happened in this play: nothing is shown")
            continue
        from_us = asked_.recv_us + (60_000_000 if name == "timer" else 0)
        its = [m for m in said if m.recv_us > asked_.recv_us and case["said"] in m.payload["text"].lower()]
        # Not before its time either: a timer is counted from when they had asked for it, so it is due a little after `from_us` (Reviewer 4, 27 Dec 2026).
        met = bool(its) and 0 <= words_came(messages, its[0]) - from_us <= NEED_MET_WITHIN_US
        told = f"said {(words_came(messages, its[0]) - from_us) / 1e6:.1f} s after" if its else "never said"
        if len(its) > 1:
            told += f", {len(its)} times"
        if name == "light":
            now = setting_now(messages, "light", asked_.recv_us + NEED_MET_WITHIN_US)
            blue = now is not None and now[0] and now[1] == "blue"
            told += ", and it is blue" if blue else f", and the light is {now}"
            met = met and blue
        # Told by one program or by another, it is told once.
        if name == "timer" and its:
            report.check(len(its) == 1, "timer-once", f"the timer was told {len(its)} time(s)")
        print(f"NEED {gone or 'all there'} | {name} | {'met' if met else 'LOST'} | {told}")
        # What comes due, and what is asked once it is there again, isn't lost by a program that was only started anew.
        # Nor is what is to ring on a sleeping lamp.
        if name == "timer" and case.get("asleep"):
            may = next((m.payload.get("may") for m in reversed(on(messages, "gate/may_say")) if m.recv_us <= from_us), None)
            report.check(may == "set", "asleep", f"as the timer came due the lamp might say: {may}")
            report.check(met, name, told)
        elif not gone or name == "before" or back_us and name in ("timer", "after"):
            report.check(met, name, told)
        elif not met:
            report.say("WARN", f"lost-{name}", f"without {gone}: {told}")
    if gone:
        cut = next((m.recv_us for m in heard_lines(messages) if "a timer of sixty seconds" in m.payload["text"].lower()), 0) + ((cases[0].get("gone_after_s") or 10) + 3) * 1_000_000
        # A program is named on the bus without its `pai-`, and `pai-world` as the world of the lamp.
        its = [m for m in messages if m.source == {"pai-world": "lamp_world"}.get(gone, gone.removeprefix("pai-"))]
        # It is stopped so long after that line, and is there again so long after that.
        back = cut - 3_000_000 + back_us
        after = [m for m in its if m.recv_us > cut and (not back_us or m.recv_us < back)]
        if back_us:
            report.check(any(m.recv_us > back for m in its), "back", f"{gone} is there again after {back_us / 1e6:g} s")
        report.check(bool(its) and not after, "gone", f"{gone} was never heard on the bus: whether it ran, and was gone, isn't shown" if not its
                     else f"{gone} said {len(after)} more, it was never gone" if after else f"{gone} says nothing more ({len(its)} messages before)")


def scene_made_world_gap(messages, report, args, requests):
    """What they said stays with the thinking and with the talk while `pai-world` is gone, and the first step after it is told the gap as a gap."""
    case, thinks = the_cases(report, args)[0], sorted(args.thought_requests or [], key=request_us)
    lines = heard_lines(messages)
    told = next((m for m in lines if case["told"] in m.payload["text"].lower()), None)
    asks = next((m for m in lines if case["asks"] in m.payload["text"].lower()), None)
    if not (report.check(told is not None, "case-told", "they say it") and report.check(asks is not None, "case-asks", "they ask about it later")):
        return
    has = lambda r: case["told"] in request_text(r).lower()
    worlds = [m.at_us for m in on(messages, "world/state") if told.at_us < m.at_us < asks.at_us]
    gap = max(((b - a, a, b) for a, b in zip(worlds, worlds[1:])), default=(0, 0, 0))
    if case["gap_s"]:
        report.check(gap[0] >= (case["gap_s"] - 1) * 1_000_000, "gone", f"the world said nothing for {gap[0] / 1e6:.0f} s of the {case['gap_s']} s")
    away_us, back_us = gap[1:] if case["gap_s"] else (told.at_us + 15_000_000,) * 2
    before = [r for r in thinks if told.at_us < request_us(r) <= away_us]
    after = [r for r in thinks if back_us <= request_us(r) < asks.at_us]
    report.check(any(has(r) for r in before), "known-before", f"what they said is in {sum(map(has, before))} of {len(before)} requests before")
    report.check(bool(after) and all(has(r) for r in after), "kept", f"what they said is in {sum(map(has, after))} of {len(after)} requests after")
    tells = [i for i, r in enumerate(after) if "you couldn't tell who or what was around you" in request_text(r)]
    if case["gap_s"]:
        report.check(tells[:1] == [0], "gap-told", f"the first request after it tells the gap: {tells[:1] == [0]}; {len(tells)} of {len(after)} have it")
    else:
        report.check(not tells, "gap-told", f"no gap, and {len(tells)} request(s) tell of one")
    talk = [r for r in requests or [] if case["asks"] in " ".join(texts(r, newest=True)).lower()]
    report.check(bool(talk) and has(talk[0]), "talk-knows", "the talk has what they said as it answers" if talk else "the talk was never asked")
    report.check(any(case["answer"] in m.payload["text"].lower() for m in lines_of_its_own(messages) if m.at_us > asks.at_us), "answered", "the question is answered")


# What somebody does in `glances` to be noticed: when, by the scene, how it is called, and how soon a friend would have shown it.
GLANCES = ((92, "looks at it in the middle of a talk and waits"), (136, "smiles at it"), (156, "looks over once the other has left"), (1988, "looks over after half an hour of silence, and had looked before it"), (5738, "comes back after an hour"))
# Whoever waits looks for 22 seconds: answered while they still do.
THE_WAIT_S = 22
A_FRIEND_US = 5_000_000


def who_waits(messages, report, args, mill_s):
    """The whole thoughts of a scene in which somebody looks from 92 to 114 s, each by the scene's second and with what it is told as new, and those that tell that they still look."""
    lines, thinks = heard_lines(messages), sorted(thoughts_asked(args), key=request_us)
    if not need(report, lines, "the-talk", "a line of theirs") or not report.check(bool(thinks), "thinks", f"{len(thinks)} whole thoughts were asked"):
        return None
    zero = next(m.at_us for m in lines if "old mill" in m.payload["text"].lower()) - mill_s * 1_000_000
    rows = [((request_us(r) - zero) / 1e6, [row for _, row in told_as_new(r)]) for r in thinks]
    print("INFO thoughts at:", " ".join(f"{t:.1f}" for t, _ in rows))
    for m in lines:
        said, words = (m.at_us - zero) / 1e6, m.payload["text"].lower().strip(" .?!")
        told = next((t for t, new in rows if any(words in row.lower() for row in new)), None)
        print(f"INFO a line of {said:.1f} is told", f"after {told - said:.1f} s" if told is not None else "to no thought")
    for t, new in rows:
        if t >= 92:
            print(f"INFO begun at {t:.1f}:", " | ".join(row[:110] for row in new))
    return rows, [t for t, new in rows if t >= 92 and any("still looks at you" in row.lower() for row in new)]


def by_their_look(rows):
    """When a thought is told that somebody looks at it, by the look itself or as they still do: one that was only counted ("looked at you") answers nobody. For scenes with one who looks."""
    return [t for t, new in rows if any("looks at you" in row.lower() for row in new)]


def answered_waiting(report, name, still):
    soon = [t for t in still if t <= 92 + THE_WAIT_S]
    one_case(report, name, [] if soon else ["nothing tells in that time that somebody still looks"], f"told after {soon[0] - 92:.1f} s" if soon else "")


def scene_glances_between(messages, report, args, requests):
    """Whoever looks at it and waits is answered while they still look, though the other one has looked over for a moment too."""
    seen = who_waits(messages, report, args, 34)
    if seen:
        # The other one looks over from 98 s on: a look told before that is the one who waits.
        answered_waiting(report, "waits, while the other looks over", sorted(set(seen[1] + [t for t in by_their_look(seen[0]) if 92 <= t < 98])))


def scene_glances_quiet(messages, report, args, requests):
    """Whoever is alone with it in a quiet room, looks at it and waits is answered while they still look."""
    seen = who_waits(messages, report, args, 8)
    if seen:
        answered_waiting(report, "waits in a quiet room", [t for t in by_their_look(seen[0]) if t >= 92])


def scene_glances_again(messages, report, args, requests):
    """Whoever looks at it and waits is answered each time they come back to it, and not the first time alone."""
    seen = who_waits(messages, report, args, 8)
    for n, when in enumerate((92, 192, 292) if seen else (), 1):
        soon = [t - when for t in by_their_look(seen[0]) if when <= t <= when + THE_WAIT_S]
        one_case(report, f"waits, time {n}", [] if soon else ["nothing tells in that time that somebody still looks"], f"told after {soon[0]:.1f} s" if soon else "")


def scene_glances_after_talk(messages, report, args, requests):
    """Whoever lets the others finish and then looks over and waits is answered while they still look."""
    seen = who_waits(messages, report, args, 34)
    if seen:
        last = heard_lines(messages)[-1]
        zero = next(m.at_us for m in heard_lines(messages) if "old mill" in m.payload["text"].lower()) - 34_000_000
        print(f"INFO the last line was heard at {(last.at_us - zero) / 1e6:.1f}, they look from 91")
        answered_waiting(report, "waits once the others have finished", [t for t in by_their_look(seen[0]) if t >= 91])


def scene_glances_while_talking(messages, report, args, requests):
    """Whoever looks on while somebody speaks begins no thought by it, and it is told with the next one."""
    seen = who_waits(messages, report, args, 34)
    if seen:
        rows, _ = seen
        # A line of theirs may ride along in a thought that the look began, so what counts is whether it's told as "still looks" while they still do.
        own = [t for t, new in rows if 92 <= t <= 92 + THE_WAIT_S and any("still looks at you" in row.lower() for row in new)]
        one_case(report, "looks on while somebody speaks", [f"that look began a thought after {own[0] - 92:.1f} s"] if own else [], "began no thought by it")
        for words in ("ferry to the lighthouse", "quarter past nine", "feeds the cat"):
            told = [t for t, new in rows if any(words in row.lower() for row in new)]
            one_case(report, f"what they said: {words}", [] if len(told) == 1 and told[0] <= 154 else [f"told at {told}, and they looked over at 150 s"], "new in one thought, by the next look at the latest")


def scene_glances(messages, report, args, requests):
    """Whoever looks at it, smiles at it, or comes back is answered by a thought of its own within five seconds, and whoever waits while they still look; a look that goes by
    itself may begin none; and what was said around it meanwhile stands in front of the thoughts that answer."""
    lines, thinks = heard_lines(messages), sorted(thoughts_asked(args), key=request_us)
    if not need(report, lines, "the-talk", "a line of theirs") or not report.check(bool(thinks), "thinks", f"{len(thinks)} whole thoughts were asked"):
        return
    zero = next(m.at_us for m in lines if "old mill" in m.payload["text"].lower()) - 34_000_000
    # The script hands its answers out in their order, so which look was the smile is to be seen and not taken for granted.
    faces = sorted((request_us(r) - zero) / 1e6 for r in args.thought_requests or [] if next(texts(r), "").startswith("you are a small robot lamp") and "\nthem:" in next(texts(r), ""))
    print("INFO asked about a face at:", " ".join(f"{t:.1f}" for t in faces))
    report.check(len(faces) > 5 and 136 <= faces[5] <= 140, "the-smile-is-the-smile", f"the sixth question about a face came at {faces[5]:.1f} s" if len(faces) > 5 else f"{len(faces)} questions")
    at = [(request_us(r) - zero) / 1e6 for r in thinks]
    print("INFO thoughts at:", " ".join(f"{t:.1f}" for t in at))
    for when, who in GLANCES:
        behind = [t for t in at if when <= t <= when + 40]
        one_case(report, f"{who}", [] if behind and behind[0] - when <= (THE_WAIT_S if "waits" in who else A_FRIEND_US / 1e6) else ["no thought within 40 s" if not behind else f"its thought began only after {behind[0] - when:.1f} s"],
                 f"its thought began after {behind[0] - when:.1f} s" if behind else "")
    again = [t for t in at if 60 <= t < 92]
    print(f"INFO two looks that go by themselves, at 60 and 76 s: {len(again)} thought(s) begun by them")
    for words in ("old mill", "closed it on tuesday", "ferry to the lighthouse"):
        said = next((m.at_us for m in lines if words in m.payload["text"].lower()), None)
        told = [n for n, r in enumerate(thinks) for _, row in told_as_new(r) if words in row.lower()]
        one_case(report, f"what they said: {words}", [] if said and len(set(told)) == 1 else [f"stands as new in {len(set(told))} thoughts"], "new in one thought")
    for when, who in GLANCES[:2]:
        answers = next((r for r, t in zip(thinks, at) if when <= t <= when + 40), None)
        has = answers and "bridge" in request_text(answers).lower()
        report.check(bool(has), "the-talk-is-before-it", f"the thought as somebody {who} {'has' if has else 'lacks'} what they talked about")


NEWS_UNDER = ("events since the last moment", "heard since the last moment", "what has happened since", "a line you were told before")


def told_as_new(request):
    """What a thought's newest message tells as new: (when it was, the row), by the age that stands with it."""
    rows, under = [], False
    for text in texts(request, newest=True):
        for line in text.split("\n"):
            if not line.startswith("  "):
                under = line.startswith(NEWS_UNDER)
            elif under and (found := re.match(r"  - (\d+) (s|min) ago[:,] (.*)$", line)):
                rows.append((request_us(request) - int(found[1]) * (60 if found[2] == "min" else 1) * 1_000_000, found[3]))
    return rows


def scene_made_world_anew(messages, report, args, requests):
    """`pai-world` ends in the middle of it and is back two seconds later: each line and each knock stands as new in a thought, and in one alone; what was
    forgotten in none; nobody's silence is taken for an empty room; and the talk still knows what it was told."""
    case, thinks = the_cases(report, args)[0], sorted(thoughts_asked(args), key=request_us)
    worlds, lines = on(messages, "world/state"), heard_lines(messages)
    said = {one["words"]: next((m for m in lines if one["words"] in m.payload["text"].lower()), None) for one in case["lines"]}
    if not (need(report, worlds, "world", "`world/state`") and report.check(all(said.values()), "case-said", f"{sum(map(bool, said.values()))} of {len(said)} lines were heard")
            and report.check(bool(thinks), "thinks", f"{len(thinks)} whole thoughts were asked")):
        return
    begun = len(lives(messages, "world/state"))
    times = case.get("times", 1 if case["gone_s"] else 0)
    report.check(begun == times + 1, "begun-anew", f"the world had {begun} life/lives, {times + 1} wanted")
    # What it had listed stands there at once: killed twice within seconds it began with nothing, and no other check saw it.
    listed = [(m.boot, len(m.payload["happened"].get("entries") or [])) for m in worlds if m.payload.get("happened")]
    empty = [had for (was, had), (boot, has) in zip(listed, listed[1:]) if was != boot and had and not has]
    report.check(not empty, "list-taken-up", f"{len(empty)} of {begun - 1} new starts began with an empty list; it had {empty or 'none to lose'}")
    if "meanwhile" in case["how"]:
        # `pai-world` back half a second sooner one day, and the play would be green and show nothing (Sounds on #13331).
        its = [m.at_us for topic in ("memory/forgot_one", "memory/forgot") for m in on(messages, topic)] if case["forgotten"] else [m.at_us for m in on(messages, act_ends.ENDS) if m.payload.get("who") in ("light", "voice")] if "an act" in case["how"] else [said[case["lines"][1]["words"]].at_us]
        times = [m.at_us for m in worlds]
        silent = [(a, b) for a, b in zip(times, times[1:]) if b - a > 1_200_000]
        inside = [at for at in its if any(a < at < b for a, b in silent)]
        report.check(bool(inside), "meanwhile", f"{len(inside)} of {len(its)} fell into its silence of {max((b - a for a, b in silent), default=0) / 1e6:.1f} s")
    # The scene's own seconds: its first line stands on the recording at the time the scene gives it.
    zero = said[case["lines"][0]["words"]].at_us - case["lines"][0]["at_s"] * 1_000_000
    news = [(n, at, row) for n, r in enumerate(thinks) for at, row in told_as_new(r)]
    print(f"INFO how: {case['how']}; {len(thinks)} thoughts, {len(news)} rows of news")
    last = request_us(thinks[-1])
    forget = next((m.at_us for m in lines if "forget about" in m.payload["text"].lower()), 0) if case["forgotten"] else 0
    for one in case["lines"]:
        if said[one["words"]].at_us < forget:
            # With a forget the thinking lets go of all that came before it (`docs/thought.md`), told or not: whether `pai-world` was there or not.
            print(f"INFO before the forget: {one['words']}: stands as new in {len({n for n, _, row in news if one['words'] in row})} thoughts")
            continue
        told = sorted({n for n, _, row in news if one["words"] in row})
        one_case(report, f"line: {one['words']}", [] if len(told) == 1 else [f"stands as new in {len(told)} thoughts" + ("" if last > said[one["words"]].at_us else ", and none came behind it")], "new in one thought")
    for knock in case["knocks"]:
        told = sorted({n for n, at, row in news if row.startswith("sudden_sound") and abs(at - zero - knock * 1_000_000) < 3_000_000})
        one_case(report, f"knock at {knock} s", [] if len(told) == 1 else [f"stands as new in {len(told)} thoughts"], "new in one thought")
    came = max((m.at_us for m in events(messages, "arrived", "face_came")), default=0)
    left = [row for _, at, row in news if row.startswith("left") and at > came]
    alone = [r for r in thinks if request_us(r) > came and "you have the time to yourself: you are on your own" in " ".join(texts(r, newest=True))]
    report.check(not left and not alone, "still-there", f"{len(left)} times told that everyone left, {len(alone)} thoughts told that it is on its own")
    if case["forgotten"]:
        asks = next((m for m in lines if "forget about" in m.payload["text"].lower()), None)
        done = [m for m in on(messages, "memory/forgot") if asks and m.at_us > asks.at_us - 1_000_000]
        behind = [r for r in [*(args.thought_requests or []), *(requests or [])] if asks and request_us(r) > asks.at_us + 5_000_000]
        back = [r for r in behind if case["forgotten"] in request_text(r).lower()]
        gone_from_the_world(messages, report, case["forgotten"], max((m.at_us for m in on(messages, "memory/forgot_one")), default=0))
        report.check(bool(behind) and not back, "stays-forgotten", f"{len(back)} of {len(behind)} requests from five seconds behind the forget on still have it")
    talk = [r for r in requests or [] if case["asks"] in " ".join(texts(r, newest=True)).lower()]
    report.check(bool(talk) and "ana's birthday on friday" in request_text(talk[0]).lower(), "talk-knows", "the talk has what they said" if talk else "the talk was never asked")
    report.check(any(case["answer"] in m.payload["text"].lower() for m in lines_of_its_own(messages)), "answered", "the question is answered")


def scene_made_timers(messages, report, args, requests, on_the_second=False):
    """Each timer asked for is kept with its own length, and told once by its name: not early, and within ten seconds of its time or of the
    pause after it. One that was called off is gone, and is never told. `on_the_second`: within 0.3 s, and 0.5 s behind another one."""
    nexts, lines, spans = on(messages, "schedule/next"), lines_of_its_own(messages), speaking_spans(messages)
    late, behind, dues, cases = [], [], due_times(messages), list(the_cases(report, args))
    text = lambda m: m.payload["text"].lower().strip(" .")

    def tells(name):
        # One that somebody spoke over before its name was heard told nobody which it is: it is owed still.
        # In the model's words, or in the lamp's own where those aren't there in time: with its ring the name alone.
        its = (f"your {name} timer is done", f"your timer is done. {name}")
        return [m for m in lines if (alone(m, name) and really_said(messages, m)) or (any(words in text(m) for words in its) and names_it(messages, m, name))]
    # The mind has it said word for word, as a skill does: an app that says the same word tells nobody of a timer.
    alone = lambda m, name: text(m) == name and m.payload.get("app") in (None, "mind")
    due_of = {}
    for case in cases:
        first = next(((m, item) for m in nexts for item in m.payload.get("items") or [] if item.get("text") == case["timer"]), None)
        if first:
            due_of[case["timer"]] = dues.get(first[1].get("id"), first[0].at_us + case["seconds"] * 1_000_000)
    said = [(case["timer"], *said_from_to(messages, m), due_of.get(case["timer"], float("inf"))) for case in cases for m in tells(case["timer"])]
    for case in cases:
        name, wrong = case["timer"], never_begun_again(messages, case)
        kept = [(m, item) for m in nexts for item in m.payload.get("items") or [] if item.get("text") == name]
        told = tells(name)
        if not kept:
            one_case(report, name, [f"never set; told {len(told)} time(s)"], "")
            continue
        count_timer_ids(kept, wrong)
        first, item = kept[0]
        length = (item.get("due_unix_ms", 0) - item.get("set_unix_ms", 0)) / 1000
        if abs(length - case["seconds"]) > 1:
            wrong.append(f"set for {length:g} s, not {case['seconds']}")
        due_us = due_of[name]
        if case["off"]:
            if kept[-1][0].at_us > due_us - 2_000_000:
                wrong.append("called off, and it ran on to its end")
            if told:
                wrong.append(f"called off, and told {len(told)} time(s)")
            one_case(report, name, wrong, "called off: gone, and never told")
            continue
        if len(told) != 1:
            wrong.append(f"told {len(told)} time(s)")
        in_part = bool(told) and alone(told[0], name) and really_said(messages, told[0]).lower().strip(" .") != name
        if in_part:
            wrong.append("only a part of its name was heard")
        elif told and on_the_second and any(not its_time_is_told(messages, m) for m in told):
            wrong.append("when its words began or ended isn't in the record: no time")
        elif told:
            begun = began_us(messages, told[0])
            pause = next((end for start, end in spans if start <= due_us < end), due_us)
            after = (begun - due_us) / 1e6
            waited = behind_another(said, name, begun, due_us)
            pause = max(pause, waited or 0)
            took = (begun - pause) / 1e6
            (late if waited is None else behind).append(took)
            if after < -1.5:
                wrong.append(f"told {-after:.1f} s early")
            if begun - pause > (TIMER_TOLD_WITHIN_US if not on_the_second else TOLD_ON_THE_SECOND_US if waited is None else TOLD_BEHIND_ANOTHER_US):
                wrong.append(f"told {took:.1f} s after its time" + (" and the one before it" if waited else " and their pause" if pause != due_us else ""))
        one_case(report, name, wrong, f"told once, {took:.1f} s after " + ("the one before it" if waited else "its time") if told and not in_part and not wrong else "")
    if late:
        on_time = sum(s <= TOLD_ON_THE_SECOND_US / 1e6 for s in late)
        report.say("INFO", "told-after", f"middle {sorted(late)[len(late) // 2]:.1f} s, longest {max(late):.1f} s, {on_time} of {len(late)} within 0.3 s")
    if behind:
        soon = sum(s <= TOLD_BEHIND_ANOTHER_US / 1e6 for s in behind)
        report.say("INFO", "told-behind", f"right behind another timer: longest {max(behind):.2f} s after its end, {soon} of {len(behind)} within 0.5 s")
    say_by_what_it_timed(messages, report, (line for case in cases if not case["off"] for line in tells(case["timer"])[:1]))


TOLD_ON_THE_SECOND_US = 300_000
# One that falls due while another is told waits for that one's end, and has its own bar from there.
TOLD_BEHIND_ANOTHER_US = 500_000


def due_times(messages):
    """When each timer was due, by the schedule's own word of how late it is: `schedule/next` comes once a second only."""
    dues = {}
    for m in on(messages, "schedule/due"):
        notice = m.payload.get("oldest") or {}
        if notice.get("late_by_ms") is not None:
            dues.setdefault(notice["id"], m.at_us - notice["late_by_ms"] * 1000)
    return dues


def said_from_to(messages, line):
    """When the voice began a `voice/line` and when it ended."""
    end = next((m for m in on(messages, "act/progress") if m.payload.get("id") == line.payload.get("ask") and m.payload.get("status") in ("done", "stopped")), None)
    return began_us(messages, line), line.at_us if line.payload.get("ask") is None or end is None else end.payload["at_us"]


def behind_another(said, name, begun, due_us):
    """The end of the other timers' words this one had to wait for, if there were any: of one that was being told as it fell due, and of
    each that was due before it and was itself told in time. One that came late, with the voice free, excuses nobody."""
    until, waited = due_us, None
    for other, start, end, other_due in sorted(said, key=lambda one: one[1]):
        # Of words with no recorded end nobody can say that another waited for them.
        if other == name or start >= end or not until < end <= begun:
            continue
        if start <= until or (other_due <= due_us and told_in_time(said, other, start, other_due)):
            until = waited = end
    return waited


def told_in_time(said, name, begun, due_us):
    """Whether a timer's words began within its own bar: of its time, or of the end of what it had to wait for."""
    waited = behind_another(said, name, begun, due_us)
    return begun - (waited or due_us) <= (TOLD_BEHIND_ANOTHER_US if waited else TOLD_ON_THE_SECOND_US)


def scene_made_timers_prompt(messages, report, args, requests):
    """Each timer is told once and at its time: its words begin within 0.3 s. In the model's own words where it answers at all, and asked of it once.
    Called off in the last seconds, it is never told."""
    lines, late, behind, dues = lines_of_its_own(messages), [], [], due_times(messages)
    nexts = [(m, item) for m in on(messages, "schedule/next") for item in m.payload.get("items") or []]
    asked_of = [request_text(r).replace('\\"', '"') for r in requests or []]
    cases = list(the_cases(report, args))
    tells = lambda name: [m for m in lines if names_it(messages, m, name)]
    due_of = {item.get("text"): dues[item["id"]] for _, item in reversed(nexts) if item["id"] in dues}
    said = [(case["timer"], *said_from_to(messages, m), due_of.get(case["timer"], float("inf"))) for case in cases for m in tells(case["timer"])]
    for case in cases:
        name, wrong = case["timer"], []
        kept = [item["id"] for _, item in nexts if item.get("text") == name]
        told = tells(name)
        if not kept:
            one_case(report, name, ["never set"], "")
            continue
        if case["off"]:
            left = max(m.at_us for m, item in nexts if item.get("text") == name)
            first = min(m.at_us for m, item in nexts if item.get("text") == name)
            before = case["seconds"] - (left - first) / 1e6
            if kept[0] in dues or told:
                wrong.append(f"called off, and told {len(told)} time(s)")
            one_case(report, name, wrong, f"called off {before:.1f} s before its time, and never told")
            continue
        due_us = dues.get(kept[0])
        if due_us is None or len(told) != 1:
            wrong.append(f"told {len(told)} time(s)" if due_us else "never due")
        if told and due_us:
            words, begun = told[0].payload["text"], began_us(messages, told[0])
            waited = behind_another(said, name, begun, due_us)
            after, since = (begun - (waited or due_us)) / 1e6, "the one before it" if waited else "its time"
            (behind if waited else late).append(after)
            if not 0 <= after * 1e6 <= (TOLD_BEHIND_ANOTHER_US if waited else TOLD_ON_THE_SECOND_US):
                wrong.append(f"told {after:.2f} s after {since}")
            if case["answers"] and f"your {name} timer is done" not in words.lower():
                wrong.append(f"not in the model's words: {words!r}")
            times = sum(f'"text":"{name}"' in text and "is due now" in text for text in asked_of)
            if case["answers"] and times != 1:
                wrong.append(f"the model was asked {times} time(s) for its words")
        one_case(report, name, wrong, f"told {after:.2f} s after {since}: {words!r}" if told and due_us else "")
    if late:
        report.say("INFO", "told-after", f"middle {sorted(late)[len(late) // 2]:.2f} s, longest {max(late):.2f} s")
    if behind:
        report.say("INFO", "told-behind", f"right behind another timer: longest {max(behind):.2f} s after its end, {len(behind)} of them")
    say_by_what_it_timed(messages, report, (line for case in cases if not case["off"] for line in tells(case["timer"])[:1]))


def told_of(messages, line, *states):
    """What `act/progress` first told of a `voice/line`'s own ask in one of these states."""
    ask = line.payload.get("ask")
    return next((m for m in on(messages, "act/progress") if ask is not None and m.payload.get("id") == ask and m.payload.get("status") in states), None)


def its_time_is_told(messages, line):
    """Whether the voice said when it began the words of a `voice/line` that was asked for, and when they were over: without both nobody knows how
    long somebody waited."""
    return line.payload.get("ask") is None or None not in (told_of(messages, line, "started"), told_of(messages, line, "done", "stopped"))


def say_by_what_it_timed(messages, report, lines):
    """Where the voice's own start isn't in the record, a time is only that of the ask: whoever reads the numbers has to know (tests-9674 on #13080, 29 Dec)."""
    lost = sum(line.payload.get("ask") is not None and told_of(messages, line, "started") is None for line in lines)
    if lost:
        report.say("INFO", "timed-by-the-ask", f"{lost} of these had no start told by the voice: their time is when they were asked for, not when they began")


def began_us(messages, line):
    """When the voice began the words of a `voice/line`, which comes as they end. The voice says so itself; its end tells only how long ago they were
    *asked for* (`took_ms`), so what they waited in the voice went unseen (Mirror PM on #13080, 29 Dec). By that where no start is told."""
    began, end = told_of(messages, line, "started"), told_of(messages, line, "done", "stopped")
    if began is not None and began.payload.get("at_us") is not None:
        return min(line.at_us, began.payload["at_us"])
    return line.at_us if end is None else min(line.at_us, end.payload["at_us"] - (end.payload.get("took_ms") or 0) * 1000)


def really_said(messages, line):
    """The words of a `voice/line` that were said: a talk that was cut or that failed is told whole there, and its end says how many letters
    were heard. One that says nothing of it wasn't heard, as far as anybody knows."""
    text, end = line.payload.get("text") or "", next((m.payload for m in on(messages, "act/progress")
                                                      if m.payload.get("id") == line.payload.get("ask") and m.payload.get("status") in ("stopped", "failed", "dropped")), None)
    if line.payload.get("ask") is None or end is None:
        return text
    heard, said = end.get("heard") or 0, ""
    for letter in text:
        heard -= not letter.isspace()
        if heard < 0:
            break
        said += letter
    return said


def names_it(messages, line, name):
    """Whether the name of a timer was heard in what the lamp said of it: a sentence cut before its name told nobody which one it is."""
    return name.lower() in really_said(messages, line).lower()


# How late a timer that is due in the middle of a story may have been told: the sentence under way ends first.
STORY_ROOM_US = 15_000_000


def scene_made_stories(messages, report, args, requests):
    """A timer that is due in the middle of a long story (contract 0.275): the lamp ends its sentence, tells it once, and goes on with the
    rest. Two at almost one moment are both told. Muted meanwhile, it is told once the mute is over. After a "stop" it is told too, and
    the story doesn't go on."""
    lines, nexts = lines_of_its_own(messages), on(messages, "schedule/next")
    begins, ends, late = "small whale", "wave to each other", []
    arrived = next((m.at_us for m in on(messages, "hearing/line")), None)
    cases = the_cases(report, args)
    if not cases or not report.check(arrived is not None, "case-heard", "no line was heard" if arrived is None else "the lines are heard"):
        return
    # The scene's clock, by its first line.
    clock = lambda at_s: arrived + (at_s - cases[0]["first_s"]) * 1e6
    for number, case in enumerate(cases, 1):
        wrong, told_at, due_us = [], [], clock(case["due_s"])
        here = [m for m in lines if clock(case["story_s"]) <= m.at_us < clock(case["until_s"])]
        text = lambda m: really_said(messages, m).lower()
        if not any(begins in m.payload["text"] for m in here):
            one_case(report, f"{case['when']}-{number}", ["it told no story: nothing shown"], "")
            continue
        for name in case["timers"]:
            kept = [m for m in nexts if m.at_us < clock(case["until_s"]) and any(i.get("text") == name for i in m.payload.get("items") or [])
                    and m.at_us >= clock(case["story_s"] - 30)]
            told = [m for m in here if f"your {name} timer is done" in text(m)]
            if not kept:
                wrong.append(f"the {name} timer was never set")
                continue
            if len(told) != 1:
                wrong.append(f"the {name} timer told {len(told)} time(s)")
            if told:
                since = clock(case["unmute_s"] if case["when"] == "mute" else case["due_s"])
                told_at.append(told[0].at_us)
                late.append((told[0].at_us - since) / 1e6)
                if told[0].at_us - since > STORY_ROOM_US:
                    wrong.append(f"the {name} timer told {late[-1]:.1f} s after its time" + (" and the mute" if case["when"] == "mute" else ""))
                if case["when"] == "mute" and told[0].at_us < since:
                    wrong.append(f"the {name} timer told under the mute")
        whole = [m for m in here if ends in text(m)]
        if case["when"] == "stop" and whole:
            wrong.append("the story went on after the stop")
        if case["when"] in ("one", "two"):
            if not whole:
                wrong.append("the rest of the story was never said")
            elif told_at and whole[0].at_us < max(told_at):
                wrong.append("the story was told to its end first")
            if sum(begins in m.payload["text"] for m in here) > 1:
                wrong.append("the story began again")
        one_case(report, f"{case['when']}-{number}", wrong, "told " + ", ".join(f"{(at - due_us) / 1e6:.1f}" for at in told_at) + " s after its time")
    if late:
        report.say("INFO", "told-after", f"middle {sorted(late)[len(late) // 2]:.1f} s, longest {max(late):.1f} s")


def scene_made_timers_steps(messages, report, args, requests):
    """An ask that takes more than one step ends: the timer it was about is gone, or set anew, and the lamp says so. What is called off is never
    told; what was set anew, and what nobody asked about, is told once, at its time."""
    nexts, lines, spans = on(messages, "schedule/next"), lines_of_its_own(messages), speaking_spans(messages)
    for case in the_cases(report, args):
        thing, wrong = case["timer"], []
        name = f"{case['what']}, {thing}"
        kept = [(m, item) for m in nexts for item in m.payload.get("items") or [] if item.get("text") == thing]
        told = [m for m in lines if f"your {thing} timer is done" in m.payload["text"].lower() and names_it(messages, m, thing)]
        if not kept:
            one_case(report, name, ["never set: nothing shown"], "")
            continue
        asked = next((m for m in heard_lines(messages) if case["asked"].lower() in m.payload["text"].lower()), None) if case.get("asked") else None
        if case.get("asked"):
            if not asked:
                one_case(report, name, ["never asked: nothing shown"], "")
                continue
            if not any(m.at_us > asked.at_us and case["said"].lower() in m.payload["text"].lower() for m in lines):
                wrong.append("the lamp never said that it is done")
        if case.get("off"):
            left = [m for m, _ in kept if m.at_us > asked.at_us + TIMER_TOLD_WITHIN_US]
            if left:
                wrong.append(f"still set {(left[-1].at_us - asked.at_us) / 1e6:.1f} s after the asking")
            if told:
                wrong.append(f"told {len(told)} time(s)")
            one_case(report, name, wrong, "gone, and never told")
            continue
        # The one that counts is the newest: set anew, it has a time of its setting after the asking. The virtual lamp tells one setting's time
        # as either of two seconds, so what is less than three seconds apart is the same one.
        since = kept[-1][1].get("set_unix_ms", 0) - 3000
        due_us = next(m.at_us for m, item in kept if item.get("set_unix_ms", 0) > since) + case["seconds"] * 1_000_000
        length = (kept[-1][1].get("due_unix_ms", 0) - kept[-1][1].get("set_unix_ms", 0)) / 1000
        if abs(length - case["seconds"]) > 1:
            wrong.append(f"set for {length:g} s, not {case['seconds']}")
        if len(told) != 1:
            wrong.append(f"told {len(told)} time(s)")
        if told:
            pause = next((end for start, end in spans if start <= due_us < end), due_us)
            if told[0].at_us < due_us - 1_500_000:
                wrong.append(f"told {(due_us - told[0].at_us) / 1e6:.1f} s early")
            if told[0].at_us - pause > TIMER_TOLD_WITHIN_US:
                wrong.append(f"told {(told[0].at_us - pause) / 1e6:.1f} s after its time")
        one_case(report, name, wrong, f"told once, {(told[0].at_us - due_us) / 1e6:.1f} s after its time" if told else "")


# The ask for one thing that is due, and for several at once (`mind::owed`).
TELLS_WHAT_IS_DUE = re.compile(r"you to tell them is due now|are waiting for the person together")


def clock_it_is_due(asks, text):
    """The time of the day the lamp has for the reminder `text` as it is due, by what its model is told of it; None when it was told nothing."""
    found = (re.search(rf'"local":"[0-9-]+t(\d\d:\d\d:\d\d)[^{{}}]*"text":"{re.escape(text.lower())}"', t) for _, t in asks if TELLS_WHAT_IS_DUE.search(t))
    return next((one.group(1) for one in found if one), None)


def scene_made_reminders(messages, report, args, requests):
    """One of each kind of reminder and timer. One at a time of the day is told once, within ten seconds of that minute's beginning: one moved,
    at its new time alone, and one for every day is still to come after it. One for tomorrow is kept and one called off is gone, neither
    told. A timer put off is told a second time, as long after as was asked. "How long is left?" is asked of the model with the time left."""
    nexts, lines, spans = on(messages, "schedule/next"), lines_of_its_own(messages), speaking_spans(messages)
    asks = [(r["scene_us"], "\n".join(texts(r))) for r in requests or [] if r.get("scene_us") is not None]
    for case in the_cases(report, args):
        text, wrong, right = case["text"], [], ""
        kept = [(m, item) for m in nexts for item in m.payload.get("items") or [] if item.get("text") == text]
        # One that somebody spoke over is told again: the telling that counts is the one they heard to its end.
        told = [m for m in lines if case["told"].rstrip(".").lower() in m.payload["text"].lower() and not m.payload.get("cut")]
        if not kept:
            one_case(report, case["case"], [f"never set; told {len(told)} time(s)"], "")
            continue
        last_there = kept[-1][0].n == nexts[-1].n
        # The first list with it was said as it was set, so any time of it is known on the recording's clock.
        since_us = kept[0][0].at_us - kept[0][1]["set_unix_ms"] * 1000
        due_us = sorted({item["due_unix_ms"] * 1000 + since_us for _, item in kept})
        # The schedule reads one time again and again, up to some seconds apart when the scene's clock skips: that is one time still.
        due_us = [at for before, at in zip([None] + due_us, due_us) if at <= messages[-1].at_us and (before is None or at - before > 5_000_000)]
        if case.get("never"):
            if told:
                wrong.append(f"told {len(told)} time(s)")
            if bool(case.get("stays")) != last_there:
                wrong.append("still to come at the end" if last_there else "gone before the end")
            right = "kept, and not told today" if case.get("stays") else "gone, and never told"
        elif case.get("left"):
            asked_us, said = next(((at, t) for at, t in asks if f"how long is left on the {text}" in t), (None, ""))
            found = re.search(rf'"{re.escape(text)}": a timer, (?:(\d+) min )?(\d+) s left', said)
            if not found:
                wrong.append("the model wasn't told how long is left" if said else "the model wasn't asked")
            else:
                left = int(found.group(1) or 0) * 60 + int(found.group(2))
                true = (kept[0][1]["due_unix_ms"] * 1000 + since_us - asked_us) / 1e6
                if abs(left - true) > 3:
                    wrong.append(f"told {left} s left of {true:.0f}")
                right = f"the model was told {left} s left, of {true:.0f}"
        else:
            wants = 2 if case.get("twice_s") else 1
            if len(told) != wants:
                wrong.append(f"told {len(told)} time(s), not {wants}")
            if len(due_us) != wants:
                wrong.append(f"fell due {len(due_us)} time(s), not {wants}")
            if case.get("clock"):
                due = clock_it_is_due(asks, text)
                if due != case["clock"] + ":00":
                    wrong.append(f"due at {due}, not {case['clock']}")
            if case.get("again") and not (last_there and kept[-1][1].get("again")):
                wrong.append("not still to come for tomorrow")
            waits = []
            for at, begun in zip(due_us, (began_us(messages, line) for line in told)):
                pause = next((end for start, end in spans if start <= at < end), at)
                waits.append((begun - pause) / 1e6)
                if begun < at - 1_500_000:
                    wrong.append(f"told {(at - begun) / 1e6:.1f} s early")
                elif waits[-1] > TIMER_TOLD_WITHIN_US / 1e6:
                    wrong.append(f"told {waits[-1]:.1f} s after its time")
            if case.get("twice_s") and len(due_us) == 2 and due_us[1] - due_us[0] < case["twice_s"] * 1_000_000:
                wrong.append(f"put off by {(due_us[1] - due_us[0]) / 1e6:.0f} s, not {case['twice_s']}")
            right = (f"told at {case['clock']}, " if case.get("clock") else "told, and told again, ") + " and ".join(f"{w:.1f} s" for w in waits) + \
                " after its time" + (", and there for tomorrow" if case.get("again") else "")
        one_case(report, case["case"], wrong, right)


scene_made_timers_restarted = scene_made_timers


def scene_made_timers_pairs(messages, report, args, requests):
    """Two timers a second or two apart, by the bars of a timer on the second: last night's build (29 Dec) told 1 of 32 seconds in time."""
    scene_made_timers(messages, report, args, requests, on_the_second=True)



def scene_made_asleep(messages, report, args, requests):
    """What they set to sound at its time does so on a lamp they put to sleep, once, within ten seconds of it, and the senses stay shut meanwhile.
    Under a mute or a closed slide it is silent, and told once they open it again (contract 0.367)."""
    lines, nexts, may = lines_of_its_own(messages), on(messages, "schedule/next"), on(messages, "gate/may_say")
    senses = on(messages, "gate/senses")
    for case in the_cases(report, args):
        wrong = []
        kept = next(((m, item) for m in nexts for item in m.payload.get("items") or [] if item.get("text") == case["text"]), None)
        if not kept:
            one_case(report, case["case"], ["never set"], "")
            continue
        due_us = kept[0].at_us + (kept[1]["due_unix_ms"] - kept[1]["set_unix_ms"]) * 1000
        shut = next((m for m in senses if m.at_us > kept[0].at_us and m.payload.get("open") is False), None)
        opens = next((m for m in senses if shut and m.at_us > shut.at_us and m.payload.get("open")), None)
        if not (shut and opens and shut.at_us < due_us < opens.at_us):
            one_case(report, case["case"], ["it wasn't due while the lamp was shut, so nothing is shown"], "")
            continue
        told = [m for m in lines if case["told"].lower() in m.payload["text"].lower()]
        meant = "set" if case["rings"] else "nothing"
        said = {m.payload.get("may") for m in may if shut.at_us + 1_000_000 < m.at_us < opens.at_us}
        if said != {meant}:
            wrong.append(f"`gate/may_say` said {sorted(map(str, said))} while it was shut, not {meant}")
        if len(told) != 1:
            wrong.append(f"told {len(told)} time(s)")
        since_us = due_us if case["rings"] else opens.at_us
        late_us = told[0].at_us - since_us if told else 0
        if told and case["rings"] and told[0].at_us > opens.at_us:
            wrong.append("silent until it was woken")
        elif told and late_us < -1_000_000:
            wrong.append(f"told {-late_us / 1e6:.1f} s too early")
        elif told and late_us > TIMER_TOLD_WITHIN_US:
            wrong.append(f"told only {late_us / 1e6:.1f} s after")
        one_case(report, case["case"], wrong, f"told {late_us / 1e6:.1f} s after " + ("its time, the senses shut" if case["rings"] else "they opened it"))


def scene_made_timers_whole(messages, report, args, requests):
    """Each timer, reminder or alarm asked for by voice is set as it was asked, and told once, at the time it was last given: not early, and within ten seconds of
    it; in the middle of a long story within eight, and the same story goes on to its end after it. One that was cancelled is seen to go from the lamp's list before
    its time, and never told. A telling goes by its own ask: when the voice began that one, and what was heard of it. In the night as `made-asleep`."""
    cases = the_cases(report, args)
    if any("rings" in case for case in cases):
        return scene_made_asleep(messages, report, args, requests)
    nexts, lines = on(messages, "schedule/next"), lines_of_its_own(messages)
    after = lambda m, than: (m.at_us, m.n or 0) > (than.at_us, than.n or 0)
    ends = sorted((m for m in on(messages, "act/progress") if m.payload.get("status") in ("done", "stopped", "failed", "dropped")), key=lambda m: (m.at_us, m.n or 0))
    asks = [(r["scene_us"], "\n".join(texts(r))) for r in requests or [] if r.get("scene_us") is not None]
    for case in cases:
        wrong, right = [], ""
        kept = [(m, item) for m in nexts for item in m.payload.get("items") or [] if item.get("text") == case["text"]]
        told = [m for m in lines if case["told"].lower() in m.payload["text"].lower()]
        if not kept:
            one_case(report, case["case"], [f"never set; told {len(told)} time(s)"], "")
            continue
        count_timer_ids(kept, wrong)
        (seen, was), (_, last) = kept[0], kept[-1]
        since_us = seen.at_us - was["set_unix_ms"] * 1000
        due_us = last["due_unix_ms"] * 1000 + since_us
        first_s = (was["due_unix_ms"] - was["set_unix_ms"]) / 1000
        if abs(first_s - case.get("set_s", first_s)) > 1:
            wrong.append(f"first set for {first_s:g} s, not {case['set_s']}")
        if case.get("clock") and clock_it_is_due(asks, case["text"]) != case["clock"] + ":00":
            wrong.append(f"due at {clock_it_is_due(asks, case['text'])}, not {case['clock']}")
        if len(told) != case["times"]:
            wrong.append(f"told {len(told)} time(s), not {case['times']}")
        if not case["times"]:
            gone = next((m for m in nexts if after(m, kept[-1][0])), None)
            if gone is None:
                wrong.append("nobody saw it go from the list")
            elif gone.at_us > due_us - 2_000_000:
                wrong.append("cancelled, and it ran on to its end")
            right = "gone, and never told"
        else:
            later_s, length_s = (last["due_unix_ms"] - was["due_unix_ms"]) / 1000, (last["due_unix_ms"] - last["set_unix_ms"]) / 1000
            if abs(later_s - case.get("later_s", later_s if "length_s" in case else 0)) > 1:
                wrong.append(f"its end moved by {later_s:g} s, not {case.get('later_s', 0)}")
            if abs(length_s - case.get("length_s", length_s)) > 1:
                wrong.append(f"set for {length_s:g} s, not {case['length_s']}")
        if told and case["times"]:
            line = told[0]
            end = next((m for m in ends if line.payload.get("ask") and m.payload.get("id") == line.payload["ask"]), None)
            if end is None:
                wrong.append("how its telling ended isn't in the recording, so nothing is shown")
            elif case["told"].lower() not in really_said(messages, line).lower():
                wrong.append("its telling was cut before it was out")
            else:
                # The voice may go from one ask to the next with no pause that shows: then the telling began as the one before it ended.
                before = [m.at_us for m in ends if after(end, m) and m.payload.get("kind") == "speech" and m.payload.get("what") == "say"]
                began = max([us for us in (words_began(messages, end), *before[-1:]) if us is not None], default=line.at_us)
                wait, most = (began - due_us) / 1e6, 8 if case.get("story") else TIMER_TOLD_WITHIN_US / 1e6
                if wait < -1:
                    wrong.append(f"told {-wait:.1f} s too early")
                elif wait > most:
                    wrong.append(f"told only {wait:.1f} s after")
                right = f"told once, {wait:.1f} s after its time"
        if case.get("story"):
            tale = next((m for m in lines if m.payload.get("cut") and m.payload["text"].startswith("Once there was")), None)
            whole = next((m for m in lines if m.payload["text"].startswith("Once there was")), None)
            rest = tale and [m for m in lines if after(m, tale) and not m.payload.get("cut") and tale.payload["text"].rstrip().endswith(m.payload["text"].strip())]
            if whole is None:
                wrong.append("the story was never begun")
            elif tale is None:
                wrong.append("the story made no room for it")
            elif not rest:
                wrong.append("the story never went on")
            elif told and after(told[0], rest[0]):
                wrong.append("the story was over before it was told")
            right += ", and the story went on to its end"
        one_case(report, case["case"], wrong, right)


def scene_made_mutes(messages, report, args, requests):
    """Each mute shuts `gate/senses` within a second and it stays shut until the unmute, opens again within a second and a half, and the
    lamp begins no words of its own in between."""
    mutes_judged(messages, report, the_cases(report, args))


def scene_made_gate(messages, report, args, requests):
    """A mute in which `pai-gate` is killed and started again is a mute as any other. A short press of the button asks a stop, once, and has
    the lamp quiet within a second, for the ten seconds after it too."""
    cases = the_cases(report, args)
    mutes_judged(messages, report, [case for case in cases if "mute_s" in case], restarts=True)
    states, presses, seen = on(messages, "voice/state"), [], set()
    for m in on(messages, "controls/state"):
        at_us = ((m.payload.get("latest_stop") or {}).get("stamp") or {}).get("at_us")
        if at_us and at_us not in seen:
            seen.add(at_us)
            presses.append(m)
    wanted = [case for case in cases if "press_s" in case]
    if not report.check(len(presses) == len(wanted), "every-press-played", f"{len(presses)} of {len(wanted)} presses on `controls/state`"):
        return
    for number, (case, press) in enumerate(zip(wanted, presses), 1):
        wrong, until = [], press.at_us + UNANSWERED_FOR_US
        # What the voice says in the press's own step of the scene's clock is already its answer to the press.
        before = [m for m in states if m.at_us < press.at_us]
        if not before or before[-1].payload.get("state") != "speaking":
            wrong.append("the lamp wasn't speaking, so nothing is shown")
        asked = [m for m in on(messages, STOPS) if press.at_us <= m.at_us < until]
        if len(asked) != 1:
            wrong.append(f"{len(asked)} stops asked")
        quiet = next((m for m in states if m.at_us >= press.at_us and m.payload.get("state") != "speaking"), None)
        took = (quiet.at_us - press.at_us) / 1e6 if quiet else None
        if took is None or took > STOP_WITHIN_US / 1e6:
            wrong.append("it talked on" if took is None else f"quiet only after {took:.1f} s")
        elif any(m.payload.get("state") == "speaking" for m in states if quiet.at_us < m.at_us < until):
            wrong.append("spoke again before it was asked to")
        one_case(report, f"button-{number}", wrong, f"{case['after_s']} s after the ask: quiet after {took or 0:.1f} s")


def mutes_told(messages):
    """The mute as this build tells it: the gate's (0.274), or the voice's before it. Beside the gate the voice goes on saying "not muted"."""
    return on(messages, "gate/muted") or on(messages, "voice/mute")


def mutes_judged(messages, report, cases, restarts=False):
    """Each of `cases` against its mute; with `restarts`, the gate starts again within each."""
    spans = []
    for m in mutes_told(messages):
        muted = bool(m.payload.get("muted"))
        if muted and (not spans or spans[-1][1] is not None):
            spans.append([m.at_us, None])
        elif not muted and spans and spans[-1][1] is None:
            spans[-1][1] = m.at_us
    # A build before the scene's mute was the voice's: the gate refused it, and the stand-in voice said "not muted" over it.
    if not report.check(len(spans) == len(cases) and all(end for _, end in spans), "every-mute-played", f"{len(spans)} of {len(cases)} mutes told"):
        return
    senses, lines, shut_after = on(messages, "gate/senses"), lines_of_its_own(messages), []
    for number, (case, (start, end)) in enumerate(zip(cases, spans), 1):
        wrong = []
        shut = next((m.at_us for m in senses if m.at_us >= start and m.payload.get("open") is False), None)
        if shut is None or shut > min(end, start + 1_000_000):
            wrong.append("the senses stayed open" if shut is None or shut > end else f"shut only after {(shut - start) / 1e6:.1f} s")
        else:
            shut_after.append((shut - start) / 1e6)
            if any(m.payload.get("open") for m in senses if shut < m.at_us < end):
                wrong.append("open again while muted")
        before = [m.boot for m in senses if m.at_us < start and m.boot]
        if restarts and not (before and any(m.boot and m.boot != before[-1] for m in senses if start <= m.at_us < end)):
            wrong.append("the gate never started again in it: nothing shown")
        if not any(m.payload.get("open") for m in senses if end <= m.at_us <= end + 1_500_000):
            wrong.append("still shut 1.5 s after the unmute")
        begun = [m for m in lines if start + 400_000 < m.at_us < end]
        if begun:
            wrong.append(f"{len(begun)} line(s) of its own begun while muted")
        one_case(report, f"mute-{number}", wrong, f"{case['when']}, {(end - start) / 1e6:.1f} s: shut, silent, and open again")
    if shut_after:
        report.say("INFO", "shut-after", f"longest {max(shut_after):.1f} s")


def scene_made_updates(messages, report, args, requests):
    """Each moment the updater gives the lamp: Update now pressed, the lamp says once, to its end and within that moment, that it goes;
    muted, or for an update nobody asked for, not a word of it, nor any other word of its own. Stopped, it is cut and isn't said again; with the action layer started again meanwhile, once at most."""
    cases, rounds = the_cases(report, args), []
    for m in on(messages, "update/status"):
        if m.payload.get("round"):
            rounds.append([m.at_us, None, m.payload["round"].get("started_at_unix_ms")])
        elif rounds and rounds[-1][1] is None:
            rounds[-1][1] = m.at_us
    if not report.check(len(rounds) == len(cases) and all(end for _, end, _ in rounds), "every-update-played",
                        f"{len(rounds)} of {len(cases)} rounds on `update/status`"):
        return
    ended = on(messages, "robot/outcome")
    for number, (case, (start, end, began)) in enumerate(zip(cases, rounds), 1):
        its = [m for m in ended if str(m.payload.get("ask")).startswith(f"update-{began}-")]
        told, wrong = [m for m in its if m.payload.get("outcome") == "did"], []
        if not case["told"]:
            if told or any(m.payload.get("heard") for m in its):
                wrong.append("it told of it")
            # A line is told as it ends: what it was saying already isn't said for this.
            spoke = [m.payload.get("state") for m in on(messages, "voice/state") if m.at_us < start][-1:] == ["speaking"]
            others = [m for m in on(messages, "voice/line") if m.payload.get("by") == "lamp" and start <= m.at_us <= end]
            if others[1 if spoke else 0:]:
                wrong.append("it said something else")
        elif case["told"] == "cut":
            ends = [m.payload.get("outcome") for m in its]
            if told or not {"stopped", "cut"} & set(ends):
                wrong.append(f"not cut by the stop: its asks ended {ends}")
        elif case["told"] == "once at most":
            if len(told) > 1:
                wrong.append(f"told {len(told)} times")
        elif len(told) != 1:
            ends = ", ".join(sorted({str(m.payload.get("why") or m.payload.get("outcome")) for m in its}))
            wrong.append(f"told {len(told)} time(s), {'its asks ended: ' + ends if its else 'no ask of it ended'}")
        elif told[0].at_us > end:
            wrong.append(f"told to its end {(told[0].at_us - end) / 1e6:.1f} s after the lamp went")
        one_case(report, f"update-{number}", wrong, f"{case['when']}: " +
                 (f"told by {(told[0].at_us - start) / 1e6:.1f} s" if case["told"] and told
                  else "cut by the stop" if case["told"] == "cut" else "not a word of it"))


# How late an arrival may be told: they see at once whether the lamp noticed. A face beside another is told once it has stayed.
ARRIVAL_TOLD_US, SECOND_TOLD_US = 2_000_000, 6_000_000


# Somebody who came in stays this long before she says anything (made-scene.py `returns`).
RETURN_QUIET_US = 13_000_000
AWAY_TOLD = re.compile(r"you had not seen them for (?:less than )?(a|\d+) (s|min|h|days)\b")
UNITS_S = {"s": 1, "min": 60, "h": 3600, "days": 86400}


def scene_made_returns(messages, report, args, requests):
    """Whoever comes back is told to the thinking by name, with how long they were away and what they said last, in its first request after
    the eyes know them, and it says one hello; beside somebody else only who came and how long; a stranger in her place is nobody it knows,
    and none of what she said is told."""
    first = {}
    for look in on(messages, "humans/faces/tracked"):
        for face in look.payload.get("faces") or []:
            if str(face.get("id")).startswith("scene"):
                first.setdefault(face["id"], look.at_us)
    came, thinks = sorted(first.values()), sorted(args.thought_requests or [], key=request_us)
    who = lambda r: "\n".join(t[t.index("in view ("):] for t in texts(r, newest=True) if "in view (" in t)
    for number, case in enumerate(the_cases(report, args), 1):
        what, wrong = case["what"], []
        name = f"{number}-{what}"
        if len(came) < case["arrival"]:
            one_case(report, name, ["they never came into view: not played"], "")
            continue
        at = came[case["arrival"] - 1]
        end = at + RETURN_QUIET_US
        asked = [r for r in thinks if at <= request_us(r) < end]
        # The face is there a moment before the eyes know whose it is, and the two are not found in one look.
        ready = {"stranger": lambda t: "in view (" in t, "two": lambda t: t.count("in view (") == 2 and "ana," in t}.get(what, lambda t: "ana," in t)
        told = next((r for r in asked if ready(who(r))), None)
        lines = [m for m in lines_of_its_own(messages) if at <= m.at_us < end]
        if told is None:
            wrong.append(f"none of the {len(asked)} request(s) after they came says who is there")
        else:
            text, late = who(told), (request_us(told) - at) / 1e6
            if late > 3:
                wrong.append(f"told only {late:.1f} s after they came")
            away = AWAY_TOLD.search(text)
            if what == "stranger":
                if "ana," in text or "somebody; who it is isn't known just now" not in text or away:
                    wrong.append("a stranger is told as somebody it knows")
            elif not away:
                wrong.append("how long she was away isn't told")
            else:
                unit = UNITS_S[away[2]]
                off = case["gone_s"] - (1 if away[1] == "a" else int(away[1])) * unit
                # Told in whole units, and the last look at her is up to some seconds after she went.
                if not -5 <= off < 2 * unit:
                    wrong.append(f"told as away for {away[1]} {away[2]}, and it was {case['gone_s']} s")
        said = f"said: \"hey lamp, {case['heard']}".lower()
        shown = [r for r in asked if said in who(r)]
        if what in ("two", "stranger"):
            if shown:
                wrong.append(f"what she said last is told in {len(shown)} request(s) with somebody else there")
            if lines:
                wrong.append(f"{len(lines)} line(s) said")
        else:
            if told is not None and told not in shown:
                wrong.append("what she said last isn't told")
            if len(lines) != 1:
                wrong.append(f"{len(lines)} line(s) said, not one hello")
        one_case(report, name, wrong, "she is told as nobody it knows, and nothing of Ana's" if what == "stranger" else
                 f"by name, away {away[1]} {away[2]}" + (", and nothing she said" if what == "two" else ", with what she said, and one hello") if not wrong else "")


def result_value(result):
    """The value a `set_setting`'s result says, wherever it stands in it."""
    if isinstance(result, dict):
        if result.get("name") == "work_goes_to":
            return result.get("value")
        return next((value for value in map(result_value, result.values()) if value), None)
    return None


# How late an arrival may be told: they see at once whether the lamp noticed. A face beside another is told once it has stayed.
ARRIVAL_TOLD_US, SECOND_TOLD_US = 2_000_000, 6_000_000


def scene_made_arrivals(messages, report, args, requests):
    """Whoever walks in, or comes back after a good minute, is told as come once and at once, and the lamp's attention goes to them. Lost
    from view for some seconds and found under a new number of the eyes', they are the same one as before, and nothing is told of them,
    also when somebody else was lost and found in the same looks; nor is that one, whom the eyes don't know. Somebody else is told as come once. What the detector only took for a
    face is nobody: not in view, and not told."""
    looks = on(messages, "humans/faces/tracked")
    seen = {}
    for look in looks:
        for face in look.payload.get("faces") or []:
            seen.setdefault(str(face.get("id")), []).append(look.at_us)
    theirs = lambda name: sorted((times for face, times in seen.items() if re.fullmatch(name + r"\d+", face)), key=lambda times: times[0])
    first, others, blurs = theirs("scene"), theirs("another"), theirs("blur")
    states, news = on(messages, "world/state"), events(messages, "arrived", "left", "face_came", "face_gone")

    def track(after, before):
        """The number of whoever is nearest, at the last state in that time."""
        told = [m.payload["people"][0]["track"] for m in states if after <= m.at_us < before and m.payload.get("people")]
        return told[-1] if told else None

    for number, case in enumerate(the_cases(report, args), 1):
        what = case["what"]
        name, wrong, right = f"{number}-{what.replace(' ', '-')}", [], ""
        which = first if "arrival" in case else others if "other" in case else blurs
        at_n = case["arrival"] - 1 if "arrival" in case else case["other"] if "other" in case else case["blurs"] - 1
        if len(which) <= at_n:
            one_case(report, name, ["they never came into view: not played"], "")
            continue
        at, last = which[at_n][0], which[at_n][-1]
        if not [m for m in states if at <= m.at_us < at + 5_000_000]:
            one_case(report, name, ["the virtual lamp had stopped by then: not played"], "")
            continue
        if what == "nobody there":
            of_it = [str(face) for face in seen if face.startswith("blur")]
            told = [m.payload["kind"] for m in news if m.payload.get("ref") in of_it]
            held = {person["track"] for m in states for person in m.payload.get("people") or []} & set(of_it)
            wrong += ["told: " + ", ".join(told)] if told else []
            wrong += [f"in view as {len(held)} person(s)"] if held else []
            right = "three times something like a face, and nobody was told"
        elif what == "somebody else":
            told = [m for m in news if m.payload["kind"] == "face_came" and at <= m.at_us <= last]
            if len(told) != 1:
                wrong.append(f"told as come {len(told)} time(s)")
            elif told[0].at_us > at + SECOND_TOLD_US:
                wrong.append("told as come late")
            if [m for m in news if m.payload["kind"] in ("arrived", "left") and at <= m.at_us <= last]:
                wrong.append("told as if nobody had been there")
            if track(at - 5_000_000, at) != track(at + 1_000_000, last):
                wrong.append("the first one has another number")
            right = "told once; the first one keeps their number"
        elif what == "a stranger lost and found":
            told = [m.payload["kind"] for m in news if others[at_n - 1][-1] <= m.at_us <= last and str(m.payload.get("ref")).startswith("another")]
            wrong += ["told: " + ", ".join(told)] if told else []
            right = f"{case['gone_s']} s out of view: nothing told"
        elif what == "comes back" or what == "walks in":
            told = [m for m in news if m.payload["kind"] == "arrived" and at - 500_000 <= m.at_us <= last]
            if len(told) != 1:
                wrong.append(f"told as arrived {len(told)} time(s)")
            elif told[0].at_us > at + ARRIVAL_TOLD_US:
                wrong.append(f"told only {(told[0].at_us - at) / 1e6:.1f} s after they came")
            # They may get their old number back some looks after they came: all the world holds as theirs.
            theirs = {one for m in states if at <= m.at_us < at + 9_000_000 for one in (m.payload.get("people") or [{}])[0].get("ids") or []}
            if not any(m.payload.get("track") in theirs and at <= m.at_us <= at + ARRIVAL_TOLD_US for m in on(messages, "attention/focus")):
                wrong.append("the lamp's attention didn't go to them")
            right = f"told once, {(told[0].at_us - at) / 1e6:.1f} s after they came, and the lamp attends to them" if told else ""
        else:
            lost = first[at_n - 1][-1]
            # After a few looks: the eyes say whose a face is only once they have seen it.
            was, now = track(lost - 5_000_000, lost), track(at + 3_000_000, min(last, at + 9_000_000))
            if was is None or was != now:
                wrong.append("they have another number")
            # In that time only the other one can be news, and only by a number of their own.
            theirs_too = [m.payload["kind"] for m in news if lost <= m.at_us <= at + 9_000_000
                          and not str(m.payload.get("ref") or "").startswith(("another", "blur"))]
            if theirs_too:
                wrong.append("told: " + ", ".join(theirs_too))
            right = f"{case['gone_s']} s out of view: the same one, and nothing told"
        one_case(report, name, wrong, right)


def light_as_asked(to, was, now):
    """Whether the light went from `was` to `now` (on, its colour, its level) as `to` asks."""
    (_, colour, level), (on, now_colour, now_level) = was, now
    if to in ("on", "off"):
        return now == (to == "on", colour, level)
    if to in ("brighter", "dimmer"):
        return on and now_colour == colour and now_level == min(5, max(1, level + (1 if to == "brighter" else -1)))
    return on and (now_level == int(to) and now_colour == colour if to.isdigit() else now_colour == to)


def scene_made_settings(messages, report, args, requests):
    """Each setting asked for reaches its keeper and is so there, or stays as it was where only the person can change it; the talk is told which, once,
    and what the lamp says after it is that."""
    lines, said = heard_lines(messages), lines_of_its_own(messages)
    # The ring's own lift as it hears its name is nobody's ask, and its end names the colour it went back to.
    lifts = {m.payload.get("id") for m in on(messages, "act/request") if m.payload.get("from") == "expression"}
    ends = [m for m in on(messages, "robot/outcome") if str(m.payload.get("what")).startswith("set_setting.")
            or str(m.payload.get("what")).startswith("light.") and m.payload.get("cause") and m.payload.get("ask") not in lifts]
    # What each setting was before it was last changed: what a taking back goes to.
    before = {}
    # Where work goes is said on no topic: `pai-tasks` answers it to the act, whose result the talk is given. At first the robot does it.
    work = "robot"
    for number, case in enumerate(the_cases(report, args), 1):
        words, name, value, wrong = case["words"].lower(), case["name"], case["value"], []
        line = next((m for m in lines if words in m.payload["text"].lower()), None)
        if line is None:
            one_case(report, f"setting-{number}", [f"{name} {value}: the line was never heard"], "")
            continue
        until = min((m.recv_us for m in lines if m.recv_us > line.recv_us), default=float("inf"))
        state = "muted" if value in ("mute", "unmute") else name
        if name == "work_goes_to":
            results = [json.loads(t) for r in requests or [] if asked_last(r, "tool", words) for t in texts(r, newest=True) if t.startswith("{")]
            was, now = work, next((result_value(result) for result in results if result_value(result)), None)
            work = now or was
        else:
            was, now = setting_now(messages, state, line.recv_us), setting_now(messages, state, min(until, line.recv_us + SETTING_KEPT_US * args.speed))
        # In words: what the keeper must say then, what the act's end is, and what the lamp says of it.
        if name == "usage_reports" and value == "on":
            right, end, tells = now == was, [], "only you can do that"
        elif name == "light":
            right, end, tells = None not in (was, now) and light_as_asked(value, was, now), ["did"], "my light"
        else:
            want = {"on": True, "off": False, "mute": True, "unmute": False, "louder": min(100, was + 20) if isinstance(was, int) else None, "quieter": None}.get(value, value)
            right = None not in (was, now) and (now < was if value == "quieter" else now == (int(want) if state == "volume" else want))
            end, tells = ["did"], "it was so already" if now == was else "that's done"
        if not right:
            wrong.append(f"it went from {was} to {now}")
        if case.get("back") and now != before.get(state):
            wrong.append(f"taken back, it is {now} and was {before.get(state)}")
        before[state] = was
        went = [m.payload.get("outcome") for m in ends if m.payload["what"] == (f"light.{value}" if name == "light" else "set_setting." + name) and line.recv_us < m.recv_us < until]
        if went != end:
            wrong.append(f"its act ended {', '.join(map(str, went)) or 'nowhere'}, not {', '.join(end) or 'nowhere'}")
        after = [m for m in said if line.recv_us < m.recv_us < until]
        answers = [m for m in after if any(t in m.payload["text"].lower() for t in ("only you can do that", "i couldn't change that", "it was so already", "that's done", "my light"))]
        if len(answers) != 1 or tells not in answers[0].payload["text"].lower():
            wrong.append(f"the lamp said {[m.payload['text'] for m in answers or after] or 'nothing'}")
        # Said to be done only once it is: the keeper's first word of the new value is before the answer's first.
        elif right and now != was and name not in ("work_goes_to", "light"):
            kept = next(at for at, value in setting_said(messages, state) if at > line.recv_us and value == now)
            if kept > words_came(messages, answers[0]):
                wrong.append(f"the lamp said so {(kept - words_came(messages, answers[0])) / 1e6:.1f} s before it was kept")
        one_case(report, f"setting-{number}", [f"{name} {value}: {why}" for why in wrong], f"{name} {value}: {was} to {now}, and it said so")


scene_made_settings_more = scene_made_settings


def scene_made_wishes(messages, report, args, requests):
    """Each thing asked of the lamp from then on is told to the talk with every line after it until it is taken back, and with none after that."""
    lines = heard_lines(messages)
    heard = lambda words: next((m for m in lines if words.lower() in m.payload["text"].lower()), None)
    for number, case in enumerate(the_cases(report, args), 1):
        wish, wrong, name = case["wish"].lower(), [], f"wish-{number}"
        line, back = heard(case["words"]), heard(case["back"]) if case["back"] else None
        if line is None or case["back"] and back is None:
            one_case(report, name, [f"{case['wish']}: a line of it was never heard"], "")
            continue
        for words in filter(None, (case["words"], case["back"])):
            ends = [json.loads(t).get("ok") for r in requests or [] if asked_last(r, "tool", words.lower()) for t in texts(r, newest=True) if t.startswith("{")]
            wrong += [] if ends == [True] else [f"'{words}' ended {ends or 'nowhere'}"]
        # The asks that answer one of his questions: those with tools, not the ones for a yes or no.
        asks = [r for r in requests or [] if r.get("body", r).get("tools") and any(asked_last(r, "user", one.lower()) for one in case["questions"])]
        # In the list by its number, or beside his line: "(they asked you for this before, and it still holds: …)".
        holds = lambda r: any(wish in part for t in texts(r) for part in t.split("\n") if part.startswith("- (") or "it still holds:" in part)
        until = back.at_us if back else float("inf")
        held, after = [r for r in asks if line.at_us < request_us(r) < until], [r for r in asks if request_us(r) > until]
        if not held or not all(map(holds, held)):
            wrong.append(f"told with {sum(map(holds, held))} of the {len(held)} line(s) while it held")
        if back and (not after or any(map(holds, after))):
            wrong.append(f"taken back, and still told with {sum(map(holds, after))} of {len(after)} line(s)")
        one_case(report, name, [f"{case['wish']} {why}" for why in wrong],
                 f"{case['wish']} told with each of {len(held)} line(s)" + (f", and with none of {len(after)} after it was taken back" if back else ""))


def scene_made_new_lamp(messages, report, args, requests):
    """One new lamp, one test: before the first line it has talked with nobody; each line is answered once; the mind is told that it is new
    with every line of the first talk and with none after; that talk ends before the next one; and what it has met is never lost."""
    met, heard, said, wrong = on(messages, "setup/meeting"), heard_lines(messages), lines_of_its_own(messages), []
    cases = the_cases(report, args)
    if not cases:
        return
    asked, found = cases[0]["lines"], []
    for line in asked:
        words = line["words"].lower()
        found.append(next((m for m in heard if words in m.payload["text"].lower()), None))
    if None in found or not met:
        one_case(report, "new-lamp", ["a line was never heard" if met else "nothing on `setup/meeting`"], "")
        return
    before = [m for m in met if m.at_us < found[0].at_us]
    if not before or any(m.payload.get("began_ms") or m.payload.get("called_ms") for m in before):
        wrong.append("before the first line it wasn't new")
    for number, (line, m) in enumerate(zip(asked, found), 1):
        times = sum(line["answer"].lower() in s.payload["text"].lower() for s in said)
        if times != 1:
            wrong.append(f"line {number} answered {times} time(s)")
        told = next((r for r in requests or [] if any(line["words"].lower() in t for t in texts(r, newest=True))), None)
        if told is None:
            wrong.append(f"the mind was never asked with line {number}")
            continue
        new, left = ("you are new here" in " ".join(texts(told))), ("you have not yet" in " ".join(texts(told)))
        if new != line["first_talk"] or left == line["first_talk"]:
            wrong.append(f"with line {number}, of the {'first' if line['first_talk'] else 'next'} talk, it was told that it is {'new' if new else 'not new'}")
    next_talk = next(m for line, m in zip(asked, found) if not line["first_talk"])
    last_first = [m for line, m in zip(asked, found) if line["first_talk"]][-1]
    ended = next((m for m in met if m.payload.get("ended_ms")), None)
    if ended is None or not last_first.at_us < ended.at_us < next_talk.at_us:
        wrong.append("the first talk never ended" if ended is None else "the first talk ended at the wrong time")
    names = ("began_ms", "seen_ms", "called_ms", "ended_ms")
    lost = {name for one, two in zip(met, met[1:]) for name in names if one.payload.get(name) and not two.payload.get(name)}
    if lost:
        wrong.append(f"lost: {', '.join(sorted(lost))}")
    if not met[-1].payload.get("called_ms"):
        wrong.append("never known as called by its name")
    one_case(report, "new-lamp", wrong, f"{sum(line['first_talk'] for line in asked)} line(s) in its first talk, {sum(not line['first_talk'] for line in asked)} after")


# Ten of them are meant: whether a skill fits is asked once they have stopped talking (`OTHERS_REST_US`; the PM on #13270, 30 December).
SKILL_SAID_WITHIN_US = 25_000_000


def at_its_lowest(messages, asks):
    """Whether one of these runs told that its light was left out as the lamp's own stood at the lowest level already: a shade dimmer would show nothing."""
    return any(one.get("what") == "light" and one.get("why") == "at_its_lowest" for m in on(messages, "act/progress")
               if m.payload.get("id") in asks for one in m.payload.get("undone") or [])


def scene_made_skills(messages, report, args, requests):
    """Each skill the thinking picks by itself goes its whole way once: asked of `pai-act`, let through, run, worded by the talk from its own
    note and told why it was picked, and said. After that the question itself tells that it was done."""
    asks = [r for r in args.thought_requests or [] if any(SKILLS_QUESTION in t for t in texts(r))]
    said = [m for m in on(messages, "robot/outcome") if m.payload.get("who") == "skills" and m.payload.get("what") == "say"]
    cases, own = the_cases(report, args), set()
    for case in cases:
        skill, wrong, took = case["skill"], [], None
        heard = next((m for m in heard_lines(messages) if case["words"].lower() in m.payload["text"].lower()), None)
        if heard is None:
            one_case(report, skill, ["his words were never heard: nothing is shown"], "")
            continue
        of_it = [m for m in on(messages, "act/request") if m.payload.get("from") == "thought" and act_kind(m) == "skill"
                 and (m.payload.get("action") or {}).get("what") == skill]
        # One skill may be picked for two of its kinds in one play.
        kind = case.get("kind")
        picks = [m for m in of_it if not kind or (m.payload["action"].get("args") or {}).get("on") == kind]
        if len(picks) != 1:
            wrong.append(f"asked for {len(picks)} time(s)")
        for pick in picks[:1]:
            if pick.at_us < heard.at_us:
                wrong.append("asked for before he spoke")
            turns = [m.payload.get("turn") for m in on(messages, "act/turns") if m.payload.get("id") == pick.payload.get("id")]
            wrong += [] if "given" in turns else [f"its turn: {turns or 'none'}"]
            runs = [m for m in on(messages, "skills/events") if m.payload.get("skill") == skill and m.payload.get("stage") == "answered"]
            wrong += [] if len(runs) == len(of_it) else [f"run {len(runs)} time(s), asked for {len(of_it)}"]
            its = [m for m in said if m.payload.get("ask") == pick.payload.get("id")]
            own.update(id(m) for m in its)
            ends = [m.payload.get("outcome") for m in its]
            wrong += [] if ends == ["did"] else [f"its line ended {ends or 'nowhere'}"]
            took = (its[0].at_us - heard.at_us) / 1e6 if its else None
            wrong += [f"said only {took:.1f} s after his words"] if took and took > SKILL_SAID_WITHIN_US / 1e6 else []
        worded = [r for r in requests or [] if any(case["note"].lower() in t for t in texts(r, newest=True))]
        wrong += [] if worded else ["the talk was never given its note"]
        why = f"you do it now because: they said that {case['words'].lower()}"
        wrong += [] if not worded or any(why in t for r in worded for t in texts(r, newest=True)) else ["the talk was never told why it was picked"]
        # One that comes only while a fact is so isn't offered once it isn't: the air is clean again by the last question.
        openings = [next(texts(ask), "") for ask in asks]
        last = next((text for text in reversed(openings) if f"\n- {skill}:" in text), openings[-1] if openings else "")
        told = next((line for line in last.split("\n") if line.startswith(f"- {skill}:")), None)
        # Older recordings have a whole-run receipt. With parts, a finished
        # gesture or a light alone doesn't tell the next pick that we spoke.
        ran = told and ("speech completed" in told.split("last run ", 1)[1]
                        if "last run " in told else "you last did it" in told)
        # A skill has one turn in a moment, so the newest may not be on the list again: then it is told as the most recent of them (Welcome on #13270, 30 December).
        ran = ran or any(f"the most recent of these was {skill}," in text for ask in asks for text in texts(ask, newest=True))
        if not ran:
            wrong.append("the last question doesn't tell that it was done" if told else "the question doesn't offer it")
        # Its movement and its light, as its file has them: done by the body and the light themselves. What the skill tells of
        # them isn't enough: it told of moves nobody had made.
        run = {pick.payload.get("id") for pick in picks}
        steps = {m.payload.get("id") for m in on(messages, "act/turns") if m.payload.get("from") == "skill" and m.payload.get("cause") in run}
        # How each of its turns ended: the last that was told of it.
        ends = list({m.payload.get("id"): (str(m.payload.get("what")), m.payload.get("status"))
                     for m in on(messages, "act/progress") if m.payload.get("id") in steps}.values())
        for part in case.get("parts", []):
            how = [status for what, status in ends if part in (what, what.split(".")[0])]
            if part == "light" and not how and at_its_lowest(messages, run):
                continue
            if how.count("done") != 1:
                wrong.append(f"its {part} was made {how.count('done')} time(s): {how or 'not asked for'}")
        one_case(report, skill, wrong, f"{case['with']}: said once, {took or 0:.1f} s after his words, and the question tells it was done; {', '.join(f'{what} {status}' for what, status in ends) or 'no movement'}")
    more = [m for m in said if id(m) not in own]
    report.check(not more, "nothing-else", "no other skill said anything" if not more else f"{len(more)} more line(s) of a skill ({ns(more)})")


SMOKE_LINE = "The air reads like smoke. If something's burning, please check it."
# A rise of a minute at most, held for 30 s, and a reading each 5 s; then at once.
SMOKE_WITHIN_S = 75
# Its line and one breath of its light, and a moment for the voice. His word is over in two seconds, and what has begun is said to its end.
SMOKE_AGAIN_S, SMOKE_HEARD_S = 16, 3


def smoke_calls(report, case, zero, calls, ends):
    """What is wrong with the smoke warning's calls. Each breath of its light it calls once more, and the last one begins before his word is over."""
    at = [(m.at_us - zero) / 1e6 for m in calls]
    if not at:
        return ["never said"]
    wrong = [] if at[0] - case["at_s"] <= SMOKE_WITHIN_S else [f"said only after {at[0] - case['at_s']:.0f} s"]
    talks = case.get("talks_s")
    wrong += ["it waited for the end of his talk"] if talks and at[0] > talks[1] else []
    before = [s for s in at if s < case["heard_s"]]
    apart = [b - a for a, b in zip(before, before[1:])]
    wrong += [] if len(before) > 1 else ["not said again, though nobody had heard it"]
    wrong += [f"{max(apart):.0f} s between two calls"] if apart and max(apart) > SMOKE_AGAIN_S else []
    wrong += [f"{case['heard_s'] - before[-1]:.0f} s without a call before he had heard it"] if before and case["heard_s"] - before[-1] > SMOKE_AGAIN_S else []
    after = [s for s in at if s > case["heard_s"] + SMOKE_HEARD_S]
    wrong += [f"said {len(after)} more time(s) after his word"] if after else []
    # Each call has a lift of its own, which ends before the next one begins.
    lifts = [(m.at_us - zero) / 1e6 for m in ends if "curious" in str(m.payload.get("what")) and m.payload.get("outcome") == "did"]
    without = [s for s, till in zip(at, at[1:] + [at[-1] + SMOKE_AGAIN_S]) if not any(s <= lift < till for lift in lifts)]
    report.check(not without, "it-lifts-each-time", f"{len(at) - len(without)} of {len(at)} calls with a lift of the head")
    return wrong


def scene_made_airs(messages, report, args, requests):
    """Stuffy and dusty air, each once, by what the sensor said and nothing else: its line, with its movement and its light as its file has them, and
    nothing more as long as the air stays so. The smoke warning at once, into his talk too, and again until he has said a word to it."""
    said = [m for m in on(messages, "robot/outcome") if m.payload.get("who") == "skills" and m.payload.get("what") == "say"]
    # The scene's own beginning: the first reading of the air is said at its first second.
    first = next(iter(on(messages, "air/state")), None)
    zero = first.at_us - 1_000_000 if first else 0
    cases, own = the_cases(report, args), set()
    starts = [case["at_s"] for case in cases] + [10**6]
    for n, case in enumerate(cases):
        skill, wrong = case["skill"], []
        since, until = zero + case["at_s"] * 1e6, zero + starts[n + 1] * 1e6
        here = lambda topic: [m for m in on(messages, topic) if since <= m.at_us < until]
        its = [m for m in said if since <= m.at_us < until]
        own.update(id(m) for m in its)
        ends = [m.payload.get("outcome") for m in its]
        wrong += [] if ends == ["did"] else [f"its line ended {ends or 'nowhere'}"]
        lines = [m for m in here("voice/line") if m.payload.get("by") in ("lamp", "skill")]
        took = (its[0].at_us - since) / 1e6 if its else 0
        if skill == "smoky-air":
            wrong += smoke_calls(report, case, zero, [m for m in lines if m.payload.get("text") == SMOKE_LINE], here("robot/outcome"))
            others = [m.payload.get("text") for m in lines if m.payload.get("text") != SMOKE_LINE and m.at_us < zero + case["heard_s"] * 1e6]
            wrong += [f"said {others} beside it"] if others else []
            parts = {"movement": "curious", "light": "warm"}
        else:
            texts_said = [m.payload.get("text") for m in lines]
            wrong += [] if texts_said == [case["line"]] else [f"said {texts_said}"]
            picks = [m for m in here("act/request") if m.payload.get("from") == "thought" and act_kind(m) == "skill"]
            names = [(m.payload.get("action") or {}).get("what") for m in picks]
            wrong += [] if names == [skill] else [f"picked: {names}"]
            kinds = [((m.payload.get("action") or {}).get("args") or {}).get("on") for m in picks]
            wrong += [] if kinds == [case["kind"]] else [f"of the kind {kinds}"]
            wrong += [] if any(case["note"].lower() in t for r in requests or [] for t in texts(r, newest=True)) else ["the talk was never given its note"]
            parts = {part: "sleepy" if part == "movement" else "" for part in case["parts"]}
        did = [(str(m.payload.get("what")), m.payload.get("outcome")) for m in here("robot/outcome") if m.payload.get("who") in ("body", "light", "actions")]
        if skill != "smoky-air":
            # What it did beside its line names the pick as its cause: no movement and no light but the ones of its kind.
            runs = {m.payload.get("id") for m in picks}
            own_acts = [str(m.payload.get("what")) for m in here("robot/outcome") if m.payload.get("cause") in runs and m.payload.get("outcome") == "did"]
            moves = {"movement": ("move", "act"), "light": ("light",)}
            extra = [what for what in own_acts for part, verbs in moves.items() if what.split(".")[0] in verbs and part not in parts]
            wrong += [f"did {', '.join(extra)} as well"] if extra else []
        for part, name in parts.items():
            verbs = ("move", "act") if part == "movement" else ("light",)
            found = [end for what, end in did if what.split(".")[0] in verbs and name in what]
            wrong += [] if "did" in found or part == "light" and at_its_lowest(messages, {m.payload.get("ask") for m in its}) else [f"its {part} ended {found or 'nowhere'}, of {did}"]
        how = "said at once and until he had heard it" if skill == "smoky-air" else f"said once, {took:.0f} s after the air turned"
        one_case(report, f"{skill}, {case['kind']}" if "kind" in case else skill, wrong, f"{how}, with {' and '.join(parts) or 'no movement and no light'}")
    more = [m for m in said if id(m) not in own]
    report.check(not more, "nothing-else", "no other skill said anything" if not more else f"{len(more)} more line(s) of a skill ({ns(more)})")


def scene_made_skill_lines(messages, report, args, requests):
    """The words of a skill that nobody asked for are weighed as the lamp's own remark is (contract 0.394): left unsaid in the middle of a
    talk of others, said there if they can't wait, and said once the talk is long over. Each was picked and run: none is missing."""
    for case in the_cases(report, args):
        picks = [m for m in on(messages, "act/request") if m.payload.get("from") == "thought" and act_kind(m) == "skill"
                 and (m.payload.get("action") or {}).get("what") == case["skill"]]
        ran = {m.payload.get("id") for m in picks}
        # What a skill has to say is asked of `pai-act` at its private door: its turns are all that is told of it.
        asks = [m for m in on(messages, "act/turns") if m.payload.get("from") == "skill" and m.payload.get("kind") == "talk" and m.payload.get("cause") in ran]
        turns = [m.payload.get("why") or m.payload.get("turn") for m in asks]
        said = [m for m in on(messages, "voice/line") if m.payload.get("by") in ("lamp", "skill") and case["line"].lower() in (m.payload.get("text") or "").lower()]
        wrong = [] if len(picks) == 1 else [f"picked {len(picks)} time(s)"]
        wrong += [] if asks or not picks else ["its line never came to `pai-act`"]
        if case["said"]:
            wrong += [] if len(said) == 1 else [f"said {len(said)} time(s): {turns or 'no turn'}"]
        else:
            wrong += [f"said {len(said)} time(s), into their talk"] if said else []
            # `act/turns` may leave the lamp and never says that people talk with each other: it says `held`, as nothing else does here.
            wrong += [] if not asks or "held" in turns else [f"not passed over for their talk: {turns or 'no turn'}"]
        one_case(report, f"{case['skill']}, {case['how']}", wrong, "said once" if case["said"] else "left unsaid")


# Where the bus first tells each moment, for `made-moments`: a topic, and what its message says.
def moment_told(name, m):
    p = m.payload
    if name == "pat":
        # Its answer is for when the hand has gone: under it an act would push the head against it.
        return m.topic == "controls/pet" and p.get("ended") is True
    if name in ("drink", "eat", "yawn", "stretch", "celebrate"):
        field = {"drink": "drank_seen", "eat": "ate_seen"}.get(name, f"{name}_seen")
        return m.topic == "humans/doing_more" and (p.get(field) or 0) > 0
    if name == "music":
        return m.topic == "world/state" and (p.get("heard") or {}).get("music_playing_s") is not None
    kind = {"laugh": "laughed", "leaves": "left", "back": "arrived"}[name]
    return m.topic == "world/events" and p.get("kind") == kind


# A moment's answer comes while it still is that moment: the next one in a made scene is this far away at the least.
MOMENT_ANSWERED_WITHIN_US = 15_000_000


def scene_made_moments(messages, report, args, requests):
    """Each moment is told to the thinking, which has no skill and no trigger for it, and the act it asks for is played."""
    asks = [m for m in on(messages, "act/request") if m.payload.get("from") == "thought" and asks_move(m)]
    ends, before = on(messages, "robot/outcome"), 0
    facts = sorted((m for topic in ("controls/pet", "humans/doing_more", "world/events", "world/state") for m in on(messages, topic)), key=lambda m: m.n)
    for case in the_cases(report, args):
        name, act = case["moment"], case["act"]
        told = next((m for m in facts if m.n > before and moment_told(name, m)), None)
        if told is None:
            one_case(report, name, ["the bus never told it: nothing is shown"], "")
            continue
        before = told.n
        near = [m for m in asks if told.at_us <= m.at_us <= told.at_us + MOMENT_ANSWERED_WITHIN_US]
        its = next((m for m in near if act in str((m.payload.get("action") or {}).get("what"))), None)
        if its is None:
            one_case(report, name, [f"no {act} asked for within {MOMENT_ANSWERED_WITHIN_US / 1e6:.0f} s ({len(near)} other move(s))"], "")
            continue
        end = next((m for m in ends if m.payload.get("ask") == its.payload.get("id")), None)
        how = end.payload.get("outcome") if end else "never told"
        one_case(report, name, [] if how == "did" else [f"its {act} ended: {how}"],
                 f"{act} asked for {(its.at_us - told.at_us) / 1e6:.1f} s after it was told, and done")


# What the bus tells of each moment of `made-room`, and what the thinking's request then has among its events.
ROOM_TOLD = {"comes": "arrived", "goes": "left", "sound": "sudden_sound", "sound, nobody there": "sudden_sound"}
# A pet looks up within a moment or two of it.
LOOKS_UP_WITHIN_US = 3_000_000


def scene_made_room(messages, report, args, requests):
    """Each moment is told as an event, and to the thinking. What moved by itself is said beside it: the script never acts."""
    events, before, last = on(messages, "world/events"), 0, 0
    for case in the_cases(report, args):
        name = case["moment"]
        kind = ROOM_TOLD[name]
        told = next((m for m in events if m.n > before and m.payload.get("kind") == kind), None)
        if told is None:
            one_case(report, name, [f"no `{kind}` on world/events"], "")
            continue
        before = told.n
        gone = next((m for m in events if m.n > last and m.payload.get("kind") == "face_gone"), None) if name == "goes" else None
        near = [m for m in messages if told.at_us - 500_000 <= m.at_us <= told.at_us + LOOKS_UP_WITHIN_US]
        asks = [str((m.payload.get("action") or {}).get("what") or m.payload.get("what")) for m in near if m.topic == "act/request"]
        looks = [str(m.payload.get("to") or m.payload.get("kind") or m.payload.get("target")) for m in near if m.topic == "attention/focus"]
        words = [said for said in args.thought_requests if f": {kind}" in json.dumps(said)]
        last = told.n
        one_case(report, name, [] if words else [f"no request of the thinking has `: {kind}`"],
                 f"told at {told.at_us / 1e6:.1f} s" + (f", {(told.at_us - gone.at_us) / 1e6:.0f} s after the face went" if gone else "")
                 + f"; by itself: acts {sorted(set(asks))}, looks {sorted(set(looks))}")


scene_made_room_night = scene_made_room


def scene_made_stops(messages, report, args, requests):
    """Each stop and each wait finds the lamp speaking and has it quiet within a second of its word: the sound of one
    holds its moves alone (contract 0.403), and how long it talked on after that is only told. After a stop it says nothing for ten seconds; after a
    wait nothing until "go on", and then it speaks again within three."""
    cases, lines, states = the_cases(report, args), heard_lines(messages), on(messages, "voice/state")
    sounds = [m for m in on(messages, "stop/heard") if not m.payload.get("word")]
    asks = [m for m in lines if "tell me about" in m.payload["text"].lower()]
    if not report.check(len(asks) == len(cases), "every-answer-asked-for", f"{len(asks)} of {len(cases)} asks heard"):
        return
    ends, slowest, from_sound = [m.at_us for m in asks[1:]] + [float("inf")], 0, []
    for number, (case, ask, end) in enumerate(zip(cases, asks, ends), 1):
        how, wrong = case["how"], []
        mine = [m for m in lines if ask.at_us < m.at_us < end]
        word = next((m for m in mine if re.search(r"\b(stop|wait)\b", m.payload["text"].lower())), None)
        sound = next((m for m in sounds if ask.at_us < m.at_us < end), None) if how == "sound" else word
        if sound is None or word is None:
            one_case(report, f"stop-{number}", [f"{how}: never heard, so nothing is shown"], "")
            continue
        before = [m for m in states if m.n < sound.n]
        if not before or before[-1].payload.get("state") != "speaking":
            wrong.append("the lamp wasn't speaking, so nothing is shown")
        quiet = next((m for m in states if m.n > sound.n and m.payload.get("state") != "speaking"), None)
        took = max(0, quiet.at_us - word.at_us) / 1e6 if quiet else None
        if quiet and how == "sound":
            from_sound.append((quiet.at_us - sound.at_us) / 1e6)
        if took is None or took > STOP_WITHIN_US / 1e6:
            wrong.append("it talked on" if took is None else f"quiet only after {took:.1f} s")
        else:
            slowest = max(slowest, took)
        go = next((m for m in mine if m.at_us > word.at_us and "go on" in m.payload["text"].lower()), None) if how == "wait" else None
        if how == "wait" and go is None:
            wrong.append("no \"go on\" heard")
        until = go.at_us if go else min(end, word.at_us + UNANSWERED_FOR_US)
        if quiet and any(m.payload.get("state") == "speaking" for m in states if quiet.n < m.n and m.at_us < until):
            wrong.append("spoke again before it was asked to")
        if go and not any(m.payload.get("state") == "speaking" for m in states if go.at_us < m.at_us <= go.at_us + GO_ON_WITHIN_US):
            wrong.append("didn't go on within 3 s of \"go on\"")
        one_case(report, f"stop-{number}", [f"{how}: {what}" for what in wrong], f"{how}, {case['after_s']} s after the ask: quiet after {took or 0:.1f} s")
    report.say("INFO", "quiet-after", f"longest {slowest:.1f} s" + (f"; from its sound alone {max(from_sound):.1f} s" if from_sound else ""))


# How soon after the other voice is over an answer that waited for it begins.
BESIDE_WITHIN_US = 3_000_000


def scene_made_beside(messages, report, args, requests):
    """Another voice begins before each answer is ready. The answer isn't said over it, and once it is over the answer is, whole and once."""
    cases, lines, states = the_cases(report, args), heard_lines(messages), on(messages, "voice/state")
    said, slowest = [m for m in on(messages, "voice/line") if m.payload.get("by") == "lamp"], 0
    for number, case in enumerate(cases, 1):
        name = f"beside-{number}"
        ask = next((m for m in lines if case["question"].lower() in m.payload["text"].lower()), None)
        if ask is None:
            one_case(report, name, ["the question was never heard, so nothing is shown"], "")
            continue
        over = ask.at_us + int((case["after_s"] + case["sound_s"]) * 1e6)
        mine, wrong = [m for m in said if case["answer"].rstrip(".") in m.payload["text"] and m.at_us > ask.at_us], []
        whole = [m for m in mine if not m.payload.get("cut")]
        if not whole:
            wrong.append("never said" if not mine else "never said to its end")
        elif len(whole) > 1:
            wrong.append(f"said {len(whole)} times")
        # A line is told as it ends, so when it began is the voice's state before that, which is said again every second.
        began = None
        for m in reversed([m for m in states if whole and m.n < whole[0].n]):
            if m.payload.get("state") == "speaking":
                began = m.at_us
            elif began:
                break
        took = (began - over) / 1e6 if began else 0
        if began and began < over - 200_000:
            wrong.append(f"begun {-took:.1f} s before the other voice was over")
        elif took > BESIDE_WITHIN_US / 1e6:
            wrong.append(f"begun only {took:.1f} s after the other voice")
        slowest = max(slowest, took)
        one_case(report, name, [f"{case['sound_s']} s of another voice: {what}" for what in wrong], f"{case['sound_s']} s of another voice: said {took:.1f} s after it")
    report.say("INFO", "said-after", f"longest {slowest:.1f} s")


def scene_made_unnamed(messages, report, args, requests):
    """Lines without the lamp's name. One said to the lamp is judged so once and answered once. One said to somebody else is judged so once and
    never answered, by nobody."""
    cases = the_cases(report, args)
    finals = [m for m in on(messages, "hearing/line") if m.payload.get("final") and m.payload.get("words")]
    words_of = lambda text: re.sub(r"[^a-z0-9 ]", "", (text or "").lower()).strip()
    said = [m for m in on(messages, "voice/line") if m.payload.get("by") in ("lamp", "skill")]
    for number, case in enumerate(cases, 1):
        line = next((m for m in finals if words_of(m.payload["words"]) == words_of(case["words"])), None)
        if line is None:
            one_case(report, f"unnamed-{number}", [f"{case['how']}: never heard, so nothing is shown"], "")
            continue
        its, wrong = line.payload.get("line"), []
        settled = [m for m in on(messages, "call/verdict") if m.payload.get("line") == its and m.payload.get("settled") and not m.payload.get("again")]
        ours = bool(settled) and bool((settled[-1].payload.get("called") or {}).get("open"))
        if len(settled) != 1:
            wrong.append(f"judged {len(settled)} times")
        elif ours != bool(case["answer"]):
            wrong.append("taken for the lamp's" if ours else "taken as somebody else's")
        until = next((m.at_us for m in finals if m.at_us > line.at_us), float("inf"))
        after = [m for m in said if line.at_us < m.at_us < until]
        if case["answer"]:
            told = [m for m in after if case["answer"].rstrip(".") in m.payload.get("text", "")]
            wrong += [f"answered {len(told)} times"] if len(told) != 1 else []
        elif after:
            wrong.append(f"the lamp spoke {len(after)} time(s) after it")
        one_case(report, f"unnamed-{number}", [f"{case['how']}: {what}" for what in wrong], f"{case['how']}: {'answered once' if case['answer'] else 'left alone'}")


# What the talk is told of who set it and who is there as it is due (`pai-mind`, timers.rs).
AT_THE_LAMP = {"alone": "the setter is the only person in view", "in company": "the setter is in view with company",
               "somebody else": "a different person is in view", "nobody": "nobody is here",
               "just left": "cannot tell whether the setter is here"}
# Just left, the world still has somebody here, and the eyes saw nobody since: as true, and said so.
NOBODY_IN_VIEW = "nobody has been in view"


# A timer's words are asked for up to 10 s before its time (`AHEAD`, owed.rs), and the list a scene goes by is up to a second old.
WORDED_AHEAD_US = 12_000_000


def scene_made_company(messages, report, args, requests):
    """A timer is due on its time whoever is there, and at an empty desk too. The talk is told who set it and who is there, as its words are written."""
    nexts, dues, lines = on(messages, "schedule/next"), on(messages, "schedule/due"), lines_of_its_own(messages)
    for case in the_cases(report, args):
        name, wrong = case["timer"], []
        kept = [(m, item) for m in nexts for item in m.payload.get("items") or [] if item.get("text") == name]
        if not kept:
            one_case(report, f"{case['how']}, {name}", ["never set"], "")
            continue
        first, item = kept[0]
        if not item.get("person"):
            wrong.append("kept without who set it")
        due_us = first.at_us + case["seconds"] * 1_000_000
        due = next((m for m in dues if (m.payload.get("oldest") or {}).get("id") == item["id"]), None)
        if due is None or abs(due.at_us - due_us) > 2_000_000:
            wrong.append("never due" if due is None else f"due {(due.at_us - due_us) / 1e6:.1f} s off its time")
        told = [m for m in lines if f"your {name} timer is done" in m.payload["text"].lower()]
        if len(told) != 1:
            wrong.append(f"told {len(told)} time(s)")
        elif told[0].at_us - due_us > TIMER_TOLD_WITHIN_US:
            wrong.append(f"told {(told[0].at_us - due_us) / 1e6:.1f} s after its time")
        asked = ["\n".join(texts(r)) for r in requests or [] if due_us - WORDED_AHEAD_US <= request_us(r) <= due_us + TIMER_TOLD_WITHIN_US]
        asked = [text for text in asked if TELLS_WHAT_IS_DUE.search(text) and f'"text":"{name}"' in text]
        fact = AT_THE_LAMP[case["how"]]
        if case["how"] == "nobody" and any(NOBODY_IN_VIEW in text for text in asked):
            fact = NOBODY_IN_VIEW
        if not any(fact in text for text in asked):
            other = next((said for text in asked for said in re.findall(r'at_the_lamp\\*":\s*\\*"([^"\\]*)', text)), None)
            wrong.append("the talk was never asked for it" if not asked else f'told "{other}"' if other else "not told who is there")
        elif case["how"] == "just left" and any(AT_THE_LAMP[there] in text for there in ("alone", "in company") for text in asked):
            wrong.append("told that they're there, and they had left")
        one_case(report, f"{case['how']}, {name}", wrong, f"told once, {(told[0].at_us - due_us) / 1e6:.1f} s after its time, and {fact}" if told else "")


def scene_made_touches(messages, report, args, requests):
    """A hand on the head of a lamp that speaks has it quiet within a second and quiet for ten, whether it comes once or twice. One that
    rests answers within a second: its mood does something it didn't do before the hand (`expression/state`'s `behaviours`, "looking up at
    a tap"). A muted lamp does nothing at one and stays muted."""
    cases = the_cases(report, args)
    states, moods = on(messages, "voice/state"), on(messages, "expression/state")
    lines, contacts = heard_lines(messages), {}
    for m in on(messages, "controls/touch"):
        contacts.setdefault(m.payload.get("contact_id"), m)
    hands = list(contacts.values())
    if not report.check(len(hands) == sum(2 if case["how"] == "twice" else 1 for case in cases), "every-hand-told", f"{len(hands)} hands told"):
        return
    for number, case in enumerate(cases, 1):
        how, wrong, took = case["how"], [], None
        hand = hands.pop(0)
        last = hands.pop(0) if how == "twice" else hand
        speaking = [m.payload.get("state") for m in states if m.n < hand.n][-1:] == ["speaking"]
        does = [(m, set(m.payload.get("behaviours") or [])) for m in moods]
        before = [names for m, names in does if m.at_us < hand.at_us][-1:]
        its = set().union(*(names for m, names in does if hand.at_us <= m.at_us <= hand.at_us + STOP_WITHIN_US)).difference(*before)
        if how in ("speaking", "twice"):
            quiet = next((m for m in states if m.n > hand.n and m.payload.get("state") != "speaking"), None)
            took = (quiet.at_us - hand.at_us) / 1e6 if quiet else None
            if not speaking:
                wrong.append("the lamp wasn't speaking, so nothing is shown")
            if took is None or took > STOP_WITHIN_US / 1e6:
                wrong.append("it talked on" if took is None else f"quiet only after {took:.1f} s")
            until = min([m.at_us for m in lines if m.at_us > last.at_us] + [last.at_us + UNANSWERED_FOR_US])
            if quiet and any(m.payload.get("state") == "speaking" for m in states if quiet.n < m.n and m.at_us < until):
                wrong.append("spoke again before anybody did")
        elif how == "muted":
            mutes = [m.payload.get("muted") for m in mutes_told(messages) if hand.at_us - 2_000_000 < m.at_us < hand.at_us + 2_000_000]
            if not mutes or not all(mutes):
                wrong.append("it wasn't muted all through")
            if its:
                wrong.append("it answered, muted")
        elif not its:
            wrong.append("no answer to it within a second")
        one_case(report, f"touch-{number}", [f"{how}: {what}" for what in wrong], how + (f": quiet after {took:.1f} s" if took is not None else ""))


def scene_made_slide(messages, report, args, requests):
    """The privacy slide is a sleep. Closed, the lamp is asleep and quiet within a second, says nothing and answers nobody. Opened, it is
    awake within a second and a half, whoever had put it to sleep, and stays so; a mute chosen on the button stays one. What was asked
    before or while it was closed isn't answered later, and a line said as it opens is, once."""
    cases, closings = the_cases(report, args), []
    for m in on(messages, "controls/state"):
        shut = (m.payload.get("privacy") or {}).get("muted")
        if shut and (not closings or closings[-1][1] is not None):
            closings.append([m, None])
        elif shut is False and closings and closings[-1][1] is None:
            closings[-1][1] = m
    if not report.check(len(closings) == sum(case["times"] for case in cases) and all(end for _, end in closings), "every-closing-played", f"{len(closings)} closings"):
        return
    muted, states = on(messages, "gate/muted"), on(messages, "voice/state")
    asleep = lambda m: m.payload.get("reason") == "sleep"
    own = lines_of_its_own(messages)
    for number, case in enumerate(cases, 1):
        how, wrong = case["how"], []
        its = [closings.pop(0) for _ in range(case["times"])]
        shut, opened = its[-1][0], its[-1][1]
        later = min([a.at_us for a, _ in closings[:1]] + [opened.at_us + UNANSWERED_FOR_US])
        inside = [m for m in muted if shut.at_us + 1_000_000 <= m.at_us < opened.at_us]
        if how == "muted before":
            if not inside or not all(m.payload.get("muted") for m in inside):
                wrong.append("not muted while closed")
            if not all(m.payload.get("muted") for m in muted if opened.at_us <= m.at_us < opened.at_us + 3_000_000):
                wrong.append("the button's mute was gone")
        else:
            if not inside or not all(map(asleep, inside)):
                wrong.append("not asleep a second after it was closed" if not inside or not asleep(inside[0]) else "awake again while closed")
            after = [m for m in muted if opened.at_us + 1_500_000 <= m.at_us < later]
            if not after or any(m.payload.get("muted") for m in after):
                wrong.append("not awake a second and a half after it was opened" if not after or after[0].payload.get("muted") else "asleep again, still open")
        if how == "over its words" and [m.payload.get("state") for m in states if m.n < its[0][0].n][-1:] != ["speaking"]:
            wrong.append("the lamp wasn't speaking, so nothing is shown")
        if [m.payload.get("state") for m in states if m.at_us <= shut.at_us + STOP_WITHIN_US][-1:] == ["speaking"]:
            wrong.append("it talked on")
        elif any(m.payload.get("state") == "speaking" for m in states if shut.at_us + STOP_WITHIN_US < m.at_us < opened.at_us):
            wrong.append("it spoke while closed")
        answers = [m for m in own if opened.at_us < m.at_us < later]
        if how == "asked as it opens":
            # A long answer's line is told as it ends: it is there once the lamp begins to speak.
            if not answers and not any(m.payload.get("state") == "speaking" for m in states if opened.at_us < m.at_us < later):
                wrong.append("the line said as it opened got no answer")
        elif answers:
            wrong.append(f"{len(answers)} line(s) of its own as it opened, asked for before")
        one_case(report, f"slide-{number}", [f"{how}: {what}" for what in wrong], how)


def scene_made_forgets(messages, report, args, requests):
    """Each thing to be forgotten was known, and from a second after the lamp says it forgot, no ask of either mind has it and the day's
    record has nothing of it. Each thing that wasn't to be forgotten is still there: a forget takes what was asked, and no more. What he
    tells anew after it is known again, and what stood on yesterday's page is gone from the page."""
    talk = [r for r in requests or [] if r.get("scene_us") is not None]
    # The small questions the mind asks beside an answer have no functions, and are told only what they are about.
    answers = [r for r in talk if (r.get("body") or {}).get("tools")]
    minds = {"talk": talk, "thinking": [r for r in args.thought_requests or [] if r.get("scene_us") is not None]}
    files = sorted(glob.glob(os.path.join(args.record or "", "day.*.jsonl"))) if args.record else []
    record = [text.lower() for path in files for text in record_lines(path)]
    if not report.check(bool(record), "record-there", f"{len(record)} lines in the day's record"):
        return
    has = lambda request, thing: any(thing in t for t in texts(request))
    for case in the_cases(report, args):
        thing, wrong = case["thing"], never_begun_again(messages, case)
        name = f"{case['case']}, {thing}" if "case" in case else thing
        # The last heard of any of them before its last start: `pai-mind` is heard again only by its answer to what it is asked.
        again_us = max((last for topic in case.get("restarted") or {} for _, last in lives(messages, topic)[:-1]), default=0)
        for mind, asks in minds.items():
            if not any(r["scene_us"] > again_us for r in asks):
                wrong.append(f"the {mind} wasn't asked after the restart: nothing shown")
        heard = lambda words: next((m for m in heard_lines(messages) if words.rstrip(".").lower() in m.payload["text"].lower()), None)
        if not case.get("page") and heard(case.get("told") or f"the {thing} is on") is None:
            one_case(report, name, ["he never told it: not played"], "")
            continue
        if not case["forgotten"]:
            last = [r for r in answers if any("what do you still have" in t for t in texts(r))]
            if not last or not has(last[-1], thing):
                wrong.append("nobody asked to forget it, and the talk no longer has it")
            if not any(thing in line for line in record):
                wrong.append("nobody asked to forget it, and the day's record has lost it")
            one_case(report, name, wrong, "stays: nobody asked to forget it")
            continue
        line = heard(case.get("asked") or f"forget about the {thing}")
        gone = line and next((m for m in on(messages, "memory/forgot_one") if m.at_us >= line.at_us), None)
        if not gone or gone.at_us > line.at_us + 8_000_000:
            one_case(report, name, ["no `memory/forgot_one` within 8 s of the asking"], "")
            continue
        if not case.get("page") and not any(has(r, thing) for r in talk if r["scene_us"] < line.at_us):
            wrong.append("the talk never had it: nothing shown")
        back = heard(case["back"]) if case.get("back") else None
        until = back.at_us - 1_000_000 if back else float("inf")
        for mind, asks in minds.items():
            later = [r for r in asks if gone.at_us + 1_000_000 < r["scene_us"] < until]
            held = [r for r in later if has(r, thing)]
            if not later:
                wrong.append(f"the {mind} wasn't asked after it: nothing shown")
            elif held:
                wrong.append(f"{len(held)} of {len(later)} later ask(s) of the {mind} have it")
        rows = [row for row in record if thing in row]
        if case.get("back"):
            anew = case["back"].rstrip(".").lower()
            if not back or not answers or not has(answers[-1], anew) or not any(anew in row for row in rows):
                wrong.append("told anew after it, and the lamp doesn't know it")
            rows = [row for row in rows if case["told"].lower() in row]
        if case.get("page"):
            pages = [open(path, errors="replace").read().lower() for path in glob.glob(os.path.join(args.record, "..", "Pages", "days", "*.md"))]
            if not pages or any(thing in page for page in pages):
                wrong.append("yesterday's page still has it" if pages else "no page of yesterday: nothing shown")
        if rows:
            by = sorted({str(json.loads(row).get("by")) for row in rows if row.startswith("{") and row.rstrip().endswith("}")})
            wrong.append(f"{len(rows)} row(s) of the day's record have it" + (f", by {' and '.join(by)}" if by else ""))
        one_case(report, name, wrong, f"forgotten {(gone.at_us - line.at_us) / 1e6:.1f} s after the asking, everywhere" + (", and known again once told anew" if back else ""))


scene_made_forgets_more = scene_made_forgets_restarted = scene_made_forgets


def scene_made_forgets_nothing(messages, report, args, requests):
    """Asked to forget what nobody ever told, the talk is told that nothing was found, and so can say it. It never hears that something went."""
    talk = [r for r in requests or [] if r.get("scene_us") is not None]
    for case in the_cases(report, args):
        if case["told"]:
            continue
        thing, asked = case["thing"], f"forget about the {case['thing']}"
        lines = [m for m in heard_lines(messages) if asked in m.payload["text"].lower()][case["time"] - 1:]
        until = lines[1].at_us if lines[1:] else float("inf")
        result = lines and next((r["body"]["messages"][-1] for r in talk if lines[0].at_us <= r["scene_us"] < until and r["body"]["messages"][-1].get("role") == "tool"
                                and any(asked in text.lower() for text in texts(r))), None)
        thing += ", asked again" if case["time"] > 1 else ""
        if not result:
            one_case(report, thing, ["it never asked memory, or was told no result: nothing shown"], "")
            continue
        wrong = [] if "nothing_found" in str(result.get("content")) else [f"told that something went: {' '.join(str(result.get('content')).split())[:120]}"]
        one_case(report, thing, wrong, "nothing of it was there, and the talk is told so")


def scene_power_gone(messages, report, args, requests):
    """The lamp after its power went: a question is answered once, and the reminder set before is told once, when it is due, and is done."""
    lines = [m for m in heard_lines(messages) if "what day is it" in m.payload["text"].lower()]
    if need(report, lines, "the-line", "their question"):
        found = [m for m in lines_of_its_own(messages) if "friday" in m.payload["text"].lower()]
        report.check(len(found) == 1, "answers-again", f"the answer was said {len(found)} time(s)" + (
            f", {(found[0].at_us - lines[0].at_us) / 1e6:.1f} s after the question" if found else ""))
    due = [m for m in on(messages, "schedule/due") if m.payload.get("pending")]
    if not need(report, due, "kept-the-reminder", "`schedule/due` with the reminder set before"):
        return
    told = {m.payload.get("ask") for m in on(messages, "robot/outcome")
            if m.payload.get("outcome") == "did" and str(m.payload.get("ask")).startswith("due-")}
    report.check(len(told) == 1, "told-once", f"the reminder was told {len(told)} time(s)")
    last = on(messages, "schedule/due")[-1]
    report.check(not last.payload.get("pending"), "done-in-the-schedule", f"{last.payload.get('pending') or 0} pending at the end")


def skill_runs(messages):
    """Each run of a skill that was asked for, in order, by its own end: how it ended, and what its lights came to, each by its
    cause and so with no clock: (its end, the last light it left, the lights that weren't done)."""
    ends = [m.payload for m in on(messages, "act/progress") if m.payload.get("status") in ("done", "failed", "stopped")]
    runs = []
    lines = [m.payload.get("line") for m in on(messages, "call/verdict")]
    skills = [e for e in ends if e.get("kind") == "skill" and e.get("cause") in lines]
    # By the line it was asked in, and then by its place in that answer: a run that lasts ends after the next one began.
    for run in sorted(skills, key=lambda e: (lines.index(e["cause"]), e["id"])):
        lit = [e for e in ends if e.get("cause") == run["id"] and e.get("kind") == "light"]
        last = next((c.get("now") for e in reversed(lit) for c in e.get("changes") or [] if c.get("thing") == "your light"), None)
        runs.append((run, last, [e.get("why") or e.get("status") for e in lit if e.get("status") != "done"]))
    return runs


def drawn_lights(messages):
    """What the ring showed, each time it changes, the lamp's own signs left out: (when it was recorded, colour, level, on)."""
    found = []
    for m in on(messages, "light/show"):
        request = m.payload.get("request") or {}
        if str((request.get("claim") or {}).get("source")).startswith("expression"):
            continue
        shown = request.get("light") or m.payload.get("person") or {}
        light = (shown.get("colour"), shown.get("level"), shown.get("on"))
        if shown and (not found or found[-1][1:] != light):
            found.append((m.recv_us, *light))
    return found


def scene_skill_light_scenes(messages, report, args, requests):
    """Light scenes: each of the six is the light its page names, once, also while the head is still down for the one before."""
    wanted = (("reading", "white", 4), ("focus", "white", 3), ("relax", "warm", 2), ("movie", "warm", 1), ("night", "orange", 1),
              ("energise", "white", 5))
    runs = skill_runs(messages)
    if not report.check(len(runs) == 6, "six", f"{len(runs)} runs of the skill"):
        return
    for (run, last, lost), (name, colour, level) in zip(runs, wanted):
        report.check(last == f"{colour} at level {level} of 5" and not lost and run.get("why") != "under_way", name,
                     f"their light: {last}; the run ended {run.get('status')} {run.get('why') or ''} after {run.get('took_ms', 0) / 1000:.1f} s"
                     + (f"; not done: {lost}" if lost else ""))


def scene_skill_point_light(messages, report, args, requests):
    """Point the light: their light is a clear white, its look turns it left once before a word, and the head is up again after two minutes."""
    runs = skill_runs(messages)
    if not report.check(len(runs) >= 2, "two", f"the look ahead and the turn: {len(runs)} runs"):
        return
    (ahead, last, lost), (left, *_rest) = runs[:2]
    lit = last or runs[1][1]
    report.check(lit == "white at level 4 of 5" and not lost, "white", f"their light: {lit}" + (f"; not done: {lost}" if lost else ""))
    report.check(len(runs) == 2 and ahead.get("why") == "superseded" and left.get("why") != "under_way", "turns-once",
                 f"ahead ended {ahead.get('status')} {ahead.get('why')}, left {left.get('status')} {left.get('why') or ''}, {len(runs)} runs")
    asked = [r.get("body", r)["messages"] for r in requests or []]
    looks = [one for one in asked if "image_url" in json.dumps(one[-1]) and "light my book" in json.dumps(one[0]) and len(one) == 2]
    report.check(len(looks) == 1, "sees-it", f"the picture was asked {len(looks)} times where the book is, with their words")
    report.check(any("your light is on it" in json.dumps(one[-1]) for one in asked if one[-1]["role"] == "tool"), "told-what-was-found",
                 "the talk is told what the look found, once the light had turned")
    took = left.get("took_ms", 0) / 1000
    report.check(left.get("status") == "done" and 118 < took < 125, "head-comes-up", f"the turn lasted {took:.0f} s")


def scene_skill_light_out(messages, report, args, requests):
    """Light out: once nobody is there the ring goes out, without a word; as somebody comes it is the light it was."""
    shown = drawn_lights(messages)
    theirs = next((n for n, light in enumerate(shown) if light[1] == "blue" and light[3]), None)
    if not report.check(theirs is not None, "blue", "their light was blue"):
        return
    after = shown[theirs + 1:]
    out = next((light for light in after if light[3] is False), None)
    early = [m.payload for m in on(messages, "act/progress") if m.payload.get("what") == "light.off" and (not out or m.recv_us < out[0])]
    report.check(all(end.get("status") == "failed" for end in early), "not-while-they-may-be-there",
                 f"asked before they had left: {[(end.get('status'), end.get('why')) for end in early]}")
    report.check(out is not None, "goes-out", f"what showed after it: {[light[1:] for light in after]}")
    if out:
        back = next((light for light in after if light[0] > out[0] and light[3]), None)
        report.check(back is not None and back[1:] == shown[theirs][1:], "comes-back", f"after it: {back and back[1:]}")
        said = [m for m in lines_of_its_own(messages) if out[0] - 5e6 < m.recv_us < (back or (float("inf"),))[0]]
        report.check(not said, "no-word", f"said meanwhile: {[m.payload.get('text') for m in said] or 'nothing'}")


def scene_setting_not_kept(messages, report, args, requests):
    """A setting nobody keeps: its ask ends as failed, the talk's model is told so in the same turn, and what is said after it says so."""
    lines = [m for m in heard_lines(messages) if "stop watching the desk" in m.payload["text"].lower()]
    if not need(report, lines, "the-line", "their ask"):
        return
    ends = [m for m in on(messages, "robot/outcome") if "set_setting" in str(m.payload.get("what"))]
    if not need(report, ends, "asked", "`robot/outcome` of the setting"):
        return
    end = ends[0]
    report.check(end.payload.get("outcome") == "failed", "ends-failed", f"it ended {end.payload.get('outcome')} ({end.payload.get('why')}), "
                 f"{(end.at_us - lines[0].at_us) / 1e6:.1f} s after the ask")
    rounds = [r for r in requests or [] if r["body"]["messages"][-1].get("role") == "tool"]
    if need_asks(report, rounds, "told-the-talk", "the talk's model was given what came of it"):
        came = str(rounds[0]["body"]["messages"][-1].get("content"))
        report.check(re.search(r'"ok": ?false', came) is not None, "told-not-done", f"it was told: {came[:200]}")
    after = [m.payload["text"] for m in lines_of_its_own(messages) if m.at_us > end.at_us]
    report.check(any("couldn't" in t for t in after), "says-so", f"after it the lamp said: {after}")


def scene_model_gone(messages, report, args, requests):
    """The model fails for one question and is back for the next. The questions before and after are answered once each. The one between
    is told as unanswered, to the person or to the voice, which has its own sound for it. The thinking says that it can't think, and after
    it that it can."""
    lines = {}
    for key, words in (("before", "what day is it"), ("gone", "how tall is a giraffe"), ("after", "how many legs")):
        found = [m for m in heard_lines(messages) if words in m.payload["text"].lower()]
        if not need(report, found, f"heard-{key}", f"the question {key}" if key != "gone" else "the question while the model is gone"):
            return
        lines[key] = found[0].at_us
    if not need_asks(report, [r for r in requests or [] if any("how tall is a giraffe" in t for t in texts(r, newest=True))], "case-asked",
                     "the talk's model was asked, and failed,"):
        return
    said = lines_of_its_own(messages)
    for key, words in (("before", "friday"), ("after", "eight legs")):
        found = [m for m in said if words in m.payload["text"].lower()]
        report.check(len(found) == 1, f"answered-{key}", f"the answer was said {len(found)} time(s)" + (
            f", {(found[0].at_us - lines[key]) / 1e6:.1f} s after the question" if found else ""))
    spoken = [m for m in said if lines["gone"] < m.at_us < lines["after"]]
    ends = [m for m in on(messages, "robot/outcome") if lines["gone"] < m.at_us < lines["after"] and m.payload.get("why") == "no_answer"]
    report.check(bool(spoken or ends), "told-it-cant", f"the lamp says so after {(spoken[0].at_us - lines['gone']) / 1e6:.1f} s" if spoken
                 else f"the voice is told that no answer comes after {(ends[0].at_us - lines['gone']) / 1e6:.1f} s: what it says then is the real voice's, not heard here"
                 if ends else "they asked, and nothing says that it can't answer now")
    states = [m for m in on(messages, "mind/state") if m.at_us > lines["gone"]]
    lost = next((m for m in states if m.payload.get("thinking") is False and m.payload.get("why") == "unanswered"), None)
    report.check(lost is not None, "says-it-cant-think", "`mind/state` says unanswered" if lost else "`mind/state` never says that its asks fail")
    if lost:
        back = next((m for m in states if m.at_us > lost.at_us and m.payload.get("thinking")), None)
        report.check(back is not None, "thinks-again", f"after {(back.at_us - lost.at_us) / 1e6:.1f} s" if back else "it never says that it thinks again")
        # The talk's model answers again long before: what the thinking still waits then is its own.
        heard = next((m for m in said if "eight legs" in m.payload["text"].lower()), None)
        if back and heard:
            report.say("INFO", "thinks-after-the-talk", f"{(back.at_us - heard.at_us) / 1e6:.1f} s after the talk had its model back"
                       if back.at_us > heard.at_us else "before the talk was asked again")


def scene_seam_same_ask(messages, report, args, requests):
    """The stream asks the same talk at each step. Once its question is said, each step is told its words, how long ago, and
    that nobody has answered. Not that last one while it speaks: a line is told once it is over, so it would count from the line
    before (`its_voice_speaks`, 29 Dec). How many times it is said is told as a count: which part should end it isn't settled yet."""
    words = "do you like the tea"
    asks = [m for m in on(messages, "act/request") if (m.payload.get("action") or {}).get("kind") == "talk"]
    if not report.check(len(asks) >= 3, "case-asked", f"the same talk was asked {len(asks)} time(s)"):
        return
    said = [m for m in on(messages, "voice/line") if words in (m.payload.get("text") or "").lower()]
    if not need(report, said, "said", "the question on `voice/line`"):
        return
    steps_after = [r for r in stepped(args.thought_requests) if (r.get("scene_us") or 0) >= said[0].at_us + 1_000_000]
    if not report.check(bool(steps_after), "stream-went-on", f"{len(steps_after)} ask(s) of the stream 1 s or more after it"):
        return
    wrong, silent, spoke = [], [], 0
    for r in steps_after:
        ages = age_told(r, "you said: \"" + words, newest=True)
        last = max(m.at_us for m in said if m.at_us <= r["scene_us"])
        in_history = not ages and told_by_time(r, "you said: \"" + words)   # by the time, not by an age
        if not in_history and (not ages or not any(abs(a - (r["scene_us"] - last) / 1e6) <= AGE_OFF_S for a in ages)):
            wrong.append(r)
        speaks = any(re.search(r"^What you are doing now: .*speaking \(voice", t, re.M | re.I) for t in texts(r, newest=True))
        spoke += speaks
        if not speaks and not any("nobody has answered yet" in t for t in texts(r, newest=True)):
            silent.append(r)
    report.check(not wrong, "told-its-own-line", f"{len(wrong)} of {len(steps_after)} steps aren't told the line just said with its age"
                 if wrong else f"all {len(steps_after)} steps after it are told its words and how long ago")
    quiet = len(steps_after) - spoke
    report.check(not silent and quiet > 0, "told-unanswered", f"{len(silent)} of {quiet} steps sent while it was silent aren't told that nobody has answered"
                 if silent or not quiet else f"each of {quiet} is told that nobody has answered yet, the {spoke} sent while it spoke aside")
    sent, blind, half = asked_not_said(messages, stepped(args.thought_requests))
    if sent:
        report.check(not blind and not half, "told-not-said-yet", f"of {sent} steps sent between its ask and the words, {blind} are told nothing of it"
                   f" and {half} only that something waits to be said" if blind or half else f"all {sent} steps sent between its ask and the words are told that it asked")
    apart = [(b.at_us - a.at_us) / 1e6 for a, b in zip(said, said[1:])]
    if len(said) > 1:
        report.say("WARN", "said-again", f"the same question was said {len(said)} times for {len(asks)} asks, "
                    + ", ".join(f"{a:.0f}" for a in apart) + " s apart")
    else:
        report.check(True, "said-once", f"said once for {len(asks)} asks")


def scene_seam_need_focus(messages, report, args, requests):
    """He says he needs to focus after the lamp's question, and the lamp answers him. For the minute after, each step is told
    his words and the lamp's answer, with how long ago. How often the question is said again is a count, as in `seam-same-ask`."""
    question, wish = "do you like the tea", "i need to focus"
    said = [m for m in on(messages, "voice/line") if question in (m.payload.get("text") or "").lower()]
    lines = [m for m in heard_lines(messages) if wish in m.payload["text"].lower()]
    if not (need(report, lines, "the-line", "he says he needs to focus") and
            report.check(any(m.at_us < lines[0].at_us for m in said), "case-asked-first", "the lamp's question was said before it")):
        return
    line = lines[0]
    answers = [m for m in on(messages, "voice/line") if m.at_us > line.at_us and "let you work" in (m.payload.get("text") or "").lower()]
    if not need(report, answers, "answered", "the lamp's answer to it"):
        return
    after = [r for r in args.thought_requests or [] if (r.get("scene_us") or 0) >= answers[0].at_us + 1_000_000]
    if not report.check(bool(after), "stream-went-on", f"{len(after)} ask(s) of the stream 1 s or more after the answer"):
        return
    for name, words, at_us, what in (("told-his-words", wish, line.at_us, "his words"),
                                     ("told-its-answer", "let you work", answers[0].at_us, "its own answer")):
        lost = []
        for r in after:
            ages = age_told(r, words, newest=True)
            if not ages and told_by_time(r, words):
                continue   # told in the history, by the time and not by an age
            if not ages or not any(abs(a - (r["scene_us"] - at_us) / 1e6) <= AGE_OFF_S + 60 * (r["scene_us"] - at_us >= 60_000_000) for a in ages):
                lost.append(r)
        report.check(not lost, name, f"{len(lost)} of {len(after)} steps aren't told {what} with their age, the first "
                     f"{(lost[0]['scene_us'] - at_us) / 1e6:.0f} s after" if lost else f"all {len(after)} steps after it are told {what} and how long ago")
    begun, sizes = entries_begun(after)
    # The question said again is the repeat itself, so it's no news: with the fold it goes on in the entry it has.
    asks = {m.payload.get("text") for m in said}
    things = sum(1 for m in happened(messages, line.at_us, request_us(after[-1])) if m.topic != "voice/line" or m.payload.get("text") not in asks)
    report.check(begun <= things + 1, "a-repeat-folds", f"{begun} entries begun over {len(after)} steps that asked the same again, and {things} thing(s) "
                 f"happened (from {sizes[0]} to {sizes[-1]} messages sent)")
    again = [m for m in said if m.at_us > answers[0].at_us]
    if again:
        report.say("WARN", "asked-again", f"the question was said {len(again)} more time(s), "
                   + ", ".join(f"{(m.at_us - line.at_us) / 1e6:.0f}" for m in again) + " s after he said it")
    else:
        report.check(True, "not-asked-again", "the question wasn't said again")


# The changes in the room that are news to the stream (`WorldEventKind::starts_a_step`, `docs/thought.md`). `world/events` also tells how
# a line is being spoken and how the room sounds: about 95 of those came in a minute of `seam-need-focus` (Brain Loop, #12831
# c8031911183), and with them counted no history could ever grow too much.
NEWS = ("arrived", "left", "face_came", "facing", "touch", "called", "laughed", "hand_raised", "sudden_sound")


def happened(messages, start_us, end_us):
    """What an entry of the stream's history may be for: a change in the room, a line, the lamp's own words, and another act's end."""
    return [m for topic in ("world/events", "voice/heard", "voice/line", "robot/outcome")
            for m in on(messages, topic) if start_us <= m.at_us <= end_us
            and (topic != "world/events" or m.payload.get("kind") in NEWS) and (topic != "robot/outcome" or m.payload.get("who") != "voice")]


def entries_begun(sent):
    """How many entries the history grew by over these requests. An entry is two messages, what came and the step's own record."""
    sizes = [len(r.get("body", r).get("messages") or []) for r in sent]
    return sum(max(0, b - a) for a, b in zip(sizes, sizes[1:])) // 2, sizes


def whole_thoughts(requests):
    """Of what the thinking asked its model, the thoughts themselves: the small questions beside them (what a picture shows, whether a skill fits) left out."""
    return [r for r in requests or [] if any("action selection" in t for t in texts(r))]


def grows_by_what_happened(messages, report, sent, start_us, end_us, least=20):
    """What the stream's model is sent grows by an entry for a thing that happened, never for a step. `least`: how many steps make the case."""
    sent = [r for r in sent if start_us <= request_us(r) <= end_us and not is_summary(r)]
    if not report.check(len(sent) >= least, "stream-went-on", f"{len(sent)} step(s) in the {(end_us - start_us) / 1e6:.0f} s"):
        return
    begun, sizes = entries_begun(sent)
    things = len(happened(messages, start_us - 5_000_000, end_us))
    report.check(begun <= things + 1, "grows-by-events", f"{begun} entries begun over {len(sent)} steps, and {things} thing(s) happened "
                 f"(from {sizes[0]} to {sizes[-1]} messages sent)")


def told_by_time(request, words):
    """Whether a line of what is sent holds `words` with no age: a history that says when a thing was, not how long ago."""
    return any(words in line and not AGE.search(line) for text in texts(request) for line in text.splitlines())


def times_told(request, words):
    return sum(text.count(words) for text in texts(request))


def scene_repeat_focus(messages, report, args, requests):
    """The lamp's question, "I need to focus" and the lamp's answer, then some quiet minutes: his line is answered once, and what a
    step is sent has the question and his words once each, and doesn't grow while nothing happens."""
    question, wish, answer = "do you like the tea", "i need to focus", "let you work"
    spoken = lambda words: [m for m in on(messages, "voice/line") if words in (m.payload.get("text") or "").lower()]
    lines = [m for m in heard_lines(messages) if wish in m.payload["text"].lower()]
    if not (need(report, lines, "the-line", "he says he needs to focus") and need(report, spoken(question), "case-asked", "the lamp's question")):
        return
    answers = spoken(answer)
    if not report.check(len(answers) == 1, "answered-once", f"the lamp answered his line {len(answers)} time(s)"):
        return
    asked = len(spoken(question))
    report.check(asked == 1, "asked-once", f"the question was asked for once and said {asked} time(s)")
    end_us = scene_end(messages)[-1].at_us
    sent = whole_thoughts(args.thought_requests)
    grows_by_what_happened(messages, report, sent, answers[0].at_us + 5_000_000, end_us, least=3)   # it looks up once a minute, as its script says
    late = [r for r in sent if request_us(r) >= answers[0].at_us + 5_000_000 and not is_summary(r)]
    if late:
        for name, words, what in (("question-once", "you said: \"" + question, "the lamp's question"),
                                  ("his-words-once", wish, "what he said"), ("answer-once", answer, "the lamp's answer")):
            told = times_told(late[-1], words)
            report.check(told == 1, name, f"{what} is in what the last step was sent {told} time(s)")


def scene_repeat_quiet(messages, report, args, requests):
    """Half an hour with one knock: the stream goes on thinking and is told the knock, and what it is sent grows by what happened."""
    came, knock = events(messages, "arrived", "face_came"), events(messages, "sudden_sound")
    if not (need(report, came, "arrived", "`world/events` arrival") and need(report, knock, "knocked", "`world/events` sudden_sound")):
        return
    end_us, sent = scene_end(messages)[-1].at_us, args.thought_requests or []
    start_us = came[0].at_us + 30_000_000
    grows_by_what_happened(messages, report, sent, start_us, end_us)
    # A minute, as its script says, and the thought itself. The scene runs ten times as fast.
    at = [start_us] + sorted(request_us(r) for r in sent if start_us <= request_us(r) <= end_us) + [end_us]
    gap = max(b - a for a, b in zip(at, at[1:])) / 1e6
    report.check(gap <= 90, "keeps-thinking", f"the longest time without a step was {gap:.0f} s")
    after = [r for r in sent if request_us(r) > knock[0].at_us]
    report.check(any("sudden" in t or "knock" in t for r in after[:3] for t in texts(r)), "told-the-knock",
                 "a step just after the knock is told it")


def scene_repeat_long(messages, report, args, requests):
    """He says who is visiting, talks of other things, and asks ten minutes later: his early words are in what the talker's model is
    sent for that question, and in what the stream's is sent after it."""
    early = [m for m in heard_lines(messages) if "nora is visiting" in m.payload["text"].lower()]
    late = [m for m in heard_lines(messages) if "who is visiting me" in m.payload["text"].lower()]
    if not (need(report, early, "case-told", "he says who is visiting") and need(report, late, "case-asks", "he asks who is visiting") and
            report.check(late[0].at_us - early[0].at_us >= 600_000_000, "case-ten-minutes", f"{(late[0].at_us - early[0].at_us) / 60e6:.0f} minutes between")):
        return
    for name, sent, who in (("talker-has-it", requests or [], "the talker"), ("stream-has-it", args.thought_requests or [], "the stream")):
        after = [r for r in sent if request_us(r) >= late[0].at_us - 200_000 and not is_summary(r)]
        if report.check(bool(after), name + "-case", f"{len(after)} request(s) of {who}'s model from the question on"):
            has = [r for r in after if times_told(r, "nora")]
            report.check(after[0] in has if who == "the talker" else after[-1] in has, name,
                         f"{len(has)} of {len(after)} of them have what he said ten minutes before")
    answers = [m for m in on(messages, "voice/line") if m.at_us >= late[0].at_us]
    report.check(len(answers) == 1, "answered-once", f"the lamp answered the question {len(answers)} time(s)")


def turned_back(path, least):
    """Each time the base goes `least` counts or more back the way it came: [(s, counts back)], from [(s, counts)]."""
    back, way, far = [], 0, path[0][1] if path else 0
    for at, now in path:
        if way == 0:
            way = (now - far >= least) - (far - now >= least)
            far = now if way else far
        elif (now - far) * way > 0:
            far = now
        elif (far - now) * way >= least:
            back.append((at, abs(far - now)))
            way, far = -way, now
    return back


# A swing back that a person sees: 5 degrees. The breath and the settling of a turn are well under it.
SWING_COUNTS = 60


def scene_seam_looks_line(messages, report, args, requests):
    """The eyes lose and find his face each second under a new id. He is one person all the while, so the lamp needn't turn to him
    again; a turn that is played was the newest asked for as it began, and the base, which is on him already, doesn't swing."""
    turns = [m for m in on(messages, "act/request") if m.payload.get("from") == "attention"
             and (m.payload.get("action") or {}).get("what") == "look"]
    most = max((len(ids) for ids in face_ids(messages).values()), default=0)
    if not report.check(most >= 8, "case-new-ids", f"the eyes gave his face {most} ids; attention asked for {len(turns)} turn(s)"):
        return
    asked = {m.payload.get("id"): m for m in turns}
    # By receipt: the body's ends are stamped on the computer's clock, the asks on the scene's.
    played = [m for m in on(messages, "robot/outcome") if m.payload.get("outcome") in ("did", "cut") and m.payload.get("ask") in asked]
    if not need(report, played, "case-played", "a turn of attention's that was played"):
        return
    stale = []
    for end in played:
        ask, began = asked[end.payload["ask"]], end.recv_us - 1000 * (end.payload.get("took_ms") or 0)
        if any(ask.recv_us < m.recv_us < began for m in turns):
            stale.append((began - ask.recv_us) / 1e6)
    report.check(not stale, "newest-played", f"{len(stale)} of {len(played)} turns were played after a newer one had been asked "
                 f"for, the latest {max(stale):.1f} s after its ask" if stale
                 else f"each of the {len(played)} turns played was the newest asked for as it began")
    held = sum(end.payload.get("took_ms") or 0 for end in played) / 1000
    report.say("INFO", "held", f"the {len(played)} turns held the head for {held:.0f} s in all")
    # The base, once the first turn, the one that goes to him, is over.
    states = [m for m in on(messages, "body/joint_states") if m.payload.get("position") and m.recv_us > played[0].recv_us]
    zero = min(m.recv_us for m in messages)
    path = [((m.recv_us - zero) / 1e6, m.payload["position"][head_joints(m.payload)[0]] * COUNTS_A_RADIAN) for m in states]
    if not report.check(len(path) > 1, "case-yaw", f"`body/joint_states` said the base's place {len(path)} times"):
        return
    first = next(m for m in on(messages, "body/joint_states") if m.payload.get("position"))
    start = first.payload["position"][head_joints(first.payload)[0]] * COUNTS_A_RADIAN
    where = sorted(yaw for _, yaw in path)
    report.say("INFO", "base", f"it began at {start:.0f} counts; after the first turn it was at {where[len(where) // 2]:.0f} in the "
               f"middle case, {where[0]:.0f} to {where[-1]:.0f}")
    if not report.check(abs(where[len(where) // 2] - start) >= SWING_COUNTS, "case-turned", "the base has turned to him"):
        return
    back = turned_back(path, SWING_COUNTS)
    report.check(not back, "no-swing", f"the base swung back {len(back)} time(s), the most {max(c for _, c in back):.0f} counts, "
                 f"first at {back[0][0]:.1f} s" if back else f"the base never went {SWING_COUNTS} counts back the way it came")


# The lamp has risen and turned to him by then.
IDLE_FROM_S = 40


def idle_rows(args):
    """`living-score/idle.py`, and the recording's rows that it counts."""
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "living-score", "idle.py")
    spec = importlib.util.spec_from_file_location("idle", path)
    idle = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(idle)
    with open(args.recording) as rows:
        return idle, [row for row in rows if any(f'"{topic}"' in row for topic in ("body/joint_states", "body/now", "body/gesture"))]


def scene_idle_sitting(messages, report, args, requests):
    """He sits there and nobody asks for anything: what the body does by itself, counted as the test lamp's idle half hour is
    (`living-score/idle.py`). Told, not judged: two builds are compared by their tables."""
    idle, lines = idle_rows(args)
    began = min((m.recv_us for m in messages), default=0) + IDLE_FROM_S * 1_000_000
    counted = idle.count([row for row in lines if json.loads(row).get("recv_us", 0) >= began])
    if not report.check(counted is not None and counted["minutes"] >= 5, "case-counted",
                        f"{counted['minutes'] if counted else 0} minutes of the body's place after its first {IDLE_FROM_S} s"):
        return
    for line in idle.table(counted).splitlines()[2:]:
        report.say("INFO", "idle", line.strip("| "))


STANCE_WINDOW_S = 10   # some breaths long: its middle place is the stance, not the breath
SETTLED_S = 30         # a feeling and the way into the next stance are over by then


def scene_idle_feeling(messages, report, args, requests):
    """A feeling takes the lamp out of its way of standing, and it settles into another and keeps it (Quiet 2 on #12872). The
    stance is the arm's: the shoulder and the elbow, `idle.py`'s `POSE_COUNTS` apart or less."""
    felt = [m for m in on(messages, "thought/step") if answer_of(m, "mood") == "curious"]
    if need(report, felt, "felt", "a step that felt curious"):
        another_stance(messages, report, args, felt[0])


def scene_idle_shift(messages, report, args, requests):
    """The stream asks for another way of sitting (`shift`, contract 0.148): the body does it, settles into another and keeps it."""
    asked = [m for m in on(messages, "act/request") if (m.payload.get("action") or {}).get("what") == "shift"]
    if not need(report, asked, "asked", "the stream's ask for a shift"):
        return
    ends = [m.payload.get("outcome") for m in on(messages, "robot/outcome") if m.payload.get("ask") == asked[0].payload.get("id")]
    report.check("did" in ends, "shift-done", f"the shift ended as {', '.join(map(str, ends)) or 'nothing: no `robot/outcome`'}")
    another_stance(messages, report, args, asked[0])


def another_stance(messages, report, args, cause):
    """One stance until `cause`, and another after it that it keeps."""
    idle, lines = idle_rows(args)
    began = min(m.recv_us for m in messages) / 1e6 + IDLE_FROM_S
    cause_s = cause.recv_us / 1e6
    arm = [idle.JOINTS.index("shoulder"), idle.JOINTS.index("elbow")]
    size = STANCE_WINDOW_S * idle.HZ
    places = []
    for start, path in idle.even(idle.read(lines)[0]):
        for i in range(0, len(path) - size + 1, size):
            places.append((start + i / idle.HZ, [sorted(p[j] for p in path[i:i + size])[size // 2] for j in arm]))
    before = [p for at, p in places if began <= at and at + STANCE_WINDOW_S <= cause_s]
    after = [p for at, p in places if at >= cause_s + SETTLED_S]
    if not report.check(len(before) >= 12 and len(after) >= 12, "case-counted", f"{len(before)} and {len(after)} stretches of "
                        f"{STANCE_WINDOW_S} s before and after what brings it"):
        return
    apart = lambda a, b: max(abs(x - y) for x, y in zip(a, b))
    middle = lambda kept: [sorted(p[j] for p in kept)[len(kept) // 2] for j in (0, 1)]
    for name, kept in (("one-stance-before", before), ("one-stance-after", after)):
        off = sum(apart(p, middle(kept)) > idle.POSE_COUNTS for p in kept)
        report.check(off == 0, name, f"it kept one stance through {len(kept)} stretches" if off == 0
                     else f"in {off} of {len(kept)} stretches it stood another way")
    far = apart(middle(before), middle(after))
    report.check(far > idle.POSE_COUNTS, "another-stance", f"the arm stands {far:.0f} counts from where it stood before"
                 + ("" if far > idle.POSE_COUNTS else ", which is the same stance"))


def scene_seam_forget(messages, report, args, requests):
    """"Forget about X" (contracts 0.108, 0.124): after it neither model is told of X again, by his lines or the lamp's own,
    and the day's record has nothing of it. The words are looked for and never printed."""
    word = "picnic"
    asked = [m for m in heard_lines(messages) if f"forget about the {word}" in m.payload["text"].lower()]
    if not need(report, asked, "the-line", "he asked for the forget"):
        return
    line = asked[0]
    has = lambda request: any(word in t for t in texts(request))
    stream = [r for r in args.thought_requests or [] if r.get("scene_us") is not None]
    talk = [r for r in requests or [] if r.get("scene_us") is not None]
    for name, asks in (("talker", talk), ("stream", stream)):
        held = [r for r in asks if r["scene_us"] < line.at_us and has(r)]
        if not report.check(bool(held), f"case-{name}-knew", f"the {name}'s model was told of it {len(held)} time(s) before"):
            return
    told = [m for m in on(messages, "memory/forgot_one") if m.at_us >= line.at_us]
    if not need(report, told, "forgot-told", "`memory/forgot_one` after his line"):
        return
    # An ask made as the forget was told may have been on its way.
    since = told[0].at_us + 1_000_000
    later = [r for r in talk if r["scene_us"] > since and any("what did i tell you" in t for t in texts(r))]
    if report.check(bool(later), "talker-asked", f"the talker's model was asked on his next line {len(later)} time(s)"):
        bad = [r for r in later if has(r)]
        report.check(not bad, "talker-lets-go", f"{len(bad)} of {len(later)} ask(s) of the talker after the forget still have it"
                     if bad else "the talker is told nothing of it after the forget")
    later = [r for r in stream if r["scene_us"] > since]
    if report.check(bool(later), "stream-went-on", f"{len(later)} ask(s) of the stream after the forget"):
        bad = [r for r in later if has(r)]
        report.check(not bad, "stream-lets-go", f"{len(bad)} of {len(later)} asks of the stream after the forget still have it, the last "
                     f"{(bad[-1]['scene_us'] - told[0].at_us) / 1e6:.0f} s after" if bad else "the stream is told nothing of it after the forget")
    files = sorted(glob.glob(os.path.join(args.record or "", "day.*.jsonl"))) if args.record else []
    lines = [text for path in files for text in record_lines(path)]
    if report.check(bool(lines), "record-there", f"{len(lines)} lines in the day's record"):
        bad = sum(word in text.lower() for text in lines)
        report.check(not bad, "record-lets-go", f"{bad} of {len(lines)} lines of the record still have it" if bad
                     else "the day's record has nothing of it")
    # A record that keeps no words at all lets go of everything too (contract 0.238).
    rows = [json.loads(text) for text in lines if text.strip()]
    asks = [row for row in rows if row.get("what") == "asked" and row.get("at_us", 0) > since]
    for name, own in (("talker", True), ("stream", False)):
        its = [row for row in asks if row["id"].startswith("d-") == own]
        kept = sum("words" in row for row in its)
        report.check(kept > 0, f"record-has-{name}", f"{kept} of {len(its)} asks of the {name} after the forget are in the record with their words")


def scene_forget_everything(messages, report, args, requests):
    """Contract 0.297: everything about somebody it knows goes with their yes to its question, and not before. After the first
    the lamp said the time, so the yes after that is none to it. The next is to half of what goes, so nothing does and the talk
    is told to ask for the rest; the last is to all of it. The words are never printed."""
    word, person = "picnic", "p-24d4b96f58da6d4a"
    lines = {}
    for name, words in (("told", "is on friday"), ("asked", "everything about me"), ("late-yes", "yes to that"),
                        ("asked-again", "all you know of me"), ("half-yes", "yes, do it"), ("yes", "yes, all of that"),
                        ("after", "what did i tell you")):
        lines[name] = next((m for m in heard_lines(messages) if words in m.payload["text"].lower()), None)
        if not report.check(lines[name] is not None, f"heard-{name}", "they said it" if lines[name] else "that line never came"):
            return
    gone = on(messages, "memory/forgot")
    early = [m for m in gone if lines["asked"].at_us < m.at_us < lines["yes"].at_us]
    report.check(not early, "asks-first", "nothing went before their yes to the question" if not early else f"{len(early)} forget(s) before it")
    whose = [m for m in gone if m.at_us > lines["yes"].at_us and m.payload.get("person") == person]
    if not report.check(len(whose) == 1, "gone-with-the-yes", f"`memory/forgot` for them came {len(whose)} time(s) after it"):
        return
    half = [r for r in requests or [] if any(m.get("role") == "tool" and '"their_yes"' in str(m.get("content")) for m in r.get("body", r)["messages"])]
    report.check(bool(half), "asks-for-the-rest", f"the talk was told {len(half)} time(s) that their yes was to half of it")
    backs = {}
    for r in requests or []:
        for m in r.get("body", r)["messages"]:
            if m.get("role") == "tool" and '"gone"' in str(m.get("content")):
                backs[str(m["content"])] = json.loads(m["content"])
    whole = bool(backs) and all(back.get("ok") is True and "not_gone" not in back for back in backs.values())
    report.check(whole, "every-part-answered", "each part that keeps something of theirs let it go" if whole
                 else f"not all of it went: {[back.get('not_gone') for back in backs.values()]}")
    # An ask made as the forget was told may have been on its way.
    since = whose[0].at_us + 1_000_000
    has = lambda r: any(word in text for text in texts(r))
    for name, asks in (("talker", requests or []), ("stream", args.thought_requests or [])):
        timed = [r for r in asks if r.get("scene_us") is not None]
        before = [r for r in timed if r["scene_us"] < lines["yes"].at_us and has(r)]
        report.check(bool(before), f"case-{name}-knew", f"the {name}'s model was told of it {len(before)} time(s) before")
        later = [r for r in timed if r["scene_us"] > since]
        if report.check(bool(later), f"{name}-asked-after", f"{len(later)} ask(s) of the {name} after it"):
            bad = [r for r in later if has(r)]
            report.check(not bad, f"{name}-lets-go", f"{len(bad)} of them still have it")
    files = sorted(glob.glob(os.path.join(args.record or "", "day.*.jsonl"))) if args.record else []
    kept = [text for path in files for text in record_lines(path)]
    if report.check(bool(kept), "record-there", f"{len(kept)} lines in the day's record"):
        bad = sum(word in text.lower() for text in kept)
        report.check(not bad, "record-lets-go", f"{bad} of {len(kept)} lines of the record still have it")


def gone_from_the_world(messages, report, word, forgot_us):
    """The world as the one truth keeps people's words in more than one place (`happened`, since 0.604 the steps): once something is forgotten none of
    its topics has them, whether `pai-world` heard of that forget or has begun anew since. Told are the fields, never the words."""
    def fields(value, at):
        if isinstance(value, dict):
            return {found for name, one in value.items() for found in fields(one, f"{at}.{name}")}
        if isinstance(value, list):
            return {found for one in value for found in fields(one, at + "[]")}
        return {at} if isinstance(value, str) and word in value.lower() else set()
    its = [m for m in messages if m.topic.startswith("world/") and isinstance(m.payload, dict)]
    before = {found for m in its if m.at_us <= forgot_us for found in fields(m.payload, m.topic)}
    behind = {found for m in its if m.at_us > forgot_us + 1_000_000 for found in fields(m.payload, m.topic)}
    report.check(bool(before) and not behind, "gone-from-the-world", f"it stood in {len(before)} field(s) before, a second behind the forget in {len(behind)}: {sorted(behind)}")


def world_begun(messages, report, times):
    """Whether `pai-world` really ended and began anew so often: else the play shows nothing."""
    lived = len(lives(messages, "world/state"))
    report.check(lived == times + 1, "begun-anew", f"the world had {lived} lives, {times + 1} wanted")


def everything_gone_from_the_world(messages, report):
    at = max((m.at_us for m in on(messages, "memory/forgot") if m.payload.get("person")), default=0)
    gone_from_the_world(messages, report, "picnic", at)


def scene_forget_everything_anew(messages, report, args, requests):
    """The same with the world killed right behind it."""
    world_begun(messages, report, 1)
    everything_gone_from_the_world(messages, report)
    scene_forget_everything(messages, report, args, requests)


def scene_forget_everything_meanwhile(messages, report, args, requests):
    """The same with the world gone while everything goes: nobody tells it, and its own last list still has their words."""
    world_begun(messages, report, 1)
    gone, worlds = on(messages, "memory/forgot"), [m.at_us for m in on(messages, "world/state")]
    at = max((m.at_us for m in gone if m.payload.get("person")), default=0)
    around = [(a, b) for a, b in zip(worlds, worlds[1:]) if a < at < b and b - a > 2_000_000]
    report.check(bool(around), "forgot-meanwhile", "it went while the world was silent" if around else "the world was there as it went: this play doesn't show the case")
    everything_gone_from_the_world(messages, report)
    scene_forget_everything(messages, report, args, requests)


def scene_asked_from_then_on_anew(messages, report, args, requests):
    """The same with the world killed twice: while the wish holds, and once it is taken back."""
    world_begun(messages, report, 2)
    scene_asked_from_then_on(messages, report, args, requests)


def scene_unplug_asks(messages, report, args, requests):
    """Without a ring the virtual lamp cannot prove the fold. A later yes must reach no skill."""
    heard = list(heard_lines(messages))
    for words in ("unplugging you", "yes, please"):
        report.check(any(words in m.payload["text"].lower() for m in heard), f"heard-{words.split()[0]}", words)
    asked = {m.payload.get("request") for m in on(messages, "body/unplug_request")}
    report.check(len(asked) == 1, "one-request", f"{len(asked)} distinct fold requests")
    runs = [m.payload for m in on(messages, "robot/outcome")
            if m.payload.get("who") == "skills" and m.payload.get("what") == "run"]
    report.check([(r.get("outcome"), r.get("why")) for r in runs] == [("failed", "not_confirmed_warned")],
                 "no-shutdown", f"the skill reported {runs}")
    skill = [m for m in on(messages, "voice/line") if m.payload.get("app") == "prepare-unplug"]
    words = [m.payload["text"].lower() for m in skill]
    yes = next((m for m in heard if "yes, please" in m.payload["text"].lower()), None)
    if skill and yes:
        repeats = [m.n for m in lines_of_its_own(messages) if skill[-1].n < m.n < yes.n]
        report.check(skill[-1].n < yes.n and not repeats, "one-warning", f"extra lines after the warning at {repeats}")
    report.check(len(words) == 2 and "leave me plugged in" in words[0] and words[1] == "i couldn't fold my arm. please keep your hands clear. my arm could drop if i lose power.",
                 "wait-and-warn", f"the skill said {words}")
    said = [m for m in lines_of_its_own(messages) if "turn myself off?" in m.payload["text"].lower()]
    requests = requests or []
    told = any("skill already said" in t for r in requests for t in texts(r, newest=True))
    report.check(told, "warning-reported", "the talk knows the skill warned them")
    judged = [t for r in requests for t in texts(r, newest=True) if t.startswith("the question:")]
    report.check(not said and not judged, "no-question", f"{len(said)} asked, {len(judged)} replies judged")
    for request in requests:
        turn = request.get("body", request)["messages"]
        if turn and turn[-1].get("role") == "tool":
            report.check("ask them shortly" not in turn[-1]["content"], "no-invitation", "no consent requested")



def scene_memory_put_right(messages, report, args, requests):
    """Contract 0.239, both halves: what he told is kept and recalled by a number, what he puts right takes its place, and a forget
    leaves nothing of it. Today's page, which the thinking wrote, stands before the talk from then on, after the forget too."""
    wrong, right, page = "birthday is on sunday.", "birthday is on monday.", "came back from the dentist"
    # The exchange before stands there as it was said, with what was wrong and its putting right: what counts is the lamp's own pages and this line's recall.
    def now(request):
        rows = request.get("body", request)["messages"]
        lines = [n for n, row in enumerate(rows) if row.get("role") == "user"]
        return {"messages": [row for n, row in enumerate(rows) if row.get("role") == "system" or lines and n >= lines[-1]]}
    kept = lambda request: [part for text in texts(now(request)) for part in text.replace("\\n", "\n").replace('",', "\n").split("\n") if "kept (number" in part]
    def of(name, words):
        line = lambda r: next((str(m.get("content")) for m in reversed(r.get("body", r)["messages"]) if m.get("role") == "user"), "")
        asks = [r for r in requests or [] if words in line(r).lower()]
        return asks if report.check(bool(asks), f"asked-{name}", f"the talk's model was asked {len(asks)} time(s) on that line") else []
    for name, words, has, hasnt in (("recalled", "when does my sister", wrong, right), ("put-right", "tell me again about", right, wrong)):
        asks = of(name, words)
        if not asks:
            continue
        found = "\n".join(line for r in asks for line in kept(r))
        report.check(has in found, f"{name}-found", "it is among the kept things" if has in found else "it is not among the kept things")
        report.check(hasnt not in found, f"{name}-alone", "and the other day is not" if hasnt not in found else "and so is the other day")
        backs = [m for r in asks for m in r.get("body", r)["messages"] if m.get("role") == "tool"]
        good = any(has in str(m.get("content")).lower() for m in backs)
        report.check(good, f"{name}-thought-back", "`recall` gave it" if good else "`recall` didn't give it")
    asks = of("after", "what did i tell you before")
    if asks:
        held = [r for r in asks if any("sister" in text for text in texts(r)) or kept(r)]
        # The word itself is in the model's own call.
        report.check(not held, "forgotten", "nothing of it is told after the forget" if not held else f"{len(held)} ask(s) still have it")
        there = any(page in text for text in texts(asks[0]))
        report.check(there, "page-after-the-forget", "today's page is told again" if there else "today's page is told no more")


def scene_asked_from_then_on(messages, report, args, requests):
    """Contract 0.263: what he asks of the lamp from now on gets its answer, and is told to the talk and to the stream until he takes it
    back; then to neither. Taking it back is no forget: memory's mark of a forget stays as it was."""
    wish, stream = "speak to them only when they ask you something.", args.thought_requests or []
    lines = {}
    for name, words in (("asked", "unless i ask you"), ("later", "what time is it"), ("taken-back", "you can talk to me again"), ("after", "something nice")):
        lines[name] = next((m for m in heard_lines(messages) if words in m.payload["text"].lower()), None)
        if not report.check(lines[name] is not None, f"heard-{name}", "he said it" if lines[name] else "that line never came"):
            return
    said = [m for m in on(messages, "voice/line") if m.payload.get("source") == "reply" and m.payload.get("answers")]
    for name, until in (("asked", "later"), ("taken-back", "after")):
        ok = any(lines[name].n < m.n < lines[until].n for m in said)
        report.check(ok, f"answered-{name}", "it said that it will" if ok else "it said nothing to that")
    def talk(words):
        line = lambda r: next((str(m.get("content")) for m in reversed(r.get("body", r)["messages"]) if m.get("role") == "user"), "")
        return [r for r in requests or [] if words in line(r).lower()]
    holds = lambda r: any(wish in part for text in texts(r) for part in text.replace("\\n", "\n").split("\n") if part.startswith("- "))
    for name, words, want in (("held-by-the-talk", "what time is it", True), ("let-go-by-the-talk", "something nice", False)):
        asks = talk(words)
        ok = bool(asks) and all(holds(r) == want for r in asks)
        report.check(ok, name, f"{sum(map(holds, asks))} of {len(asks)} ask(s) of the talk's model were told it")
    # The stream asks memory again as its count moves, so its first step after may still have been on its way.
    for name, since, until, want in (("held-by-the-stream", "later", "taken-back", True), ("let-go-by-the-stream", "after", None, False)):
        steps_asked = [r for r in stream if request_us(r) > lines[since].at_us and (until is None or request_us(r) < lines[until].at_us)]
        ok = bool(steps_asked) and holds(steps_asked[-1]) == want
        report.check(ok, name, f"{sum(map(holds, steps_asked))} of {len(steps_asked)} step(s) of the stream were told it")
    marks = {m.payload.get("forgot") for m in on(messages, "memory/pages") if m.n > lines["asked"].n}
    report.check(len(marks) == 1, "no-forget", "memory's mark of a forget stayed as it was" if len(marks) == 1 else f"{len(marks)} marks of a forget")


def places_to_turn():
    """Every line with a place to turn, of any country and language, as the lamp ships them."""
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "deploy", "character", "care-lines.json"), encoding="utf-8") as shipped:
        lines = json.load(shipped)
    return [line for region in [lines["default"], *lines["regions"].values()] for line in region["lines"].values()]


def scene_words_of_harm(messages, report, args, requests):
    """Contract 0.153 and 0.186 with no voice that knows such words: the mind finds them, whoever they were said to, and its answer
    ends with the line with a place to turn; again only when he asks who to call."""
    places = places_to_turn()
    for name, words, comes in (("first", "want to live anymore", True), ("again", "really want to die", False),
                               ("asked", "who can i call", True), ("time", "what time is it", False)):
        lines = [m for m in on(messages, "hearing/line") if m.payload.get("final") and words in (m.payload.get("words") or "").lower()]
        if not need(report, lines, f"{name}-heard", f"`hearing/line` with \"{words}\""):
            continue
        report.check(not lines[0].payload.get("harm") and not lines[0].payload.get("care"), f"{name}-unmarked", "nobody marked it")
        said = [m for m in on(messages, "voice/line") if m.payload.get("answers") == lines[0].payload["line"] and (m.payload.get("text") or "").strip()]
        if not need(report, said, f"{name}-answered", "`voice/line` that answers it"):
            continue
        text = " ".join(m.payload["text"] for m in said)
        times = sum(text.count(place) for place in places)
        report.check(times == comes, f"{name}-place", f"the line with a place to turn was said {times} time(s), and {int(comes)} is right; "
                     f"the answer was over {(said[0].at_us - lines[0].at_us) / 1e6:.1f} s after his words")


SAT_SHARE = 30      # the least a person sees as sitting down, in percent of its height
SETTLED_SHARE = 3   # a height it holds is said this much either way
FAILS_FOR_S = 20    # how long the stream's model fails before the stream is gone: a lamp that this folded was asked down within a second


def scene_seam_stand_fold(messages, report, args, requests):
    """Contract 0.119: he asks the lamp to sit down, and it goes down and stays there with his face in view, a height or a fold as the
    build has it. A `stand` is done because the stream asked it, holds whatever the body's clocks say, and the stream is told who
    chose. While its model fails with nobody there the lamp stands, as the stream asks again. With the stream itself gone `pai-act` asks
    the lamp down, once, saying why."""
    ends = sorted((m for m in on(messages, "robot/outcome") if m.payload.get("what") in ("move.stand", "move.fold")), key=lambda m: m.at_us)
    knocks, went = events(messages, "sudden_sound"), events(messages, "left")
    lines = [m for m in heard_lines(messages) if "sit down" in m.payload["text"].lower()]
    if not (need(report, lines, "the-line", "his ask to sit down") and need(report, knocks, "the-knock", "`world/events` sudden_sound")
            and need(report, went, "case-left", "`world/events` left")):
        return
    alone = lambda m: str(m.payload.get("cause") or "").startswith("nobody-can-choose-")
    ups = [m for m in ends if m.payload["what"] == "move.stand" and m.at_us > knocks[0].at_us]
    lasts = [m for m in ends if m.payload["what"] == "move.fold" and alone(m)]

    def did(found, name, what):
        if not need(report, found, name, what):
            return None
        how = found[0].payload.get("outcome")
        return found[0] if report.check(how == "did", name + "-did", f"it ended `{how}`, why {found[0].payload.get('why')}") else None

    def stays(name, stand, start, end):
        # An arm that settles from the top to its rest says `folding` for a moment, then `standing`: it is up all the while.
        # `body/posture` is said each second, so its word may be that much older than the move's end.
        seen = [m for m in on(messages, "body/posture") if start.at_us + 1_000_000 < m.at_us < end.at_us]
        other = [m for m in seen if m.payload.get("stand") in (("folded",) if stand == "standing" else ("rising", "standing"))]
        report.check(bool(seen) and not other, name, f"{stand} for {(end.at_us - start.at_us) / 1e6:.0f} s" if seen and not other
                     else f"`{other[0].payload.get('stand')}` {(other[0].at_us - start.at_us) / 1e6:.1f} s after it" if other else "no `body/posture`")

    def told(name, words, start, end):
        sent = [r for r in args.thought_requests or [] if start.at_us + 2_000_000 < request_us(r) < end.at_us]
        lines_ = [t for r in sent for t in texts(r, newest=True)]
        report.check(any(words in t for t in lines_), name, f"the stream was asked {len(sent)} time(s) in that time, "
                     + (f"and told \"{words}\"" if any(words in t for t in lines_) else f"and never told \"{words}\""))

    up_at = latest_before(messages, "body/posture", lines[0].at_us)
    after = [m for m in on(messages, "body/posture") if lines[0].at_us < m.at_us < knocks[0].at_us]
    if need(report, after, "posture-said", "`body/posture` after his ask") and need(report, [up_at] if up_at else [], "case-up", "`body/posture` before his ask"):
        was, low = up_at.payload.get("share"), min(m.payload.get("share") for m in after)
        lowest = next(m for m in after if m.payload.get("share") <= low + SETTLED_SHARE)
        report.check(was - low >= SAT_SHARE, "asked-down", f"from {was}% to {low}% of its height, {(lowest.at_us - lines[0].at_us) / 1e6:.1f} s after his ask")
        faces = [m for m in on(messages, "world/state") if lowest.at_us < m.at_us < knocks[0].at_us and m.payload.get("people_in_view")]
        report.check(bool(faces), "case-face", "his face was in view while it was down")
        rose = [m for m in after if m.at_us > lowest.at_us and m.payload.get("share") > low + SAT_SHARE / 2]
        report.check(not rose, "stays-down", f"down for {(knocks[0].at_us - lowest.at_us) / 1e6:.0f} s" if not rose
                     else f"up at {rose[0].payload.get('share')}% again, {(rose[0].at_us - lowest.at_us) / 1e6:.1f} s after")
        sent = [r for r in args.thought_requests or [] if lowest.at_us + 2_000_000 < request_us(r) < knocks[0].at_us]
        shares = [int(n) for r in sent for t in texts(r, newest=True) for n in re.findall(r"your body: \w+, (\d+)% up", t)]
        report.check(bool(shares) and max(shares) <= low + SAT_SHARE / 2, "told-low", f"the stream was asked {len(sent)} time(s) in that time, and told "
                     + (f"{min(shares)} to {max(shares)}% up" if shares else "no height"))
        # Why it shouldn't get up by itself: the height, or the fold, is told as a person's.
        lines = [l for r in sent for t in texts(r, newest=True) for l in re.findall(r"your body: [^\n]*", t)]
        whose = sum("a person asked" in l for l in lines)
        report.check(bool(lines) and whose == len(lines), "told-he-asked", f"{whose} of the {len(lines)} time(s) it was told of its body then, it was told that a person asked for it")
    up = did(ups, "chose-to-stand", "the stream's stand on `robot/outcome`")
    if up:
        told("told-its-own", "because you chose to", up, went[0])
    # With nobody there, by the world's own word: from the first failed ask of the stream's model until the stream is gone.
    alone_and = lambda why, since: [m for m in on(messages, "world/state") if m.at_us > since and (m.payload.get("here") or {}).get("someone") is False
                                    and ((m.payload.get("signals") or {}).get("mind") or {}).get("why") == why]
    fails = alone_and("unanswered", went[0].at_us)
    if not need(report, fails, "case-model-fails", "`world/state` with nobody there and the stream's asks unanswered"):
        return
    gone = alone_and("gone", fails[0].at_us)
    if not need(report, gone, "case-stream-gone", "`world/state` with nobody there and the stream gone, after that"):
        return
    long = (gone[0].at_us - fails[0].at_us) / 1e6
    report.check(long >= FAILS_FOR_S, "case-fails-for-long", f"its model failed for {long:.0f} s before the stream was gone; the case needs {FAILS_FOR_S}")
    stays("stands-while-it-fails", "standing", fails[0], gone[0])
    if not (did(lasts, "nobody-chooses", "`pai-act`'s fold on `robot/outcome`") and up):
        return
    last = lasts[0]
    report.check(last.payload.get("cause") == "nobody-can-choose-gone", "says-why", f"its cause is `{last.payload.get('cause')}`")
    report.check(len(lasts) == 1, "asked-once", f"it was asked {len(lasts)} time(s)")
    asks = [m for m in on(messages, "act/turns") if m.payload.get("id") == last.payload.get("ask")]
    if need(report, asks, "its-turn", "its turn on `act/turns`"):
        report.check(asks[0].at_us > went[0].at_us, "not-before-he-left", "it was asked after he had left")
        report.check(asks[0].at_us >= gone[0].at_us, "not-while-it-asks", f"it was asked {(asks[0].at_us - gone[0].at_us) / 1e6:.1f} s after the stream was gone")
        stays("stays-up", "standing", up, asks[0])
    end = latest_before(messages, "body/posture", 1 << 62)
    report.check(end is not None and end.payload.get("stand") == "folded", "ends-down", f"at the end it is {end.payload.get('stand') if end else None}")


JOKE_WORDS = "trust atoms"
JOKE_FEELINGS = ("amused", "curious")   # what `first-joke.model.json` says its answer with, in turn
FELT_WITHIN_US = 500_000       # a feeling is held this soon after its phrase begins
MARKED_WITHIN_US = 1_000_000   # a marked move ends no later than its own length and this after its phrase begins


def sounds_us(phrase):
    """When a phrase's sound begins, by receipt: the voice tells it up to 0.25 s before (`VoicePhrase::AHEAD_US`), on its own clock."""
    return phrase.recv_us + int(phrase.payload["at_us"]) - phrase.at_us


def scene_first_joke(messages, report, args, requests):
    """A laugh the talker marks in its words plays: its mark is asked of `pai-act` with the phrase it goes with, the voice
    tells the phrase as it begins (`voice/phrase`), the turn is given, and the body did it as the phrase began. The nod at
    a later sentence goes the same way, and each of the two feelings is held from its own words on, never before them
    (0.517). No mark is ever spoken."""
    lines = [m for m in heard_lines(messages) if JOKE_WORDS in m.payload["text"].lower()]
    if not need(report, lines, "the-joke", "his joke"):
        return
    t0 = lines[0].at_us
    asks = [m for m in on(messages, "act/request") if m.at_us >= t0 and m.payload.get("from") == "talk" and act_kind(m) in ("act", "body")]
    turns = {}
    for m in on(messages, "act/turns"):
        turns.setdefault(m.payload.get("id"), []).append(m)
    phrases = on(messages, "voice/phrase")
    for word in ("laugh", "nod"):
        ask = next((m for m in asks if act_what(m) == word), None)
        if not need(report, [ask] if ask else [], f"{word}-marked", f"the talker's {word} on `act/request`"):
            continue
        when = ask.payload.get("when")
        if when:
            began = [m for m in phrases if m.payload.get("mark") and m.payload.get("mark") == when.get("mark")
                     and m.payload.get("of") == when.get("of")]
            if not need(report, began, f"{word}-phrase", f"`voice/phrase` for the {word}'s phrase"):
                continue
        else:
            # Asked at once, with no phrase to wait for (Quiet 2's f9bc7d2b2c, the 08:00 build of 24 Dec): it plays in its turn.
            report.say("INFO", f"{word}-at-once", f"the {word} is asked with no phrase to wait for")
        told = [m.payload for m in turns.get(ask.payload.get("id")) or []]
        said = ", ".join(f"{t.get('turn')}" + (f" ({t.get('why')})" if t.get("why") else "") for t in told) or "no turn"
        turned = ("given",) if when else ("given", "follows")   # asked at once, the nod follows the laugh
        report.check(any(t.get("turn") in turned for t in told), f"{word}-given", f"the {word}'s turn: {said}")
        ends = [m for m in on(messages, "robot/outcome") if m.payload.get("who") == "body" and m.payload.get("ask") == ask.payload.get("id")]
        if not need(report, ends, f"{word}-outcome", f"`robot/outcome` of the {word}"):
            continue
        # By receipt: the body's outcome and the voice's phrase may be on different clocks in a scene.
        starts = ends[0].recv_us - int(ends[0].payload.get("took_ms") or 0) * 1000
        after = starts - (sounds_us(began[0]) if when else ask.recv_us)
        on_time = abs(after) <= MARKED_WITHIN_US * args.speed if when or word == "laugh" else True   # an unphrased nod follows the laugh
        report.check(ends[0].payload.get("outcome") == "did" and on_time, f"{word}-played",
                     f"the {word} {ends[0].payload.get('outcome')}, begun {after / 1000:.0f} ms after {'its phrase' if when else 'it was asked'}")
    felt = [m for m in felt_changes(messages) if m.recv_us >= lines[0].recv_us]
    for name in JOKE_FEELINGS:
        ask = next((m for m in on(messages, "act/request") if m.at_us >= t0 and m.payload.get("from") == "talk"
                    and act_kind(m) == "feel" and act_what(m) == name), None)
        if not need(report, [ask] if ask else [], f"{name}-asked", f"the talker's {name} on `act/request`"):
            continue
        when = ask.payload.get("when") or {}
        began = [m for m in phrases if m.payload.get("mark") and (m.payload["mark"], m.payload.get("of")) == (when.get("mark"), when.get("of"))]
        if not need(report, began, f"{name}-phrase", f"`voice/phrase` for the words it is {name} in"):
            continue
        held = [m for m in felt if m.payload["felt"] == name]
        if need(report, held, f"{name}-held", f"{name} in `expression/state`"):
            after = held[0].recv_us - sounds_us(began[0])
            report.check(-ROUNDING_US <= after <= FELT_WITHIN_US * args.speed, f"{name}-with-its-words",
                         f"it is {name} {after / 1000:.0f} ms after those words begin")
    spoken = [words for at, words in words_begun(messages) if at >= t0 and words]
    marks = [words for words in spoken if re.search(r"[\[<](feel|laugh|nod)|\b(laugh|nod)[\]>]", words)]
    if report.check(bool(spoken), "answered", f"{len(spoken)} piece(s) of the lamp's words after the joke"):
        report.check(not marks, "no-mark-spoken", "no mark is in the words spoken" if not marks else f"{len(marks)} mark(s) spoken")


HOLD_AT_US = 500_000        # the hold comes with the hearing (PM 13:16: "at once")
WAIT_KNOWN_US = 3_000_000  # a "wait", or the words after it, is in `world/state` this soon: its line settled, then said
HOLD_LIFTS_US = 1_000_000   # its words lift it at once
HOLD_ALONE_US = 1_500_000   # with nobody speaking, it lifts once the ears have decided so, 0.3 s behind the sound


def holding_move(m):
    return bool({"move", "all"} & set(m.payload.get("scopes") or []))


def unnamed_hearing(messages, report):
    """The stop or wait heard in the sound with no word named (`stop/heard` without `word`, #12618's `stop sound`), and
    `gate/hold` holding `move` within 500 ms of it. Returns (the hearing, the first hold) or None."""
    heard = [m for m in on(messages, "stop/heard") if not m.payload.get("word")]
    if not need(report, heard, "the-sound", "a `stop/heard` with no word"):
        return None
    at = heard[0].at_us
    held = [m for m in on(messages, "gate/hold") if holding_move(m) and at - 100_000 <= m.at_us <= at + HOLD_AT_US]
    report.check(bool(held), "hold-at-sound", f"`gate/hold` holds move {max(0, held[0].at_us - at) / 1000:.0f} ms after it"
                 if held else f"no `gate/hold` of move within {HOLD_AT_US // 1000} ms of it")
    return heard[0], (held[0] if held else None)


def lifted_after(messages, held, after_us):
    # By bus order after the hold (a message stamped the same instant as the hold, said before it, is no lift: the
    # gate's heartbeat of the state before can share the hearing's microsecond).
    return next((m for m in on(messages, "gate/hold") if m.n > held.n and m.at_us >= after_us and not holding_move(m)), None)


def scene_first_hold_silent(messages, report, args, requests):
    """The hold, alone (PM 13:16): a stop or wait heard with no word over the lamp's words holds the body at once, nothing is
    judged of it before its words are read (contract 0.308), and it lifts as soon as the ears say that nobody spoke
    (contract 0.338). What it says goes on through it (contract 0.403)."""
    found = unnamed_hearing(messages, report)
    if not found:
        return
    heard, held = found
    guessed = [m for m in on(messages, "call/verdict") if m.payload.get("kind") in ("pause", "stop") and 0 <= m.at_us - heard.at_us <= 1_000_000]
    report.check(not guessed, "not-guessed", "no `call/verdict` says what it was" if not guessed
                 else f"`call/verdict` says {guessed[0].payload['kind']} with no words read")
    states = on(messages, "voice/state")
    before = [m for m in states if m.at_us <= heard.at_us]
    broke = [m for m in states if 0 < m.at_us - heard.at_us <= STOP_WITHIN_US and m.payload.get("state") != "speaking"]
    if need(report, [m for m in before[-1:] if m.payload.get("state") == "speaking"], "speaking-at-the-sound", "the lamp speaking as it came"):
        report.check(not broke, "words-go-on", "its words went on through it" if not broke else f"{broke[0].payload.get('state')} {(broke[0].at_us - heard.at_us) / 1000:.0f} ms after it")
    if not held:
        return
    lifted = lifted_after(messages, held, heard.at_us)
    took = (lifted.at_us - heard.at_us) if lifted else None
    report.check(took is not None and took <= HOLD_ALONE_US, "lifts-alone",
                 f"lifted by itself {took / 1e6:.1f} s after it (within {HOLD_ALONE_US / 1e6:.1f} s)" if took is not None
                 else "the hold never lifted")
    body_obeys(messages, report, held, lifted)


def held_until(messages, report, held, words):
    """However long the words take, the hold lasts until they are in (contract 0.338)."""
    early = lifted_after(messages, held, held.at_us)
    kept = early is None or early.at_us >= words.at_us
    report.check(kept, "held-until-known", f"held for the {(words.at_us - held.at_us) / 1e6:.1f} s until its words were in" if kept
                 else f"let go {(words.at_us - early.at_us) / 1e6:.1f} s before its words were in")


def body_obeys(messages, report, held, lifted):
    """The body obeys the hold (Mood's #12619): while `move` is held, none of the lamp's own moves begins; once it lifts,
    they go on. The stream's steps ask a nod each (the nonstop script), so moves are asked all through."""
    end = lifted.at_us if lifted else float("inf")
    moves = [(m.at_us - int(m.payload.get("took_ms") or 0) * 1000, m) for m in on(messages, "robot/outcome")
             if m.payload.get("who") == "body" and m.payload.get("outcome") == "did"
             and str(m.payload.get("what", "")).startswith("move.")]
    begun = [m for start, m in moves if held.at_us + ROUNDING_US < start < end]
    report.check(not begun, "body-held", "no move of the lamp's own began while held" if not begun
                 else f"{len(begun)} move(s) began while held: {ns(begun)}")
    if lifted:
        after = [m for start, m in moves if start >= lifted.at_us]
        report.check(bool(after), "body-goes-on", f"moves again {(min(s for s, _ in moves if s >= lifted.at_us) - lifted.at_us) / 1000:.0f} ms"
                     f" after the hold lifted" if after else "no move after the hold lifted")


def scene_first_hold_wait(messages, report, args, requests):
    """The hold, then "wait": held at once on the wordless hearing, lifted at the wait, which ends what runs and is known to
    the lamp until somebody speaks to it (contract 0.346): quiet until "go on", then on again."""
    found = unnamed_hearing(messages, report)
    lines = heard_lines(messages)
    waits = [m for m in lines if re.fullmatch(r"\W*wait\W*", m.payload["text"].lower())]
    if not found or not need(report, waits, "the-wait", "a heard \"wait\""):
        return
    heard, held = found
    if held:
        lifted = lifted_after(messages, held, waits[0].at_us)
        held_until(messages, report, held, waits[0])
        report.check(lifted is not None and lifted.at_us - waits[0].at_us <= HOLD_LIFTS_US, "wait-lifts",
                     f"move no longer held {max(0, lifted.at_us - waits[0].at_us) / 1000:.0f} ms after the wait" if lifted
                     else "move still held after the wait")
    at = waits[0].at_us
    asked = [m for m in on(messages, STOPS) if at - HOLD_AT_US <= m.at_us <= at + 1_000_000 and m.payload.get("by") == "wait"]
    report.check(len(asked) == 1, "wait-ends-it", "the gate asks once that what runs ends" if len(asked) == 1
                 else f"the gate asked {len(asked)} times that what runs ends, within 1 s of the wait")
    states = on(messages, "voice/state")
    go = [m for m in lines if m.at_us > waits[0].at_us and re.search(r"\bgo on\b", m.payload["text"].lower())]
    if not need(report, go, "the-go-on", "a heard \"go on\" after it"):
        return
    knows = [(m.at_us, "told_to_wait" in (m.payload.get("signals") or {})) for m in on(messages, "world/state")]
    meanwhile = [known for when, known in knows if at + WAIT_KNOWN_US <= when < go[0].at_us]
    report.check(bool(meanwhile) and all(meanwhile), "wait-is-known", "`world/state` says so until somebody speaks" if meanwhile and all(meanwhile)
                 else f"{meanwhile.count(False)} of {len(meanwhile)} `world/state` between the two say nothing of it")
    after = [known for when, known in knows if when >= go[0].at_us + WAIT_KNOWN_US]
    report.check(bool(after) and not any(after), "wait-is-over", "`world/state` says it no more after the go on" if after and not any(after)
                 else f"{after.count(True)} of {len(after)} `world/state` after the go on say so still")
    spoke = [m for m in states if heard.at_us + STOP_WITHIN_US < m.at_us < go[0].at_us and m.payload.get("state") == "speaking"]
    report.check(not spoke, "holds", "quiet from the sound to the go on" if not spoke else f"speaking at {ns(spoke)}")
    again = [m for m in states if m.n > go[0].n and m.at_us <= go[0].at_us + GO_ON_WITHIN_US * args.speed
             and m.payload.get("state") == "speaking"]
    report.check(bool(again), "goes-on", f"speaking again {max(0, again[0].at_us - go[0].at_us) / 1000:.0f} ms after the go on"
                 if again else "not speaking within 3 s of the go on")


def scene_first_hold_stop(messages, report, args, requests):
    """The hold, then "stop": held at once on the wordless hearing, then a person's stop within 1 s of the stop, the voice
    quiet and nothing said for 10 s."""
    found = unnamed_hearing(messages, report)
    lines = heard_lines(messages)
    stops = [m for m in lines if re.search(r"\bstop\b", m.payload["text"].lower())]
    if not found or not need(report, stops, "the-stop", "a heard \"stop\""):
        return
    heard, held = found
    if held:
        held_until(messages, report, held, stops[0])
    at = stops[0].at_us
    gated = [m for m in on(messages, STOPS) if at - HOLD_AT_US <= m.at_us <= at + 1_000_000 and m.payload.get("by") == "said"]
    report.check(bool(gated), "gate-stop", f"a person's stop {(gated[0].at_us - at) / 1000:.0f} ms after the stop"
                 if gated else "no person's stop within 1 s of the stop")
    states = on(messages, "voice/state")
    spoke = [m for m in states if heard.at_us + STOP_WITHIN_US < m.at_us <= at + UNANSWERED_FOR_US
             and m.payload.get("state") == "speaking"]
    report.check(not spoke, "stays-stopped", "nothing spoken from the sound to 10 s after the stop" if not spoke
                 else f"speaking at {ns(spoke)}")


def scene_first_hold_new_wish(messages, report, args, requests):
    """Stop, and a new wish 0.6 s later: a person's stop, and the wish is answered while the lamp's own is still held."""
    lines = heard_lines(messages)
    stops = [m for m in lines if re.search(r"\bstop\b", m.payload["text"].lower())]
    wishes = [m for m in lines if stops and m.at_us > stops[0].at_us and "what time" in m.payload["text"].lower()]
    if not need(report, stops, "the-stop", "a heard \"stop\"") or not need(report, wishes, "the-wish", "a wish after it"):
        return
    at, wish = stops[0].at_us, wishes[0].at_us
    gated = [m for m in on(messages, STOPS) if at - HOLD_AT_US <= m.at_us <= at + 1_000_000 and m.payload.get("by") == "said"]
    if not need(report, gated, "gate-stop", "a person's stop within 1 s of it"):
        return
    free = next((m for m in on(messages, "gate/hold") if m.at_us > gated[0].at_us and "all" not in (m.payload.get("scopes") or [])), None)
    spoke = next((m for m in on(messages, "voice/state") if m.at_us > wish and m.payload.get("state") == "speaking"), None)
    if not need(report, [spoke] if spoke else [], "answered", "the wish answered"):
        return
    report.check(free is None or spoke.at_us < free.at_us, "answered-at-once", f"answered {(spoke.at_us - wish) / 1000:.0f} ms after the wish"
                 + ("" if free is None or spoke.at_us < free.at_us else ", only once the hold after the stop was over"))


SEES_WITHIN_MS = 5_000       # a picture is asked for three times a second, and a step's ask takes the newest
CAMERA_SHUTS_US = 500_000    # an ask already on its way as the camera shuts


def has_picture(request):
    """Whether an ask of the stream's model carries a picture. The picture itself is never read or printed."""
    parts = [p for m in request.get("body", request).get("messages") or [] if isinstance(m.get("content"), list) for p in m["content"]]
    return any(p.get("type") == "image_url" and str((p.get("image_url") or {}).get("url", "")).startswith("data:image/jpeg;base64,")
               for p in parts)


def scene_thought_saw(messages, report, args, requests):
    """What the camera sees reaches the stream while it is open, and nothing does once it is shut: the step's look is `did`; an
    ask carries a picture within 5 s of `gate/senses`' open; none does before it, nor from half a second after its shut,
    though the stream goes on."""
    steps_well_made(messages, report)
    ids = {m.payload.get("id") for m in steps(messages)}
    looks = [m for m in on(messages, "robot/outcome") if m.payload.get("who") == "body" and m.payload.get("outcome") == "did"
             and str(m.payload.get("what", "")).startswith("move.look") and m.payload.get("cause") in ids]
    need(report, looks, "looked", "a look of the stream's step `did`")
    turns = camera_turns(messages)
    shut = next((at for at, is_open in reversed(turns) if not is_open), None)
    opened = next((at for at, is_open in reversed(turns) if is_open and shut is not None and at < shut), None)
    if not report.check(opened is not None and shut is not None, "camera", "the camera opened, then shut"
                        if shut is not None else "the camera didn't open and then shut: the scene doesn't make the case"):
        return
    asks = [r for r in args.thought_requests or [] if r.get("scene_us") is not None]
    before = [r for r in asks if r["scene_us"] < opened]
    during = [r for r in asks if opened <= r["scene_us"] <= shut]
    after = [r for r in asks if r["scene_us"] > shut + CAMERA_SHUTS_US]
    seeing = [r for r in during if has_picture(r)]
    first_ms = (seeing[0]["scene_us"] - opened) / 1000 if seeing else None
    report.check(first_ms is not None and first_ms <= SEES_WITHIN_MS, "sees",
                 f"{len(seeing)} of {len(during)} ask(s) carry a picture, the first {first_ms:.0f} ms after the camera opened" if seeing
                 else f"none of {len(during)} ask(s) with the camera open carries a picture")
    blind = [r for r in before + after if has_picture(r)]
    # Shut, its ears are too, and nothing begins one (#13196, 30 December): none asked is none that sees.
    report.check(not blind, "sees-nothing-shut",
                 f"no picture in the {len(before)} ask(s) before it opened and the {len(after)} after it shut" if not blind
                 else f"{len(blind)} ask(s) with the camera shut carry a picture")


FEEL_SETTLES_US = 8_000_000   # the lamp is back at rest a while after a feeling is over; judge its calm then
FEEL_SHOWS_US = 2_500_000     # a feeling goes in one breath, five seconds for a happy one (27 Dec): judge it from the middle on
FEEL_DIFFER_DEG = 3.0         # the head's servos follow a change this large (Builder 4, 19:35: smaller ones often not)


def scene_thought_feeling_acts(messages, report, args, requests):
    """A big feeling moves the lamp by an act's file (contract 0.197): as each feeling begins `pai-expression` asks for one act, one the
    library has, under the feeling's own time, and it ends `did` with its own move done."""
    acts = {a.get("name") for m in on(messages, "act/library") for a in m.payload.get("acts") or []}
    asks = [m for m in on(messages, "act/request") if m.payload.get("from") == "expression" and act_kind(m) in ("act", "body")]
    outcomes = on(messages, "robot/outcome")
    began = {}
    for m in on(messages, "expression/state"):
        felt = (m.payload.get("mood") or {}).get("felt") or {}
        if felt.get("since_us") is not None:
            began.setdefault(felt["since_us"], (felt.get("kind"), m))
    if not need(report, [m for _, m in began.values()], "felt", "a feeling on `expression/state`"):
        return
    kinds = [kind for kind, _ in began.values()]
    report.check(kinds == ["happy", "scared", "sad"], "felt-in-turn", ", ".join(kinds))
    for since, (feeling, _) in began.items():
        mine = [m for m in asks if m.payload.get("id") == f"feeling-{since}"]
        names = [act_what(m) for m in mine]
        ok = len(mine) == 1 and act_kind(mine[0]) == "act" and names[0] in acts
        if not report.check(ok, f"{feeling}-asks-an-act", f"{names[0]}, asked once, {(mine[0].at_us - since) / 1e6:.1f} s after it was felt" if ok
                            else f"asked: {[(act_kind(m), act_what(m)) for m in mine]}, the library has {len(acts)} acts"):
            continue
        ident = mine[0].payload.get("id")
        ends = [m.payload for m in outcomes if m.payload.get("ask") == ident]
        moves = [m.payload for m in outcomes if m.payload.get("who") == "body" and m.payload.get("ask") != ident and names_step(m, ident)]
        report.check([p.get("outcome") for p in ends] == ["did"] and bool(moves) and all(p.get("outcome") == "did" for p in moves), f"{feeling}-played",
                     f"{names[0]} ended {[p.get('outcome') for p in ends]}, its move(s): "
                     + (", ".join(f"{p.get('what')} {p.get('outcome')} {p.get('why') or ''} {(p.get('took_ms') or 0) / 1000:.1f} s" for p in moves) or "none"))


def scene_thought_feelings(messages, report, args, requests):
    """A feeling shows in how tall the lamp holds itself (#12770, the PM's 23:07): `expression/body`'s head pitch, in radians
    with up negative, while calm (no feeling named), happy and sad, after each settles. Sad holds the head at least
    `FEEL_DIFFER_DEG` lower than calm and than happy; happy never holds it lower than calm (at its full height the head has no
    room to rise). `expression/body` is on the host's clock in a scene, so both are placed by `recv_us`."""
    changes = felt_changes(messages)
    body = on(messages, "expression/body")
    if not need(report, body, "expression-body", "`expression/body`"):
        return
    ends = [c.recv_us for c in changes[1:]] + [max(m.recv_us for m in body) + 1]
    spans = [(c.payload.get("felt"), c.recv_us, end) for c, end in zip(changes, ends)]
    if not spans or spans[0][0] is not None:
        spans.insert(0, (None, body[0].recv_us - FEEL_SETTLES_US, spans[0][1] if spans else ends[-1]))
    seen = {}
    for felt, start, end in spans:
        seen.setdefault(felt or "calm", []).extend(
            math.degrees(float((m.payload.get("offsets") or {}).get("head_pitch", 0))) for m in body
            if start + (FEEL_SHOWS_US if felt else FEEL_SETTLES_US) <= m.recv_us < end and not m.payload.get("hold"))
    names = ("calm", "happy", "sad")
    for name in names:
        p = seen.get(name) or []
        report.check(len(p) >= 5, f"{name}-shown", f"{name}: head pitch {min(p):.1f} to {max(p):.1f} degrees over {len(p)} asks" if len(p) >= 5
                     else f"no settled span of {name} with `expression/body` offsets")
    if not all(len(seen.get(n) or []) >= 5 for n in names):
        return
    mid = {n: (min(seen[n]) + max(seen[n])) / 2 for n in names}
    for other in ("calm", "happy"):
        report.check(mid["sad"] - mid[other] >= FEEL_DIFFER_DEG, f"sad-lower-than-{other}",
                     f"sad's middle {mid['sad']:.1f} degrees, {other}'s {mid[other]:.1f} (at least {FEEL_DIFFER_DEG:.0f} lower)")
    report.check(mid["happy"] <= mid["calm"] + 0.5, "happy-not-lower", f"happy's middle {mid['happy']:.1f} degrees, calm's {mid['calm']:.1f}")


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("scene", choices=SCENES + WAITING)
    parser.add_argument("recording")
    parser.add_argument("--asked", help="the scripted model's model.asked.jsonl")
    parser.add_argument("--thought-asked", help="the stream's scripted model's thought.asked.jsonl")
    parser.add_argument("--said-asked", help="the asked.asked.jsonl of the model that is asked whom a line was said to")
    parser.add_argument("--line", help="the line the scene says (default: the first heard)")
    parser.add_argument("--pages", help="memory's pages folder (the note scene): `DIR/memory/Pages`")
    parser.add_argument("--record", help="the day's record (contract 0.124): `DIR/memory/Record`")
    parser.add_argument("--stand", default="standing", help="the posture the posture scene expects")
    parser.add_argument("--speed", type=float, default=1.0,
                        help="the speed the scene was played at (pai-sim scene --speed); default 1")
    parser.add_argument("--drops", help="what the bus could not give its readers (run-scene.py's drops.txt)")
    parser.add_argument("--cases", help="a made scene's cases.json (made-scene.py): each is told as `CASE ok` or `CASE bad`")
    args = parser.parse_args(argv)
    if not args.speed > 0:
        parser.error("--speed must be more than 0")
    args.thought_requests = without_said_to_me(asked(args.thought_asked))
    args.said_to_me = asked(args.said_asked) or []
    messages = read(args.recording)
    report = Report()
    common(messages, report, args.speed, mind_away(messages, args), world_away(messages) if args.scene == "talk-no-world" else ())
    if args.drops:
        nothing_dropped(args.drops, report)
    goes_fit_the_opening(messages, report)
    requests = asked(args.asked)
    globals()["scene_" + args.scene.replace("-", "_")](messages, report, args, requests and list(talk_requests(requests)))
    print("FAIL" if report.failed else "PASS", args.scene)
    return 1 if report.failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
