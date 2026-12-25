#!/usr/bin/env python3
"""The checks after each switch (PM 08:15, #12464), from a bus recording of the lamp: counts and times only.

Record a few minutes on the lamp with `pai-bus record-all REC.jsonl`, play the iMac's lines at it ("Hey Lamp, what time
is it?", later "stop"), then:

    python3 -B -I live-check.py REC.jsonl

It prints no words: no line, no answer, no `seeing` text. Only how many, how fast and which kind, as the rule for the
office lamps asks. Each line is PASS, FAIL or SHOW (a number for a person to judge, such as how robotic it looks).

- **Talk:** each line called by its name, and how soon the voice spoke after it (3 s). Each line heard while the voice
  was speaking, and how soon it rested after it (the stop: 1 s).
- **Sees:** steps whose `seeing` answer is filled; faces tracked, and the head's aims at a face.
- **Thinks:** steps a minute and their causes; the share with no action (rest); the body's and the light's outcomes
  for the steps' asks, by how they went (`did`, `dropped`, `failed`, `cut`).
- **Moves (piece Q):** each kind of body move, how long it took (median, fastest, slowest), and the warmest servo's
  reading at the start, at most and at the end (from the body's `diagnostics`). Run it before and after the moves are
  opened up, on the same lamp, and compare.
- **The done bar (the PM's 14:47), first, as Builder 3's strip counts it (#12644):** "Hey Lamp" answered within 3 s, a
  stop held within 1 s, rest at 90% or more, steps cut under 10%, awake or asleep, restarts, and `pai-act`'s turns given,
  cut and passed by rank. `--bar` prints only this table, for Pipeline after every switch.
- **The seams (the product owner's stage 1, 24 Dec),** the same counts as the `seam-*` scenes: acts done with no turn from
  `pai-act`; asks that never got their own `robot/outcome`; answers to a person's line, asked and never spoken; lines with
  no settled `call/verdict` or more than one. Each is 0 when its seam holds. `--seams` prints only these.
- **Robotic (the PM's 12:49):** the lamp's own lines said again within 10 min (by a hash, never the words), looks at the
  same target in a row, body moves a minute by kind, and the share of steps that end in rest.
"""
import argparse
import hashlib
import json
import os
import sys
from collections import Counter

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import check  # noqa: E402  (the same recording reader as the scenes)

ANSWER_WITHIN_US = 3_000_000
STOP_WITHIN_US = 1_000_000
CUT_SHARE_MOST = 0.10
SEES_SHARE_LEAST = 0.95
EMPTY = {"", "nothing", "none", "-", "n/a"}


def say(word, name, text):
    print(f"{word:4} {name}: {text}")


def voice_changes(messages):
    """(at_us, state) for each change of `voice/state`."""
    out, last = [], None
    for m in check.on(messages, "voice/state"):
        state = m.payload.get("state")
        if state != last:
            out.append((m.at_us, state))
            last = state
    return out


def state_at(changes, at_us):
    state = None
    for at, s in changes:
        if at > at_us:
            break
        state = s
    return state


def first_after(changes, at_us, wanted, within_us):
    for at, s in changes:
        if at_us <= at <= at_us + within_us and s == wanted:
            return at
    return None


def finals(messages):
    seen, out = set(), []
    for m in check.on(messages, "hearing/line"):
        ident = m.payload.get("line")
        if m.payload.get("final") is False or ident in seen:
            continue
        seen.add(ident)
        out.append(m)
    return out


def talk(messages):
    changes = voice_changes(messages)
    lines = finals(messages)
    verdicts = {m.payload.get("line"): m for m in check.on(messages, "call/verdict")}

    def called(m):
        v = verdicts.get(m.payload.get("line"))
        return bool(((v.payload if v else m.payload).get("called") or {}).get("open"))

    asked = [m for m in lines if called(m) and state_at(changes, m.at_us) != "speaking"]
    if asked:
        waits = [first_after(changes, m.at_us, "speaking", ANSWER_WITHIN_US) for m in asked]
        quick = [w - m.at_us for w, m in zip(waits, asked) if w is not None]
        say("PASS" if len(quick) == len(asked) else "FAIL", "talk-answered-3s",
            f"{len(quick)} of {len(asked)} called line(s) answered within 3 s"
            + (f" (after {', '.join(f'{q / 1e6:.1f}' for q in quick)} s)" if quick else ""))
    else:
        say("SHOW", "talk-answered-3s", "no called line while the voice was resting")
    # The stops `pai-mind` judged (Hearing c7986651772): each `call/verdict` of kind stop or pause said while the voice
    # was speaking, timed from the verdict to the voice leaving `speaking`. A final line's words come after a stop has
    # already silenced the lamp, so lines heard while speaking counted talk across it and missed the stops that worked.
    judged = [m for m in check.on(messages, "call/verdict") if m.payload.get("kind") in ("stop", "pause")
              and state_at(changes, m.at_us) == "speaking"]
    if judged:
        left = [next((at for at, s in changes if at >= m.at_us and s != "speaking"), None) for m in judged]
        took = [a - m.at_us for a, m in zip(left, judged) if a is not None and a - m.at_us <= 10_000_000]
        quick = [t for t in took if t <= STOP_WITHIN_US]
        kinds = Counter(m.payload.get("kind") for m in judged)
        say("PASS" if len(quick) == len(judged) else "FAIL", "stop-1s",
            f"{len(quick)} of {len(judged)} stop or pause verdict(s) ({', '.join(f'{k} {v}' for k, v in sorted(kinds.items()))}) "
            f"left speaking within 1 s (ms: {', '.join(f'{t / 1e3:.0f}' for t in sorted(took)) or 'none'}). A stop the iMac "
            "said that `pai-mind` never judged isn't here: compare with its own list")
    else:
        say("SHOW", "stop-1s", "no stop or pause verdict while the voice was speaking")


def sees(messages, steps):
    filled = [m for m in steps if str((m.payload.get("answers") or {}).get("seeing", "")).strip().lower() not in EMPTY]
    # Nearly all: a step's "nothing" in an empty room is a fair answer (Pipeline c7985112673: 1416 of 1423 read as a FAIL).
    say("PASS" if steps and len(filled) >= SEES_SHARE_LEAST * len(steps) else "FAIL" if steps else "SHOW", "sees-in-steps",
        f"{len(filled)} of {len(steps)} step(s) with a `seeing` answer (words not shown: a person reads them on the screen)")
    looks = check.on(messages, "humans/faces/tracked")
    with_face = [m for m in looks if m.payload.get("faces")]
    aims = [m for m in check.on(messages, "body/gaze_command") if (m.payload.get("target") or m.payload.get("face"))]
    say("SHOW", "faces", f"{len(with_face)} of {len(looks)} look(s) had a face; {len(aims)} aim(s) of the head at one")


def thinks(messages, steps):
    if not steps:
        say("FAIL", "steps", "no `thought/step` in the recording")
        return
    span = max(1, steps[-1].at_us - steps[0].at_us)
    causes = Counter(m.payload.get("cause") for m in steps)
    say("SHOW", "steps", f"{len(steps)} step(s), {len(steps) / (span / 60e6):.1f} a minute; causes {dict(causes)}")
    rest = [m for m in steps if not m.payload.get("actions")]
    say("SHOW", "rest", f"{len(rest)} of {len(steps)} step(s) with no action ({100 * len(rest) // len(steps)}%)")
    kinds = Counter(a.get("kind") for m in steps for a in m.payload.get("actions") or [])
    say("SHOW", "actions", f"{dict(kinds)}")
    ids = {m.payload.get("id") for m in steps}
    def of_a_step(cause):
        cause = str(cause or "")
        return cause in ids or cause.rsplit("-", 1)[0] in ids  # an action's ask is the step's id with its place

    outcomes = [m for m in check.on(messages, "robot/outcome")
                if m.payload.get("who") in ("body", "light") and of_a_step(m.payload.get("cause"))]
    went = Counter((m.payload.get("who"), m.payload.get("outcome")) for m in outcomes)
    cut = sum(n for (_, o), n in went.items() if o == "cut")
    did = sum(n for (_, o), n in went.items() if o == "did")
    if outcomes:
        say("PASS" if did and cut <= CUT_SHARE_MOST * len(outcomes) else "FAIL", "moves-did",
            f"{did} of {len(outcomes)} body and light outcome(s) `did`, {cut} cut: {dict(sorted(went.items()))}")
    else:
        say("FAIL" if kinds.get("body") or kinds.get("light") else "SHOW", "moves-did",
            "no body or light outcome for the steps' asks")


def moves(messages):
    """Piece Q (PM 10:05): how long each kind of move took on the body, and how warm the warmest servo got. Before and
    after the moves are opened up, on the same lamp: a peek, a lean and a turn to someone, then ten lively minutes."""
    took = {}
    for m in check.on(messages, "robot/outcome"):
        p = m.payload
        if p.get("who") != "body" or p.get("took_ms") is None:
            continue
        took.setdefault(p.get("what") or "?", []).append((int(p["took_ms"]), p.get("outcome")))
    for what, rows in sorted(took.items()):
        ms = sorted(t for t, _ in rows)
        ways = Counter(o for _, o in rows)
        say("SHOW", "move-time", f"{what}: {len(ms)}, median {ms[len(ms) // 2]} ms, fastest {ms[0]}, slowest {ms[-1]} "
            f"({', '.join(f'{k} {v}' for k, v in sorted(ways.items()))})")
    if not took:
        say("SHOW", "move-time", "no body outcome with `took_ms`")
    warm = []
    for m in check.on(messages, "diagnostics"):
        if m.payload.get("name") != "body":
            continue
        facts = {kv.get("key"): kv.get("value") for kv in m.payload.get("values") or []}
        try:
            warm.append((m.at_us, int(float(facts["warmest_reading"])), facts.get("warmest_joint")))
        except (KeyError, TypeError, ValueError):
            pass
    if warm:
        top = max(warm, key=lambda w: w[1])
        say("SHOW", "warmest", f"warmest servo reading {warm[0][1]} at the start, {top[1]} at most ({top[2]}, "
            f"{(top[0] - warm[0][0]) / 60e6:.1f} min in), {warm[-1][1]} at the end, over {(warm[-1][0] - warm[0][0]) / 60e6:.1f} min")
    else:
        say("SHOW", "warmest", "no body `diagnostics` with a warmest reading")


def seams(messages):
    """Stage 1's seams, counted on a lamp's own recording. SHOW, not FAIL: they go down build by build."""
    if not check.on(messages, "act/turns"):
        say("SHOW", "seams", "no `act/turns`: the build has no `pai-act`, or it gave no turn")
        return
    acts, free = check.acts_done(messages), check.turnless(messages)
    say("SHOW", "seam-1-turns", f"{len(free)} of {len(acts)} acts done with no turn from `pai-act`"
        + (f": {check.acts_by_actor(free)}" if free else ""))
    asked = check.asks_ended(messages)
    lost = check.unended(asked)
    say("SHOW", "seam-3-ends", f"{sum(not ends for _, ends, _ in asked)} of {len(asked)} asks with no `robot/outcome` of their own"
        + (f": {lost}" if lost else "") + f"; {sum(len(ends) > 1 for _, ends, _ in asked)} ended more than once")
    # An answer to a person: a talk that names the line it answers.
    turns = {}
    for m in check.on(messages, "act/turns"):
        turns.setdefault(m.payload.get("id"), []).append(m.payload)
    answers = [m for m, _, _ in asked if check.act_kind(m) == "talk" and (m.payload.get("action") or {}).get("answers")]
    never = [m for m in answers if not any(t.get("turn") == "given" for t in turns.get(m.payload.get("id"), []))]
    whys = Counter(t.get("why") for m in never for t in turns.get(m.payload.get("id"), [])[-1:])
    say("SHOW", "seam-1-answers", f"{len(never)} of {len(answers)} answers to a person's line never got a turn"
        + (f" ({', '.join(f'{k} {v}' for k, v in whys.most_common())})" if never else ""))
    # Seam 2: one settled verdict for each final line (contract 0.114).
    finals_ = {m.payload.get("line") for m in check.on(messages, "hearing/line") if m.payload.get("final") is True}
    settled = Counter(m.payload.get("line") for m in check.on(messages, "call/verdict") if m.payload.get("settled") is True)
    if not settled:
        say("SHOW", "seam-2-verdicts", f"no settled `call/verdict` for {len(finals_)} lines: a build before 0.114")
        return
    none, more = sum(not settled[i] for i in finals_), sum(settled[i] > 1 for i in finals_)
    say("SHOW", "seam-2-verdicts", f"of {len(finals_)} lines, {none} with no settled verdict, {more} with more than one")


LOOKS = ("look_at_face", "look_left", "look_right", "look_up", "look_down", "glance", "peek")
REPEAT_WITHIN_US = 600_000_000   # #12595's ten minutes


def robotic(messages, steps):
    """The repeat and "robotic" counts (the PM's 12:49): the lamp's own lines said again within ten minutes, compared by a
    hash of their words, never printed; looks at the same target in a row; body moves a minute; the share of steps that
    end in rest. Times are the recorder's (`recv_us`), the one clock every message shares (Pipeline c7982624621: the
    stamps mix the lamp's clocks)."""
    said = [(m.recv_us, hashlib.sha256(" ".join(str(m.payload.get("text", "")).lower().split()).encode()).hexdigest()[:12])
            for m in check.on(messages, "voice/line") if m.payload.get("by", "lamp") == "lamp" and m.payload.get("text")]
    again = sum(1 for k, (at, h) in enumerate(said) if any(h2 == h and at - at2 <= REPEAT_WITHIN_US for at2, h2 in said[:k]))
    kinds = Counter(h for _, h in said)
    say("SHOW", "repeats", f"{again} of the lamp's {len(said)} line(s) said again within 10 min; the most said line "
        f"{max(kinds.values()) if kinds else 0} time(s); {len(kinds)} different line(s)" if said
        else "no `voice/line` of the lamp's: it spoke no line in this recording")
    body = [m for m in check.on(messages, "robot/outcome") if m.payload.get("who") == "body"]
    did = [m for m in body if m.payload.get("outcome") == "did"]
    looks = [m for m in body if str(m.payload.get("what", "")).removeprefix("move.") in LOOKS]
    target = lambda m: (str(m.payload.get("what")), str(m.payload.get("at") or m.payload.get("target") or ""))
    runs, run = [], 1
    for a_, b_ in zip(looks, looks[1:]):
        if target(a_) == target(b_):
            run += 1
        else:
            runs.append(run)
            run = 1
    if looks:
        runs.append(run)
    looks_did = sum(1 for m in looks if m.payload.get("outcome") == "did")
    say("SHOW", "same-look", f"{len(looks)} look(s) asked, {looks_did} did; {sum(r - 1 for r in runs)} at the same target as "
        f"the one before; longest run {max(runs) if runs else 0}")
    times = [m.recv_us for m in messages if m.recv_us]
    span = (max(times) - min(times)) / 60e6 if times else 0
    by = Counter(f"{m.payload.get('what', '?')} {m.payload.get('outcome', '?')}" for m in body)
    say("SHOW", "moves-a-minute", f"{len(body) / span:.1f} asked and {len(did) / span:.1f} did a minute over {span:.1f} min"
        + (" (" + ", ".join(f"{k} {v}" for k, v in by.most_common(6)) + ")" if by else "") if span else "no recording span")
    rest = [m for m in steps if not (m.payload.get("actions") or [])]
    say("SHOW", "rest-share", f"{len(rest)} of {len(steps)} step(s) end in rest ({100 * len(rest) / len(steps):.0f}%)"
        if steps else "no `thought/step`")


CALL_PIECES_US = 4_000_000      # name/heard pieces this close are one call (Builder 3's strip, #12644)
ANSWER_LOOK_US = 10_000_000     # no answer in 10 s: unanswered
STOP_PIECES_US = 2_000_000
REST_SHARE_LEAST = 0.90
STEP_CUT_MOST = 0.10
RANKS = {"app": 2, "attention": 3, "talk": 4, "thought": 5, "expression": 6}


def groups(times, apart):
    out = []
    for t in sorted(times):
        if not out or t - out[-1] >= apart:
            out.append(t)
    return out


def step_numbers(steps):
    """{run: [n]} from `thought/step` ids, `{run}-{n}`: a step is numbered when it begins, and a cut step's number never
    reaches the bus, so the numbers missing within a run are the steps cut (or failed) before they ended."""
    runs = {}
    for m in steps:
        run, _, n = str(m.payload.get("id", "")).rpartition("-")
        if n.isdigit():
            runs.setdefault(run, []).append(int(n))
    return runs


# Programs that run on a timer and end: a new start of one is its schedule, not a restart.
PLANNED_RUNS = ("selftest",)
OPENING_US = 5_000_000   # kept values reach a new recorder within its first seconds


def done_bar(messages, steps, rows):
    """The done bar as one table (the PM's 14:47 on #12464), from the recording and on the recorder's clock (`recv_us`),
    each line the same as Builder 3's strip on Inside the lamp (#12644): "Hey Lamp" to the first answer, stop to the hold,
    the rest share, the cut share, restarts, and `pai-act`'s turns given and cut by rank."""
    print("--- the done bar")
    t = lambda m: m.recv_us

    # "Hey Lamp" answered within 3 s: from each call (name/heard, pieces within 4 s one call) to the first answer:
    # `pai-talk`'s turn given, the voice's outcome less its time, or the voice speaking.
    calls = groups([t(m) for m in check.on(messages, "name/heard")], CALL_PIECES_US)
    answers = sorted([t(m) for m in check.on(messages, "act/turns") if m.payload.get("from") == "talk" and m.payload.get("turn") == "given"]
                     + [t(m) - 1000 * int(m.payload.get("took_ms") or 0) for m in check.on(messages, "robot/outcome")
                        if m.payload.get("who") == "voice" and m.payload.get("outcome") == "did"]
                     + [at for at, s in [(t(m), m.payload.get("state")) for m in check.on(messages, "voice/state")] if s == "speaking"])
    waits = []
    for c in calls:
        first = next((a for a in answers if c <= a <= c + ANSWER_LOOK_US), None)
        waits.append(None if first is None else first - c)
    quick = [w for w in waits if w is not None and w <= ANSWER_WITHIN_US]
    said = sorted(f"{w / 1e6:.1f}" for w in waits if w is not None)
    say("PASS" if calls and len(quick) == len(calls) else "FAIL" if calls else "SHOW", "bar-hey-lamp-3s",
        f"{len(quick)} of {len(calls)} call(s) answered within 3 s (s: {', '.join(said) or 'none'}; "
        f"{sum(w is None for w in waits)} unanswered in 10 s)" if calls else "no `name/heard` in the recording")

    # Stop within 1 s: from each stop/heard (pieces within 2 s one stop) to the gate's hold with a scope or a cut.
    stops = groups([t(m) for m in check.on(messages, "stop/heard")], STOP_PIECES_US)
    held = sorted([t(m) for m in check.on(messages, "gate/hold") if m.payload.get("scopes")]
                  + [t(m) for m in check.on(messages, "robot/outcome") if m.payload.get("outcome") == "cut"])
    took = []
    for st in stops:
        first = next((h for h in held if st <= h <= st + ANSWER_LOOK_US), None)
        took.append(None if first is None else first - st)
    inside = [w for w in took if w is not None and w <= STOP_WITHIN_US]
    ms = sorted(w // 1000 for w in took if w is not None)
    say("PASS" if stops and len(inside) == len(stops) else "FAIL" if stops else "SHOW", "bar-stop-1s",
        f"{len(inside)} of {len(stops)} stop(s) held or cut within 1 s (median {ms[len(ms) // 2] if ms else '-'} ms; "
        f"{sum(w is None for w in took)} with neither in 10 s)" if stops else "no `stop/heard` in the recording")

    # Rest at 90% or more.
    rest = [m for m in steps if not (m.payload.get("actions") or [])]
    share = len(rest) / len(steps) if steps else None
    say("PASS" if share is not None and share >= REST_SHARE_LEAST else "FAIL" if steps else "SHOW", "bar-rest-90",
        f"{len(rest)} of {len(steps)} step(s) ended with no action ({100 * share:.0f}%)" if steps else "no `thought/step`")

    # Steps cut under 10%: the numbers each run began that never reached the bus.
    runs = step_numbers(steps)
    begun = sum(max(ns) - min(ns) + 1 for ns in runs.values())
    missing = sum(max(ns) - min(ns) + 1 - len(set(ns)) for ns in runs.values())
    say("PASS" if begun and missing <= STEP_CUT_MOST * begun else "FAIL" if begun else "SHOW", "bar-steps-cut-10",
        f"{missing} of {begun} step(s) begun never ended ({100 * missing / begun:.0f}%: cut, failed or refused, from the step "
        f"numbers missing within each run)" if begun else "no numbered `thought/step`")

    # Awake or asleep.
    states = [bool(m.payload.get("asleep")) for m in check.on(messages, "mood/state") or check.on(messages, "thought/state")]
    say("SHOW", "bar-awake", f"asleep in {sum(states)} of {len(states)} state message(s), now {'asleep' if states[-1] else 'awake'}"
        if states else "no `mood/state` or `thought/state`")

    # Restarts: the recorder marks a message whose publisher began again (`restarted`). A boot id is kept per publisher,
    # one per source and topic (Pipeline, on the kept move-build recording: every (source, boot id) pair has exactly one
    # topic, and several sources say the same topic, like `robot/outcome`), so a change is one (source, topic)'s boot id changing over the recording, in the recorder's order; it is counted under its source.
    # Keyed on the source alone, one source's interleaved topics looked like 440017 reboots (PM 16:51 had 152 boot ids).
    # The self-test is a timer's run that starts, says its result and ends: each run is a new publisher by design, so its
    # starts are shown apart and fail nothing (Pipeline on the soak: its 2 restarts and 1 boot id change were its runs).
    planned = lambda r: (r["header"].get("source") or "") in PLANNED_RUNS
    runs = sum(1 for r in rows if r.get("restarted") and planned(r))
    rows = [r for r in rows if not planned(r)]
    # A topic's kept value is handed to the recorder first, from whichever process wrote it last. If that process was
    # replaced before the recording began, the next message comes "restarted", with another boot id: no restart inside the
    # recording (Pipeline, `cdef0d4c1d`: `pai-eyes`, one process since before it). A kept value that had expired is not
    # written at all, and its mark passes to the topic's first row (the bus's `subscribe.rs`, `owed`). So a mark on a
    # topic's first row, or right after its opening kept value, says nothing of the recording. The first kind is counted
    # apart: a real restart shows on the source's topics that were heard before it. A boot id is made for each publisher,
    # so a source's topics never share one and can't be compared.
    # apart too: a mark right after an opening message, since a program that spoke once and then restarted looks the same.
    seen, opening, real, first_marks, after_opening = Counter(), {}, [], Counter(), Counter()
    last, reboots, kept = {}, Counter(), {}
    ordered = sorted(rows, key=lambda r: r.get("n", 0))
    began = min((r.get("recv_us") or 0 for r in ordered), default=0)
    for r in ordered:
        source, topic, boot = r["header"].get("source") or "?", r["header"].get("topic"), r["header"].get("boot")
        key = (source, topic)
        after_kept = seen[key] == 1 and opening[key] - began <= OPENING_US
        if r.get("restarted"):
            if not seen[key]:
                first_marks[source] += 1
            elif after_kept:
                after_opening[source] += 1
            else:
                real.append(r)
        if boot:
            kept.setdefault(boot, set()).add(source)
            if key in last and last[key] != boot and not (after_kept and r.get("restarted")):
                reboots[source] += 1
            last[key] = boot
        opening.setdefault(key, r.get("recv_us") or 0)
        seen[key] += 1
    again = Counter(r["header"].get("source") or r["header"].get("topic") for r in real)
    say("PASS" if not again and not reboots else "FAIL", "bar-restarts",
        f"{sum(again.values())} publisher restart(s)" + (f" ({', '.join(f'{k} {v}' for k, v in again.most_common())})" if again else "")
        + f"; {sum(reboots.values())} boot id change(s) on a topic"
        + (f" ({', '.join(f'{k} {v}' for k, v in reboots.most_common(5))})" if reboots else "")
        + f"; {len(kept)} boot id(s) among the sources"
        + (f"; {sum(first_marks.values())} mark(s) on a topic's first row, not judged"
           f" ({', '.join(f'{k} {v}' for k, v in first_marks.most_common(5))})" if first_marks else "")
        + (f"; {sum(after_opening.values())} mark(s) right after a topic's opening message, not judged"
           f" ({', '.join(f'{k} {v}' for k, v in after_opening.most_common(5))})" if after_opening else "")
        + (f"; the self-test's timer runs apart ({runs} start(s))" if runs else ""))

    # pai-act's turns by rank: given, follows, waits, passed (and why), and the given ones that ended cut.
    turns = check.on(messages, "act/turns")
    if not turns:
        say("SHOW", "bar-turns", "no `act/turns`: the build has no `pai-act`, or it gave no turn")
        return
    outcome = {}
    for m in check.on(messages, "robot/outcome"):
        for key in (m.payload.get("ask"), m.payload.get("cause")):
            if key:
                outcome.setdefault(str(key), m.payload.get("outcome"))
    by = {}
    for m in turns:
        p = m.payload
        row = by.setdefault(p.get("from") or "?", Counter())
        row[p.get("turn") or "?"] += 1
        if p.get("turn") == "passed":
            row["why " + str(p.get("why"))] += 1
        if p.get("turn") == "given" and outcome.get(str(p.get("id"))) == "cut":
            row["given, cut"] += 1
    for who, row in sorted(by.items(), key=lambda kv: RANKS.get(kv[0], 9)):
        say("SHOW", "bar-turns", f"rank {RANKS.get(who, '?')} {who}: given {row['given']} (cut {row['given, cut']}), "
            f"follows {row['follows']}, waits {row['waits']}, passed {row['passed']}"
            + "".join(f", {k} {v}" for k, v in sorted(row.items()) if k.startswith("why ")))


def raw_rows(path):
    out = []
    with open(path) as f:
        for line in f:
            try:
                row = json.loads(line)
            except ValueError:
                continue
            if isinstance(row, dict) and isinstance(row.get("header"), dict):
                out.append(row)
    return out


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("recording")
    parser.add_argument("--bar", action="store_true", help="only the done bar's table")
    parser.add_argument("--seams", action="store_true", help="only the seams' counts")
    args = parser.parse_args(argv)
    messages = check.read(args.recording)
    if args.seams:
        seams(messages)
        return 0
    steps = check.on(messages, "thought/step")
    done_bar(messages, steps, raw_rows(args.recording))
    if args.bar:
        return 0
    print("--- the seams")
    seams(messages)
    print("--- the rest")
    talk(messages)
    sees(messages, steps)
    thinks(messages, steps)
    moves(messages)
    robotic(messages, steps)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
