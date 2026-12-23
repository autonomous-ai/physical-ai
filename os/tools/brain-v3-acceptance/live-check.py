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
- **Robotic (the PM's 12:49):** the lamp's own lines said again within 10 min (by a hash, never the words), looks at the
  same target in a row, body moves a minute by kind, and the share of steps that end in rest.
"""
import argparse
import hashlib
import os
import sys
from collections import Counter

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import check  # noqa: E402  (the same recording reader as the scenes)

ANSWER_WITHIN_US = 3_000_000
STOP_WITHIN_US = 1_000_000
CUT_SHARE_MOST = 0.10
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
    during = [m for m in lines if state_at(changes, m.at_us) == "speaking"]
    if during:
        rested = [first_after(changes, m.at_us, "resting", STOP_WITHIN_US) for m in during]
        quick = [r - m.at_us for r, m in zip(rested, during) if r is not None]
        say("SHOW", "stop-1s", f"{len(during)} line(s) heard while speaking; resting within 1 s after {len(quick)}"
            + (f" ({', '.join(f'{q / 1e3:.0f}' for q in quick)} ms)" if quick else "")
            + ". The stop is the one the iMac said; the others may be talk across it")
    else:
        say("SHOW", "stop-1s", "no line heard while the voice was speaking")


def sees(messages, steps):
    filled = [m for m in steps if str((m.payload.get("answers") or {}).get("seeing", "")).strip().lower() not in EMPTY]
    say("PASS" if steps and len(filled) == len(steps) else "FAIL" if steps else "SHOW", "sees-in-steps",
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


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("recording")
    args = parser.parse_args(argv)
    messages = check.read(args.recording)
    steps = check.on(messages, "thought/step")
    talk(messages)
    sees(messages, steps)
    thinks(messages, steps)
    moves(messages)
    robotic(messages, steps)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
