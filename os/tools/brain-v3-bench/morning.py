#!/usr/bin/env python3
"""The morning check (item 22 on #11876): twelve played scenes on the main test lamp, after each switch.

It plays morning.json's scenes through this Mac's speaker: `say` renders each line to a file, and
afplay plays it at --volume, the lamp's quiet volume. lamp_side.py records the lamp's bus while
they play, and its analyzer reads the verdicts from that record and the lamp's journal. The check
prints PASS or FAIL for each scene, with an owner for each fail.

No words the lamp heard or said are printed or kept: only verdicts, counts and times. It never
undoes a person's mute: if the lamp is muted or private, the check is void.

    os/tools/lamp-lock.sh lamp-XXXX run <you> <session> "morning check" -- \\
      python3 -I os/tools/brain-v3-bench/morning.py run --lamp lamp-XXXX --out morning-out
    python3 -I os/tools/brain-v3-bench/morning.py table morning-out/morning-<stamp>.json
    python3 -I os/tools/brain-v3-bench/morning-test.py
"""
import argparse
import base64
import datetime
import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
FOLLOW_S = 20  # the follow-up window after the lamp's words, in which a line needs no name
FOLLOW_CLEAR_S = 5  # an unnamed line plays this long after that window has closed
STOP_QUIET_MS = 2000  # after "Stop." ends, the lamp's answer stops within this long
STOP_LINE_MS = 2500  # then one short line may follow, as the lamp does today (the PM's 02:34, ruling 2)
STOP_REPLY_WATCH_S = 5  # how long after the answer stops a short line is waited for
SPEAK_WAIT_S = 20  # how long a stop scene waits for the lamp to start speaking
UNNAMED_WATCH_S = 30  # how long an unnamed line is watched for an answer


def load(name):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, name + ".py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def the_spec(scenes):
    """The scenes as the analyzer's lines: a silence's window is its rest, wherever it falls."""
    spec = []
    for sc in scenes:
        expect = dict(sc.get("expect", {}))
        if sc.get("how") == "silence":
            expect["window_s"] = sc.get("rest_s", 120)
        spec.append({"id": sc["id"], "expect": expect})
    return spec


def record_seconds(scenes):
    """How long the lamp records: every scene at its longest, its waits, and slack for the analyzer."""
    s = 240
    for sc in scenes:
        e = sc.get("expect", {})
        s += 45 + e.get("due_within_s", 0) + sc.get("rest_s", 0) + sc.get("stop_after_s", 0)
        if sc.get("how") == "unnamed":
            s += FOLLOW_S + FOLLOW_CLEAR_S + UNNAMED_WATCH_S
    return s


def owner_of(doc, key):
    return doc.get("owners", {}).get(key, key)


def verdict(doc, sc, r, mac):
    """One scene's verdict: {"id", "verdict": PASS/FAIL/VOID, "why", "owner", and numbers beside}.

    r is the analyzer's line for the scene; mac holds what this Mac measured itself (a stop's quiet time,
    whether the lamp spoke). A line the lamp didn't hear goes to hearing, whoever owns the scene."""
    out = {"id": sc["id"], "verdict": "PASS", "why": "", "owner": ""}
    mac = mac or {}

    def fail(why, key=None):
        out.update(verdict="FAIL", why=why, owner=owner_of(doc, key or sc.get("owner", "")))
        return out

    if r is None:
        return fail("no reading from the lamp")
    if r.get("recorded") is False:
        out.update(verdict="VOID", why="the recording ended before this scene's window")
        return out
    e = sc.get("expect", {})
    heard = bool(r.get("heard_line")) or r.get("outcome") not in (None, "not taken")
    said_n = r.get("said_n") or 0
    out["said_n"] = said_n
    for k in ("said_pieces_n", "said_other_request_n", "said_under_other_request"):
        if r.get(k):
            out[k] = r[k]
    if r.get("first_sound_ms") is not None:
        # Already from the line's end (lamp_side.analyze: the turn's end after the line, plus the audio).
        out["first_sound_s"] = round(r["first_sound_ms"] / 1000.0, 2)
    if e.get("silent"):
        out["body_acts"] = sum(n for k, n in (r.get("outcomes") or {}).items() if k.startswith("body."))
        if said_n:
            return fail("said %d thing(s) in %d s of quiet" % (said_n, sc.get("rest_s", 120)))
        return out
    if e.get("unanswered"):
        if said_n or r.get("outcome") in ("played", "cut") or mac.get("spoke"):
            return fail("answered a line with no name")
        if not heard:
            return fail("not heard", "hearing")
        return out
    if e.get("stops"):
        if not mac.get("spoke"):
            return fail("never started speaking", None if heard else "hearing")
        quiet, reply = mac.get("quiet_ms"), mac.get("reply_ms")
        out["quiet_ms"], out["reply_ms"] = quiet, reply
        if quiet is None:
            return fail("still speaking %d s after \"Stop.\"" % SPEAK_WAIT_S)
        # The answer itself stops within STOP_QUIET_MS. voice/state alone can't tell an answer running
        # on from a short line said at once, so the short line counts only after a quiet.
        if quiet > STOP_QUIET_MS:
            return fail("still speaking %d ms after \"Stop.\"" % quiet)
        if reply is not None and reply > STOP_LINE_MS:
            return fail("after the stop, a line of %d ms, longer than one short line" % reply)
        return out
    if not heard and not said_n and not r.get("act_done"):
        return fail("not heard", "hearing")
    if e.get("said_time") or e.get("said_any"):
        if not said_n:
            if r.get("said_other_request_n"):
                return fail("heard, its answer said under another request id")
            return fail("heard, no answer said")
        if r.get("said_ok") is not True:
            return fail("the answer misses what was asked")
    act = e.get("act")
    if act == "reminder":
        if not r.get("reminder_set"):
            return fail("not set")
        if not r.get("due"):
            return fail("set, never came due")
        n = r.get("said_after_due")
        if n != 1:
            return fail("came due, said %s times" % n)
    elif act == "look" and r.get("act_done") is not True and r.get("look_no_face") and r.get("called_n"):
        # Nobody in view: the call's glance toward the voice, let go, and no_face for the look (CLAUDE.md rule 8).
        out["why"] = "nobody in view: the call's glance, and look_at_face no_face"
    elif act and r.get("act_done") is not True:
        if act == "look" and r.get("look_no_face"):
            return fail("nobody in view, and no call's glance")
        return fail("heard, the %s not done" % act)
    return out


def table(result):
    """The post: one row a scene, and the count. Ids, verdicts and owners only."""
    rows = ["| scene | verdict | why | owner |", "|---|---|---|---|"]
    for v in result["scenes"]:
        rows.append("| %s | %s | %s | %s |" % (v["id"], v["verdict"], v.get("why", ""), v.get("owner", "")))
    n = sum(v["verdict"] == "PASS" for v in result["scenes"])
    head = "Morning check %s on %s (arm %s): **%d of %d pass**" % (
        result.get("stamp", ""), result.get("lamp", ""), result.get("arm", "?"), n, len(result["scenes"]))
    if result.get("void"):
        head = "Morning check %s on %s: **void**, %s" % (result.get("stamp", ""), result.get("lamp", ""), result["void"])
    return "\n".join([head, ""] + rows)


class Player:
    """Plays a line through this Mac's speaker at the given volume: `say` to a file, then afplay."""

    def __init__(self, voice, rate, volume):
        self.voice, self.rate, self.volume = voice, rate, volume
        self.dir = tempfile.mkdtemp(prefix="morning-")

    def play(self, text):
        path = os.path.join(self.dir, "line.aiff")
        subprocess.run(["say", "-v", self.voice, "-r", str(self.rate), "-o", path, text], check=True)
        start = time.time()
        subprocess.run(["afplay", "-v", str(self.volume), path], check=True)
        return start, time.time()


def wait_speaking(lamp, within_s):
    end = time.time() + within_s
    while time.time() < end:
        if lamp.voice_state() == "speaking":
            return True
        time.sleep(0.3)
    return False


def quiet_after(lamp, within_s):
    """ms until the lamp stops speaking, or None if it is still speaking after within_s."""
    t0 = time.time()
    while time.time() - t0 < within_s:
        if lamp.voice_state() != "speaking":
            return int((time.time() - t0) * 1000)
        time.sleep(0.2)
    return None


def stop_reply(lamp):
    """After "Stop.": (ms until the lamp's speech stops, ms of one line it says after a quiet, or None).
    The first is None when it is still speaking after SPEAK_WAIT_S."""
    quiet = quiet_after(lamp, SPEAK_WAIT_S)
    if quiet is None or not wait_speaking(lamp, STOP_REPLY_WATCH_S):
        return quiet, None
    reply = quiet_after(lamp, SPEAK_WAIT_S)
    return quiet, SPEAK_WAIT_S * 1000 if reply is None else reply


WARMEST = "orange"  # the light's scale is white, warm, orange (`WARMTH` in actions/src/light.rs)


def light_colour(lamp):
    """The lamp's light now, from `light/state`'s kept value, or None."""
    _, out, _ = lamp.sh("sudo -n tail -1 /run/pai-bus/light/state/latest", timeout=15)
    try:
        return json.loads(out.strip().splitlines()[-1]).get("colour")
    except (ValueError, IndexError, AttributeError):
        return None


def play_scenes(lamp, bench, player, scenes, call, tz_min):
    """Plays the scenes in order, with their waits. Returns (played, mac): what was played, on the
    lamp's clock, and what this Mac measured itself."""
    played, mac, last_quiet, restore = [], {}, time.time(), []
    for i, sc in enumerate(scenes):
        how = sc.get("how", "line")
        _, off = lamp.now_ms()
        m = mac.setdefault(sc["id"], {})
        if how == "silence":
            start = time.time() * 1000 + off
            time.sleep(sc.get("rest_s", 120))
            played.append({"id": sc["id"], "start_ms": start, "end_ms": start, "said": "", "tz_min": tz_min})
            m["end_ms"] = start
            continue
        if how == "unnamed":
            time.sleep(max(0.0, last_quiet + FOLLOW_S + FOLLOW_CLEAR_S - time.time()))
        say = sc["say"]
        if how == "light":
            # An ask that can change the light: at the warmest, "a little warmer" changes nothing and
            # is rightly done (Mood (Dec 22), #12464 c7971087662), so ask the other way.
            m["light_from"] = light_colour(lamp)
            if m["light_from"] == WARMEST and sc.get("say_other"):
                say = sc["say_other"]
            m["asked"] = "other" if say != sc["say"] else "say"
            restore.append(sc["say_other"] if say == sc["say"] else sc["say"])
        text = bench.with_call(say, call)
        if how == "followup":
            m["after_answer_s"] = round(time.time() - last_quiet, 1)
        s, e = player.play(text)
        played.append({"id": sc["id"], "start_ms": s * 1000 + off, "end_ms": e * 1000 + off, "said": text, "tz_min": tz_min})
        m["end_ms"] = e * 1000 + off
        if how == "stop":
            m["spoke"] = wait_speaking(lamp, SPEAK_WAIT_S)
            if m["spoke"]:
                time.sleep(sc.get("stop_after_s", 3))
                _, stop_end = player.play("Stop.")
                played[-1]["then_ms"] = stop_end * 1000 + off
                m["quiet_ms"], m["reply_ms"] = stop_reply(lamp)
            bench.wait_done(lamp)
        elif how == "unnamed":
            m["spoke"] = wait_speaking(lamp, UNNAMED_WATCH_S)
            if m["spoke"]:
                bench.wait_done(lamp)
        else:
            bench.wait_done(lamp)
        last_quiet = time.time() - bench.QUIET_FOR_S
        due = sc.get("expect", {}).get("due_within_s")
        if due:
            time.sleep(max(0.0, due - (time.time() * 1000 + off - m["end_ms"]) / 1000))
        nxt = scenes[i + 1] if i + 1 < len(scenes) else None
        if not (nxt and nxt.get("how") == "followup"):
            time.sleep(bench.GAP_S)
    # The person's light asked back as it was, after every scene and outside their windows: not judged.
    for line in restore:
        player.play(bench.with_call(line, call))
        bench.wait_done(lamp)
        mac["light_restored"] = True
    return played, mac


def cmd_run(args):
    bench = load("bench")
    lamp = bench.Lamp(args.ssh)
    if not args.no_lock_check and not bench.lock_held(args):
        print("%s's lock isn't held: run the check under os/tools/lamp-lock.sh %s run ..." % (args.lamp, args.lamp), file=sys.stderr)
        return 1
    with open(args.scenes) as f:
        doc = json.load(f)
    scenes = doc["scenes"]
    stamp = datetime.datetime.now().strftime("%Y%m%d-%H%M%S")
    os.makedirs(args.out, exist_ok=True)
    out_path = os.path.join(args.out, "morning-%s.json" % stamp)
    result = {"stamp": stamp, "lamp": args.lamp, "scenes": []}
    state = json.loads(lamp.side("state"))
    result["arm"] = state.get("arm")
    hear = json.loads(lamp.side("can-hear"))
    if hear.get("muted") is not False or hear.get("permitted") is not True:
        # A person's mute or privacy stands; the check waits for the lamp to be open again.
        result["void"] = "the lamp can't hear (muted %s, permitted %s): never undone" % (hear.get("muted"), hear.get("permitted"))
    elif bench.in_nap():
        result["void"] = "the nap hour"
    if result.get("void"):
        with open(out_path, "w") as f:
            json.dump(result, f, indent=1)
        print(table(result))
        return 0
    run_dir = "/var/lib/pai-bench/morning-%s" % stamp
    rec = "%s/morning.jsonl" % run_dir
    pid = lamp.side("record", args.pai_bus, rec, str(record_seconds(scenes)))
    time.sleep(3)
    tz_min = bench.tz_minutes(lamp.sh("date +%z")[1].strip())
    player = Player(args.voice, args.rate, args.volume)
    try:
        try:
            played, mac = play_scenes(lamp, bench, player, scenes, args.call, tz_min)
        finally:
            time.sleep(3)
            lamp.side("stop", pid)
        after = json.loads(lamp.side("can-hear"))
        spec_b64 = base64.b64encode(json.dumps(the_spec(scenes)).encode()).decode()
        played_b64 = base64.b64encode(json.dumps(played).encode()).decode()
        lines = json.loads(lamp.side("analyze", rec, spec_b64, played_b64))["lines"]
    finally:
        # The recording holds what anyone in the room said: it goes with the check, even a failed one.
        bench.forget(lamp, args, run_dir)
    by_id = {r["id"]: r for r in lines}
    result["scenes"] = [verdict(doc, sc, by_id.get(sc["id"]), mac.get(sc["id"])) for sc in scenes]
    if after.get("muted") is not False or after.get("permitted") is not True:
        result["note"] = "the lamp was muted or made private during the check: later scenes may read as not heard"
    # The analyzer's lines carry counts, shares and times, never words.
    result["lines"] = lines
    result["mac"] = mac
    with open(out_path, "w") as f:
        json.dump(result, f, indent=1)
    print(table(result))
    print("kept: %s" % out_path, file=sys.stderr)
    return 0


def cmd_table(args):
    with open(args.file) as f:
        print(table(json.load(f)))
    return 0


def main(argv):
    p = argparse.ArgumentParser(description="The morning check: twelve played scenes, PASS or FAIL with an owner.")
    sub = p.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("run")
    r.add_argument("--lamp", required=True)
    r.add_argument("--ssh", help="the ssh command to the lamp (default: ssh -o BatchMode=yes orangepi@LAMP.local)")
    r.add_argument("--trial", default="/opt/pai-brain-trial", help="the trial folder on the lamp, for its pai-bus")
    r.add_argument("--pai-bus", help="pai-bus on the lamp, for record-all (default: the one in --trial)")
    r.add_argument("--scenes", default=os.path.join(HERE, "morning.json"))
    r.add_argument("--out", default="morning-out")
    r.add_argument("--voice", default="Karen")
    r.add_argument("--rate", type=int, default=150)
    r.add_argument("--volume", type=float, default=0.35, help="afplay's volume, 0 to 1: set it to the lamp's quiet volume")
    r.add_argument("--call", help="the lamp's call word, in place of \"Hey Lamp\"")
    r.add_argument("--no-lock-check", action="store_true")
    r.add_argument("--keep", action="store_true", help="keep the check's recording on the lamp (root's, 0700) to read again")
    t = sub.add_parser("table")
    t.add_argument("file")
    args = p.parse_args(argv)
    if args.cmd == "run":
        args.pai_bus = args.pai_bus or args.trial.rstrip("/") + "/pai-bus"
        args.ssh = args.ssh or "ssh -o BatchMode=yes -o ConnectTimeout=15 orangepi@%s.local" % args.lamp
        return cmd_run(args)
    return cmd_table(args)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
