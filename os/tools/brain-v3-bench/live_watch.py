#!/usr/bin/env python3
"""The live watch (item 3 of the PM's 03:05 on #11876): the stream on the main test lamp after each
switch, every 30 minutes until 09:30, as counts and kinds only, never words.

Each window runs watch_side.py on the lamp (as root, read-only), which taps `thought/step`
and `robot/outcome` and reads `pai-thought`'s journal. It prints one post:

- steps per minute by cause;
- acts per hour by kind, and the body's and light's words;
- talks per hour, answering or the lamp's own, and the steps that rest;
- each step's whole time (median, 90th percentile, longest), refusals, failures and cuts;
- flags for what would look robotic at the desk: chatter, the same act in steps in a row, own
  remarks back to back, and a stuck rhythm.

It only reads, so it takes no lock (joining.md: "Reads need no ask") and never plays a sound:

    python3 -I os/tools/brain-v3-bench/live_watch.py run --lamp lamp-XXXX --until 09:30 --out watch-out
    python3 -I os/tools/brain-v3-bench/live_watch.py post watch-out/watch-<stamp>.json
    python3 -I os/tools/brain-v3-bench/live-watch-test.py
"""
import argparse
import datetime
import json
import os
import shlex
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
SIDE = os.path.join(HERE, "watch_side.py")
ENDS = os.path.join(HERE, "..", "act_ends.py")


def side_code():
    """What a lamp is sent: how an act ends, and the script that reads it."""
    with open(ENDS) as ends, open(SIDE) as side_script:
        return ends.read() + "\n" + side_script.read()


def side(ssh, pai_bus, seconds):
    code = side_code()
    cmd = "sudo -n python3 -I - count %s %d" % (shlex.quote(pai_bus), seconds)
    p = subprocess.run(shlex.split(ssh) + [cmd], input=code, capture_output=True, text=True, timeout=seconds + 120)
    if p.returncode != 0:
        raise RuntimeError("watch_side: exit %d: %s" % (p.returncode, p.stderr.strip()[:300]))
    return json.loads(p.stdout.strip().splitlines()[-1])


def cells(d):
    return ", ".join("%s %s" % (k, v) for k, v in d.items()) if d else "none"


def millis(v):
    """A time in ms for the post, or "-" when there is none (no step in the window)."""
    return "-" if v is None else "%d ms" % v


def post(w, lamp=""):
    """One window as a short post: numbers and kinds only."""
    start = datetime.datetime.fromtimestamp(w["start_unix"]).strftime("%H:%M") if w.get("start_unix") else "?"
    ms = w.get("step_ms") or {}
    lines = [
        "**Live watch, %s, %s for %d min:** %d steps." % (
            lamp, start, w["seconds"] // 60, w["steps"]),
        "- **Steps a minute, by cause:** %s." % cells(w.get("steps_per_min")),
        "- **Acts an hour, by kind:** %s. Moves: %s." % (cells(w.get("acts_per_hour")), cells(w.get("moves"))),
        "- **Talks an hour:** %s. **Rests:** %d steps (%s)." % (
            cells(w.get("talks_per_hour")), w.get("rests", 0),
            "-" if w.get("rest_share") is None else "%d%%" % round(100 * w["rest_share"])),
        "- **A step's whole time:** median %s, 90th %s, longest %s (%s steps). Refused %d, failed %d, cut %d, not published %d." % (
            millis(ms.get("p50")), millis(ms.get("p90")), millis(ms.get("max")), ms.get("n") or 0, w.get("refused", 0), w.get("failed", 0),
            w.get("cut", 0), w.get("not_published", 0)),
        "- **Acts ended (act/progress):** %s." % cells(w.get("outcomes")),
        "- **The body's moves that played, by name:** %s. Busiest minute: %d." % (
            cells(w.get("body_moves")), w.get("body_busiest_minute", 0)),
    ]
    found = w.get("flags") or []
    lines.append("- **Would look robotic:** %s." % ("; ".join(found) if found else "nothing flagged"))
    return "\n".join(lines)


def until_time(hhmm, now=None):
    now = now or datetime.datetime.now()
    h, m = (int(x) for x in hhmm.split(":"))
    end = now.replace(hour=h, minute=m, second=0, microsecond=0)
    return end if end > now else end + datetime.timedelta(days=1)


def cmd_run(args, side_fn=side, clock=time.time):
    os.makedirs(args.out, exist_ok=True)
    end = until_time(args.until).timestamp()
    n = 0
    while clock() < end and (not args.windows or n < args.windows):
        seconds = int(min(args.every, end - clock()))
        if seconds < 60:
            break
        n += 1
        try:
            w = side_fn(args.ssh, args.pai_bus, seconds)
        except (RuntimeError, ValueError, subprocess.SubprocessError, OSError) as e:
            print("window %d: %s" % (n, e), file=sys.stderr)
            continue
        stamp = datetime.datetime.fromtimestamp(w.get("start_unix") or clock()).strftime("%Y%m%d-%H%M")
        with open(os.path.join(args.out, "watch-%s.json" % stamp), "w") as f:
            json.dump(w, f, indent=1)
        text = post(w, args.lamp)
        with open(os.path.join(args.out, "watch.md"), "a") as f:
            f.write(text + "\n\n")
        print(text + "\n", flush=True)
    return 0


def main(argv):
    p = argparse.ArgumentParser(description="The live watch: the stream on a lamp, as counts every 30 minutes.")
    sub = p.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("run")
    r.add_argument("--lamp", required=True)
    r.add_argument("--ssh", help="the ssh command to the lamp (default: ssh -o BatchMode=yes orangepi@LAMP.local)")
    r.add_argument("--trial", default="/opt/pai-brain-trial", help="the trial folder on the lamp, for its pai-bus")
    r.add_argument("--pai-bus", help="pai-bus on the lamp (default: the one in --trial)")
    r.add_argument("--every", type=int, default=1800, help="a window's seconds")
    r.add_argument("--until", default="09:30", help="the last window ends by this time, HH:MM on this Mac")
    r.add_argument("--windows", type=int, default=0, help="stop after this many (0: until --until)")
    r.add_argument("--out", default="watch-out")
    t = sub.add_parser("post")
    t.add_argument("file")
    t.add_argument("--lamp", default="")
    args = p.parse_args(argv)
    if args.cmd == "post":
        with open(args.file) as f:
            print(post(json.load(f), args.lamp))
        return 0
    args.pai_bus = args.pai_bus or args.trial.rstrip("/") + "/pai-bus"
    args.ssh = args.ssh or "ssh -o BatchMode=yes -o ConnectTimeout=15 orangepi@%s.local" % args.lamp
    return cmd_run(args)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
