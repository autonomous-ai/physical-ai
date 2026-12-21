#!/usr/bin/env python3
"""The wake trial's rows, read on the lamp, and the counts made from them (the PM's (c) on #11876,
21 Dec: a name model swapped in for the installed one, with the live test playing its calls).

On the lamp, sent over ssh and run as root as lamp_side.py is:

    python3 -I - rows FROM_MS

prints, as one JSON line, what pai-name's and pai-voice's journal logged from FROM_MS (Unix ms, the
lamp's clock) to now: each hearing at pai-name's bar and near it (when it began, its score), each
name-words shadow line of the voice (PAI_NAME_WORDS_SHADOW=on: when, band, score and what the words
began with, as a class), each start of pai-name, when each of the voice's lines had its words back
and when one was known as a call, and when each line's speech began (request numbers and times), when the two units' rows begin in the journal, the
time read, and the running name model's SHA-256. Times, scores and classes only, never words, and
nothing is kept on the lamp.

A test lamp's journal is rotated by size and holds well under an hour of these units, so wake_day.py
reads rows every 5 minutes and keeps them, and counts later with count() below, once the live test
has saved the calls it played.

count() makes the counts for a window. A wake is pai-name's "heard its name" (its bar). Each is:
- a played call's: it began from PLAYED_BEFORE_MS before a played call to PLAYED_AFTER_MS after its end;
- a person's call: the voice's shadow line for the same hearing (the same score, within
  SHADOW_WITHIN_MS) says the line's words began with the name ("Hey Lamp", or a greeting then
  "Lam" or "Lamb", which #9697 counts as calls);
- the name said but refused ("OK Lamp", `ok_lamp`): the model heard the name where a person said
  it, so it is no false wake of the model; it is counted apart;
- a false wake: the shadow says the words began otherwise (its `began` class is counted), or no
  shadow line names that hearing (`no_line`: no line was judged with it at its start). A filler
  before the greeting ("uh, hey Lamp") is a call by the voice's rule, but the shadow has no class
  for it (`other`), so it counts here: rare (the 7 Dec probe), and named in the README.
A played call is heard when a wake began in its window, else missed; a missed one's best near
hearing (pai-name's "near its name", 0.5 up to the bar) in the same window is counted by band.
"""
import hashlib
import json
import os
import re
import subprocess
import sys
import time

NAME, VOICE = "pai-name.service", "pai-voice.service"
WAKE = re.compile(r"heard its name: score=(\d+(?:\.\d+)?)(?: began_ms_ago=(\d+))?")
NEAR = re.compile(r"near its name: score=(\d+(?:\.\d+)?)(?: began_ms_ago=(\d+))?")
SHADOW = re.compile(r"request (\d+): name words shadow: band=(near|bar) score=(\d+(?:\.\d+)?) began=(\w+) answered=(yes|no)")
STARTED = re.compile(r"^Started .*pai-name")
# The voice's lines: when a line's words came back, and when it was known as a call: let out as one
# (SIMPLE_CALLED), or the name alone, its answer waiting for the line after it; and a call found
# partway into a line, with how far in.
LINE_HEARD = re.compile(r"request (\d+) heard \d+ words")
LINE_CALLED = re.compile(r"request (\d+): (?:its answer is played: a detector wake, direct greeting, tap or computer turn "
                         r"called the lamp|only the lamp's name: its answer waits)")
CALL_PARTWAY = re.compile(r"request (\d+): a call came (\d+) ms into the line")
# A line's speech at its confirming moment, as spans in ms before it, oldest first (line_speech.rs): the
# line began its first span's start before the log, when no older span was dropped.
LINE_SPEECH = re.compile(r"request (\d+): its line's speech at the confirming moment: spans_ms_before=(\d+)-\d+\S* "
                         r"speech_ms=(\d+) dropped=(\d+)")
CALL_BEGAN = ("greeting_lamp", "greeting_lam_or_lamb")
NAME_REFUSED = ("ok_lamp",)
# A played call's window: the name is its first words, and pai-name dates a hearing from its start.
PLAYED_BEFORE_MS, PLAYED_AFTER_MS = 500, 1500
# The shadow is written when the voice judges the line, after its words are back: a line may run long.
SHADOW_WITHIN_MS = 60000
NEAR_BANDS = ((0.8, "0.8-0.9"), (0.65, "0.65-0.8"), (0.5, "0.5-0.65"))
KEYS = ("wakes", "nears", "shadows", "starts", "lines_heard", "lines_called", "calls_partway", "line_starts")


def read_journal(rows):
    """journalctl -o json rows as (unix_ms, unit, message), by time."""
    out = []
    for raw in rows:
        raw = raw.strip()
        if not raw:
            continue
        try:
            d = json.loads(raw)
            msg = d.get("MESSAGE")
            at = int(d["__REALTIME_TIMESTAMP"]) / 1000.0
        except (ValueError, KeyError, TypeError):
            continue
        if isinstance(msg, str):
            out.append((at, d.get("_SYSTEMD_UNIT") or d.get("UNIT") or "", msg))
    out.sort(key=lambda e: e[0])
    return out


def events(rows, from_ms=None):
    """The rows' hearings, shadow lines and starts, logged at or after from_ms: times, scores and classes."""
    ev = {key: [] for key in KEYS}
    for at, _, msg in rows:
        if from_ms is not None and at < from_ms:
            continue
        m = WAKE.search(msg)
        if m:
            ev["wakes"].append([at - int(m.group(2) or 0), float(m.group(1))])
            continue
        m = NEAR.search(msg)
        if m:
            ev["nears"].append([at - int(m.group(2) or 0), float(m.group(1))])
            continue
        m = SHADOW.search(msg)
        if m:
            ev["shadows"].append([at, m.group(2), float(m.group(3)), m.group(4)])
            continue
        if STARTED.search(msg):
            ev["starts"].append(at)
            continue
        m = LINE_HEARD.search(msg)
        if m:
            ev["lines_heard"].append([at, int(m.group(1))])
            continue
        m = LINE_CALLED.search(msg)
        if m:
            ev["lines_called"].append([at, int(m.group(1))])
            continue
        m = CALL_PARTWAY.search(msg)
        if m:
            ev["calls_partway"].append([at, int(m.group(1)), int(m.group(2))])
            continue
        m = LINE_SPEECH.search(msg)
        if m:
            # When it began, its request, its speech in ms, and how many older spans were dropped.
            ev["line_starts"].append([at - int(m.group(2)), int(m.group(1)), int(m.group(3)), int(m.group(4))])
    return ev


def merge(reads):
    """The events of several reads, as one."""
    ev = {key: [] for key in KEYS}
    for r in reads:
        for key in KEYS:
            ev[key].extend(r.get(key, []))
    for key in KEYS:
        ev[key].sort(key=lambda e: e[0] if isinstance(e, list) else e)
    return ev


def count(ev, from_ms, to_ms, played):
    """The trial's counts over [from_ms, to_ms), from events() and the calls played. The caller makes sure
    the rows of the window, and SHADOW_WITHIN_MS after it, were read."""
    wakes = [(b, s) for b, s in ev["wakes"] if from_ms <= b < to_ms]
    nears = [(b, s) for b, s in ev["nears"] if from_ms <= b < to_ms]
    shadows = [{"at": a, "band": band, "score": s, "began": began} for a, band, s, began in ev["shadows"]
               if from_ms - 3000 <= a < to_ms + SHADOW_WITHIN_MS]
    calls = [p for p in played if isinstance(p.get("start_ms"), (int, float)) and isinstance(p.get("end_ms"), (int, float))
             and from_ms <= p["start_ms"] < to_ms]

    def in_call(began, p):
        return p["start_ms"] - PLAYED_BEFORE_MS <= began <= p["end_ms"] + PLAYED_AFTER_MS

    heard, missed_near = 0, {label: 0 for _, label in NEAR_BANDS}
    missed_near["none"] = 0
    for p in calls:
        if any(in_call(b, p) for b, _ in wakes):
            heard += 1
            continue
        best = max((s for b, s in nears if in_call(b, p)), default=None)
        label = next((lab for low, lab in NEAR_BANDS if best is not None and best >= low), "none")
        missed_near[label] += 1

    used = set()
    by = {"played": 0, "person": 0, "refused": 0, "false": 0}
    false_began, false_scores = {}, []
    for began, score in wakes:
        if any(in_call(began, p) for p in calls):
            by["played"] += 1
            continue
        match = None
        for i, s in enumerate(shadows):
            if i in used or s["band"] != "bar" or abs(s["score"] - score) > 0.0015:
                continue
            if began - 3000 <= s["at"] <= began + SHADOW_WITHIN_MS:
                match = i
                break
        kind = "no_line"
        if match is not None:
            used.add(match)
            kind = shadows[match]["began"]
        if kind in CALL_BEGAN:
            by["person"] += 1
        elif kind in NAME_REFUSED:
            by["refused"] += 1
        else:
            by["false"] += 1
            false_began[kind] = false_began.get(kind, 0) + 1
            false_scores.append(score)
    return {
        "seen_from_ms": from_ms, "seen_to_ms": to_ms,
        "played_calls": len(calls), "played_heard": heard, "played_missed_near": missed_near,
        "wakes": len(wakes), "wakes_by": by, "false_by_began": false_began,
        "false_scores": sorted(round(s, 3) for s in false_scores),
        "shadow_lines": len([s for s in shadows if s["at"] < to_ms]),
        "pai_name_starts": sum(1 for a in ev["starts"] if from_ms <= a < to_ms),
    }


def first_row_ms(unit):
    """When the journal's oldest row of `unit` was written, in Unix ms (system and user files rotate apart)."""
    p = subprocess.Popen(["journalctl", "-u", unit, "-o", "json", "--output-fields=__REALTIME_TIMESTAMP",
                          "--no-pager", "-q"], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    try:
        first = p.stdout.readline()
    finally:
        p.kill()
        p.wait()
    try:
        return int(json.loads(first)["__REALTIME_TIMESTAMP"]) // 1000
    except (ValueError, KeyError, TypeError):
        return None


def model_sha():
    """The SHA-256 of the name model the running pai-name loaded: --name-model, else name.onnx in --models."""
    try:
        pid = subprocess.run(["systemctl", "show", "-p", "MainPID", "--value", NAME],
                             capture_output=True, text=True, timeout=15).stdout.strip()
        with open("/proc/%s/cmdline" % pid, "rb") as f:
            args = f.read().decode(errors="replace").split("\0")
    except (OSError, ValueError, subprocess.SubprocessError):
        return None
    path = None
    for flag, value in zip(args, args[1:]):
        if flag == "--name-model":
            path = value
        elif flag == "--models" and path is None:
            path = os.path.join(value, "name.onnx")
    if not path:
        return None
    try:
        with open(path, "rb") as f:
            return hashlib.sha256(f.read()).hexdigest()
    except OSError:
        return None


def main(argv):
    if len(argv) != 2 or argv[0] != "rows":
        print(__doc__, file=sys.stderr)
        return 2
    from_ms = int(argv[1])
    # Both units' rows are there from the later of their first rows.
    firsts = [first_row_ms(unit) for unit in (NAME, VOICE)]
    read_ms = int(time.time() * 1000)
    rows = subprocess.run(["journalctl", "-u", NAME, "-u", VOICE, "--since", "@%d" % (from_ms // 1000),
                           "--until", "@%d" % (read_ms // 1000 + 1), "-o", "json", "--no-pager"],
                          capture_output=True, text=True, timeout=600).stdout.splitlines()
    out = events([r for r in read_journal(rows) if r[0] < read_ms], from_ms)
    out.update({"from_ms": from_ms, "read_ms": read_ms,
                "units_from_ms": None if None in firsts else max(firsts), "model_sha256_now": model_sha()})
    print(json.dumps(out))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
