#!/usr/bin/env python3
"""Brain v3's A/B bench: today's build (A) against Brain v3 (B) on a real lamp, with the real voice.

Run on the Mac beside the lamp, under the lamp's lock (os/tools/lamp-lock.sh run ...). See README.md.

    bench.py run   --lamp lamp-XXXX --trial DIR [--order A,B,A,B] [--out OUT] ...
    bench.py table OUT                 the A against B table of a run's rounds
    bench.py round --lamp ... --arm A  one round on the arm the lamp is on now (no switch)

Per round: check the lamp can hear, start `pai-bus record-all` on the lamp, play each line
of lines.json from this Mac's speakers, wait for the lamp to finish, then have
lamp_side.py read the round on the lamp. Only verdicts, times and counts come back.
"""
import argparse
import base64
import datetime
import json
import os
import shlex
import statistics
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
LAMP_SIDE = os.path.join(HERE, "lamp_side.py")
NAP = (1225, 1330)  # the lamp's nap hour, by the Mac's clock: no played lines
SETTLE_S = 90  # after a switch, before the first line
QUIET_FOR_S = 1.5  # the lamp is done when it has spoken and then been quiet this long
LINE_MAX_S = 30
GAP_S = 2.0
CARRY_WAIT_S = 45  # after a carried reminder falls due, how long its saying is waited for
CARRY_EARLY_MS = 20000  # a carried reminder due sooner than this after the round's recorder starts is void


class Lamp:
    def __init__(self, ssh):
        self.ssh = shlex.split(ssh)

    def sh(self, command, timeout=120, input_text=None):
        p = subprocess.run(self.ssh + [command], capture_output=True, text=True, timeout=timeout, input=input_text)
        return p.returncode, p.stdout, p.stderr

    def side(self, *args, timeout=300):
        with open(LAMP_SIDE) as f:
            code = f.read()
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


def round_(lamp, args, arm, number, spec, run_dir, carry=None, carried=None):
    """One round. carry: a line to set last, falling due in the next round. carried: one set in the
    round before, {"due_ms", "words"} on the lamp's clock: this round waits for it before its own lines."""
    if in_nap():
        return {"arm": arm, "round": number, "void": "the nap hour"}
    hear = json.loads(lamp.side("can-hear"))
    if hear.get("muted") is not False or hear.get("permitted") is not True:
        return {"arm": arm, "round": number, "void": "the lamp can't hear: %s" % hear}
    rec = "%s/r%d-%s.jsonl" % (run_dir, number, arm)
    seconds = len(spec) * (LINE_MAX_S + 10) + 240 + (carried and CARRY_WAIT_S or 0) + (carry and LINE_MAX_S + 10 or 0)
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
        start = time.time() * 1000 + off
        say(text, args.voice, args.rate)
        end = time.time() * 1000 + off
        played.append({"id": line["id"], "start_ms": start, "end_ms": end, "said": text, "tz_min": tz_min})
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
            due = line.get("expect", {}).get("due_within_s")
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
    out = json.loads(lamp.side("analyze", rec, spec_b64, played_b64))
    out.update({"arm": arm, "round": number})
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
        parts.append("held")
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
        rows.append("- **%s:** first sound median %s over %d answers; said as expected %d of %d; acts done %d of %d; not taken %d, held %d, cut %d." % (
            arm, "%.2f s" % (statistics.median(sounds) / 1000) if sounds else "none", len(sounds),
            sum(said), len(said), sum(acts), len(acts),
            sum(x["outcome"] == "not taken" for x in lines), sum(x["outcome"] == "held" for x in lines),
            sum(x["outcome"] == "cut" for x in lines)))
        if dues:
            rows[-1] += " Carried reminders said once: %d of %d." % (sum(x["result"] == "said once" for x in dues), len(dues))
    rows.append("")
    rows.append("Times run from the end of the played line to the lamp's first sound. \"said\" is checked on the lamp against each line's expected content; no words leave it.")
    return "\n".join(rows) + "\n"


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name in ("run", "round"):
        p = sub.add_parser(name)
        p.add_argument("--lamp", required=True, help="the lamp's name, as lamp-lock.sh takes it")
        p.add_argument("--ssh", help="the ssh command to the lamp (default: ssh -o BatchMode=yes orangepi@LAMP.local)")
        p.add_argument("--lines", default=os.path.join(HERE, "lines.json"))
        p.add_argument("--out", default=os.path.join(os.getcwd(), "bench-out"))
        p.add_argument("--pai-bus", help="pai-bus on the lamp, for record-all (default: the one in --trial, as the B build carries it)")
        p.add_argument("--keep", action="store_true", help="keep the run's recordings on the lamp (root's, 0700) to read again")
        p.add_argument("--call", help='the words that call this lamp alone, in place of "Hey Lamp" (its name)')
        p.add_argument("--voice", default="Karen")
        p.add_argument("--rate", type=int, default=150)
        if name == "run":
            p.add_argument("--trial", required=True, help="the folder on the lamp with B's binaries and barm-steps.sh")
            p.add_argument("--order", default="A,B,A,B")
            p.add_argument("--no-lock-check", action="store_true", help="for a lamp with no lamp-lock.sh lock")
        else:
            p.add_argument("--arm", required=True, choices=["A", "B"])
    t = sub.add_parser("table")
    t.add_argument("out")
    args = ap.parse_args(argv)
    if args.cmd == "table":
        print(table(args.out))
        return 0
    if not args.pai_bus:
        if args.cmd == "round":
            ap.error("round needs --pai-bus: the lamp's pai-bus, for record-all")
        args.pai_bus = args.trial.rstrip("/") + "/pai-bus"
    args.ssh = args.ssh or "ssh -o BatchMode=yes -o ConnectTimeout=15 orangepi@%s.local" % args.lamp
    return cmd_run(args) if args.cmd == "run" else cmd_round(args)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
