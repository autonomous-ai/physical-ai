# journal_filter.py: runs on the lamp beside lamp_loop.py, as the login user (in systemd-journal), over the
# same SSH session. It follows pai-voice's, pai-name's, pai-policy's, pai-mind's, pai-thought's and pai-choice's
# journal and prints, for
# the lines below only, a time, numbers, ids and a fixed code (the old Inside view's rules, and the lines
# pai-mind writes for the journal "never the words": a line's id, how it ended, its times, its acts' count, a
# decision's ids). The text of a line never leaves the lamp: a line no rule knows is dropped here, and a reason
# the rules don't know is "other".
# Output: one "J {json}" line each (sent to standard error, beside the loop's standard output), and "J {}"
# every 5 s, so a closed session ends this within 5 s. Given a time (seconds since 1970) as its argument, it
# first sends the first-answer-audio lines logged since then (marked "hist"), for the latency record of turns
# no one watched.
import json
import os
import re
import select
import subprocess
import sys
import time

HELD = [
    ("not_called", r"not .Hey Lamp., and no conversation going on"),
    ("nobody_spoke", r"nobody spoke to the lamp"),
    ("short_sound", r"a short sound"),
    ("own_echo", r"the lamp.s own echo"),
    ("busy_new", r"a new session in a busy room"),
    ("talked_about", r"a busy room: the lamp was talked about"),
    ("someone_else", r"a quiet room: a conversation with the lamp is going on, but the line is someone else"),
    ("asleep", r"only the lamp.s name, and the lamp asleep"),
    ("day_used", r"the lamp.s day is nearly used"),
    ("other_answer", r"it answers nothing the lamp asked"),
    ("no_words", r"no words heard in it"),
]
PLAYED = [
    ("hey_lamp", r"(lamp|pai)-name heard .Hey Lamp. at its start"),
    ("within_20s", r"begun within 20 s of the end of the lamp"),
    ("after_call", r"begun within 15 s of .Hey Lamp."),
    ("name_near", r"its name was heard close to the lamp"),
    ("name_room", r"(the lamp.s|its) name was heard in the room"),
    ("text_called", r"the text shows it was called"),
    ("going_on", r"a conversation with the lamp is going on"),
    ("lamp_began", r"the lamp began this turn itself"),
    ("not_busy", r"the room is not known to be busy"),
    ("trusted", r"the session has heard enough to be trusted"),
]
HELD = [(c, re.compile(p)) for c, p in HELD]
PLAYED = [(c, re.compile(p)) for c, p in PLAYED]
NAME = re.compile(r"heard its name: score=([0-9]\.[0-9]+)")
HEARD = re.compile(r"request ([0-9]+) heard ([0-9]+) words, the last ([0-9]+) ms after the line ended")
FIRST = re.compile(r"request ([0-9]+) first answer audio ([0-9]+) ms after the words were heard(: its fixed line)?")
STT = re.compile(r"request ([0-9]+): speech to text [a-z]+ in ([0-9]+) ms")
VERDICT = re.compile(r"request ([0-9]+): its answer is (held back|played): (.*)$")
DECISION = re.compile(r"(?:lamp|pai)-policy: decision ([0-9]+) about=([a-z_]{1,32}) choice=([a-z_]{1,32}) "
                      r"probability=([0-9.]{1,8}) by=([a-z_]{1,16}) took_ms=([0-9]{1,9})")
OUTCOME = re.compile(r"(?:lamp|pai)-policy: outcome of decision ([0-9]+) choice=([a-z_]{1,32}) lamp=(spoke|silent) "
                     r"spoke_after_ms=([0-9]{1,9}|-|none) heard_to_sound_ms=([0-9]{1,9}|-|none)")
# pai-talk (Brain v3; pai-mind before the rename of #12831): "line {id}: {how it ended}; first words {N ms|none}, the end {M} ms after it came; {k} acts"
# then its model rounds
# and "decision {id} for {line id}: said {bool}, quiet {code|-}" (crates/talk: lib.rs, bus_door.rs)
# Since the model's rounds are told (crates/talk lib.rs told_rounds), each round follows:
# "; model {n}: asked at {N} ms, begun at {N} ms|not begun, done at {N} ms|not done". Its times are kept.
ROUND = r"; model [0-9]{1,2}: asked at [0-9]{1,8} ms, (?:begun at [0-9]{1,8} ms|not begun), (?:done at [0-9]{1,8} ms|not done)"
MIND_LINE = re.compile(r"pai-(?:mind|talk): line ([A-Za-z0-9_.:@-]{1,64}): ([a-z_]{1,32}); first words (none|[0-9]{1,7} ms), "
                       r"the end ([0-9]{1,8}) ms after it came; ([0-9]{1,3}) acts((?:" + ROUND + r"){0,8})$")
ROUND_TIMES = re.compile(r"; model [0-9]{1,2}: asked at ([0-9]{1,8}) ms, (?:begun at ([0-9]{1,8}) ms|not begun), "
                         r"(?:done at ([0-9]{1,8}) ms|not done)")
MIND_DECISION = re.compile(r"pai-(?:mind|talk): decision ([A-Za-z0-9_.:@-]{1,64}) for ([A-Za-z0-9_.:@-]{1,64}): "
                           r"said (true|false), quiet ([a-z0-9_:.-]{1,64}|-)$")
# The stream (pai-think; pai-thought before the rename of #12831), for the Stream view. It writes a step's id, its cause, its
# actions' count and its time, never the moment's or the answer's words (crates/think main.rs); a cut,
# failed or refused step's reason is mapped here to a fixed code, and a reason no rule knows is "other", since
# a refused step's reason can quote what the model wrote. pai-choice writes codes per step and per action
# (crates/choice run.rs): an action's id is its step's id and "-" and its place in the step.
STEP_ID = r"([A-Za-z0-9_.:@-]{1,96})"
THOUGHT_STEP = re.compile(r"pai-(?:thought|think): step " + STEP_ID + r": ([a-z_]{1,24}), ([0-9]{1,3}) actions, ([0-9]{1,7}) ms$")
THOUGHT_CUT = re.compile(r"pai-(?:thought|think): step " + STEP_ID + r": cut by (a new moment|a forget)$")
THOUGHT_FAILED = re.compile(r"pai-(?:thought|think): step " + STEP_ID + r": failed: (.*)$")
THOUGHT_REFUSED = re.compile(r"pai-(?:thought|think): step " + STEP_ID + r": refused: (.*)$")
FAILED_STATUS = re.compile(r"status ([0-9]{3})")
REFUSED = [("kind_not_listed", r"^an action of a kind not on the list"), ("too_many", r"too many"),
           ("too_long", r"too long"), ("not_parsed", r"pars|JSON|json")]
REFUSED = [(c, re.compile(p)) for c, p in REFUSED]
CHOICE_PASSED = re.compile(r"pai-choice: thought/step " + STEP_ID + r": ([a-z]{1,12}) passed over \(([a-z_]{1,32})\)$")
CHOICE_REFUSED = re.compile(r"pai-choice: thought/step " + STEP_ID + r": refused \(([a-z_]{1,32})\)$")
CHOICE_TASK = re.compile(r"pai-choice: thought/step " + STEP_ID + r": a task, not carried yet$")
CHOICE_FOLLOWS = re.compile(r"pai-choice: thought/step " + STEP_ID + r": ([a-z]{1,12}) follows the step's move before it$")
CHOICE_LIGHT = re.compile(r"pai-choice: thought/step " + STEP_ID + r": light not sent: ")
UNITS = ["pai-voice", "pai-name", "pai-policy", "pai-mind", "pai-talk", "pai-thought", "pai-think", "pai-choice"]


def reduce(line):
    """A journal line -> a dict of a time, numbers and fixed codes, or None. Never the line's text."""
    head, _, rest = line.partition(" ")
    try:
        at = int(float(head) * 1000)
    except ValueError:
        return None
    m = NAME.search(rest)
    if m:
        score = float(m.group(1))
        return {"k": "woke", "at": at, "score": round(score, 3)} if 0 <= score <= 1 else None
    m = HEARD.search(rest)
    if m:
        return {"k": "heard", "at": at, "request": int(m.group(1)), "words": int(m.group(2)), "last_ms": int(m.group(3))}
    m = FIRST.search(rest)
    if m:
        return {"k": "first", "at": at, "request": int(m.group(1)), "ms": int(m.group(2)), "fixed": bool(m.group(3))}
    m = STT.search(rest)
    if m:
        return {"k": "stt", "at": at, "request": int(m.group(1)), "ms": int(m.group(2))}
    m = VERDICT.search(rest)
    if m:
        played = m.group(2) == "played"
        why = m.group(3)
        code = next((c for c, p in (PLAYED if played else HELD) if p.search(why)), "other")
        return {"k": "verdict", "at": at, "request": int(m.group(1)), "played": played, "reason": code}
    m = DECISION.search(rest)
    if m:
        p = float(m.group(4))
        if not 0 <= p <= 1:
            return None
        return {"k": "decision", "at": at, "number": int(m.group(1)), "about": m.group(2), "choice": m.group(3),
                "probability": round(p, 3), "by": m.group(5), "took_ms": int(m.group(6))}
    m = MIND_LINE.search(rest)
    if m:
        first = m.group(3)
        return {"k": "mline", "at": at, "line": m.group(1), "ended": m.group(2),
                "first_ms": int(first[:-3]) if first != "none" else None, "end_ms": int(m.group(4)),
                "acts": int(m.group(5)),
                "rounds": [[int(x) if x else None for x in r] for r in ROUND_TIMES.findall(m.group(6))]}
    m = MIND_DECISION.search(rest)
    if m:
        return {"k": "mdecision", "at": at, "id": m.group(1), "for": m.group(2), "said": m.group(3) == "true",
                "quiet": None if m.group(4) == "-" else m.group(4)}
    m = THOUGHT_STEP.search(rest)
    if m:
        return {"k": "tstep", "at": at, "id": m.group(1), "cause": m.group(2), "actions": int(m.group(3)),
                "ms": int(m.group(4))}
    m = THOUGHT_CUT.search(rest)
    if m:
        return {"k": "tend", "at": at, "id": m.group(1), "how": "cut",
                "why": "new_moment" if m.group(2) == "a new moment" else "forget"}
    m = THOUGHT_FAILED.search(rest)
    if m:
        status = FAILED_STATUS.search(m.group(2))
        why = "status_" + status.group(1) if status else ("timeout" if "timed out" in m.group(2) else "other")
        return {"k": "tend", "at": at, "id": m.group(1), "how": "failed", "why": why}
    m = THOUGHT_REFUSED.search(rest)
    if m:
        why = next((c for c, p in REFUSED if p.search(m.group(2))), "other")
        return {"k": "tend", "at": at, "id": m.group(1), "how": "refused", "why": why}
    m = CHOICE_PASSED.search(rest)
    if m:
        return {"k": "cact", "at": at, "id": m.group(1), "kind": m.group(2), "how": "passed_over", "code": m.group(3)}
    m = CHOICE_REFUSED.search(rest)
    if m:
        return {"k": "cact", "at": at, "id": m.group(1), "how": "refused", "code": m.group(2)}
    m = CHOICE_TASK.search(rest)
    if m:
        return {"k": "cact", "at": at, "id": m.group(1), "kind": "task", "how": "not_carried", "code": "no_task_path"}
    m = CHOICE_FOLLOWS.search(rest)
    if m:
        return {"k": "cact", "at": at, "id": m.group(1), "kind": m.group(2), "how": "follows", "code": "after_the_move"}
    m = CHOICE_LIGHT.search(rest)
    if m:
        return {"k": "cact", "at": at, "id": m.group(1), "kind": "light", "how": "not_sent", "code": "light_not_sent"}
    m = OUTCOME.search(rest)
    if m:
        num = lambda w: int(w) if w.isdigit() else None
        return {"k": "outcome", "at": at, "number": int(m.group(1)), "choice": m.group(2), "spoke": m.group(3) == "spoke",
                "spoke_after_ms": num(m.group(4)), "heard_to_sound_ms": num(m.group(5))}
    return None


def history(since):
    """First-answer-audio lines logged since `since`: request, time and ms only."""
    try:
        out = subprocess.run(["journalctl", "-u", "pai-voice", "-o", "short-unix", "--no-pager", "--since", "@%d" % int(since)],
                             capture_output=True, text=True, timeout=60).stdout
    except (OSError, subprocess.SubprocessError):
        return
    for line in out.splitlines():
        if "first answer audio" not in line:
            continue
        event = reduce(line)
        if event and event.get("k") == "first":
            event["hist"] = True
            sys.stdout.write("J " + json.dumps(event, separators=(",", ":")) + "\n")
    sys.stdout.flush()


def recent():
    """The last 15 minutes of the same lines, marked "back", so a page that opens after a talk still shows its
    last line step by step."""
    try:
        out = subprocess.run(["journalctl", "-o", "short-unix", "--no-pager", "--since", "-15min"]
                             + [arg for unit in UNITS for arg in ("-u", unit)],
                             capture_output=True, text=True, timeout=60).stdout
    except (OSError, subprocess.SubprocessError):
        return
    for line in out.splitlines():
        event = reduce(line)
        if event and event.get("k") != "first":
            event["back"] = True
            sys.stdout.write("J " + json.dumps(event, separators=(",", ":")) + "\n")
    sys.stdout.flush()


def main():
    if len(sys.argv) > 1:
        try:
            history(float(sys.argv[1]))
        except ValueError:
            pass
    recent()
    p = subprocess.Popen(["journalctl", "-f", "-n", "0", "-o", "short-unix", "--no-pager"]
                         + [arg for unit in UNITS for arg in ("-u", unit)],
                         stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, bufsize=0)

    def out(obj):
        sys.stdout.write("J " + json.dumps(obj, separators=(",", ":")) + "\n")
        sys.stdout.flush()

    started = beat = time.monotonic()
    buf = b""
    try:
        while time.monotonic() - started < 6 * 3600:
            ready, _, _ = select.select([p.stdout], [], [], 5)
            if ready:
                chunk = os.read(p.stdout.fileno(), 65536)
                if not chunk:
                    break
                buf += chunk
                *lines, buf = buf.split(b"\n")
                if len(buf) > 65536:
                    buf = b""
                for raw in lines:
                    event = reduce(raw.decode("utf-8", "replace"))
                    del raw
                    if event:
                        out(event)
            if time.monotonic() - beat >= 5:
                out({})
                beat = time.monotonic()
    except (BrokenPipeError, OSError):
        pass
    finally:
        p.kill()


if __name__ == "__main__":     # also when given to python3 -c, as serve.py does
    main()
