#!/usr/bin/env python3
"""wire-hunt.py ID [PASSES=20]: on the lamp, as root, the body stopped. Finds the turn of the lamp that opens a loose servo wire.

A loose wire or plug opens for a moment at one place: a servo loses its 12 V, is silent for about a second and comes back
limp (lamp-a024, 24 Dec: elbow and head pitch, five times, each time with the base turned 15 to 36 degrees to one side).
This turns ONE joint at a time while the others lie still, and writes down where each servo drops out:
  1. base yaw over its whole range    2. wrist roll, 50 degrees to one side and 19 to the other
The arm is folded and let go; the shoulder alone lifts it 17 degrees clear of the base and holds. The elbow lies on its
support and the head at rest, both without torque, so a servo that loses its power lets nothing fall. Body v2 only.
Speed 600, acceleration 40, as the arm stress. Any strain, a silent base yaw, shoulder or wrist roll, 60 C, or SIGTERM: the
arm goes down slowly and all five let go. Last lines: HUNT ... for each joint, one line a drop-out before them."""
import os, re, select, signal, socket, statistics, subprocess, sys, termios, time

ID, PASSES = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 20
PORT = os.environ.get("SERVO_PORT", "/dev/ttyACM0")
if socket.gethostname() != "lamp-" + ID and "SERVO_PORT" not in os.environ:
    sys.exit(f"this is {socket.gethostname()}, not lamp-{ID}")
env = open("/etc/lampOS/body/lamp.env").read()
if "--body v2" not in env and os.environ.get("BODY_V2") != "yes":
    sys.exit("body v2 only: on a v1 arm the elbow has no support to lie on")
nums = lambda key: [int(x) for x in re.findall(key + r" ([\d,]+)", env)[-1].split(",")]
PITCH, ROLL, YAW = nums("--home"); SHOULDER, ELBOW = nums("--folded-arm")
FOLD = {1: YAW, 2: SHOULDER, 3: ELBOW, 4: ROLL, 5: PITCH}
NAME = {1: "base yaw", 2: "shoulder", 3: "elbow", 4: "wrist roll", 5: "head pitch"}
LIFT, SPEED, ACCEL = 200, 600, 40
if "SERVO_PORT" not in os.environ and subprocess.run(["fuser", PORT], capture_output=True).stdout.strip():
    sys.exit("another program is on the servo wire: stop the lamp's body first")
fd = os.open(PORT, os.O_RDWR | os.O_NOCTTY)
t = termios.tcgetattr(fd); t[0] = t[1] = t[3] = 0; t[2] = termios.CS8 | termios.CREAD | termios.CLOCAL; t[4] = t[5] = termios.B1000000
termios.tcsetattr(fd, termios.TCSANOW, t)


def ask(sid, ins, params, n):
    f = [0xFF, 0xFF, sid, len(params) + 2, ins] + params; f.append(~sum(f[2:]) & 0xFF)
    termios.tcflush(fd, termios.TCIOFLUSH); os.write(fd, bytes(f)); buf = b""; end = time.time() + 0.02
    while len(buf) < 6 + n and time.time() < end:
        if select.select([fd], [], [], 0.01)[0]:
            buf += os.read(fd, 64)
    i = buf.find(b"\xff\xff"); r = buf[i:i + 6 + n] if i >= 0 else b""
    return r[5:5 + n] if len(r) == 6 + n and r[2] == sid and (~sum(r[2:-1]) & 0xFF) == r[-1] else None


def state(sid):
    """position, load, volts, temperature; None without an answer"""
    d = ask(sid, 2, [56, 6], 6); v = ask(sid, 2, [62, 2], 2)
    return None if d is None or v is None else (d[0] | d[1] << 8, (d[4] | d[5] << 8) & 0x3FF, v[0] / 10, v[1])


def goal(sid, pos, speed=SPEED):   # a goal turns torque on
    ask(sid, 3, [41, ACCEL], 0); ask(sid, 3, [42, pos & 0xFF, pos >> 8, 0, 0, speed & 0xFF, speed >> 8], 0)


def let_go(*sids):
    for _ in range(3):
        for sid in sids:
            ask(sid, 3, [40, 0], 0)


say = lambda text: print(time.strftime("%H:%M:%S"), text, flush=True)
deg = lambda sid, pos: f"{(pos - FOLD[sid]) * 360 / 4096:+.0f}°"
stop = [None]
for s in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
    signal.signal(s, lambda n, _f: stop.__setitem__(0, stop[0] or f"stopped ({signal.Signals(n).name})"))
over = {}


def guard(sid, st, dt):
    """The joints that work: a strain or heat ends the hunt."""
    over[sid] = over.get(sid, 0.0) + dt if st[1] > 500 else 0.0
    if over[sid] >= 1.0:
        stop[0] = stop[0] or f"{NAME[sid]}: strain, load {st[1]} at {st[0]}"
    heat[sid].append(st[3])
    if len(heat[sid]) >= 50 and statistics.median(heat[sid][-50:]) >= 60:
        stop[0] = stop[0] or f"{NAME[sid]}: 60 C"


heat = {i: [] for i in FOLD}


def move(sid, target, timeout=12.0):
    goal(sid, target); end = time.time() + timeout; last = time.time()
    while not stop[0]:
        st = state(sid); now = time.time()
        if st:
            guard(sid, st, now - last)
            if abs(st[0] - target) <= 30:
                return True
        last = now
        if now > end:
            stop[0] = stop[0] or f"{NAME[sid]}: did not reach {target}"
    return False


def hunt(joint, lo, hi):
    """joint to and fro PASSES times each way; every drop-out of any servo with the joint's place and way."""
    drops, way, target = [], {+1: 0, -1: 0}, hi
    seen = {i: time.time() for i in FOLD}; down = {}; pos = FOLD[joint]; last = time.time(); since = last
    goal(joint, target, SPEED)
    while not stop[0] and min(way.values()) < PASSES:
        for sid in FOLD:
            st = state(sid); now = time.time()
            if sid == joint and st:
                pos = st[0]; guard(sid, st, now - last); last = now
                if abs(pos - target) <= 20:
                    way[1 if target == hi else -1] += 1; target = lo if target == hi else hi; goal(joint, target); since = now
                elif now - since > 12:
                    stop[0] = stop[0] or f"{NAME[joint]}: held up at {pos}"
            elif sid == 2 and st:
                guard(2, st, 0.02)
            lost = st is None and now - seen[sid] > 0.12 or st is not None and st[2] < 9.0
            if st:
                seen[sid] = now
            if lost and sid not in down:
                down[sid] = now; d = 1 if target == hi else -1
                if drops and now - drops[-1][0] < 1.5 and drops[-1][1] == d:
                    drops[-1][3].add(sid)      # the same drop-out, one servo more
                else:
                    drops.append([now, d, pos, {sid}])
                if sid in (joint, 2):
                    stop[0] = stop[0] or f"{NAME[sid]} itself lost its power at {deg(joint, pos)}"
            elif not lost and st and sid in down:
                away = now - down.pop(sid)
                say(f"{NAME[sid]} back after {away:.1f} s")
    for at, d, p, who in drops:
        say(f"DROP {', '.join(NAME[i] for i in sorted(who))}: {NAME[joint]} at {deg(joint, p)} ({p}), turning {'up' if d > 0 else 'down'}")
    ups, downs = [d for d in drops if d[1] > 0], [d for d in drops if d[1] < 0]
    where = lambda q: f"{len(q)} of {way[1 if q is ups else -1]}" + (f" at {deg(joint, min(x[2] for x in q))} to {deg(joint, max(x[2] for x in q))}" if q else "")
    line = f"HUNT {NAME[joint]}: turning up {where(ups)}, turning down {where(downs)}"
    return line, drops


def down_and_out(why):
    here = state(2)
    if here and here[0] - SHOULDER > 40:
        goal(2, SHOULDER, 300); end = time.time() + 8
        while time.time() < end:
            st = state(2)
            if st and abs(st[0] - SHOULDER) <= 40:
                break
        else:
            say(f"{why}; the shoulder did not come down: torque left on so it does not drop"); return
    let_go(1, 2, 3, 4, 5); say(f"{why}; folded, torque off on all five")


now = {i: state(i) for i in FOLD}
if any(v is None for v in now.values()):
    sys.exit("no answer from servo " + ", ".join(str(i) for i, v in now.items() if v is None))
if abs(now[2][0] - SHOULDER) > 60 or abs(now[3][0] - ELBOW) > 60:
    sys.exit(f"the arm is not folded: shoulder {now[2][0]} for {SHOULDER}, elbow {now[3][0]} for {ELBOW}")
lim = ask(1, 2, [9, 4], 4)
if lim is None:
    sys.exit("the base yaw's limits are not read")
lo, hi = lim[0] | lim[1] << 8, lim[2] | lim[3] << 8
let_go(3, 4, 5); say(f"start: {PASSES} times each way; at rest {({NAME[i]: v[0] for i, v in now.items()})}")
lines = []
try:
    if move(2, SHOULDER + LIFT):
        for joint, a, b in ((1, lo + 60, hi - 60), (4, ROLL - 570, ROLL + 210)):
            line, _ = hunt(joint, a, b); lines.append(line)
            if stop[0]:
                break
            move(joint, FOLD[joint]); let_go(joint)
            quiet = end = time.time()   # a drop-out on the way home is not the next joint's: all five answer for 2 s first
            while time.time() - quiet < 2.0 and time.time() - end < 15:
                if any(state(i) is None for i in FOLD):
                    quiet = time.time()
finally:
    down_and_out("stopped: " + stop[0] if stop[0] else "done")
for line in lines:
    print(line, flush=True)
sys.exit(1 if stop[0] else 0)
