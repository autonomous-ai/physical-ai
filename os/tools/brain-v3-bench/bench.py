#!/usr/bin/env python3
"""Brain v3's A/B bench: today's build (A) against Brain v3 (B) on a real lamp, with the real voice.

Run on the Mac beside the lamp, under the lamp's lock (os/tools/lamp-lock.sh run ...). See README.md.

    bench.py run   --lamp lamp-XXXX --trial DIR [--order A,B,A,B] [--out OUT] ...
    bench.py table OUT                 the A against B table of a run's rounds
    bench.py round --lamp ... --arm A  one round on the arm the lamp is on now (no switch)
    bench.py live  --lamp lamp-XXXX    Brain v3's continuous real-use test: a pass every 20 minutes

Per round: check the lamp can hear, start `pai-bus record-all` on the lamp, play each line
of lines.json from this Mac's speakers, wait for the lamp to finish, then have
lamp_side.py read the round on the lamp. Only verdicts, times and counts come back.
"""
import argparse
import base64
import datetime
import importlib.util
import json
import os
import re
import shlex
import signal
import statistics
import subprocess
import socket
import sys
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
SIDE_SCRIPT = os.path.join(HERE, "lamp_side.py")
ENDS_SCRIPT = os.path.join(HERE, "..", "act_ends.py")


def side_code():
    """What a lamp is sent: how an act ends, and the script that reads it."""
    with open(ENDS_SCRIPT) as ends, open(SIDE_SCRIPT) as side:
        return ends.read() + "\n" + side.read()
NAP = (1225, 1330)  # the lamp's nap hour, by the Mac's clock: no played lines
SETTLE_S = 90  # after a switch, before the first line
QUIET_FOR_S = 1.5  # the lamp is done when it has spoken and then been quiet this long
LINE_MAX_S = 30
GAP_S = 2.0
LEASE_RENEW_S = 240  # a live pass renews the lamp's lock this often (its lease is 600 s)
CARRY_WAIT_S = 45  # after a carried reminder falls due, how long its saying is waited for
CARRY_EARLY_MS = 20000  # a carried reminder due sooner than this after the round's recorder starts is void
BUSY_LINES = 2  # in the first live pass of each hour, this many lines are played over a bed of talk


def load_room_sound():
    """hear-m2's room_sound.py beside this file (#11876 c7907855451): plays a line as a case, `busy`, `far` or
    `heldout`, and returns the line's own start and end in seconds from the call. Missing, every line plays plain."""
    path = os.path.join(HERE, "room_sound.py")
    if not os.path.exists(path):
        return None
    spec = importlib.util.spec_from_file_location("room_sound", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def plan_cases(ids, number, busy, heldout):
    """{line id: case} for one live pass (#11876 c7907629237): `far` on one line in every pass, `heldout` on one
    when its clips are on this Mac (the kept Hey Lamp set's voices that training never saw: no person's own voice
    is played in the office, the PM's 17:12 on #12233), and `busy` on BUSY_LINES lines when this pass
    carries the hour's bed of talk. Each turns with the pass number, so every line meets each case in time; no
    line has two."""
    out, n = {}, len(ids)
    if not n:
        return out
    wanted = [("far", 0)] + ([("heldout", 2)] if heldout else []) + ([("busy", 1), ("busy", 3)][:BUSY_LINES] if busy else [])
    for case, shift in wanted:
        for k in range(n):
            line = ids[(number + shift + k) % n]
            if line not in out:
                out[line] = case
                break
    return out


def cases_cell(result):
    """The pass's cases, one per line played as one: case and line, whether the voice took it as called, how it
    was answered, the cut and the time from the line's end to the lamp's first sound. No words."""
    by = {x["id"]: x for x in result.get("lines", [])}
    parts = []
    for p in result.get("played", []):
        case = p.get("case")
        if not case:
            continue
        r = by.get(p["id"]) or {}
        took = "NOT CALLED" if r.get("not_called") else (r.get("outcome") or "not judged")
        cell = "%s %s: %s" % (case, p["id"], took)
        if r.get("cut_words"):
            cell += " %s" % r["cut_words"]
        if r.get("first_sound_ms") is not None:
            cell += " %.1f s" % (r["first_sound_ms"] / 1000)  # already from the line's end (lamp_side.analyze)
        parts.append(cell)
    return "; ".join(parts)


def busy_played(result):
    """Whether the pass played its bed of talk: a pass that voided (the nap hour, a lamp that can't hear) didn't,
    so the hour's bed is still due."""
    return not result.get("void") and any(p.get("case") == "busy" for p in result.get("played", []))


class Lamp:
    def __init__(self, ssh):
        self.ssh = shlex.split(ssh)

    def sh(self, command, timeout=120, input_text=None):
        p = subprocess.run(self.ssh + [command], capture_output=True, text=True, timeout=timeout, input=input_text)
        return p.returncode, p.stdout, p.stderr

    def side(self, *args, timeout=300):
        code = side_code()
        cmd = "sudo -n python3 -I - " + " ".join(shlex.quote(a) for a in args)
        rc, out, err = self.sh(cmd, timeout=timeout, input_text=code)
        if rc != 0:
            raise RuntimeError("lamp_side %s: exit %d: %s" % (args[0], rc, err.strip()[:300]))
        return out.strip()

    def now_ms(self):
        """The lamp's clock, and its offset from this Mac's, in ms."""
        t0 = time.time() * 1000
        _, out, _ = self.sh("date +%s%3N")
        t1 = time.time() * 1000
        lamp = int(out.strip())
        return lamp, lamp - (t0 + t1) / 2

    def voice_state(self):
        _, out, _ = self.sh("sudo -n tail -1 /run/pai-bus/voice/state/latest", timeout=15)
        try:
            return json.loads(out.strip().splitlines()[-1]).get("state")
        except (ValueError, IndexError):
            return None


def the_design():
    """Brain v3's design in this checkout, for the lamp's side to compare with the lamp:
    {"contract", "commit", "programs", "links"}, read by os/tools/brain-v3-design/brain_design.py."""
    spec = importlib.util.spec_from_file_location("brain_design", os.path.join(HERE, "..", "brain-v3-design", "brain_design.py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    out = mod.design()
    links = mod.links_to_judge(out)
    return {"contract": out["source"]["contract_version"], "commit": out["source"]["commit"][:10],
            # Also a program that only stands at the end of a link: the lamp half knows a sender by this list.
            "programs": sorted({*out["programs"], *(end for link in links for end in link[1:3])}), "links": links}


def tz_minutes(z):
    """`date +%z`'s "+0700" as minutes east of UTC."""
    sign = -1 if z.startswith("-") else 1
    return sign * (int(z[1:3]) * 60 + int(z[3:5]))


def with_call(text, call):
    """The line with the lamp's call word in place of "Hey Lamp", so other lamps in the room
    don't take it (#11876: in the first rounds, other lamps answered and cut answers)."""
    if call and text.startswith("Hey Lamp"):
        return call + text[len("Hey Lamp"):]
    return text


def in_nap():
    hm = int(datetime.datetime.now().strftime("%H%M"))
    return NAP[0] <= hm < NAP[1]


def say(text, voice, rate):
    subprocess.run(["say", "-v", voice, "-r", str(rate), text], check=True)


def wait_done(lamp):
    """Wait until the lamp has spoken and then been quiet for QUIET_FOR_S, or LINE_MAX_S."""
    spoke, quiet_since, end = False, None, time.time() + LINE_MAX_S
    while time.time() < end:
        st = lamp.voice_state()
        if st == "speaking" or st == "thinking":
            spoke, quiet_since = spoke or st == "speaking", None
        elif spoke and st in ("resting", "listening"):
            quiet_since = quiet_since or time.time()
            if time.time() - quiet_since >= QUIET_FOR_S:
                return True
        time.sleep(0.4)
    return False


def round_(lamp, args, arm, number, spec, run_dir, carry=None, carried=None, design=None, cases=None, room=None):
    """One round. cases: {line id: case}, played by room (room_sound) as that case. design: the_design(), to compare the lamp with it in this round. carry: a line to set last, falling due in the next round. carried: one set in the
    round before, {"due_ms", "words"} on the lamp's clock: this round waits for it before its own lines."""
    if in_nap():
        return {"arm": arm, "round": number, "void": "the nap hour"}
    hear = json.loads(lamp.side("can-hear"))
    if hear.get("muted") is not False or hear.get("permitted") is not True:
        return {"arm": arm, "round": number, "void": "the lamp can't hear: %s" % hear}
    rec = "%s/r%d-%s.jsonl" % (run_dir, number, arm)
    seconds = (len(spec) * (LINE_MAX_S + 10) + 240 + (carried and CARRY_WAIT_S or 0) + (carry and LINE_MAX_S + 10 or 0)
               + sum(line.get("expect", {}).get("due_within_s", 0) + line.get("expect", {}).get("window_s", 0) for line in spec))
    if carried:
        seconds += max(0, int((carried["due_ms"] - lamp.now_ms()[0]) / 1000))
    pid = lamp.side("record", args.pai_bus, rec, str(seconds))
    time.sleep(3)
    tz_min = tz_minutes(lamp.sh("date +%z")[1].strip())
    played, carry_due_ms = [], None

    def play(line):
        text = line["say"] if isinstance(line["say"], str) else line["say"][(number - 1) % len(line["say"])]
        text = with_call(text, args.call)
        _, off = lamp.now_ms()
        case = (cases or {}).get(line["id"]) if room else None
        if case:
            # The line's own start and end, inside what the case played (a bed of talk begins before it).
            called_ms = time.time() * 1000 + off
            line_s, line_e = room.play(case, text, args.voice, args.rate)
            start, end = called_ms + 1000 * line_s, called_ms + 1000 * line_e
        else:
            start = time.time() * 1000 + off
            say(text, args.voice, args.rate)
            end = time.time() * 1000 + off
        played.append({"id": line["id"], "start_ms": start, "end_ms": end, "said": text, "tz_min": tz_min})
        if case:
            played[-1]["case"] = case
        wait_done(lamp)
        if line.get("then"):
            # The person's answer to what the lamp read back (a task's yes), once it has gone quiet.
            time.sleep(0.8)
            say(line["then"], args.voice, args.rate)
            played[-1]["then_ms"] = time.time() * 1000 + off
            wait_done(lamp)
        time.sleep(GAP_S)
        return end, off

    try:
        if carried:
            now, _ = lamp.now_ms()
            entry = {"id": "carry-due", "kind": "due", "start_ms": now - 3000, "end_ms": carried["due_ms"] + CARRY_WAIT_S * 1000,
                     "words": carried["words"]}
            if now > carried["due_ms"] - CARRY_EARLY_MS:
                entry["void"] = "due before this round was recording"
            else:
                time.sleep((entry["end_ms"] - now) / 1000)
            played.append(entry)
        for line in spec:
            end, off = play(line)
            due = line.get("expect", {}).get("due_within_s") or line.get("expect", {}).get("window_s")
            if due:
                time.sleep(max(0, due - (time.time() * 1000 + off - end) / 1000))
        if carry:
            end, _ = play(carry)
            carry_due_ms = end + 1000 * carry["expect"]["due_after_s"]
    finally:
        time.sleep(3)
        lamp.side("stop", pid)
    spec_b64 = base64.b64encode(json.dumps(spec + ([carry] if carry else [])).encode()).decode()
    played_b64 = base64.b64encode(json.dumps(played).encode()).decode()
    against = []
    if design:
        asked = {k: design[k] for k in ("programs", "links")}
        against = [args.pai_bus, base64.b64encode(json.dumps(asked).encode()).decode()]
    out = json.loads(lamp.side("analyze", rec, spec_b64, played_b64, *against))
    if design and out.get("design"):
        out["design"].update({k: design[k] for k in ("contract", "commit")})
    out.update({"arm": arm, "round": number, "call": args.call or "Hey Lamp"})
    # When each line played, on the lamp's clock, ids and times only: wake_day.py counts calls heard from them.
    out["played"] = [{k: p[k] for k in ("id", "kind", "case", "start_ms", "end_ms") if k in p} for p in played]
    if carry and any(x["id"] == carry["id"] and x.get("reminder_set") for x in out["lines"]):
        out["carry_due_ms"], out["carry_words"] = carry_due_ms, carry["expect"]["reminder_words"]
    return out


def switch(lamp, args, to):
    script = "%s/barm-steps.sh" % args.trial
    step = "on %s" % shlex.quote(args.trial) if to == "B" else "back"
    rc, out, err = lamp.sh("sudo -n sh %s %s" % (shlex.quote(script), step), timeout=300)
    if rc != 0:
        raise RuntimeError("the switch to %s failed (exit %d): %s" % (to, rc, (err or out).strip()[-300:]))
    if to == "B":
        rc, out, err = lamp.sh("sudo -n sh %s check" % shlex.quote(script), timeout=120)
        if rc != 0:
            lamp.sh("sudo -n sh %s back" % shlex.quote(script), timeout=300)
            raise RuntimeError("B's check failed, A put back: %s" % (err or out).strip()[-300:])
    time.sleep(SETTLE_S)


def forget(lamp, args, run_dir):
    """The run's recordings hold what people said: they go with the run, even one that failed."""
    if not args.keep:
        lamp.side("forget", run_dir)


def preflight(lamp, args):
    """Before anything changes: the trial's script and a pai-bus that runs. None when all is there."""
    script = "%s/barm-steps.sh" % args.trial
    rc, _, _ = lamp.sh("sudo -n test -f %s" % shlex.quote(script), timeout=30)
    if rc != 0:
        return "no %s on the lamp: copy the trial's binaries and script there first" % script
    rc, _, _ = lamp.sh("sudo -n test -x %s" % shlex.quote(args.pai_bus), timeout=30)
    if rc != 0:
        return "%s isn't there or can't run (an artifact's copy may need chmod 0755)" % args.pai_bus
    return None


def lock_held(args):
    tool = os.path.join(HERE, "..", "lamp-lock.sh")
    p = subprocess.run([tool, args.lamp, "status"], capture_output=True, text=True)
    return p.returncode == 1


def cmd_run(args):
    lamp = Lamp(args.ssh)
    if not args.no_lock_check and not lock_held(args):
        print("%s's lock isn't held: run the bench under os/tools/lamp-lock.sh %s run ..." % (args.lamp, args.lamp), file=sys.stderr)
        return 1
    problem = preflight(lamp, args)
    if problem:
        print(problem, file=sys.stderr)
        return 1
    with open(args.lines) as f:
        doc = json.load(f)
    spec, carry_line = doc["lines"], doc.get("carry")
    stamp = datetime.datetime.now().strftime("%Y%m%d-%H%M%S")
    run_dir = "/var/lib/pai-bench/%s" % stamp
    os.makedirs(args.out, exist_ok=True)
    order = [a.strip() for a in args.order.split(",") if a.strip()]
    on, carried = "A", None
    try:
        for i, arm in enumerate(order, 1):
            if arm != on:
                switch(lamp, args, arm)
                on = arm
            # The due reminder said once: set at the end of an A round, it falls due in the B round after it.
            carry = carry_line if carry_line and arm == "A" and i < len(order) and order[i] == "B" else None
            result = round_(lamp, args, arm, i, spec, run_dir, carry=carry, carried=carried)
            carried = {"due_ms": result["carry_due_ms"], "words": result["carry_words"]} if result.get("carry_due_ms") else None
            with open(os.path.join(args.out, "r%d-%s.json" % (i, arm)), "w") as f:
                json.dump(result, f, indent=1)
            print("round %d (%s): %s" % (i, arm, result.get("void") or "%d lines" % len(result["lines"])), flush=True)
    finally:
        try:
            if on != "A":
                switch(lamp, args, "A")
        finally:
            forget(lamp, args, run_dir)
    print(table(args.out))
    with open(os.path.join(args.out, "table.md"), "w") as f:
        f.write(table(args.out))
    return 0


LIVE_HEAD = ["start", "pass", "arm", "result", "time", "light", "reminder", "look", "task",
             "restarts", "health", "hearing", "why"]
# The design against the lamp in the pass (lamp_side.judge_links), last so an older live.tsv's rows still fit.
DESIGN_HEAD = ["flowing", "silent", "no_publisher", "no_reader", "not_yet"]
LIVE_HEAD += DESIGN_HEAD
# The lines the voice took as not said to the lamp (a missed wake), counted apart from the build's own result; last again.
LIVE_HEAD += ["missed_wake"]
# The room it played in, from pai-name's minute lines (lamp_side.room): median loudness in dB full scale, and the
# frames pai-name lost. A busy room's pass is reported beside a quiet room's, never read as one; last again.
LIVE_HEAD += ["room_db", "frames_lost"]
# The lines played as a case (a bed of talk, from across the room, a person's own call): cases_cell; last again.
LIVE_HEAD += ["cases"]


def task_cell(r):
    """How far the line's agent task went. Under A, the voice's own lines; under B, the mind's asks and
    pai-tasks' robot/outcome, so a task that stopped says where and by which code."""
    ended, asks = r.get("task_ended"), r.get("task_asks") or []
    if ended:
        return "task " + " ".join(x for x in ended if x)
    if asks:
        verb, setting = asks[-1]
        taken = setting in (None, "accepted")
        return "task " + {"prepare": "offered, not run", "run": "run, no outcome yet", "cancel": "cancelled"}.get(verb, verb) if taken \
            else "task %s refused: %s" % (verb, setting)
    return "task " + ("/".join(k for k in ("started", "handed", "news") if r.get("task_" + k)) or "none")


def live_cell(r):
    """One line of a live pass, short: how it was taken, what was said, the act."""
    # A line the voice took as not said to the lamp never reached the mind: it's a missed call, not a quiet answer.
    parts = ["NOT CALLED" if r.get("not_called") else r["outcome"]]  # what followed a line no turn took still shows (B's mind acts on it)
    if r.get("said_ok") is not None:
        parts.append("said " + ("ok" if r["said_ok"] else "WRONG"))
    if r.get("recorded") is False and not r.get("act_done"):
        parts.append("not recorded")  # what was not seen is not known: no "NOT done", no "none"
    elif r.get("act") == "task":
        parts.append(task_cell(r))
    elif r.get("act") == "reminder":
        parts.append("reminder " + ("not set" if not r.get("reminder_set") else
                                    "set, not due" if not r.get("due") else "said x%s" % r.get("said_after_due")))
    elif r.get("act"):
        parts.append("%s %s" % (r["act"], "done" if r.get("act_done") else "NOT done"))
    if r.get("yes_not_called"):
        parts.append("yes NOT CALLED")
    if r.get("act_by") == "robot/outcome":
        parts.append("(robot/outcome)")
    return " ".join(parts)


def live_ok(r):
    """A line passes when it was taken and answered aloud (or held, as the voice may), said right when words
    are expected, and its act done. A turn heard and left silent fails (hear-m2's P1 on #11953)."""
    if r["outcome"] in ("not taken", "no answer") or r.get("not_called") or r.get("said_ok") is False:
        return False
    if r.get("said_expected") and r.get("said_ok") is not True:
        return False
    if r.get("act") == "reminder":
        return bool(r.get("reminder_set")) and r.get("said_after_due") == 1
    if r.get("act"):
        return bool(r.get("act_done"))
    return True


def live_row(start, n, state, result):
    """The pass's row: PASS when every line the lamp took as called was taken, said right and its act done; VOID
    when it didn't run, or when the recording ended before its lines did, so they can't be judged.

    A missed wake (a line the voice took as not said to the lamp, `not_called`) is the hearing's, not the build's:
    it is counted in `missed_wake` and named in `why`, and the result is the called lines' alone. So is a task's yes
    taken as not called (`yes_not_called`): the line is judged up to the yes, its act isn't. With every line missed,
    or no line at all, there is nothing of the build's to judge: NO CALL."""
    by = {x["id"]: x for x in result.get("lines", [])}
    unseen = [i for i, x in by.items() if x.get("recorded") is False]
    # A task's yes the voice took as not called is a missed wake too: the line before it still counts, its act doesn't.
    missed = [i if x.get("not_called") else i + " (its yes)" for i, x in by.items() if x.get("not_called") or x.get("yes_not_called")]
    called = [x if not x.get("yes_not_called") else dict(x, act=None) for x in by.values() if not x.get("not_called")]
    if result.get("void"):
        verdict, why = "VOID", result["void"]
    elif unseen:
        verdict, why = "VOID", "the recording ended before: " + ", ".join(unseen)
    elif not called:
        verdict, why = "NO CALL", "every line a missed wake" if missed else "no line judged"
    else:
        verdict = "PASS" if all(live_ok(x) for x in called) else "CHECK"
        why = "missed wake, not the build's: " + ", ".join(missed) if missed else ""
    row = [start, str(n), state.get("arm", "?"), verdict]
    row += [live_cell(by[i]) if i in by else "" for i in ("time", "light", "reminder", "look", "task")]
    row += [str(state.get(k)) for k in ("restarts", "health", "hearing")] + [why]
    counts = (result.get("design") or {}).get("counts") or {}
    rm = result.get("room") or {}
    return row + [str(counts.get(k, "")) for k in DESIGN_HEAD] + [str(len(missed)) if by else ""] + \
        [str(rm.get("loud_p50_db", "")), str(rm.get("frames_lost", ""))] + [cases_cell(result)]


def live_table(path):
    """live.tsv with this version's header: made, or an older one's header (the same columns, fewer) replaced,
    its rows kept. Returns why not, when the file is something else."""
    head = "\t".join(LIVE_HEAD)
    lines = []
    if os.path.exists(path):
        with open(path) as f:
            lines = f.read().splitlines()
    if lines and lines[0] == head:
        return None
    if lines and not head.startswith(lines[0] + "\t"):
        return "%s is not a live test's table: give another --out" % path
    with open(path + ".tmp", "w") as f:
        f.write("\n".join([head] + lines[1:]) + "\n")
    os.replace(path + ".tmp", path)
    return None


def passes_kept(out, table_path):
    """The highest pass number already in `out`, so a live test started again adds to it and overwrites none."""
    numbers = [int(m.group(1)) for name in os.listdir(out) if (m := re.fullmatch(r"live-(\d+)\.json", name))]
    with open(table_path) as f:
        numbers += [int(row[1]) for line in f if len(row := line.split("\t")) > 1 and row[1].isdigit()]
    return max(numbers, default=0)


class Lease:
    """The lamp's own lock (os/tools/lamp-lock.sh) for one live pass: taken if free, renewed, released."""

    def __init__(self, args):
        self.tool = os.path.join(HERE, "..", "lamp-lock.sh")
        self.who = [args.lamp]
        self.mine = ["brain-v3-live", args.session]
        self.stop = threading.Event()
        self.lost = False

    def lock(self, step, *rest):
        return subprocess.run([self.tool] + self.who + [step] + self.mine + list(rest), capture_output=True, text=True).returncode

    def take(self):
        code = self.lock("try", "the 20-minute live test")
        if code == 0:
            threading.Thread(target=self.renew, daemon=True).start()
        return code

    def renew(self):
        while not self.stop.wait(LEASE_RENEW_S):
            if self.lock("renew") == 1:
                self.lost = True  # another took it: this pass is void
                return

    def release(self):
        self.stop.set()
        self.lock("release")


def cmd_live(args):
    """Brain v3's continuous real-use test: a live pass every --every seconds on whichever arm the lamp runs."""
    lamp = Lamp(args.ssh)
    with open(args.lines) as f:
        spec = json.load(f)["live"]
    rc, _, _ = lamp.sh("sudo -n test -x %s" % shlex.quote(args.pai_bus), timeout=30)
    if rc != 0:
        print("%s isn't there or can't run: the live test records with it" % args.pai_bus, file=sys.stderr)
        return 1
    os.makedirs(args.out, exist_ok=True)
    table_path = os.path.join(args.out, "live.tsv")
    problem = live_table(table_path)
    if problem:
        print(problem, file=sys.stderr)
        return 1
    try:
        design = the_design()
    except Exception as e:  # docs the parser can't read cost the counts, never the live test
        design = None
        print("the design can't be read, so the passes have no design counts: %s: %s" % (type(e).__name__, str(e)[:200]), file=sys.stderr)
    n = first = passes_kept(args.out, table_path)
    restarts_before = None
    room = load_room_sound()
    last_busy_ms = None  # when the bed of talk last played: room_sound.busy_due says when it's due again (once an hour)
    while not args.passes or n - first < args.passes:
        n += 1
        began, start = time.time(), datetime.datetime.now().strftime("%Y-%m-%d %H:%M:%S")
        lease = None if args.no_lock_check else Lease(args)
        code = lease.take() if lease else 0
        state, result = {}, {}
        if code != 0:
            result = {"void": "the lamp's lock is held" if code == 1 else "the lamp's lock could not be read"}
        else:
            run_dir = "/var/lib/pai-bench/live-%s" % datetime.datetime.now().strftime("%Y%m%d-%H%M%S")
            try:
                state = json.loads(lamp.side("state"))
                # `heldout` waits for its clips on this Mac (the held-out voices of the kept set), so it's off.
                now_ms = time.time() * 1000
                cases = plan_cases([line["id"] for line in spec], n, busy=room.busy_due(last_busy_ms, now_ms), heldout=False) \
                    if room else {}
                result = round_(lamp, args, state["arm"], n, spec, run_dir, design=design, cases=cases, room=room)
                if busy_played(result):
                    last_busy_ms = now_ms
            except Exception as e:  # any failure voids this pass, not the live test
                result = {"void": "the pass failed: %s: %s" % (type(e).__name__, str(e)[:200])}
            finally:
                try:
                    forget(lamp, args, run_dir)
                finally:
                    if lease:
                        lease.release()
            if lease and lease.lost and not result.get("void"):
                result = {"void": "the lamp's lock was lost during the pass"}
            # The parts' restarts in this pass: NRestarts counts from each unit's start, so the change is shown.
            if isinstance(state.get("restarts"), int):
                total = state["restarts"]
                state["restarts"] = "%+d" % (total - restarts_before) if restarts_before is not None else "total %d" % total
                restarts_before = total
            with open(os.path.join(args.out, "live-%d.json" % n), "w") as f:
                json.dump(dict(result, state=state), f, indent=1)
        row = live_row(start, n, state, result)
        with open(table_path, "a") as f:
            f.write("\t".join(x.replace("\t", " ") for x in row) + "\n")
        print("\t".join(row), flush=True)
        if args.passes and n - first >= args.passes:
            break
        time.sleep(max(0, args.every - (time.time() - began)))
    return 0


def cmd_round(args):
    lamp = Lamp(args.ssh)
    with open(args.lines) as f:
        spec = json.load(f)["lines"]
    run_dir = "/var/lib/pai-bench/%s" % datetime.datetime.now().strftime("%Y%m%d-%H%M%S")
    os.makedirs(args.out, exist_ok=True)
    try:
        result = round_(lamp, args, args.arm, 1, spec, run_dir)
    finally:
        forget(lamp, args, run_dir)
    with open(os.path.join(args.out, "r1-%s.json" % args.arm), "w") as f:
        json.dump(result, f, indent=1)
    print(table(args.out))
    return 0


# ---------------------------------------------------------------- the table


def cell(r):
    if r.get("recorded") is False and r.get("act") and not r.get("act_done"):
        return cell(dict(r, act=None, recorded=True)) + ", not recorded to its end"
    if r.get("kind") == "due":
        if r.get("void"):
            return "VOID: " + r["void"]
        parts = [r["result"] if r["result"] == "said once" else "**%s**" % r["result"]]
        parts.append("%d impulse%s" % (r["impulses"], "" if r["impulses"] == 1 else "s"))
        parts += ["%s %d" % (k, n) for k, n in sorted(r["outcomes"].items())]
        if r["consumer_said"]:
            parts.append("the voice's own route said it %d" % r["consumer_said"])
        return ", ".join(parts)
    # A line no turn of the voice took can still have words or acts (B's mind): they follow.
    parts = ["not taken"] if r["outcome"] == "not taken" else []
    if r["first_sound_ms"] is not None:
        parts.append("%.2f s" % (r["first_sound_ms"] / 1000))
    if r["outcome"] == "cut":
        parts.append("cut %s" % r["cut_words"])
    elif r["outcome"] == "held":
        parts.append("**not taken as called**" if r.get("not_called") else "held")
    elif r["outcome"] == "no answer":
        parts.append("**no answer**")
    if r["said_ok"] is not None:
        parts.append("said ✓" if r["said_ok"] else "**said ✗**")
    elif r["said_n"] == 0 and r["outcome"] == "played":
        parts.append("nothing on voice/said")
    if "posture" in r:
        parts.append("body/posture: %s" % (r["posture"] or "none"))
    if r.get("carried"):
        parts.append("reminder %s" % ("set, falls due next round" if r.get("reminder_set") else "**not set**"))
    elif r.get("act"):
        if r["act"] == "reminder":
            set_, due, once = r.get("reminder_set"), r.get("due"), r.get("said_after_due")
            parts.append("reminder %s" % ("**not set**" if not set_ else "set, " + (
                "**not due**" if not due else ("said once" if once == 1 else "**said %s times**" % once))))
        else:
            parts.append("%s %s" % (r["act"], "✓" if r["act_done"] else ("**✗**" if r["act_done"] is False else "?")))
    return ", ".join(parts) or r["outcome"]


def table(out_dir):
    rounds = []
    for name in sorted(os.listdir(out_dir)):
        if name.startswith("r") and name.endswith(".json"):
            with open(os.path.join(out_dir, name)) as f:
                rounds.append(json.load(f))
    rounds.sort(key=lambda r: r["round"])
    heads = ["%s%d" % (r["arm"], sum(1 for x in rounds[: rounds.index(r) + 1] if x["arm"] == r["arm"])) for r in rounds]
    ids = []
    for r in rounds:
        for line in r.get("lines", []):
            if line["id"] not in ids:
                ids.append(line["id"])
    rows = ["| line | " + " | ".join(heads) + " |", "|---|" + "---|" * len(heads)]
    for i in ids:
        cells = []
        for r in rounds:
            if r.get("void"):
                cells.append("VOID: " + r["void"])
                continue
            found = [x for x in r["lines"] if x["id"] == i]
            cells.append(cell(found[0]) if found else "")
        rows.append("| %s | %s |" % (i, " | ".join(cells)))
    rows.append("")
    for arm in sorted({r["arm"] for r in rounds}):
        every = [x for r in rounds if r["arm"] == arm and not r.get("void") for x in r["lines"]]
        lines = [x for x in every if x.get("kind") != "due"]
        dues = [x for x in every if x.get("kind") == "due" and not x.get("void")]
        sounds = [x["first_sound_ms"] for x in lines if x["first_sound_ms"] is not None]
        said = [x["said_ok"] for x in lines if x["said_ok"] is not None]
        acts = [x["act_done"] for x in lines if x.get("act") and x["act_done"] is not None]
        rows.append("- **%s:** first sound median %s over %d answers; said as expected %d of %d; acts done %d of %d; not taken %d, not taken as called %d, no answer %d, held %d, cut %d." % (
            arm, "%.2f s" % (statistics.median(sounds) / 1000) if sounds else "none", len(sounds),
            sum(said), len(said), sum(acts), len(acts),
            sum(x["outcome"] == "not taken" for x in lines), sum(bool(x.get("not_called")) for x in lines),
            sum(x["outcome"] == "no answer" for x in lines),
            sum(x["outcome"] == "held" and not x.get("not_called") for x in lines),
            sum(x["outcome"] == "cut" for x in lines)))
        if dues:
            rows[-1] += " Carried reminders said once: %d of %d." % (sum(x["result"] == "said once" for x in dues), len(dues))
    rows.append("")
    rows.append("Times run from the end of the played line to the lamp's first sound. \"said\" is checked on the lamp against each line's expected content; no words leave it.")
    return "\n".join(rows) + "\n"


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name in ("run", "round", "live"):
        p = sub.add_parser(name)
        p.add_argument("--lamp", required=True, help="the lamp's name, as lamp-lock.sh takes it")
        p.add_argument("--ssh", help="the ssh command to the lamp (default: ssh -o BatchMode=yes orangepi@LAMP.local)")
        p.add_argument("--lines", default=os.path.join(HERE, "lines.json"))
        p.add_argument("--out", default=os.path.join(os.getcwd(), "bench-out"))
        p.add_argument("--pai-bus", help="pai-bus on the lamp, for record-all (default: the one in --trial, as the B build carries it)")
        p.add_argument("--keep", action="store_true", help="keep the run's recordings on the lamp (root's, 0700) to read again")
        p.add_argument("--call", help='the call words to play in place of "Hey Lamp"; the lamp takes only "Hey Lamp" or "Lamp ơi" as a call')
        p.add_argument("--voice", default="Karen")
        p.add_argument("--rate", type=int, default=150)
        if name == "run":
            p.add_argument("--trial", required=True, help="the folder on the lamp with B's binaries and barm-steps.sh")
            p.add_argument("--order", default="A,B,A,B")
            p.add_argument("--no-lock-check", action="store_true", help="for a lamp with no lamp-lock.sh lock")
        elif name == "round":
            p.add_argument("--arm", required=True, choices=["A", "B"])
        else:
            p.add_argument("--trial", default="/opt/pai-brain-trial", help="the trial folder, for its pai-bus")
            p.add_argument("--every", type=int, default=1200, help="seconds from one pass's start to the next's")
            p.add_argument("--passes", type=int, default=0, help="stop after this many (0: keep going)")
            p.add_argument("--session", default="%s-%d" % (socket.gethostname().split(".")[0], os.getpid()))
            p.add_argument("--no-lock-check", action="store_true", help="for a lamp with no lamp-lock.sh lock")
    t = sub.add_parser("table")
    t.add_argument("out")
    args = ap.parse_args(argv)
    if args.cmd == "table":
        print(table(args.out))
        return 0
    if args.cmd == "live" and args.out == os.path.join(os.getcwd(), "bench-out"):
        args.out = os.path.join(os.getcwd(), "live-out")
    if not args.pai_bus:
        if args.cmd == "round":
            ap.error("round needs --pai-bus: the lamp's pai-bus, for record-all")
        args.pai_bus = args.trial.rstrip("/") + "/pai-bus"
    # A stop by `kill` ends as Ctrl-C does: through the steps that put A back, remove the recording and
    # give the lock back.
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    args.ssh = args.ssh or "ssh -o BatchMode=yes -o ConnectTimeout=15 orangepi@%s.local" % args.lamp
    return {"run": cmd_run, "round": cmd_round, "live": cmd_live}[args.cmd](args)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
