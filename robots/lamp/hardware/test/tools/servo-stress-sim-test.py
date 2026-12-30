#!/usr/bin/env python3
# Host test for servo-stress.py: the whole program against a stand-in for the servo bus and the clock. No lamp, no servo.
# 1. A servo that loses its 12 V for a moment fails a factory run (kyle-aus, 28 Dec: "count as fail, need replace, since they not
#    stable"), and nothing else is taken for it. The real cut is lamp-a024's of 24 Dec: servos 3 and 5 from 12 V to 5 V in 40 ms,
#    about a second of silence, then back with their torque off.
# 3. The benchmark at full speed with the arm still (SERVO_STRESS_TALL=hold): base, wrist and head go all the way, and the head goes down only while the
#    arm is at the high stand, also when the run is stopped in the middle of a nod.
# 2. How hard each joint normally pushes is recorded from the test's own moves, and one push by a hand does not change it.
# 4. Body v2 is the default and does a v1 arm no harm (kyle-aus, 30 Dec): no arm is ever driven, nor its torque switched on, for a stand outside its head
#    servo's own limits, whether the stand comes from lamp.env (another arm's) or from BODY_V2=yes.
#
#   python3 servo-stress-sim-test.py
import contextlib, io, os, re, sys, tempfile, time as real, types

HERE = os.path.dirname(os.path.abspath(__file__))
HOME = {1: 2062, 2: 2044, 3: 2049, 4: 2044, 5: 2012}


def run(kind, minutes="3", env={}, at=60, head=(612, 3584), stand="1772,2044,2062,2636,2589"):
    """One run of the program with a fault of this kind from its second `at` on: (exit code, its lines, torque and place at the end). The head servo's own
    limits and lamp.env's stand can be another arm's; run.sent is every goal and torque that was sent."""
    src = open(os.path.join(HERE, "servo-stress.py"), encoding="utf-8").read()
    clk = types.SimpleNamespace(t=1766600000.0); t0 = clk.t
    mod = types.SimpleNamespace(time=lambda: clk.t, monotonic=lambda: clk.t, sleep=lambda s: setattr(clk, "t", clk.t + s),
                                strftime=lambda f, *a: real.strftime(f, real.localtime(clk.t)))
    pos, torq, goal, lost, hits = dict(HOME), {i: 0 for i in HOME}, {}, set(), {}
    speed, run.track, run.sent = {}, [], []
    folding = [False]

    def cut(s):
        """Servo s now: its volts, None for silent."""
        t = clk.t - t0 - at + 60
        if kind in ("cut", "cut twice") and s in (3, 5) and 60 <= t < 61.1:
            lost.add(s); torq[s] = 0; return 6.2 if t < 60.04 else None
        if kind == "cut twice" and s in (3, 5) and folding[0] and 0.5 <= clk.t - folding[0] < 1.2:
            torq[s] = 0; return None
        if kind == "limp" and s == 4 and 60 <= t < 60.5:
            torq[s] = 0; return None
        if kind == "silent" and s == 4 and 60 <= t < 60.5:
            return None
        if kind in ("false read", "two false reads") and s == 3 and t >= 60:
            k = hits.get(s, 0); want = 1 if kind == "false read" or t < 90 else 2
            if k < want:
                hits[s] = k + 1; return 7.0
        if kind == "supply" and 60 <= t < 61:
            return 7.5   # all five at once: the adapter, not a wire
        return 12.1

    def now(s):
        if kind == "jam" and s == 1 and clk.t - t0 >= at and not folding[0]:
            return pos[s]     # the base meets something and stands still
        if s in goal and torq[s]:
            g, since, p = goal[s]; d = min(abs(g - p), max(600, speed.get(s, 600)) * (clk.t - since)); pos[s] = int(p + (d if g > p else -d))
        return pos[s]

    def load(s):
        """In 0.1 %: going up, going down or to the side, and standing."""
        now(s); way = goal[s][0] - pos[s] if s in goal and torq[s] else 0
        if not torq[s]:
            return 0
        up = {1: 220, 2: 350, 3: 300, 4: 210, 5: 200}; other = {1: 230, 2: 210, 3: 280, 4: 200, 5: 250}; still = {1: 10, 2: 120, 3: 90, 4: 0, 5: 40}
        v = up[s] if way > 25 else other[s] if way < -25 else 20 if abs(pos[s] - HOME[s]) < 30 else still[s]
        if kind == "jam" and s == 1 and clk.t - t0 >= at and not folding[0]:
            return 900
        if kind == "hand" and s == 2 and 60 <= clk.t - t0 < 63:
            v = 480   # somebody leans on it for three seconds
        return v

    def write(s, a, d):
        clk.t += .002
        if a in (40, 42) and any(d):
            run.sent.append((s, a, d[0] | d[1] << 8 if a == 42 else d[0]))
        if cut(s) is None:
            return
        if a == 42:
            speed[s] = d[4] | d[5] << 8 if len(d) > 5 else 600
            now(s); goal[s] = (d[0] | d[1] << 8, clk.t, pos[s]); torq[s] = 1   # a goal switches the torque on, as on the real ones
        if a == 40:
            if kind == "lost write" and d[0] and s == 2 and clk.t - t0 > at and not hits.get(s):
                hits[s] = 1; return
            now(s); torq[s] = d[0]
            if s in goal:
                goal[s] = (goal[s][0], clk.t, pos[s])

    def read(s, a, n):
        clk.t += .004
        if a != 62:
            t = clk.t - t0 - at + 60
            if (kind in ("cut", "cut twice") and s in (3, 5) and 60.04 <= t < 61.1) or (kind in ("limp", "silent") and s == 4 and 60 <= t < 60.5) \
                    or (kind == "cut twice" and s in (3, 5) and folding[0] and 0.5 <= clk.t - folding[0] < 1.2):
                clk.t += .1; cut(s); return None
        if a == 56:
            for i in pos:
                now(i)
            run.track.append((clk.t - t0, dict(pos)))
            v = load(s); return bytes([pos[s] & 255, pos[s] >> 8, 0, 0, v & 255, v >> 8])
        if a == 62:
            v = cut(s); return None if v is None else bytes([round(v * 10), 38])
        if a == 9:
            lo, hi = head if s == 5 else (612, 3584)
            return bytes([lo & 255, lo >> 8, hi & 255, hi >> 8])
        if a == 40:
            return bytes([torq[s]])
        return bytes(n)

    class Idle:
        procs = [1]; state = "on"
        def __init__(self, *a): pass
        def start(self): pass
        def stop(self): pass
        def verdict(self): return "PASS: loaded 90 % of the run"
        def summary(self): return "x"

    with tempfile.TemporaryDirectory() as d:
        open(d + "/lamp.env", "w").write(f'BODY_POSES="--home 2012,2044,2062 --folded-arm 2044,2049 --stand {stand}"\n')
        cutat = src.index("fd = os.open(PORT"); src = src[:cutat] + src[src.index("def state(sid):"):]
        src = src.replace('LOG = "/var/lib/lamp-test/servo-stress.log"', f'LOG = "{d}/stress.log"')
        src = src.replace("soak = CpuSoak(say)", "soak = Idle()").replace("ring = RingCycle(say)", "ring = Idle()")
        src = src.replace('    folding[0] = True\n', '    folding[0] = True; mark_fold()\n')
        src = re.sub(r"(?m)^    os.setpriority\(os.PRIO_PROCESS, 0, -10\).*$", "    pass", src)
        old_time, old_env, old_argv = sys.modules["time"], dict(os.environ), sys.argv
        exits = []
        g = {"__name__": "stress", "__file__": os.path.join(HERE, "servo-stress.py"), "read": read, "write": write, "Idle": Idle,
             "mark_fold": lambda: folding.__setitem__(0, clk.t)}
        import atexit
        keep = atexit.register; atexit.register = lambda f, *a: exits.append(f)
        sys.modules["time"] = mod; os.environ.update({"ENV_FILE": d + "/lamp.env"}, **env); sys.argv = ["servo-stress.py", minutes]
        out = io.StringIO(); rc = None
        try:
            with contextlib.redirect_stdout(out):
                try:
                    exec(compile(src, "servo-stress.py", "exec"), g)
                except SystemExit as e:
                    rc = e.code
        finally:
            sys.modules["time"] = old_time; os.environ.clear(); os.environ.update(old_env); sys.argv = old_argv; atexit.register = keep
    for s in pos:
        now(s)
    return rc, out.getvalue(), torq, pos


ok = True


def check(name, cond, detail=""):
    global ok
    ok &= bool(cond)
    print(f"{'ok  ' if cond else 'FAIL'} {name}{': ' + str(detail) if detail != '' and not cond else ''}")


verdict = lambda out: next((l for l in out.splitlines() if l.startswith("RECORD SERVO_STRESS=")), "no verdict")
down = lambda torq, pos: not any(torq.values()) and all(abs(pos[s] - HOME[s]) <= 60 for s in (2, 3, 5))

rc, out, torq, pos = run("none")
check("a good lamp passes", rc == 0 and "SERVO_STRESS=PASS" in out and "0 power cuts" in out, verdict(out))
said = lambda out, k: next((l.split("=", 1)[1] for l in out.splitlines() if l.startswith(f"RECORD SERVO_STRESS_PUSH_{k}=")), None)
PUSH = {"MOVE": "23/35/30/21/25", "UP": "2/35/30/2/25", "STAND": "2/12/9/2/4"}
check("   its normal push: at most in a cycle, getting up, standing", {k: said(out, k) for k in PUSH} == PUSH, {k: said(out, k) for k in PUSH})
good = out
rc, out, torq, pos = run("hand")
check("   a hand on it for 3 s changes the highest load, not the normal push", rc == 0 and "/48/" in verdict(out) and all(said(out, k) == PUSH[k] for k in PUSH),
      ({k: said(out, k) for k in PUSH}, verdict(out)))
rc, out, torq, pos = run("none", "0.6")
check("   too few cycles: nothing recorded", rc == 0 and said(out, "MOVE") is None and int(said(good, "CYCLES")) >= 5, (said(out, "MOVE"), said(good, "CYCLES")))
for kind, why in (("cut", "servo 3 and 5 at 5 V, then silent, then limp"), ("limp", "silent for half a second, back limp"),
                  ("two false reads", "a low read twice in one run")):
    rc, out, torq, pos = run(kind)
    check(f"{why}: fails", rc == 1 and re.search(r"SERVO_STRESS=FAIL servo [345]: power lost, .*: change the servo and its cable, then test again", out), verdict(out))
    check("   counted, the arm folded and let go", "1 power cuts" in out and "folded; torque off on all five" in out and down(torq, pos), (torq, pos))
rc, out, torq, pos = run("cut twice")
check("cut again while the arm comes down: still folded and let go", rc == 1 and "power lost" in verdict(out) and down(torq, pos), (verdict(out), torq, pos))
for kind, why in (("silent", "half a second of silence with its torque still on"), ("false read", "one read of 7 V, 12 V right after"),
                  ("lost write", "a torque command that got lost"), ("supply", "all five low together: the adapter")):
    rc, out, torq, pos = run(kind)
    check(f"{why}: no power cut", rc == 0 and "0 power cuts" in out, verdict(out))
rc, out, torq, pos = run("false read")
check("   and the odd read is in the log", "one read of 7.0 V, not low again" in out)
V2 = {"BODY_V2": "yes"}
rc, out, torq, pos = run("none", "7", V2)
check("body v2, cycles and hold: passes", rc == 0 and "0 power cuts" in out and "held 2 min" in verdict(out), verdict(out))
check("   its normal push: the elbow lies still when it gets up to the lower stand", said(out, "MOVE") == "23/35/30/21/25" and said(out, "UP").split("/")[1:3] == ["35", "2"],
      {k: said(out, k) for k in PUSH})
rc, out, torq, pos = run("cut", "7", V2, at=360)
check("   no normal push of a lamp that failed", said(out, "MOVE") is None, said(out, "MOVE"))
check("   cut while the lower stand is held: fails", rc == 1 and "change the servo and its cable" in verdict(out) and down(torq, pos), (verdict(out), torq, pos))
# the two arms: the ends of all on record are 738-892 to 2099-2475 (v2) and 1172-1441 to 2861-3090 (v1)
LOWER, V1_ARMS, V2_ARMS = "1018,2044,2062,2475,2050", ((1172, 2861), (1441, 3090)), ((738, 2099), (892, 2475))
heads = lambda: [p for s, a, p in run.sent if s == 5 and a == 42]
for head in V1_ARMS:
    rc, out, torq, pos = run("none", "1", head=head)
    check(f"a v1 arm ({head[0]}-{head[1]}) on its own stand passes, never past its ends", rc == 0 and "SERVO_STRESS=PASS" in out and min(heads()) >= head[0] + 20 and max(heads()) <= head[1] - 20, (verdict(out), min(heads()), max(heads())))
    rc, out, torq, pos = run("none", "1", head=head, stand=LOWER)
    check("   with a v2 arm's stand in its lamp.env: refused, and nothing was ever sent to a servo", rc == 2 and "the stand in lamp.env outside this lamp's limits: servo 5 asked 1018-" in verdict(out) and not run.sent, (rc, verdict(out), run.sent[:3]))
    rc, out, torq, pos = run("none", "7", V2, head=head)
    check("   told to do a v2 arm's stands: refused, and nothing was ever sent to a servo", rc == 2 and "body v2 stands outside this lamp's limits: servo 5 asked 1018-" in verdict(out) and not run.sent, (rc, verdict(out), run.sent[:3]))
for head in V2_ARMS:
    rc, out, torq, pos = run("none", "6", V2, head=head)
    check(f"a v2 arm ({head[0]}-{head[1]}) on its own stands passes, never past its ends", rc == 0 and min(heads()) == 1018 and max(heads()) <= head[1] - 20, (verdict(out), min(heads()), max(heads())))
# at full speed with the arm still: the head's way down is free only with the arm at the high stand (elbow open, or it meets the lower arm)
FASTEST = {"SERVO_STRESS_ALL": "1", "SERVO_STRESS_SPEED": "3400", "SERVO_STRESS_ACCEL": "50", "SERVO_STRESS_TALL": "hold", "SERVO_STRESS_FULL": "1,4,5", **V2}
low_head = lambda: [p for _, p in run.track if p[5] > HOME[5] - 216 + 30 and not (p[2] >= HOME[2] + 640 and p[3] >= HOME[3] + 280) and p[3] > HOME[3] + 5]
rc, out, torq, pos = run("none", "6", FASTEST)
ends = {s: (min(p[s] for _, p in run.track), max(p[s] for _, p in run.track)) for s in (1, 4, 5)}
check("full speed, the arm still: passes", rc == 0 and "0 power cuts" in out and "the arm still at the high stand" in out, verdict(out))
check("   base, wrist and head go all the way", all(lo <= 672 + 20 and hi >= 3524 - 20 for lo, hi in ends.values()), ends)
check("   the arm never leaves the high stand while the head is low", not low_head(), low_head()[:2])
check("   and it is up again before it folds", down(torq, pos), (torq, pos))
HALF = {**FASTEST, "SERVO_STRESS_SPEED": "2600", "SERVO_STRESS_ACCEL": "38", "SERVO_STRESS_SHARE": "0.5"}
rc, out, torq, pos = run("none", "6", HALF)
swung = [(ph, p) for ph, p in run.track]; mids = {1: HOME[1], 4: HOME[4], 5: max(HOME[5] - 810, 672 + 713)}
ends = {s: (min(p[s] for _, p in run.track), max(p[s] for _, p in run.track)) for s in (1, 4)}
check("   half moves at three quarters of the speed: passes", rc == 0 and "0.5 of the whole range" in out and "speed 2600, acceleration 38" in out and down(torq, pos), verdict(out))
check("   base and wrist go half of their way, round home", all(abs(lo - (HOME[s] - 713)) <= 25 and abs(hi - (HOME[s] + 713)) <= 25 for s, (lo, hi) in ends.items()), ends)
check("   the head's half nod stays round the high stand's, inside its whole one", 672 - 5 <= min(p[5] for _, p in run.track) and not low_head(), min(p[5] for _, p in run.track))
rc, out, torq, pos = run("none", "6", {**HALF, "SERVO_STRESS_TALL": "straight"})
check("   half moves with the arm moving: the head no lower than ever", rc == 0 and not low_head(), (verdict(out), low_head()[:2]))
rc, out, torq, pos = run("none", "6", {**FASTEST, "SERVO_STRESS_TALL": "straight"})
top = [p for _, p in run.track if abs(p[2] - HOME[2] - 1064) < 40 and abs(p[3] - HOME[3] - 1239) < 40]
check("   with the arm too: straight up, then the tall pose, and folded at the end", rc == 0 and len(top) > 200 and max(p[3] for _, p in run.track) >= HOME[3] + 1830 and down(torq, pos), (verdict(out), len(top)))
rc, out, torq, pos = run("none", "4", {**FASTEST, "SERVO_STRESS_TALL": "straight", "SERVO_STRESS_RAMP": "1000:15,2000:30,3400:50", "SERVO_STRESS_RAMP_SECS": "40"})
check("   in steps of one's own, slowly up to full speed", rc == 0 and "now 2000" in out and "now 3400" in out, verdict(out))
for at in (95, 97, 99):      # the head is at another place of its nod each time
    rc, out, torq, pos = run("jam", "6", FASTEST, at=at)
    check(f"   the base meets something at {at} s: stops, folded and let go", rc == 1 and "on a full-range swing" in verdict(out) and down(torq, pos), (verdict(out), torq, pos))
    check("      the head came up first", not low_head(), low_head()[:2])
rc, out, torq, pos = run("cut", env={"SERVO_STRESS_FULL": "1,4,5", **V2})
check("the benchmark ends on it as before", rc == 1 and "power lost" in verdict(out) and "its wire or plug" in verdict(out), verdict(out))
print("PASS" if ok else "FAILED")
sys.exit(0 if ok else 1)
