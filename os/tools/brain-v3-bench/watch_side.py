#!/usr/bin/env python3
"""The live watch's lamp side (item 3 of the PM's 03:05 on #11876): one window of the stream on the lamp,
as counts and kinds only.

Run on the lamp by live_watch.py, as root, with this file on stdin:
    sudo -n python3 -I - count PAI_BUS SECONDS

It taps `thought/step`, `robot/outcome` and `mood/state` for SECONDS with `pai-bus tap`, follows
`pai-thought`'s journal through the same window as it is written (the lamp's journal is capped and can
turn over in under an hour), and prints one JSON object. Nothing is written on the
lamp. The record's answers and the actions' `what` stay in memory and are never printed, except the
body's and the light's closed words (nod, glance, warm, dim...), which are the lamp's own moves.
It reads and changes nothing: no lock is taken, nothing is played.
"""
import json
import re
import statistics
import subprocess
import sys
import threading
import time

TOPICS = ("thought/step", "robot/outcome", "mood/state")
STEP = re.compile(r"pai-thought: step (\S+): (\w+), (\d+) actions, (\d+) ms")
REFUSED = re.compile(r"pai-thought: step \S+: refused: ")
FAILED = re.compile(r"pai-thought: step \S+: failed: ")
CUT = re.compile(r"pai-thought: step \S+: cut by ")
UNPUBLISHED = re.compile(r"pai-thought: step \S+: not published: ")
CLOSED = {"body": {"nod", "glance", "lean", "look", "turn away"}, "light": {"warm", "dim", "lift", "settle"}}
CODE = re.compile(r"[a-z0-9_:.-]{1,40}")
KINDS = ("body", "light", "skill", "talk", "task", "note", "intention")

# What would look robotic to someone at the desk (the PM's 03:05), as numbers to flag.
UNASKED_TALKS_PER_HOUR = 3  # the lamp's own remarks: rest is the default
TALKS_PER_HOUR = 20
METRONOME_CV = 0.05  # gaps between steps this even look like a clock, not a living thing
METRONOME_MIN = 6
SAME_ACT_RUN = 2  # the same body or light word in this many steps in a row


def split_tap(line):
    """`pai-bus tap`'s line: the header's JSON, a space, the payload's JSON. (header, payload) or None."""
    try:
        header, end = json.JSONDecoder().raw_decode(line)
        payload = json.loads(line[end:].strip())
    except ValueError:
        return None
    return (header, payload) if isinstance(header, dict) else None


def closed_word(kind, what):
    """A body or light act's word when it is one of the lamp's own, else None (never free text)."""
    w = (what or "").strip().lower().rstrip(".")
    return w if w in CLOSED.get(kind, ()) else None


def asleep_share(moods, end):
    """The share of time asleep, by time, not by message: `mood/state` may be said only when it
    changes. Each state holds until the next, and the last until `end`. None with no state seen."""
    seen = [(t, bool(m.get("asleep"))) for t, m in moods if isinstance(m, dict) and "asleep" in m]
    if not seen:
        return None
    seen.sort(key=lambda x: x[0])
    marks = [t for t, _ in seen[1:]] + [max(end, seen[-1][0])]
    total = marks[-1] - seen[0][0]
    if total <= 0:
        return 1.0 if seen[-1][1] else 0.0
    asleep = sum(b - t for (t, a), b in zip(seen, marks) if a)
    return round(asleep / total, 2)


def count(steps, outcomes, moods, journal, seconds, end=None):
    """The window's numbers. steps: [(t, payload)]; outcomes: [(t, payload)]; moods: [(t, payload)];
    journal: pai-thought's lines; seconds: the window's length; end: when the window ended, on the
    same clock as the times (default: the last time seen)."""
    hours, minutes = seconds / 3600.0, seconds / 60.0
    out = {"seconds": seconds, "steps": len(steps)}
    causes = {}
    for _, s in steps:
        c = s.get("cause") or "?"
        causes[c] = causes.get(c, 0) + 1
    out["steps_per_min"] = {c: round(n / minutes, 2) for c, n in sorted(causes.items())} if minutes else {}
    acts, words, talks_answer, talks_own, rests = {}, {}, 0, 0, 0
    for _, s in steps:
        actions = [a for a in s.get("actions") or [] if isinstance(a, dict)]
        if not actions:
            rests += 1
        for a in actions:
            kind = a.get("kind")
            if kind not in KINDS:
                continue
            acts[kind] = acts.get(kind, 0) + 1
            w = closed_word(kind, a.get("what"))
            if w:
                key = "%s:%s" % (kind, w)
                words[key] = words.get(key, 0) + 1
            if kind == "talk":
                if a.get("answers"):
                    talks_answer += 1
                else:
                    talks_own += 1
    out["acts_per_hour"] = {k: round(n / hours, 1) for k, n in sorted(acts.items())} if hours else {}
    out["moves"] = dict(sorted(words.items()))
    out["talks_per_hour"] = {"answering": round(talks_answer / hours, 1), "own": round(talks_own / hours, 1)} if hours else {}
    out["rests"] = rests
    out["rest_share"] = round(rests / len(steps), 2) if steps else None
    done = {}
    for _, o in outcomes:
        k = "%s:%s" % (o.get("who") or "?", o.get("outcome") or "?")
        done[k] = done.get(k, 0) + 1
    out["outcomes"] = dict(sorted(done.items()))
    # The body's moves that played, by the code pai-world gives them (glance, called, lean...): the lamp's
    # own move names, never words. With the busiest minute, they show a lamp that fidgets on its own.
    moved = sorted(t for t, o in outcomes if o.get("who") == "body" and o.get("outcome") == "did")
    names = {}
    for _, o in outcomes:
        if o.get("who") == "body" and o.get("outcome") == "did":
            n = o.get("what") if isinstance(o.get("what"), str) and CODE.fullmatch(o.get("what")) else "unnamed"
            names[n] = names.get(n, 0) + 1
    out["body_moves"] = dict(sorted(names.items(), key=lambda kv: (-kv[1], kv[0])))
    out["body_busiest_minute"] = max((sum(1 for u in moved if t <= u < t + 60) for t in moved), default=0)
    if end is None:
        end = max([t for t, _ in moods] or [0])
    out["asleep_share"] = asleep_share(moods, end)
    took = [int(m.group(4)) for line in journal if (m := STEP.search(line))]
    out["step_ms"] = {"n": len(took), "p50": int(statistics.median(took)) if took else None,
                      "p90": int(sorted(took)[int(0.9 * (len(took) - 1))]) if took else None,
                      "max": max(took) if took else None}
    out["refused"] = sum(1 for line in journal if REFUSED.search(line))
    out["failed"] = sum(1 for line in journal if FAILED.search(line))
    out["cut"] = sum(1 for line in journal if CUT.search(line))
    out["not_published"] = sum(1 for line in journal if UNPUBLISHED.search(line))
    out["flags"] = flags(steps, out, hours)
    return out


def flags(steps, out, hours):
    """What would look robotic to someone at the desk, each a short reason with its number."""
    found = []
    if hours and out["talks_per_hour"].get("own", 0) > UNASKED_TALKS_PER_HOUR:
        found.append("chatter: %.1f own remarks an hour (more than %d)" % (out["talks_per_hour"]["own"], UNASKED_TALKS_PER_HOUR))
    if hours and sum(out["talks_per_hour"].values()) > TALKS_PER_HOUR:
        found.append("chatter: %.1f talks an hour (more than %d)" % (sum(out["talks_per_hour"].values()), TALKS_PER_HOUR))
    # The same body or light word in steps in a row.
    run, last, worst = 0, None, (0, None)
    for _, s in steps:
        mine = sorted({"%s:%s" % (a.get("kind"), w) for a in s.get("actions") or [] if isinstance(a, dict)
                       and (w := closed_word(a.get("kind"), a.get("what")))})
        if mine and mine == last:
            run += 1
        else:
            run = 1 if mine else 0
        last = mine or None
        if run > worst[0]:
            worst = (run, mine)
    if worst[0] >= SAME_ACT_RUN:
        found.append("the same act in %d steps in a row: %s" % (worst[0], ", ".join(worst[1])))
    # Two own remarks in a row, nobody having spoken.
    own = [any(isinstance(a, dict) and a.get("kind") == "talk" and not a.get("answers") for a in s.get("actions") or [])
           for _, s in steps]
    pairs = sum(1 for a, b in zip(own, own[1:]) if a and b)
    if pairs:
        found.append("own remarks in two steps in a row: %d times" % pairs)
    # A stuck rhythm: the clock's steps, or the body's moves, as even as a metronome.
    for name, times in (("clock steps", [t for t, s in steps if s.get("cause") == "clock"]),
                        ("body moves", [t for t, s in steps if any(isinstance(a, dict) and a.get("kind") == "body"
                                                                   for a in s.get("actions") or [])])):
        gaps = [b - a for a, b in zip(times, times[1:])]
        if len(gaps) >= METRONOME_MIN and statistics.mean(gaps) > 0:
            cv = statistics.pstdev(gaps) / statistics.mean(gaps)
            if cv < METRONOME_CV:
                found.append("a stuck rhythm: %s every %.1f s (spread %.0f%%)" % (name, statistics.mean(gaps), 100 * cv))
    return found


def tap(pai_bus, topic, seconds, into):
    p = subprocess.Popen([pai_bus, "tap", topic, "--name", "watch", "--seconds", str(seconds)],
                         stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, errors="replace")
    for line in p.stdout:
        got = split_tap(line.strip())
        if got:
            into.append((time.time(), got[1]))
    p.wait()


def follow(command, into):
    """Read a following command's lines into `into` until it is stopped. The lamp's journal is capped and
    can turn over in under an hour (#12464 c7970940306), so a window reads it as it is written, not after."""
    p = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, errors="replace")
    reader = threading.Thread(target=lambda: into.extend(line.rstrip("\n") for line in p.stdout), daemon=True)
    reader.start()
    return p, reader


def main(argv):
    if len(argv) != 3 or argv[0] != "count":
        print(__doc__, file=sys.stderr)
        return 2
    pai_bus, seconds = argv[1], int(argv[2])
    start = int(time.time())
    got = {t: [] for t in TOPICS}
    journal = []
    jproc, jreader = follow(["journalctl", "-u", "pai-thought", "-f", "-n", "0", "--no-pager", "-o", "cat"], journal)
    threads = [threading.Thread(target=tap, args=(pai_bus, t, seconds, got[t])) for t in TOPICS]
    for th in threads:
        th.start()
    for th in threads:
        th.join()
    time.sleep(2)  # the last step's journal line, written just after its message
    jproc.terminate()
    jproc.wait()
    jreader.join(timeout=5)
    out = count(got["thought/step"], got["robot/outcome"], got["mood/state"], journal, seconds, end=time.time())
    out["start_unix"] = start
    print(json.dumps(out))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
