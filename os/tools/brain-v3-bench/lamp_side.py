#!/usr/bin/env python3
"""Historical input: voice/privacy has no writer on a split lamp. Missing samples are not a zero count.

Brain v3's A/B bench, the part that runs on the lamp.

It is sent over ssh and run as root with `python3 -I - COMMAND ...`. Everything
it reads stays on the lamp: the bus recording, what was heard and what was
said. What it prints is verdicts, times and counts, never words.

    can-hear                       voice/mute and voice/privacy, as true/false
    state                          which arm runs, the parts' restarts, health, and hearing (open, muted or private)
    record PAI_BUS FILE SECONDS    start `pai-bus record-all FILE` in the background; prints its pid
    stop PID                       stop that recorder
    analyze FILE SPEC_B64 PLAYED_B64 [PAI_BUS DESIGN_B64]
                                   one round's verdicts, as JSON (see `analyze`), and with a design the
                                   state of each of its links on this lamp (see `design_now`)
    forget DIR                     remove a run's folder under /var/lib/pai-bench

FILE and DIR must be under /var/lib/pai-bench, which is root's alone (0700).
"""
import base64
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import time

if "ends_beside" not in globals():  # on a lamp it stands in front of this script (`side_code`)
    sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
    from act_ends import ends_beside

HOME = "/var/lib/pai-bench"
VOICE, ACTIONS, SKILLS = "pai-voice.service", "pai-actions.service", "pai-skills.service"
NAME = "pai-name.service"
# pai-name's own line each minute: how loud each step's sound was, and the frames it lost.
NAME_MINUTE = re.compile(r"last minute: .*?sound_lost=(\d+).*?loudest_db_p50=(-?[\d.]+).*?loudest_db_p99=(-?[\d.]+)")
HEAR_TOPICS = ("voice/mute", "voice/privacy")
# A line's turn is the first one the voice says it heard within this of the played line's end.
TAKE_BEFORE_MS, TAKE_AFTER_MS = 1500, 8000
# After a reminder comes due, how long its words may take to be said.
SAY_DUE_WITHIN_MS = 30000
HOUR_WORDS = ["twelve", "one", "two", "three", "four", "five", "six", "seven", "eight",
              "nine", "ten", "eleven"]
LEAD_WORDS = {"hey", "lamp", "a", "the", "to", "is", "it", "you", "your", "me", "of", "in", "or", "at"}

# The voice's own lines (pai-voice), the same in A and B: the voice is today's in both.
HEARD = re.compile(r"request (\d+) heard (\d+) words, the last (\d+) ms after the line ended")
FIRST_AUDIO = re.compile(r"request (\d+) first answer audio (\d+) ms after the words were heard")
PLAYED = re.compile(r"request (\d+): its answer is played")
HELD = re.compile(r"request (\d+): its answer is held back")
# The voice heard the words and took them as said to nobody: no call word in them, and no conversation going on.
NOT_CALLED = re.compile(r"request (\d+): its answer is held back: not .*no conversation going on")
CUT = re.compile(r"request (\d+): (\d+) of its answer's (\d+) words were played, .*before it was cut")
CALLED = re.compile(r"request (\d+) chat round \d+ called ([a-z_]+)")
ASKED_FOR = re.compile(r"request (\d+) asked for ([a-z_]+);")
TASK_HANDED = re.compile(r"^pai-voice: task \d+ handed over")
TASK_NEWS = re.compile(r"^pai-voice: task news told")
# A reminder said by the voice's own fixed line (the schedule's route, and a skill's quoted say).
FIXED_SAID = re.compile(r"request (\d+) first answer audio \d+ ms after the words were heard: its fixed line, said now \(local reminder\)")
SKILL_SPOKEN = re.compile(r"^pai-skills: reminders Done: say: spoken")
RAISED = re.compile(r"^pai-skills: reminders raised impulse (\S+)")
DUE_SAID = re.compile(r"reminder id (\d+) delivery \d+: said")
# pai-actions' own line when an act is done, the same whichever part asked for it.
ACT_DONE = re.compile(r"^pai-actions: ([a-z_]+): done in (\d+) ms")
LOOK_CALLS = {"take_a_look"}
# body/posture's stand, and the words that say it (pai_msgs/BodyPosture: good for three periods of 1 s).
POSTURE_LASTS_MS = 3000
POSTURE_WORDS = {"standing": ["stand", "upright"], "rising": ["stand", "upright", "rising", "getting up"],
                 "folded": ["fold", "tucked", "lying", "down"], "folding": ["fold", "tucked", "lying", "down"]}
# A carried reminder: how long after it falls due its saying is looked for.
CARRY_SAY_MS = 45000
REMINDER_ACTS = {"set_reminder", "set_timer"}
# The topics whose payloads the verdicts read. Of every other topic only who sent on it is kept, so a
# pass's recording (about 0.3 MB a second on lamp-dbda) is not all held in the lamp's memory.
READ_TOPICS = {"body/posture", "hearing/line", "light/state", "mind/decision", "robot/outcome", "act/progress", "schedule/due",
               "skills/impulses", "voice/heard", "voice/said"}
# record-all stops for good at its size limit, 64 MiB unless told: lamp-dbda reached that in 212 s, before a
# live pass's look and task. So the limit follows the round's length, well over that rate, within the disk.
RECORD_MB_PER_S, RECORD_MB_LEAST, RECORD_MB_MOST, DISK_MB_LEFT = 1.0, 64, 2048, 2048
# A line is judged only if the recording reached this near the end of what the line waits for.
RECORDED_WITHIN_MS = 5000


def under_home(path):
    real, home = os.path.realpath(path), os.path.realpath(HOME)
    return real == home or real.startswith(home + "/")


# ---------------------------------------------------------------- reading


class Recording:
    """A round's recording, read.

    messages: READ_TOPICS' messages as (unix_ms, topic, payload dict), in order of time;
    unreadable: how many lines could not be read;
    last_ms: when its last message came, whatever the topic (None when it has none);
    senders: {topic: {the bus name that sent on it: how many messages}}, every topic's."""

    def __init__(self):
        self.messages, self.unreadable, self.last_ms, self.senders = [], 0, None, {}


def read_recording(lines):
    """Times are the wall clock: the recording's first line ties `recv_us` to it."""
    out, base = Recording(), None
    for raw in lines:
        raw = raw.strip()
        if not raw:
            continue
        try:
            row = json.loads(raw)
        except ValueError:
            out.unreadable += 1  # a line cut off when the recorder stopped
            continue
        if not isinstance(row, dict):
            out.unreadable += 1
            continue
        if "recording" in row:
            head = row["recording"] or {}
            base = (head.get("recv_us") or 0, head.get("recv_unix_ms") or 0)
            continue
        header = row.get("header")
        if not isinstance(header, dict):
            continue  # declarations, notices
        topic, source = header.get("topic"), header.get("source")
        if base and row.get("recv_us") is not None:
            ms = base[1] + (row["recv_us"] - base[0]) / 1000.0
        else:
            ms = header.get("at_unix_ms") or 0
        out.last_ms = ms if out.last_ms is None else max(out.last_ms, ms)
        if topic and source:
            sent = out.senders.setdefault(topic, {})
            sent[source] = sent.get(source, 0) + 1
        if topic not in READ_TOPICS or "payload_b64" not in row:
            continue
        try:
            payload = json.loads(base64.b64decode(row["payload_b64"]))
        except (ValueError, TypeError, UnicodeDecodeError):
            out.unreadable += 1
            continue
        if topic == "voice/said" and isinstance(payload, dict):
            payload["_by"] = source  # the bus name that said it: which program, never words
        out.messages.append((ms, topic, payload))
    # An end told on act/progress alone (contract 0.336).
    for place, end in ends_beside([(topic, payload) for _, topic, payload in out.messages]):
        out.messages.append((out.messages[place][0], "robot/outcome", end))
    out.messages.sort(key=lambda m: m[0])
    return out


def read_journal(rows):
    """journalctl -o json rows as (unix_ms, unit, pid, message)."""
    out = []
    for raw in rows:
        raw = raw.strip()
        if not raw:
            continue
        try:
            d = json.loads(raw)
        except ValueError:
            continue
        msg = d.get("MESSAGE")
        if not isinstance(msg, str):
            continue
        out.append((int(d["__REALTIME_TIMESTAMP"]) / 1000.0, d.get("_SYSTEMD_UNIT", ""), str(d.get("_PID", "")), msg))
    out.sort(key=lambda e: e[0])
    return out


# ---------------------------------------------------------------- checks


def words(text):
    return re.findall(r"[a-z0-9']+", (text or "").lower())


def heard_share(played, heard):
    """How much of the played line's own words the voice heard, in percent."""
    want = [w for w in words(played) if w not in LEAD_WORDS]
    if not want:
        return None
    got = set(words(heard))
    return round(100 * sum(w in got for w in want) / len(want))


def answers(messages, keep):
    """The answers on voice/said that `keep(ms, payload)` takes, each whole. The voice says an answer a piece at
    a time (`bus_out.rs` `said`): each piece is its own message holding only its own words, and only the last is
    marked `finished`. So the pieces are joined per request (those with none, a mind's words, as one stream) up
    to each finished one. An answer whose finished piece never came isn't counted."""
    pending, whole = {}, []
    for ms, t, pl in messages:
        if t != "voice/said" or not keep(ms, pl):
            continue
        key = pl.get("request")
        pending.setdefault(key, []).append(pl.get("text") or "")
        if pl.get("finished"):
            whole.append("".join(pending.pop(key)))
    return whole


def names_the_hour(text, unix_ms, tz_min):
    """Whether `text` names the hour it was at `unix_ms` on the lamp's clock, or the next one
    (a time said as "ten to eight"), by digits or by word."""
    t = time.gmtime(unix_ms / 1000.0 + tz_min * 60)
    said = (text or "").lower()
    for h24 in (t.tm_hour, (t.tm_hour + 1) % 24):
        h12 = h24 % 12
        if re.search(r"\b0?%d(:|\s*h\b|\s*o'?clock|\s|\.|,|$)" % (h12 or 12), said) or re.search(r"\b%02d:\d\d\b" % h24, said):
            return True
        if re.search(r"\b%s\b" % HOUR_WORDS[h12], said):
            return True
    return False


def hours_named(text):
    """The hours `text` names, as numbers: 1 to 12 from a clock time or an hour's word, 0 to 23 from "HH:MM".
    Numbers only, so a round's verdict can say what hour was named without the words."""
    said, out = (text or "").lower(), set()
    for m in re.finditer(r"\b(\d{1,2}):\d\d\b", said):
        out.add(int(m.group(1)))
    for m in re.finditer(r"\b0?(\d{1,2})(?=\s*o'?clock|\s*h\b|\s*(a\.?m|p\.?m)\b)", said):
        out.add(int(m.group(1)))
    for h12, word in enumerate(HOUR_WORDS):
        if re.search(r"\b%s\b" % word, said):
            out.add(h12 or 12)
    return sorted(out)


def stands_named(text):
    """Which stands `text` names without a "not" before them (body/posture's labels, not the words)."""
    return sorted(stand for stand, ws in POSTURE_WORDS.items() if stand in ("standing", "folded") and names_unnegated(text, ws))


def said_matches(expect, texts, unix_ms, tz_min):
    if not texts:
        return None
    if expect.get("said_time"):
        return any(names_the_hour(t, unix_ms, tz_min) for t in texts)
    pats = expect.get("said_any")
    if pats:
        return any(re.search(r"\b" + re.escape(p.lower()), (t or "").lower()) for t in texts for p in pats)
    return None


def not_called(voice, end_ms):
    """Whether the voice heard the words played to `end_ms` and took them as not said to the lamp."""
    for ms, _, pid, msg in voice:
        if (m := HEARD.search(msg)) and end_ms - TAKE_BEFORE_MS <= ms <= end_ms + TAKE_AFTER_MS and int(m.group(2)):
            return any(p2 == pid and (h := NOT_CALLED.search(other)) and h.group(1) == m.group(1) for _, _, p2, other in voice)
    return False


def posture_at(messages, end_ms):
    """body/posture's stand when the line ended, if it was said within its lasting time; else None."""
    stand = None
    for ms, topic, payload in messages:
        if topic == "body/posture" and end_ms - POSTURE_LASTS_MS <= ms <= end_ms:
            stand = payload.get("stand")
    return stand


# A "not" up to two words before, with no stop between: "not standing, folded" says folded.
NEGATION = re.compile(r"\b(not|never|no longer|n't)( +[\w']+){0,2} *$")


def names_unnegated(text, words):
    """Whether one of `words` is said in `text` without a "not" just before it."""
    low = (text or "").lower().replace("\u2019", "'")
    for w in words:
        for m in re.finditer(r"\b" + re.escape(w), low):
            if not NEGATION.search(low[max(0, m.start() - 24):m.start()].replace("n't", " n't")):
                return True
    return False


def says_posture(texts, stand):
    """Whether what was said names the stand body/posture gave, and not the other one: a word
    with "not" before it doesn't count ("not standing, folded" says folded)."""
    want = POSTURE_WORDS.get(stand, [])
    other = sorted({w for k, ws in POSTURE_WORDS.items() for w in ws if w not in want})
    return any(names_unnegated(t, want) and not names_unnegated(t, other) for t in texts)


# An outcome's act and a sound the lamp made are the same saying when the sound falls within the act's
# time (from at - took_ms to at), give or take this.
SAME_SAYING_MS = 2000


def is_due_ask(outcome):
    """Whether an outcome is of the mind's own ask to say a due reminder (docs/contract/0.177.md)."""
    return str(outcome.get("ask")).startswith("due-")


def reminder_says(messages, journal, start, end, words):
    """How often a reminder come due was said in [start, end], and by which route (the PM's 21:5x on #11876;
    Reviewer 4's HOLD on #11968).

    Every saying the lamp sounded is one event:
    - the voice's own fixed line: each "(local reminder)" audio line, and any "delivery N: said" beyond those;
    - words on voice/said holding the reminder's words, from any other request.
    A `did` say on robot/outcome caused by a reminders impulse, or a `did` of the mind's ask for a due one (its id
    begins `due-`), is the same saying as an event within its act's
    time; one with no such event is a saying of its own. So a double say by two routes counts 2, with or
    without outcomes."""
    want = [w.lower() for w in words]
    voice = [(ms, msg) for ms, unit, _, msg in journal if unit == VOICE and start <= ms <= end]
    skills = [(ms, msg) for ms, unit, _, msg in journal if unit == SKILLS and start - 5000 <= ms <= end]
    fixed = [(ms, m.group(1)) for ms, msg in voice if (m := FIXED_SAID.search(msg))]
    deliveries = [ms for ms, msg in voice if DUE_SAID.search(msg)]
    fixed_requests = {req for _, req in fixed}
    events = [ms for ms, _ in fixed] + deliveries[len(fixed):]
    n_fixed = len(events)
    events += [ms for ms, t, pl in messages if t == "voice/said" and pl.get("finished") and start <= ms <= end
               and str(pl.get("request")) not in fixed_requests
               and any(w in (pl.get("text") or "").lower() for w in want)]
    impulses = {m.group(1) for _, msg in skills if (m := RAISED.search(msg))}
    for ms, t, pl in messages:
        if t == "skills/impulses" and start - 5000 <= ms <= end:
            impulses |= {i["id"] for i in pl.get("impulses") or [] if isinstance(i, dict) and i.get("skill") == "reminders" and i.get("id")}
    says = [(ms, pl.get("took_ms") or 0) for ms, t, pl in messages if t == "robot/outcome" and start <= ms <= end
            and pl.get("outcome") == "did"
            and (is_due_ask(pl) or pl.get("cause") in impulses and is_say(pl.get("what")))]
    used, alone = set(), 0
    for ms, took in says:
        match = next((i for i, ev in enumerate(events) if i not in used
                      and ms - took - SAME_SAYING_MS <= ev <= ms + SAME_SAYING_MS), None)
        if match is None:
            alone += 1
        else:
            used.add(match)
    by = {"fixed line": n_fixed, "voice/said": len(events) - n_fixed, "robot/outcome": len(says),
          "robot/outcome alone": alone, "skill spoken": sum(1 for _, msg in skills if SKILL_SPOKEN.search(msg))}
    return len(events) + alone, by, impulses


def carried_due(messages, journal, p):
    """A reminder set in the round before, falling due in this one: how often it was said, and its outcome."""
    start, end = p["start_ms"], p["end_ms"]
    dues = due_moments(messages, start, end)
    says, by, impulses = reminder_says(messages, journal, dues[0] if dues else start, end, p.get("words", []))
    outcomes = {}
    for ms, t, pl in messages:
        if t == "robot/outcome" and start <= ms <= end and (is_due_ask(pl) or pl.get("cause") in impulses):
            k = "%s.%s:%s" % (pl.get("who"), pl.get("what"), pl.get("outcome"))
            outcomes[k] = outcomes.get(k, 0) + 1
    r = {"id": p["id"], "kind": "due", "due_n": len(dues), "says": says, "said_by": by, "impulses": len(impulses),
         "outcomes": outcomes, "consumer_said": by["fixed line"]}
    r["result"] = "not due" if not dues else ("said once" if says == 1 else ("not said" if says == 0 else "said %d times" % says))
    return r


def due_moments(messages, start_ms, end_ms):
    """When a reminder or timer came due: schedule/due is the schedule's state, said every second
    (pai_msgs/ScheduleDue, kind latest), so a thing comes due where its `pending` count rises."""
    before, out = None, []
    for ms, topic, payload in messages:
        if topic != "schedule/due":
            continue
        pending = payload.get("pending") if isinstance(payload.get("pending"), int) else 0
        if before is not None and pending > before and start_ms <= ms <= end_ms:
            out.append(ms)
        before = pending
    return out


def outcomes_in(messages, start_ms, end_ms):
    """The contract's robot/outcome in the window: (who, what, outcome) for each act that ended."""
    return [(pl.get("who"), pl.get("what") or "", pl.get("outcome")) for ms, t, pl in messages
            if t == "robot/outcome" and start_ms <= ms < end_ms]


def act_name(what):
    """An act's name on robot/outcome, by the contract (0.10): the verb, then after a dot what it acted on where
    it names one: `say`, `say.<skill>`, `move.<move>`, or an action's own name such as `set_reminder`."""
    verb, _, target = (what or "").partition(".")
    return verb, target or None


def is_say(what):
    return act_name(what)[0] == "say"


# The mind's look moves (mind/src/acts.rs, MOVES), and look_at_face, its "look at me" (#11986).
LOOKS = {"look_left", "look_right", "look_up", "look_down", "look_at_face"}


def line_of(messages, end_ms):
    """The played line's own id on hearing/line: the first final line within the turn's reach of its end."""
    for ms, topic, payload in messages:
        if topic == "hearing/line" and payload.get("final") and end_ms - TAKE_BEFORE_MS <= ms <= end_ms + TAKE_AFTER_MS:
            return payload.get("line")
    return None


def decisions_on(messages, line, start_ms, end_ms):
    """The ids of the mind's decisions on this line.

    By id, as the mind hears the line on hearing/line. Its chat door makes a line id of its own
    (mind/src/http.rs, new_id("h")) that no topic joins to hearing/line, so there it's by time: a decision on a line published in this line's window. One whose cause_id is another
    line on hearing/line is that line's, whenever it came."""
    known = {pl.get("line") for _, t, pl in messages if t == "hearing/line"}
    return {pl["id"] for ms, t, pl in messages if t == "mind/decision" and pl.get("cause") == "line" and pl.get("id")
            and (pl.get("cause_id") == line if pl.get("cause_id") in known else start_ms <= ms < end_ms)}


def look_done(messages, line, heard, start_ms, end_ms):
    """A look the body did for this line: a `did` from the body for one of LOOKS, whose cause is the line's
    hearing/line id, or whose ask is an act (`<decision>-a<n>`) of the mind's decision on the line (the HOLDs on
    #11983). An idle look of the body's own has neither: it stays in the counts. A line never heard has none."""
    if line is None and not heard:
        return False
    decisions = decisions_on(messages, line, start_ms, end_ms)
    for ms, t, pl in messages:
        if t != "robot/outcome" or not start_ms <= ms < end_ms:
            continue
        verb, target = act_name(pl.get("what"))
        if pl.get("who") != "body" or verb != "move" or target not in LOOKS or pl.get("outcome") != "did":
            continue
        ask = re.fullmatch(r"(.+)-a\d+", pl.get("ask") or "")
        if (line is not None and pl.get("cause") == line) or (ask and ask.group(1) in decisions):
            return True
    return False


def nobody_to_look_at(messages, start_ms, end_ms):
    """For a look asked with nobody in view: whether a look_at_face was dropped `no_face`, and how many of
    the body's call glances (`move.called`) played from the line's start to the next line."""
    no_face, called = False, 0
    for ms, t, pl in messages:
        if t != "robot/outcome" or pl.get("who") != "body" or not start_ms <= ms < end_ms:
            continue
        if pl.get("what") == "move.look_at_face" and pl.get("outcome") == "dropped" and pl.get("why") == "no_face":
            no_face = True
        elif pl.get("what") == "move.called" and pl.get("outcome") == "did":
            called += 1
    return no_face, called


# pai-tasks' acts that start a task: `run` is the bus goal's (the mind's and, later, the voice's), `work` and
# `confirm` its socket's (os/crates/tasks, TASK_ACTS). Its `cancel` and `stop` end one.
TASK_STARTS = {"run", "work", "confirm"}


def task_chain(messages, lines, heard, start_ms, end_ms, voice_asked):
    """How far this line's agent task went, from Brain v3's own topics.

    lines: the hearing/line ids of the line and of the person's yes after it; heard: the voice took the line. A
    line never heard has no task.
    - `asks`: the mind's tasks acts in its decisions on those lines, in order: [verb, setting], where the
      setting is `accepted` or the refusal's code;
    - `ended`: [outcome, why] of the task's robot/outcome from pai-tasks, or None. It is this line's when its
      ask is an act (`<decision>-a<n>`) of one of those decisions or its cause is one of those lines, or, with
      neither, when the voice itself called for the task on this line. A `did` is kept over any other."""
    if not lines and not heard:
        return [], None
    decisions = set()
    for line in lines or {None}:
        decisions |= decisions_on(messages, line, start_ms, end_ms)
    # A decision is told again as it acts and as its words are over, each time with all its acts: the last one counts.
    asked, ended = {}, None
    for ms, t, pl in messages:
        if not start_ms <= ms < end_ms:
            continue
        if t == "mind/decision" and pl.get("id") in decisions:
            asked[pl["id"]] = [[a.get("verb"), a.get("setting")] for a in pl.get("acts") or [] if a.get("actor") == "tasks"]
        elif t == "robot/outcome" and pl.get("who") == "tasks" and act_name(pl.get("what"))[0] in TASK_STARTS:
            ask = re.fullmatch(r"(.+)-a\d+", pl.get("ask") or "")
            mine = (ask and ask.group(1) in decisions) or (pl.get("cause") and pl["cause"] in lines)
            if (mine or (voice_asked and not pl.get("cause"))) and not (ended and ended[0] == "did"):
                ended = [pl.get("outcome"), pl.get("why")]
    return [ask for asks in asked.values() for ask in asks], ended


def light_changed(messages, start_ms, end_ms):
    before = None
    for ms, topic, payload in messages:
        if topic != "light/state":
            continue
        if ms < start_ms:
            before = payload
        elif ms <= end_ms:
            if before is not None and payload != before:
                return True
            before = payload if before is None else before
    return False if before is not None else None


# ---------------------------------------------------------------- the round


def room(journal_rows, from_ms, to_ms):
    """The room the pass played in, from pai-name's minute lines (each covers the minute before it) that
    overlap [from_ms, to_ms]: the median of each minute's median loudness and the loudest minute's 99th
    percentile, in dB full scale, and the frames pai-name lost. A busy or loud room is a result reported
    beside a quiet room's, never read as one (the owner's rule, 15 Dec). None when no minute line is there."""
    minutes = []
    for raw in journal_rows:
        try:
            d = json.loads(raw)
            at = int(d["__REALTIME_TIMESTAMP"]) / 1000.0
        except (ValueError, KeyError, TypeError):
            continue
        m = NAME_MINUTE.search(d.get("MESSAGE") or "") if isinstance(d.get("MESSAGE"), str) else None
        if m and from_ms < at <= to_ms + 60000:
            minutes.append((float(m.group(2)), float(m.group(3)), int(m.group(1))))
    if not minutes:
        return None
    p50 = sorted(x[0] for x in minutes)
    mid = len(p50) // 2
    median = p50[mid] if len(p50) % 2 else (p50[mid - 1] + p50[mid]) / 2
    return {"minutes": len(minutes), "loud_p50_db": round(median, 1),
            "loud_p99_db": round(max(x[1] for x in minutes), 1), "frames_lost": sum(x[2] for x in minutes)}


def analyze(recording_lines, journal_rows, played, spec):
    """One round's verdicts.

    played: [{"id", "start_ms", "end_ms", "said"}...] on the lamp's clock, plus "tz_min" on each.
    spec:   lines.json's lines, by id.
    Returns {"lines": [...], "unreadable": N, "senders": ...}; each line: id, request, heard_pct, turn_end_ms,
    first_sound_ms, outcome (played / held / cut / no answer / not taken), cut_words, said_n, said_ok, act,
    act_done, and for a reminder: reminder_set, due, said_after_due. A line the recording ended before is
    `recorded: false`: what was not seen then is not known, so its act is not judged not done."""
    recording = read_recording(recording_lines)
    messages = recording.messages
    journal = read_journal(journal_rows)
    voice = [e for e in journal if e[1] == VOICE]
    actions = [e for e in journal if e[1] == ACTIONS]
    by_id = {s["id"]: s for s in spec}
    taken, results, waited = set(), [], []  # waited: until when each line's window needs the recording
    for i, p in enumerate(played):
        if p.get("kind") == "due":
            waited.append(p["end_ms"])
            results.append(carried_due(messages, journal, p) if not p.get("void") else {"id": p["id"], "kind": "due", "void": p["void"]})
            continue
        s = by_id.get(p["id"], {})
        expect = s.get("expect", {})
        # The line's window: to the next played line, or for the last, its own window_s (default 60 s).
        nxt = played[i + 1]["start_ms"] if i + 1 < len(played) else p["end_ms"] + 1000 * expect.get("window_s", 60)
        waited.append(nxt if i + 1 < len(played) or "window_s" in expect else p["end_ms"])
        r = {"id": p["id"], "request": None, "heard_pct": None, "turn_end_ms": None,
             "first_sound_ms": None, "outcome": "not taken", "cut_words": None,
             "said_n": 0, "said_ok": None, "act": expect.get("act"), "act_done": None}
        # The turn: the first heard line of the voice's near the played line's end, not taken by another.
        key = None
        for ms, _, pid, msg in voice:
            m = HEARD.search(msg)
            if m and p["end_ms"] - TAKE_BEFORE_MS <= ms <= p["end_ms"] + TAKE_AFTER_MS and (pid, m.group(1)) not in taken:
                key = (pid, m.group(1))
                r["request"], r["turn_end_ms"] = int(m.group(1)), int(m.group(3))
                break
        calls = set()
        if key:
            taken.add(key)
            pid, req = key
            mine = [(ms, msg) for ms, _, p2, msg in voice if p2 == pid and re.search(r"request %s\b" % req, msg)]
            audio = played_ = held = cut = None
            for _, msg in mine:
                if (m := FIRST_AUDIO.search(msg)) and m.group(1) == req and audio is None:
                    audio = int(m.group(2))
                if (m := PLAYED.search(msg)) and m.group(1) == req:
                    played_ = True
                if (m := HELD.search(msg)) and m.group(1) == req:
                    held = True
                if (m := CUT.search(msg)) and m.group(1) == req:
                    cut = "%s/%s" % (m.group(2), m.group(3))
                if (m := CALLED.search(msg) or ASKED_FOR.search(msg)) and m.group(1) == req:
                    calls.add(m.group(2))
            if audio is not None and r["turn_end_ms"] is not None:
                r["first_sound_ms"] = r["turn_end_ms"] + audio
            if cut:
                r["outcome"], r["cut_words"] = "cut", cut
            elif held:
                r["outcome"] = "held"
                r["not_called"] = any(m.group(1) == req for _, msg in mine if (m := NOT_CALLED.search(msg)))
            elif audio is not None or played_:
                r["outcome"] = "played"
            else:
                r["outcome"] = "no answer"  # heard as a turn, and nothing was sounded for it
            # What was heard, against what was played: a share, not the words.
            heard = [pl for ms, t, pl in messages if t == "voice/heard" and pl.get("finished")
                     and str(pl.get("request")) == req and ms >= p["start_ms"] - 1000]
            if heard:
                r["heard_pct"] = heard_share(p.get("said", ""), heard[0].get("text"))
        # What was said in answer: the voice's words tied to the request, or, when they carry
        # none (a mind's words), every finished thing said before the next played line.
        said = answers(messages, lambda ms, pl: p["end_ms"] <= ms < nxt
                       and (pl.get("request") is None or r["request"] is None or pl.get("request") == r["request"]))
        if not said and r["request"] is not None:
            # A line heard in two parts ("Hey Lamp," then the question) is answered under the second
            # request. With nothing under the turn's own, the answers under another request in this
            # line's window are this line's (Hearing (Dec 22), #11876 c7969335099).
            said = answers(messages, lambda ms, pl: p["end_ms"] <= ms < nxt and pl.get("request") is not None)
            r["said_under_other_request"] = bool(said)
        r["said_n"] = len(said)
        # Beside said_n, counts only: every voice/said piece in the window whatever its request, and the
        # finished answers left out because they carry another request (a reply's id the turn didn't log).
        in_window = [pl for ms, t, pl in messages if t == "voice/said" and p["end_ms"] <= ms < nxt]
        r["said_pieces_n"] = len(in_window)
        r["said_other_request_n"] = sum(1 for pl in in_window if pl.get("finished") and pl.get("request") is not None
                                        and r["request"] is not None and pl.get("request") != r["request"])
        # Heard on hearing/line at all (B's route; A's voice logs its turn instead), named or not.
        r["heard_line"] = line_of(messages, p["end_ms"]) is not None
        r["said_ok"] = said_matches(expect, said, p["end_ms"], p.get("tz_min", 0))
        r["said_expected"] = bool(expect.get("said_time") or expect.get("said_any"))
        # Beside the verdict, numbers and names only (the PM's 09:56 on #11876: the check or the lamp?):
        # which program said it, and what the answer named against what the lamp had.
        by_ = [pl.get("_by") for ms, t, pl in messages if t == "voice/said" and pl.get("finished")
               and p["end_ms"] <= ms < nxt
               and (pl.get("request") is None or r["request"] is None or pl.get("request") == r["request"])]
        if said:
            r["said_from"] = sorted({b for b in by_ if b})
        if expect.get("said_time"):
            lamp = time.gmtime(p["end_ms"] / 1000.0 + p.get("tz_min", 0) * 60)
            r["lamp_hour"], r["tz_min"] = lamp.tm_hour, p.get("tz_min")
            r["hours_named"] = [hours_named(x) for x in said]
        elif expect.get("said_any"):
            r["named_expected"] = sum(said_matches(expect, [x], p["end_ms"], 0) is True for x in said)
        if expect.get("posture"):
            # Against where the body is, as body/posture says (B's pai-posture writes it; A has none).
            r["posture"] = posture_at(messages, p["end_ms"])
            if r["posture"] is not None and said:
                r["said_ok"] = says_posture(said, r["posture"])
            r["stands_named"] = [stands_named(x) for x in said]
        done = [(ms, m.group(1)) for ms, _, _, msg in actions if (m := ACT_DONE.search(msg)) and p["end_ms"] <= ms < nxt]
        outcomes = outcomes_in(messages, p["end_ms"], nxt)
        # Act names and how they went, counted: what B's actors did, by the contract's topic.
        r["outcomes"] = {}
        for who, what, o in outcomes:
            k = "%s.%s:%s" % (who, what, o)
            r["outcomes"][k] = r["outcomes"].get(k, 0) + 1
        act = expect.get("act")
        if act == "light":
            r["act_done"] = light_changed(messages, p["end_ms"], nxt)
        elif act == "look":
            by_voice = bool(calls & LOOK_CALLS) or any(a in LOOK_CALLS for _, a in done)
            r["line"] = line_of(messages, p["end_ms"])
            r["act_done"] = by_voice or look_done(messages, r["line"], r["request"] is not None, p["end_ms"], nxt)
            r["act_by"] = "voice call" if by_voice else ("robot/outcome" if r["act_done"] else None)
            # With nobody in view there is no face to look at: look_at_face drops no_face, and the living
            # answer is the call's glance toward the voice, let go (Builder 4, #12464 c7972727136).
            r["look_no_face"], r["called_n"] = nobody_to_look_at(messages, p["start_ms"], nxt)
        elif act == "task":
            # A: the voice's calls and its hand-over and news lines. B: the mind's asks and pai-tasks' robot/outcome.
            mine = [msg for ms, _, _, msg in voice if p["end_ms"] <= ms < nxt]
            lines = {line_of(messages, p["end_ms"]), line_of(messages, p["then_ms"]) if p.get("then_ms") else None} - {None}
            asks, ended = task_chain(messages, lines, r["request"] is not None, p["end_ms"], nxt, "start_agent_task" in calls)
            r["task_asks"], r["task_ended"] = asks, ended
            r["yes_not_called"] = bool(p.get("then_ms")) and not_called(voice, p["then_ms"])
            r["task_started"] = "start_agent_task" in calls or bool(asks) or bool(ended)
            by_tasks = bool(ended) and ended[0] == "did"
            r["task_handed"] = any(TASK_HANDED.search(m) for m in mine) or by_tasks
            r["task_news"] = any(TASK_NEWS.search(m) for m in mine)
            r["act_done"] = r["task_handed"]
            r["act_by"] = "robot/outcome" if by_tasks else ("voice" if r["task_handed"] else None)
        elif act == "reminder":
            set_at = [ms for ms, a in done if a in REMINDER_ACTS]
            set_at += [ms for ms, t, pl in messages if t == "robot/outcome" and p["end_ms"] <= ms < nxt
                       and pl.get("outcome") == "did" and pl.get("what") in REMINDER_ACTS]
            set_at.sort()
            r["act_done"] = r["reminder_set"] = bool(set_at)
            if expect.get("carry"):
                r["carried"] = True  # it falls due in the next round, and is read there
                results.append(r)
                continue
            due_by = p["end_ms"] + 1000 * expect.get("due_within_s", 110)
            dues = due_moments(messages, set_at[0], due_by) if set_at else []
            r["due"] = bool(dues)
            want = [w.lower() for w in expect.get("reminder_words", [])]
            if dues:
                r["said_after_due"], r["said_by"], _ = reminder_says(messages, journal, dues[0], dues[0] + SAY_DUE_WITHIN_MS, want)
                r["said_once_lines"] = r["said_by"]["fixed line"]
            else:
                r["said_after_due"] = None
        results.append(r)
    for r, until in zip(results, waited):
        r["recorded"] = recording.last_ms is not None and recording.last_ms >= until - RECORDED_WITHIN_MS
        if not r["recorded"]:
            for k in ("act_done", "said_ok"):
                if r.get(k) is False:
                    r[k] = None
    return {"lines": results, "unreadable": recording.unreadable, "senders": recording.senders}


# ---------------------------------------------------------------- the design, against this lamp


def bus_info(text):
    """`pai-bus info TOPIC`'s text as ({publisher's bus name: pid}, [(subscriber's bus name, pid)] listening)."""
    pubs, subs = {}, []
    for line in text.splitlines():
        if m := re.match(r"publisher (\S+) pid=(\d+)", line):
            pubs[m.group(1)] = int(m.group(2))
        elif m := re.match(r"subscriber (\S+)\.(\d+)\.\d+ listening", line):
            subs.append((m.group(1), int(m.group(2))))
    return pubs, subs


def program_named(name, programs):
    """The design's program a bus name stands for when no entry on the bus gives its process: the one whose
    short name is the bus name or one of its words (`world_hearing` is pai-world's), if only one is."""
    found = {p for p in programs if p[4:] == name or p[4:] in name.split("_")}
    return found.pop() if len(found) == 1 else None


def judge_links(design, senders, infos, on_bus, unit_of, active):
    """The state of each link of the design on this lamp.

    design: {"programs": [...], "links": [[topic, writer, reader, flag, kept, named]...]}, brain_design.py's
    (`named`: the reader's own code names the topic; an older design without it is taken as not named);
    senders: the recording's {topic: {bus name: count}}; infos: {topic: bus_info's}; on_bus: the topics the bus
    has; unit_of: pid -> program or None; active: the programs running.
    The states are the PM's dashboard's, where "sends" here is "sent in this pass":
    - not_yet: the design itself says so, and it isn't there;
    - no_publisher: the writer isn't running, or one the design doesn't name as a writer sends in its place, or
      the topic isn't on the bus. Another of the design's own writers sending (robot/outcome has many) is no sign
      against this one, which may have had nothing to say in the pass;
    - no_reader: the reader has no listening socket on it. `maybe` marks a kept topic, whose value may be read
      when it's needed, which the bus doesn't show. A kept topic the reader's code names is read when needed:
      judged as if read (flowing or silent), with `when_needed` set and counted under `read_when_needed`;
    - flowing: sent in this pass, with the reader listening; silent: neither sent nor anything above wrong."""
    names = {}
    for pubs, subs in infos.values():
        for name, pid in list(pubs.items()) + subs:
            if program := unit_of(pid):
                names.setdefault(name, set()).add(program)

    def program(name):
        known = names.get(name) or set()
        return next(iter(known)) if len(known) == 1 else program_named(name, design["programs"])

    links, unknown, writers = [], set(), {}
    for topic, w, *_ in design["links"]:
        writers.setdefault(topic, set()).add(w)
    for topic, w, r, flag, kept, *rest in design["links"]:
        named = bool(rest and rest[0])
        sent = {}
        for name in senders.get(topic, {}):
            p = program(name)
            if p is None:
                unknown.add(name)
            sent[p or name] = True
        readers = {unit_of(pid) for _, pid in infos.get(topic, ({}, []))[1]}
        sends, reads = w in sent, r in readers
        maybe = when_needed = False
        if not reads and kept and named and r in active:
            reads = when_needed = True
        if flag == "awaited" and not (sends and reads):
            state = "not_yet"
        elif w not in active or (not sends and (set(sent) - writers[topic] or topic not in on_bus)):
            state = "no_publisher"
        elif not reads:
            state, maybe = "no_reader", bool(kept)
        else:
            state = "flowing" if sends else "silent"
        links.append({"topic": topic, "w": w, "r": r, "state": state, "maybe": maybe, "when_needed": when_needed})
    counts = {k: sum(x["state"] == k for x in links) for k in DESIGN_STATES}
    counts["no_reader_maybe"] = sum(x["maybe"] for x in links)
    counts["read_when_needed"] = sum(x["when_needed"] for x in links)
    return {"counts": counts, "links": links, "unknown_senders": sorted(unknown)}


DESIGN_STATES = ("flowing", "silent", "no_publisher", "no_reader", "not_yet")


def design_now(pai_bus, design, senders):
    """`judge_links` with what this lamp's bus and systemd say now. Reads only."""
    def run(*a):
        return subprocess.run(a, capture_output=True, text=True, timeout=20).stdout

    def unit_of(pid):
        try:
            with open("/proc/%d/cgroup" % pid) as f:
                m = re.search(r"/(pai-[a-z0-9-]+)\.service", f.read())
        except OSError:
            return None
        return m.group(1) if m else None

    on_bus = {line.split()[0] for line in run(pai_bus, "topics").splitlines() if line.strip()}
    infos = {t: bus_info(run(pai_bus, "info", t)) for t in sorted({x[0] for x in design["links"]} & on_bus)}
    units = run("systemctl", "list-units", "pai-*.service", "--state=active", "--no-legend", "--plain").splitlines()
    active = {line.split()[0][:-len(".service")] for line in units if line.strip()}
    return judge_links(design, senders, infos, on_bus, unit_of, active)


# ---------------------------------------------------------------- commands


def record_mb(seconds, free_bytes):
    """The recorder's size limit for a round of `seconds`, leaving DISK_MB_LEFT of the lamp's disk."""
    room = int(free_bytes / 2**20) - DISK_MB_LEFT
    return max(1, min(room, RECORD_MB_MOST, max(RECORD_MB_LEAST, int(seconds * RECORD_MB_PER_S))))


def latest(topic):
    try:
        with open("/run/pai-bus/%s/latest" % topic, "rb") as f:
            last = f.read().strip().splitlines()[-1]
        return json.loads(last)
    except (OSError, IndexError, ValueError):
        return None


def main(argv):
    if not argv:
        print(__doc__, file=sys.stderr)
        return 2
    cmd = argv[0]
    if cmd == "can-hear":
        mute, privacy = latest("voice/mute"), latest("voice/privacy")
        print(json.dumps({"muted": (mute or {}).get("muted"), "permitted": (privacy or {}).get("permitted")}))
        return 0
    if cmd == "state":
        # Which arm runs (B's pai-mind is active only under B), the parts' restarts, health, and the
        # person's own controls of the microphones: voice/mute and voice/privacy.
        def run(*a):
            return subprocess.run(a, capture_output=True, text=True).stdout.strip()
        units = run("systemctl", "list-units", "pai-*.service", "--all", "--no-legend", "--plain").splitlines()
        restarts = 0
        for line in units:
            n = run("systemctl", "show", "-p", "NRestarts", "--value", line.split()[0])
            restarts += int(n) if n.isdigit() else 0
        health = (latest("robot/health") or {}).get("level")
        mute, privacy = (latest("voice/mute") or {}).get("muted"), (latest("voice/privacy") or {}).get("permitted")
        hearing = "muted" if mute else ("private" if privacy is False else ("open" if mute is False and privacy else None))
        arm = "B" if run("systemctl", "is-active", "pai-mind") == "active" else "A"
        print(json.dumps({"arm": arm, "restarts": restarts, "health": health, "hearing": hearing}))
        return 0
    if cmd == "record" and len(argv) == 4:
        pai_bus, path, secs = argv[1], argv[2], argv[3]
        if not under_home(path):
            print("not under %s" % HOME, file=sys.stderr)
            return 2
        os.makedirs(os.path.dirname(path), mode=0o700, exist_ok=True)
        os.chmod(HOME, 0o700)
        most = record_mb(int(secs), shutil.disk_usage(HOME).free)
        with open(os.devnull, "wb") as null:
            proc = subprocess.Popen([pai_bus, "record-all", path, "--seconds", str(int(secs)), "--max-mb", str(most)],
                                    stdout=null, stderr=null, start_new_session=True)
        time.sleep(1.0)
        if proc.poll() is not None:
            print("record-all stopped at once (exit %s)" % proc.returncode, file=sys.stderr)
            return 1
        print(proc.pid)
        return 0
    if cmd == "stop" and len(argv) == 2:
        try:
            os.kill(int(argv[1]), signal.SIGINT)
        except ProcessLookupError:
            pass
        return 0
    if cmd == "analyze" and len(argv) in (4, 6):
        path = argv[1]
        if not under_home(path):
            print("not under %s" % HOME, file=sys.stderr)
            return 2
        spec = json.loads(base64.b64decode(argv[2]))
        played = json.loads(base64.b64decode(argv[3]))
        since = int(min(p["start_ms"] for p in played) / 1000) - 30
        until = int(max(p["end_ms"] for p in played) / 1000) + 300
        rows = subprocess.run(["journalctl", "-u", VOICE, "-u", ACTIONS, "-u", SKILLS, "--since", "@%d" % since,
                               "--until", "@%d" % until, "--no-pager", "-o", "json"],
                              capture_output=True, text=True).stdout.splitlines()
        with open(path, encoding="utf-8", errors="replace") as f:
            out = analyze(f, rows, played, spec)
        first, last = min(p["start_ms"] for p in played), max(p["end_ms"] for p in played)
        names = subprocess.run(["journalctl", "-u", NAME, "--since", "@%d" % (first / 1000 - 60),
                                "--until", "@%d" % (last / 1000 + 120), "--no-pager", "-o", "json"],
                               capture_output=True, text=True).stdout.splitlines()
        out["room"] = room(names, first, last)
        senders = out.pop("senders")
        if len(argv) == 6:
            # The design's counts are beside the verdicts: a failure here leaves them out, never the pass.
            try:
                out["design"] = design_now(argv[4], json.loads(base64.b64decode(argv[5])), senders)
            except (OSError, ValueError, subprocess.SubprocessError) as e:
                out["design"] = {"failed": type(e).__name__}
        print(json.dumps(out))
        return 0
    if cmd == "forget" and len(argv) == 2:
        if not under_home(argv[1]) or os.path.realpath(argv[1]) == os.path.realpath(HOME):
            print("not a run's folder under %s" % HOME, file=sys.stderr)
            return 2
        subprocess.run(["rm", "-rf", "--", os.path.realpath(argv[1])], check=False)
        return 0
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
