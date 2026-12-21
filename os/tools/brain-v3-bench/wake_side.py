#!/usr/bin/env python3
"""The wake trial's counts, read on the lamp (the PM's (c) on #11876, 21 Dec: a name model swapped in
for the installed one, with the live test playing its calls). Sent over ssh and run as root with
`python3 -I - count FROM_MS TO_MS PLAYED_B64`, as lamp_side.py is. It reads the journal only:
pai-name's own lines and pai-voice's name-words shadow (PAI_NAME_WORDS_SHADOW=on). What it prints
is counts, scores, times and the running model's SHA-256, never words.

    count FROM_MS TO_MS PLAYED_B64
        FROM_MS, TO_MS: the window, Unix ms on the lamp's clock.
        PLAYED_B64: base64 of JSON [{"id", "start_ms", "end_ms"}...], the calls the live test played
        in the window (bench.py keeps them in each pass's live-N.json), on the lamp's clock.

The journal on a test lamp is rotated by size and may hold less than an hour, so only what it still
holds is read: the window starts no earlier than the journal's oldest row, and ends SHADOW_WITHIN_MS
before now, so a wake's shadow line has been written. The window read is returned as seen_from_ms and
seen_to_ms; read it every half hour (wake_day.py --tally) to cover a day.

A wake is pai-name's "heard its name" (its bar). Each wake is one of:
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
import base64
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
CALL_BEGAN = ("greeting_lamp", "greeting_lam_or_lamb")
NAME_REFUSED = ("ok_lamp",)
# A played call's window: the name is its first words, and pai-name dates a hearing from its start.
PLAYED_BEFORE_MS, PLAYED_AFTER_MS = 500, 1500
# The shadow is written when the voice judges the line, after its words are back: a line may run long.
SHADOW_WITHIN_MS = 60000
NEAR_BANDS = ((0.8, "0.8-0.9"), (0.65, "0.65-0.8"), (0.5, "0.5-0.65"))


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


def hearings(rows, pattern):
    """(began_ms, score) of each line `pattern` matches: logged at its end, dated back to its start."""
    out = []
    for at, _, msg in rows:
        m = pattern.search(msg)
        if m:
            out.append((at - int(m.group(2) or 0), float(m.group(1))))
    return out


def count(rows, from_ms, to_ms, played, oldest_ms=None, now_ms=None):
    """The trial's counts from the journal rows of pai-name and pai-voice, over the part of
    [from_ms, to_ms) the journal holds: from its oldest row, to SHADOW_WITHIN_MS before now."""
    if oldest_ms is not None:
        from_ms = max(from_ms, oldest_ms)
    if now_ms is not None:
        to_ms = min(to_ms, now_ms - SHADOW_WITHIN_MS)
    if to_ms <= from_ms:
        to_ms = from_ms
    wakes = [w for w in hearings(rows, WAKE) if from_ms <= w[0] < to_ms]
    nears = [n for n in hearings(rows, NEAR) if from_ms <= n[0] < to_ms]
    shadows = []
    for at, _, msg in rows:
        m = SHADOW.search(msg)
        if m and from_ms <= at < to_ms + SHADOW_WITHIN_MS:
            shadows.append({"at": at, "band": m.group(2), "score": float(m.group(3)), "began": m.group(4)})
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
    false_began, scores = {}, {"person": [], "false": []}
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
            scores["person"].append(score)
        elif kind in NAME_REFUSED:
            by["refused"] += 1
        else:
            by["false"] += 1
            false_began[kind] = false_began.get(kind, 0) + 1
            scores["false"].append(score)
    restarts = sum(1 for at, _, msg in rows if from_ms <= at < to_ms and STARTED.search(msg))
    return {
        "seen_from_ms": from_ms, "seen_to_ms": to_ms,
        "played_calls": len(calls), "played_heard": heard, "played_missed_near": missed_near,
        "wakes": len(wakes), "wakes_by": by, "false_by_began": false_began,
        "false_scores": sorted(round(s, 3) for s in scores["false"]),
        "shadow_lines": len([s for s in shadows if s["at"] < to_ms]),
        "pai_name_starts": restarts,
    }


def oldest_ms():
    """When the journal's oldest row was written, in Unix ms: before it, nothing can be counted."""
    p = subprocess.Popen(["journalctl", "-o", "json", "--output-fields=__REALTIME_TIMESTAMP", "--no-pager", "-q"],
                         stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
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
    if len(argv) != 4 or argv[0] != "count":
        print(__doc__, file=sys.stderr)
        return 2
    from_ms, to_ms = int(argv[1]), int(argv[2])
    played = json.loads(base64.b64decode(argv[3]).decode())
    oldest = oldest_ms()
    rows = subprocess.run(["journalctl", "-u", NAME, "-u", VOICE, "--since", "@%d" % (from_ms // 1000),
                           "--until", "@%d" % ((to_ms + SHADOW_WITHIN_MS) // 1000 + 1), "-o", "json", "--no-pager"],
                          capture_output=True, text=True, timeout=600).stdout.splitlines()
    out = count(read_journal(rows), from_ms, to_ms, played, oldest, int(time.time() * 1000))
    out["journal_oldest_ms"] = oldest
    out["model_sha256_now"] = model_sha()
    print(json.dumps(out))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
