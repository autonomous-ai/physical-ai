#!/usr/bin/env python3
"""wire-slow.py ID [PASSES=3] [SPEED=100] [SERVOS=4,5,1,2,3]: on the lamp, as root, the body stopped. Which servo's move drops the power, and at which angle.

kyle-aus, 24 Dec: "make movement slow, each servo a time, check when in drop". The lamp stands on its low stand (body v2: the
elbow on its support, the head raised). One servo at a time goes to and fro over its range at SPEED counts a second (100 is
9 degrees), the other four hold still. When a servo loses its 12 V (under 9 V, or silent for 0.12 s while others answer):
  - the moving servo stops at that place, and it is timed how long the power stays away while nothing moves (5 s at most);
  - if it stays away, the servo goes on slowly, and the angle where the power is back is written down;
  - the servos that lost it come back limp: they get their place again, then the test goes on.
It feels its way: up to 200 counts a second a moving servo that drives over 30 % (shoulder and elbow 35 %) for 0.15 s has
met something: it stops there. The base yaw and the wrist then stay 10 degrees short of that place, also in the later, faster
steps (WIRE_FREE, a file with the free range); for any other servo the test ends. Slow moves need 9 to 20 % (lamp-a024). So
run it slow before it goes fast.
Every read goes to CSV (WIRE_CSV, or servo-bench/slow-TIME.csv). A strain, 60 C, a power away for 60 s, or SIGTERM: it folds
slowly and all five let go. The last lines, SLOW ..., say it for each servo."""
import json, os, re, select, signal, socket, statistics, subprocess, sys, termios, time

ID = sys.argv[1]; PASSES = int(sys.argv[2]) if len(sys.argv) > 2 else 3; SPEED = int(sys.argv[3]) if len(sys.argv) > 3 else 100
ONLY = [int(x) for x in sys.argv[4].split(",")] if len(sys.argv) > 4 else [4, 5, 1, 2, 3]
SIM = "SERVO_PORT" in os.environ; PORT = os.environ.get("SERVO_PORT", "/dev/ttyACM0")
if socket.gethostname() != "lamp-" + ID and not SIM:
    sys.exit(f"this is {socket.gethostname()}, not lamp-{ID}")
env = open(next(p for p in ("/etc/pai/body/lamp.env", "/etc/lampOS/body/lamp.env") if os.path.exists(p))).read()
nums = lambda key: [int(x) for x in re.findall(key + r" ([\d,]+)", env)[-1].split(",")]
p, r, y = nums("--home"); s, e = nums("--folded-arm"); FOLD = {1: y, 2: s, 3: e, 4: r, 5: p}
STAND = {1: y, 2: s + 431, 3: e + 1, 4: r, 5: p - 994}
NAME = {1: "base yaw", 2: "shoulder", 3: "elbow", 4: "wrist roll", 5: "head pitch"}
if not SIM and subprocess.run(["fuser", PORT], capture_output=True).stdout.strip():
    sys.exit("another program is on the servo wire: stop it first")
fd = os.open(PORT, os.O_RDWR | os.O_NOCTTY)
t = termios.tcgetattr(fd); t[0] = t[1] = t[3] = 0; t[2] = termios.CS8 | termios.CREAD | termios.CLOCAL; t[4] = t[5] = termios.B1000000
termios.tcsetattr(fd, termios.TCSANOW, t)
csv = open(os.environ.get("WIRE_CSV") or f"/var/lib/lamp-test/servo-bench/slow-{time.strftime('%Y%m%d-%H%M%S')}.csv", "w", buffering=1 << 16)
csv.write("t,moving,servo,pos,load,volt,temp\n"); T0 = time.time()


def ask(sid, ins, params, n):
    f = [0xFF, 0xFF, sid, len(params) + 2, ins] + params; f.append(~sum(f[2:]) & 0xFF)
    termios.tcflush(fd, termios.TCIOFLUSH); os.write(fd, bytes(f)); buf = b""; end = time.time() + 0.02
    while len(buf) < 6 + n and time.time() < end:
        if select.select([fd], [], [], 0.01)[0]:
            buf += os.read(fd, 64)
    i = buf.find(b"\xff\xff"); q = buf[i:i + 6 + n] if i >= 0 else b""
    return q[5:5 + n] if len(q) == 6 + n and q[2] == sid and (~sum(q[2:-1]) & 0xFF) == q[-1] else None


def goal(sid, pos, speed=300, accel=None):   # a goal turns torque on
    accel = accel or (40 if speed >= 600 else 20)   # at 600 as the arm stress moves
    pos = int(pos); ask(sid, 3, [41, accel], 0); ask(sid, 3, [42, pos & 0xFF, pos >> 8, 0, 0, speed & 0xFF, speed >> 8], 0)


say = lambda text: print(time.strftime("%H:%M:%S"), text, flush=True)
deg = lambda sid, at: f"{(at - FOLD[sid]) * 360 / 4096:+.1f}°"
stop = [None]
for sig in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
    signal.signal(sig, lambda n, _f: stop.__setitem__(0, stop[0] or f"stopped ({signal.Signals(n).name})"))
pos, seen, lost, over, touch, warm, moving = {}, {}, {}, {}, {}, {i: [] for i in FOLD}, [0]
met, free, FREE = [], {}, os.environ.get("WIRE_FREE")
if FREE and os.path.exists(FREE):
    free = {int(k): v for k, v in json.load(open(FREE)).items()}
low, missed = set(), [0]   # seen under 9 V since the last look at it; short silences of a servo that kept its power


def look():
    """One read of all five: where they are, and which have no power."""
    for sid in FOLD:
        d = ask(sid, 2, [56, 6], 6); v = ask(sid, 2, [62, 2], 2); now = time.time()
        if d is None or v is None:
            csv.write(f"{now - T0:.3f},{moving[0]},{sid},,,,\n")
            if now - seen.get(sid, now) > 0.12:
                lost.setdefault(sid, now)
            seen.setdefault(sid, now); continue
        at, load, volt, temp = d[0] | d[1] << 8, (d[4] | d[5] << 8) & 0x3FF, v[0] / 10, v[1]
        csv.write(f"{now - T0:.3f},{moving[0]},{sid},{at},{load},{volt},{temp}\n")
        dt = now - seen.get(sid, now); pos[sid] = at; seen[sid] = now
        if volt < 9.0:
            lost.setdefault(sid, now); low.add(sid); continue
        if volt > 11.0:
            lost.pop(sid, None)
        over[sid] = over.get(sid, 0.0) + min(dt, 0.2) if load > 500 else 0.0
        touch[sid] = touch.get(sid, 0.0) + min(dt, 0.05) if sid == moving[0] and SPEED <= 200 and load > (350 if sid in (2, 3) else 300) else 0.0
        if touch[sid] >= 0.15 and not stop[0]:
            goal(sid, at, 100); touch[sid] = 0.0; what = f"{NAME[sid]}: something is in its way at {deg(sid, at)}, load {load / 10:.0f} %"
            if sid in (1, 4):
                met.append((at, what))
            else:
                stop[0] = what
        warm[sid] = warm[sid][-60:] + [temp]
        if over[sid] >= 1.0:
            stop[0] = stop[0] or f"{NAME[sid]}: strain, load {load} at {at}"
        if len(warm[sid]) > 50 and statistics.median(warm[sid]) >= 60:
            stop[0] = stop[0] or f"{NAME[sid]}: 60 C"


def until(done, secs):
    end = time.time() + secs
    while not stop[0] and time.time() < end:
        look()
        if done():
            return True
    return False


def drop(joint, way, target):
    """The power is away: stop there, time it, and bring the limp servos back to their place."""
    at, t0, who = pos[joint], time.time(), set(lost)
    alone = {i: a for i, a in pos.items() if i != joint}
    if joint not in lost:
        goal(joint, at, SPEED)
    still = until(lambda: who.update(lost) or not lost, 5.0)
    if not still and not stop[0]:
        if joint not in lost:
            goal(joint, target, SPEED)
        if not until(lambda: who.update(lost) or not lost, 55.0) and not stop[0]:
            stop[0] = f"{', '.join(NAME[i] for i in sorted(lost))}: no power for 60 s, since {NAME[joint]} was at {deg(joint, at)}"
    away, back = time.time() - t0, pos[joint]
    limp = [i for i in who if i in low or (ask(i, 2, [40, 1], 1) or b"\1")[0] == 0]; low.clear()
    if not limp and not stop[0]:   # its torque is still on: it missed some answers, its power never went
        missed[0] += 1; goal(joint, target, SPEED); return None
    again = 0
    for _ in range(8):   # limp now: their place again; where the wire is loose it may drop once more, then a little further on
        if stop[0]:
            break
        until(lambda: False, 0.3)
        for sid in who - {joint}:
            goal(sid, STAND[sid], 200)
        until(lambda: lost or all(abs(pos[i] - STAND[i]) <= 60 for i in who - {joint}), 12.0)
        if not lost:
            break
        again += 1; who.update(lost); until(lambda: who.update(lost) or not lost, 10.0)
        if joint not in lost:
            goal(joint, pos[joint] + max(-60, min(60, target - pos[joint])), SPEED); until(lambda: False, 1.0)
    say(f"DROP {', '.join(NAME[i] for i in sorted(who))}: {NAME[joint]} at {deg(joint, at)} ({at}), turning {'up' if way > 0 else 'down'}; "
        + (f"back after {away:.1f} s with nothing moving" if still else f"still away after 5 s there, back {away:.1f} s later at {deg(joint, back)}")
        + (f"; {again} more while it was put right" if again else "") + f"; the others at " + ", ".join(f"{NAME[i]} {deg(i, a)}" for i, a in sorted(alone.items())))
    return way, at, back, still, sorted(who)


def sweep(joint, lo, hi):
    if joint in free:
        lo, hi = max(lo, free[joint][0]), min(hi, free[joint][1])
    met.clear(); moving[0] = joint; out, done, target, hits, rest = [], {1: 0, -1: 0}, lo, 0, [pos[joint], time.time()]
    goal(joint, target, SPEED); limit = (hi - lo) / SPEED + 15; since = time.time()
    say(f"{NAME[joint]} alone, {deg(joint, lo)} to {deg(joint, hi)}, {PASSES} times each way")
    while not stop[0] and min(done.values()) < PASSES:
        look(); way = 1 if target == hi else -1
        if abs(pos[joint] - rest[0]) > 3:
            rest[:] = [pos[joint], time.time()]
        if met:   # stay 10 degrees short of it from now on
            at, what = met.pop(); hits += 1
            if target == hi:
                hi = at - 114
            else:
                lo = at + 114
            say(f"{what}; from now on it turns from {deg(joint, lo)} to {deg(joint, hi)}")
            if hits > 3 or hi - lo < 680 or not lo + 60 <= FOLD[joint] <= hi - 60:
                stop[0] = stop[0] or f"{NAME[joint]}: not enough free room ({deg(joint, lo)} to {deg(joint, hi)})"; break
            free[joint] = [lo, hi]; target = lo if target > lo and at > (lo + hi) / 2 else hi; goal(joint, target, SPEED); since = time.time()
        elif lost:
            x = drop(joint, way, target); out += [x] if x else []; goal(joint, target, SPEED); since = time.time()
        elif abs(pos[joint] - target) <= 15 or abs(pos[joint] - target) <= 60 and time.time() - rest[1] > 0.5:   # there, or at rest a little short
            done[way] += 1; target = lo if target == hi else hi; goal(joint, target, SPEED); since = time.time()
        elif time.time() - since > limit:
            stop[0] = stop[0] or f"{NAME[joint]}: held up at {pos[joint]}"
    moving[0] = 0
    # Home again, at 300, and a second there: a drop on this way counts for this joint as well.
    way, since, there = 1 if STAND[joint] > pos[joint] else -1, time.time(), None; goal(joint, STAND[joint])
    while not stop[0] and time.time() - since < 15.0 and (there is None or time.time() - there < 1.0):
        look()
        if lost:
            x = drop(joint, way, STAND[joint]); goal(joint, STAND[joint])
            if x:
                out.append(x); since, there = time.time(), None
        elif there is None and abs(pos[joint] - STAND[joint]) <= 60:
            there = time.time()
    drops = lambda w: [x for x in out if x[0] == w]
    print(f"ROW {joint},{SPEED},{done[1]},{len(drops(1))},{done[-1]},{len(drops(-1))},{' '.join(f'{(x[1] - FOLD[joint]) * 360 / 4096:.0f}' for x in out)},{'+'.join(str(i) for i in sorted({i for x in out for i in x[4]}))}", flush=True)
    part = lambda w: f"{sum(x[0] == w for x in out)} in {done[w]}" + ("" if not any(x[0] == w for x in out) else " at " + ", ".join(deg(joint, x[1]) for x in out if x[0] == w))
    return f"SLOW {NAME[joint]}: drops turning up {part(1)}; turning down {part(-1)}"


def limits(sid):
    q = ask(sid, 2, [9, 4], 4)
    if q is None:
        sys.exit(f"servo {sid}: its limits are not read")
    return (q[0] | q[1] << 8) + 60, (q[2] | q[3] << 8) - 60


look(); look()
if len(pos) < 5 or lost:
    sys.exit(f"not all five answer: {sorted(pos)}")
yaw, roll, nod = limits(1), limits(4), limits(5)
if not (660 <= nod[0] < 1060 and nod[1] < 2590):   # the arm itself tells, as in factory-run.sh: lamp.env may still say v1
    sys.exit(f"a v2 arm only (its head pitch goes from 738-892 to 2099-2466; this one {nod[0] - 60}-{nod[1] + 60}): on a v1 arm nothing holds a limp elbow")
if abs(pos[2] - FOLD[2]) > 60 or abs(pos[3] - FOLD[3]) > 60:   # it still stands as the lamp's body left it
    way = {i: abs(pos[i] - FOLD[i]) for i in FOLD}; far = max(way.values()); say(f"it stands at {pos}: folding it first")
    for i in FOLD:
        goal(i, FOLD[i], max(60, int(200 * way[i] / far)))
    if not until(lambda: lost or all(abs(pos[i] - FOLD[i]) <= 60 for i in FOLD), 25.0) or lost:
        sys.exit(f"stopped: it did not fold, {pos}, no power at {sorted(lost)}: torque left on so the arm does not drop")
PLAN = [(4, *roll), (5, nod[0], FOLD[5] - 216), (1, *yaw), (2, FOLD[2] + 200, FOLD[2] + 701), (3, FOLD[3] + 1, FOLD[3] + 342)]
PLAN = [x for sid in ONLY for x in PLAN if x[0] == sid]
say(f"start: {SPEED} counts a second ({SPEED * 360 / 4096:.0f}° a second), at rest {pos}")
lines = []
try:
    low.clear()
    for sid in FOLD:
        goal(sid, STAND[sid])
    if until(lambda: all(abs(pos[i] - STAND[i]) <= 60 for i in FOLD), 15.0):
        for joint, lo, hi in PLAN:
            lines.append(sweep(joint, lo, hi)); say(lines[-1])
            if stop[0]:
                break
    elif not stop[0]:
        stop[0] = f"it did not reach its stand: {pos}"
finally:
    # Down and let go, whatever stopped it: that is still so at the next read (60 C, a load that takes 0.3 s to fall, a second stop
    # signal), so stop is not looked at here. Only a shoulder or elbow that strains for a second, on something under the arm, ends it.
    end = time.time() + 5.0
    while lost and time.time() < end:
        look()
    why = stop[0]; over.clear(); end = time.time() + 15.0
    for sid in FOLD:
        goal(sid, FOLD[sid])
    home = lambda *ids: all(abs(pos[i] - FOLD[i]) <= 60 for i in ids)
    head = lambda: home(5) or 5 in lost or over.get(5, 0.0) >= 1.0   # down, or it cannot come: no power, or held
    while not (home(2, 3) and head()) and time.time() < end and max(over.get(2, 0.0), over.get(3, 0.0)) < 1.0:
        look()
    if home(2, 3):
        for _ in range(3):
            for sid in FOLD:
                ask(sid, 3, [40, 0], 0)
        say(f"{'stopped: ' + why if why else 'done'}; folded, torque off on all five"
            + ("" if home(5) else "; the head has no power" if 5 in lost else f"; the head is still up, at {deg(5, pos[5])}, and limp"))
    else:
        for sid in FOLD:
            goal(sid, pos[sid])
        why = why or "the arm did not fold"
        say(f"stopped: {why}; NOT folded at {pos}: all stand still, torque left on so the arm does not drop")
    csv.close()
if missed[0]:
    lines.append(f"{missed[0]} short silences of a servo that kept its power (missed answers, not a loose wire)")
if free:
    lines.append("free room: " + ", ".join(f"{NAME[i]} {deg(i, a)} to {deg(i, b)}" for i, (a, b) in sorted(free.items())))
    if FREE:
        json.dump(free, open(FREE, "w"))
print("\n".join(lines), flush=True)
sys.exit(1 if why else 0)
