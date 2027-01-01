#!/usr/bin/env python3
# servo-calibrate.py — the factory run's spoken servo calibration (kyle-aus,
# 6 Nov: a replaced servo on lamp-a0ae). Torque stays off; a person moves the
# joints by hand while the lamp tells them what to do on its own speaker.
#
#   servo-calibrate.py check            exit 0 calibrated, 3 needs calibrating
#   servo-calibrate.py release          torque off on all five, read back; exit 4
#                                       (left on) when the arm is not folded, so
#                                       that it does not drop, 5 when a servo
#                                       does not read off
#   servo-calibrate.py run [SECONDS]    spoken: 10 s warning, 5 s at rest, then
#                                       the joints moved, and the head pads and
#                                       buttons pressed, until the person
#                                       presses the reset button (SECONDS at
#                                       most, default 300); checked, then
#                                       written to the servos
#
# Every press while calibrating is counted and recorded (kyle-aus, 10 Nov):
# the head pads (chip 0's driven lines among 37, 96, 97, 98), the button, the
# privacy switch and the reset. A reset press ends the movement; if a joint
# has not yet moved far enough the lamp says so and keeps recording. On a
# HAT v2 board the lines are v2's, as input-check.py reads them (kyle-aus,
# 7 Dec): Touch 1 and 2, BT_2, BT_3 and the slide switch, and a BT_3 press
# ends the movement (v2 has no reset button).
# lamp-controls and lamp-ears are stopped while the lines are read (as
# input-check.py does) and started again after.
#
# A servo needs calibrating when base yaw, wrist roll or head pitch still has
# the factory limits 0-4095 (new or replaced servos; every calibrated lamp has
# them narrowed; a wrist roll turned all the way round has not, see ROLL_SIDE),
# or the shoulder or elbow offset 0. So does a lamp that has a
# lamp.env, when its shoulder, elbow or head pitch, the arm folded, reads more
# than REST_OFF counts (13 degrees) from the rest in it: an arm that was opened
# or changed, whose servos all look calibrated (17-18 Dec: four lamps came back
# with the shoulder a quarter turn off, and only a person who remembered
# CALIBRATE=yes had them calibrated). The base yaw and the wrist roll are read
# and said, never counted: nothing stops them, so a hand turns them on a lamp
# that needs no calibration. And so does a lamp whose last calibration was
# begun and did not end well (CAL_BEGUN_FILE).
# Offsets: the rest pose reads 2048 (head pitch 2010, inside
# the body's home window 1740-2030). Limits: the moved range +-20 for yaw, roll
# and pitch (ROLL_SIDE each way for a roll turned half a turn or more to one
# side); shoulder and elbow keep 0-4095. Nothing is written unless the
# rest was still and every limited joint moved through most of its range.
# lamp.env is set aside (lamp.env.before-cal-<time>) before the first write to
# a servo: its numbers count from the old offsets, and a calibration that is
# cut half way must not leave a lamp that starts on them. So are the poses of
# the kit's own body v2 (tools/body-v2, STAND_ENV), which its body takes over
# lamp.env's: without them it does not start, until the run writes them again.
# Prints RECORD KEY=value lines for factory-run.sh (check also records each
# servo's register 85 and firmware). Run as root, with
# lamp-body stopped (it owns the servo port otherwise). lamp.env, the pins file
# and lampOS's parts go by the names they have on this lamp (lamp-names.sh).
import importlib.util, json, os, re, select, subprocess, sys, termios, time

PROMPTS = os.environ.get("PROMPTS", "/var/lib/lamp-test/prompts")
PORT = os.environ.get("SERVO_PORT", "/dev/ttyACM0")
NAMES = {1: "base yaw", 2: "shoulder", 3: "elbow", 4: "wrist roll", 5: "head pitch"}
TARGET = {1: 2048, 2: 2048, 3: 2048, 4: 2048, 5: 2010}
LIMITED = (1, 4, 5)
# Joints whose offset tells a new servo: they keep 0-4095 limits, so only
# offset 0 (as shipped; calibration writes 1 for 0) shows one (review #12331).
NEW_BY_OFFSET = (2, 3)
# Smallest moved range accepted (calibrated lamps move about yaw 2490, roll
# 2250, pitch 1700 counts).
MIN_MOVE = {1: 1800, 4: 1800, 5: 1200}
REST_SPREAD = 30
# Some hands turn the head 145 to 174 degrees to either side (111 in the middle of the 100 calibrations before 29 Dec 2026). Turned that far from a
# rest that is not in the middle it passes half a turn, where the count starts again at 0, and its moved range says nothing: 0-4095 is what a servo has that
# nobody has calibrated, so each later run asked for the calibration again and threw the passed stress away with it (lamp-8f93, 30 Dec). Then it gets this
# much to each side of rest, 132 degrees; and one that was stored as a whole turn before is known by its offset, which a new servo does not have.
ROLL, ROLL_SIDE = 4, 1500
# The joints that rest on a stop when the lamp is folded, and how far each may be from lamp.env's rest, in counts (4096 a turn).
# The kept logs have 5 reruns of an arm nobody had changed, at most 77 counts off on any joint, and 23 of one that was then
# calibrated, 295 or more on one of these three; 62 other reruns do not say where the lamp rested.
RESTS = (2, 3, 5)
REST_OFF = 150
ENV_FILE = os.environ.get("ENV_FILE")          # this lamp's own when not given
STAND_ENV = os.environ.get("STAND_ENV", "/opt/hw-first/body-v2/stand.env")   # tools/body-v2's, on the lamps that have it
PINS = os.environ.get("PINS")
# The presses counted while calibrating, as input-check.py --touch-from reads them, with the boot and the board they were made in.
TOUCH_FILE = os.environ.get("CAL_TOUCH_FILE", "/var/lib/lamp-test/cal-touch.json")
# There from a calibration's first write until it is through: lamp.env is set aside by then, so the rest no longer tells.
BEGUN_FILE = os.environ.get("CAL_BEGUN_FILE", "/var/lib/lamp-test/cal-begun")
HERE = os.path.dirname(os.path.abspath(__file__))


def lamp_names():
    """The names lampOS goes by on this lamp (units, folders, bus): what lamp-names.sh says."""
    at = os.path.join(os.path.dirname(os.path.abspath(__file__)), "lamp-names.sh")
    said = subprocess.run(["bash", at], stdout=subprocess.PIPE, universal_newlines=True)
    if said.returncode:
        sys.exit("lamp-names.sh does not say which lampOS this lamp has (its reason is above): copy the kit again")
    return dict(line.split("=", 1) for line in said.stdout.splitlines())


fd = os.open(PORT, os.O_RDWR | os.O_NOCTTY)
t = termios.tcgetattr(fd); t[0] = 0; t[1] = 0; t[2] = termios.CS8 | termios.CREAD | termios.CLOCAL; t[3] = 0
t[4] = t[5] = termios.B1000000; termios.tcsetattr(fd, termios.TCSANOW, t)


def xfer(i, inst, params, n):
    pkt = [0xFF, 0xFF, i, len(params) + 2, inst] + params
    pkt.append((~sum(pkt[2:])) & 0xFF)
    termios.tcflush(fd, termios.TCIOFLUSH); os.write(fd, bytes(pkt))
    buf = b""; end = time.time() + 0.1
    while len(buf) < 6 + n and time.time() < end:
        if select.select([fd], [], [], 0.02)[0]:
            buf += os.read(fd, 64)
    k = buf.find(b"\xff\xff")
    if k < 0 or len(buf) < k + 6 + n:
        return None
    return buf[k + 5:k + 5 + n]


def read(i, addr, n):
    d = xfer(i, 2, [addr, n], n)
    if d is None:
        return None
    return d[0] | (d[1] << 8) if n == 2 else d[0]


def write(i, addr, vals):
    if xfer(i, 3, [addr] + vals, 0) is None:
        raise SystemExit(f"servo-calibrate: id {i}: no answer writing register {addr}")


def write16(i, addr, v): write(i, addr, [v & 0xFF, (v >> 8) & 0xFF])
def sm_get(v): return -(v & 0x7FF) if v & 0x800 else v
def sm_put(v): return (0x800 | (-v)) if v < 0 else v


def raw(i):
    p = read(i, 56, 2); o = read(i, 31, 2)
    return None if p is None or o is None else (p + sm_get(o)) % 4096


player = None


def speak(key, wait=True):
    """One prompt at a time on the lamp's speaker; a missing prompt is silence."""
    global player, number
    path = f"{PROMPTS}/{key}.wav"
    print(f"servo-calibrate: say {key}", flush=True)
    if player is not None:
        player.wait()
    player = number = None
    if not os.path.exists(path):
        return
    player = subprocess.Popen(["aplay", "-q", "-D", "device_speaker", path],
                              stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    if wait:
        player.wait(); player = None


number = None                                  # the head pad whose number plays, or None


def say_pad(n):
    """A head pad's number ("one", "two") as it is touched, as input-check.py's
    Voice.pad: it cuts a prompt short, and never repeats over itself."""
    global player, number
    path = f"{PROMPTS}/factory_number_{n}.wav"
    playing = player is not None and player.poll() is None
    if not os.path.exists(path) or (playing and number == n):
        return
    if playing:
        player.terminate(); player.wait()
    player = subprocess.Popen(["aplay", "-q", "-D", "device_speaker", path],
                              stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    number = n


def limits():
    return {i: (read(i, 9, 2), read(i, 11, 2)) for i in range(1, 6)}


def rest_of(env):
    """The folded rest in lamp.env's text, by servo; None when there are no poses in it, {} when they name no rest."""
    poses = re.findall(r"^BODY_POSES=(.*)", env, re.M)
    if not poses:
        return None
    home = re.search(r"--home (\d+),(\d+),(\d+)(?!\d)", poses[-1])          # PITCH,ROLL,YAW
    fold = re.search(r"--folded-arm (\d+),(\d+)(?!\d)", poses[-1])          # SHOULDER,ELBOW
    if not home or not fold:
        return {}
    pitch, roll, yaw = map(int, home.groups())
    shoulder, elbow = map(int, fold.groups())
    return {1: yaw, 2: shoulder, 3: elbow, 4: roll, 5: pitch}


def off_rest(rest, at):
    """The joints with a stop to rest on that are, at the counts in `at`, more than REST_OFF from lamp.env's rest, each said."""
    said = []
    for i in RESTS:
        off = (at[i] - rest[i] + 2048) % 4096 - 2048
        if abs(off) > REST_OFF:
            said.append(f"{NAMES[i]} at {at[i]}, {abs(off)} counts from lamp.env's {rest[i]}")
    return said


def position(i):
    """Where servo i is, in lamp.env's counts: the middle of 5 good reads, as one alone is wrong now and then."""
    good = []
    for _ in range(25):
        p = read(i, 56, 2)
        if p is not None and p <= 4095:
            good.append(p)
            if len(good) == 5:
                return sorted(good)[2]
        time.sleep(0.01)
    raise SystemExit(f"servo-calibrate: {NAMES[i]}'s position not read")


def check():
    lim = limits()
    missing = [i for i, v in lim.items() if None in v]
    if missing:
        raise SystemExit(f"servo-calibrate: no answer from servo(s) {missing}")
    need = []
    for i in (i for i in LIMITED if lim[i] == (0, 4095)):
        off = read(i, 31, 2) if i == ROLL else 0
        if off is None:
            raise SystemExit(f"servo-calibrate: {NAMES[i]}'s offset not read")
        if sm_get(off) == 0:
            need.append(f"{NAMES[i]} at 0-4095")
    # The shoulder and elbow keep 0-4095 by design, so their limits never tell
    # a new servo (review #12331, point 2). A new servo comes with offset 0
    # (register 31), which a calibration never writes (judge() makes it 1).
    for i in NEW_BY_OFFSET:
        off = read(i, 31, 2)
        if off is None:
            raise SystemExit(f"servo-calibrate: {NAMES[i]}'s offset not read")
        if sm_get(off) == 0:
            need.append(f"{NAMES[i]} offset 0, a new servo")
    # What tells of an opened or changed arm: the folded lamp is not where lamp.env says it rests.
    rest = None
    if os.path.exists(ENV_FILE):
        with open(ENV_FILE) as f:
            rest = rest_of(f.read())
    if rest is not None:
        at = {i: position(i) for i in range(1, 6)}
        print("servo-calibrate: at rest " + ", ".join(
            f"{NAMES[i]} {at[i]} (lamp.env {rest.get(i, 'none')})" for i in range(1, 6)))
        need += off_rest(rest, at) if rest else ["lamp.env names no rest"]
    if os.path.exists(BEGUN_FILE):
        need.append("the last calibration was not finished")
    print("servo-calibrate: limits " + ", ".join(f"{NAMES[i]} {a}-{b}" for i, (a, b) in lim.items()))
    off = {i: read(i, 31, 2) for i in lim}     # as a calibration records them, for a card that has no record of one (factory-run.sh)
    if None not in off.values():
        print("servo-calibrate: stored " + " ".join(f"{i}:{sm_get(off[i])}/{a}-{b}" for i, (a, b) in lim.items()))
    # Kept for reference (#7946): each servo's maximum acceleration (register
    # 85, new servos ship 50 or 254) and its firmware (registers 0-1) and
    # servo version (3-4), so a batch can be traced later. Read only.
    def v(i, a):
        x = read(i, a, 1)
        return "?" if x is None else x
    print("RECORD SERVO_MAX_ACCEL=" + " ".join(f"{i}:{v(i, 85)}" for i in range(1, 6)))
    print("RECORD SERVO_FIRMWARE=" + " ".join(
        f"{i}:{v(i, 0)}.{v(i, 1)}/{v(i, 3)}.{v(i, 4)}" for i in range(1, 6)))
    # P, D and I (registers 21-23), read only. Feetech's servos come with 32/32/0; a lamp that once ran the first software (hal/follower) holds a
    # P of 16, and pushes half as hard for the same way behind its goal. lampOS judges "a hand" by that push (#13131).
    print("RECORD SERVO_GAIN=" + " ".join(f"{i}:{v(i, 21)}/{v(i, 22)}/{v(i, 23)}" for i in range(1, 6)))
    if need:
        print(f"RECORD SERVO_CAL_NEEDED=yes ({', '.join(need)})")
        return 3
    return 0


_IC = None


def input_check():
    """input-check.py beside this file, loaded once."""
    global _IC
    if _IC is None:
        spec = importlib.util.spec_from_file_location("input_check", os.path.join(HERE, "input-check.py"))
        _IC = importlib.util.module_from_spec(spec); spec.loader.exec_module(_IC)
    return _IC


def open_inputs():
    """The head pads, buttons, reset and privacy switch as (Line, rest), by
    name, as input-check.py reads them on this board, and the key of the
    press that ends the movement."""
    ic = input_check()
    hat, why = ic.detect_hat()
    if hat not in ic.END_PRESS:
        raise SystemExit(f"servo-calibrate: the main board is neither v1 nor v2 ({why}): HAT=v1|v2 sets it")
    print(f"servo-calibrate: board HAT {hat} ({why})", flush=True)
    inputs, _, _, _ = ic.open_inputs(hat, json.load(open(PINS)))
    return inputs, ic.END_PRESS[hat]


def past_half(pos):
    """Whether a joint was turned more than half a turn to one side of its rest: from there on its count goes on from the other end."""
    at = pos[0] - TARGET[ROLL]
    for a, b in zip(pos, pos[1:]):
        at += (b - a + 2048) % 4096 - 2048
        if not -2048 <= at <= 2047:
            return True
    return False


def judge(rows):
    """Offsets and limits from the rest window and the moved range, and what is short."""
    rest = [r for at, r in rows if 1.5 <= at <= 4.5]
    if len(rest) < 10:
        return None, ["too few servo reads at rest"], []
    out = {}; problems = []; short = []
    for i in range(1, 6):
        vals = sorted(r[i - 1] for r in rest)
        mid = vals[len(vals) // 2]
        if max(abs((v - mid + 2048) % 4096 - 2048) for v in vals) > REST_SPREAD:
            problems.append(f"{NAMES[i]} not still at rest")
        off = mid - TARGET[i]
        off = off - 4096 if off > 2047 else off + 4096 if off < -2047 else off
        if off == 0 and i in NEW_BY_OFFSET:
            off = 1   # check() reads offset 0 as a new servo; 1 count is 0.09 degrees
        pos = [(r[i - 1] - mid + TARGET[i]) % 4096 for _, r in rows]
        lo, hi = min(pos), max(pos)
        if i in LIMITED:
            if hi - lo < MIN_MOVE[i]:
                short.append(f"{NAMES[i]} moved only {lo}-{hi}")
            lo, hi = max(0, lo - 20), min(4095, hi + 20)
            if i == ROLL and (past_half(pos) or (lo, hi) == (0, 4095)):
                lo, hi = TARGET[i] - ROLL_SIDE, TARGET[i] + ROLL_SIDE
                off = off or 1                 # never 0: that is a new servo's
        else:
            lo, hi = 0, 4095
        out[i] = (off, lo, hi)
    return out, problems, short


def run(secs):
    # The voice holds the speaker, and a busy speaker makes every prompt
    # silent (lamp-9224, 9 Nov); factory-run.sh starts it again at its end.
    subprocess.run(["systemctl", "stop", *VOICE], check=False)
    held = [u for u in (f"{PART}-ears", f"{PART}-controls")
            if subprocess.run(["systemctl", "is-active", "--quiet", u]).returncode == 0]
    for u in held:
        subprocess.run(["systemctl", "stop", u], check=False)
    try:
        return calibrate(secs)
    finally:
        # Started and stopped by several steps of a run, a part can reach its start limit (5 in 10 min) and stay down: cleared first.
        for u in held:
            subprocess.run(["systemctl", "reset-failed", u], check=False)
            subprocess.run(["systemctl", "start", u], check=False)


def set_aside():
    """The calibration marked as begun, then lamp.env, and the kit's own body v2's poses made from it, under another name, for
    good. So is lampOS's note of a stand it has just lowered (from 25419 on; body_v2.rs, LOW_STAND_PENDING), which a power cut
    leaves: it holds the lamp.env of before, and an update could put that one back over the new calibration. False when any of it
    cannot be done."""
    try:
        with open(BEGUN_FILE, "w") as f:
            f.write(time.strftime("%F %T %z\n"))
        os.sync()
        for poses in (STAND_ENV, ENV_FILE + ".v2-stand-pending", ENV_FILE):
            if os.path.lexists(poses):
                to = f"{poses}.before-cal-{time.strftime('%Y%m%d%H%M%S')}"
                os.rename(poses, to)
                os.sync()
                print(f"servo-calibrate: {os.path.basename(poses)} set aside as {to}", flush=True)
    except OSError as e:
        print(f"servo-calibrate: {e}", flush=True)
        return False
    return True


def calibrate(secs):
    inputs, end_press = open_inputs()
    # Per input, as input-check.py counts them: presses away from rest, every
    # change, the longest held and whether it is still away at the end.
    seen = {k: {"pulses": 0, "longest_s": 0.0, "changes": 0, "away_at_end": False} for k in inputs}
    since = {k: None for k in inputs}
    numbers = input_check().pad_numbers(inputs)
    print("servo-calibrate: inputs " + ", ".join(inputs), flush=True)
    if not set_aside():                        # before the first write to a servo
        return fail("lamp.env could not be set aside: nothing was written to a servo")
    for i in range(1, 6):
        write(i, 40, [0])                      # torque off: the joints move by hand
    speak("factory_cal_needed")                # "...starts in ten seconds..."
    time.sleep(3)
    speak("factory_cal_rest", wait=False)      # "Hold still."
    rows = []; t0 = time.time(); moved_cue = False; last = 0; ended = "time"
    while (now := time.time() - t0) < secs:
        if now >= 5 and not moved_cue:
            speak("factory_cal_move", wait=False)   # move, touch, press; reset when done
            moved_cue = True
        row = [raw(i) for i in range(1, 6)]
        if None not in row:
            rows.append((now, row))
        reset_pressed = False
        for k, (line, rest) in inputs.items():
            on = line.value() != rest; c = seen[k]
            if on != c["away_at_end"]:
                c["changes"] += 1
                if on:
                    c["pulses"] += 1; since[k] = now
                    if k in numbers:
                        say_pad(numbers[k])
                    print(f"servo-calibrate: {now:5.1f} s {k.lower()} pressed ({c['pulses']})", flush=True)
                    if k == end_press and now >= 5:
                        reset_pressed = True
                else:
                    c["longest_s"] = max(c["longest_s"], round(now - since[k], 2))
            c["away_at_end"] = on
        if now - last > 5:
            print(f"servo-calibrate: {now:4.0f} s " + " ".join(f"{i}={v}" for i, v in enumerate(row, 1)), flush=True)
            last = now
        if reset_pressed:
            out, problems, short = judge(rows)
            if problems or not short:
                ended = "reset" if end_press == "RESET_BUTTON" else end_press.lower(); break
            print(f"servo-calibrate: {end_press.lower()} pressed but " + "; ".join(short) + ": keep moving", flush=True)
            speak("factory_cal_more", wait=False)   # "Keep moving..."
    for k, c in seen.items():
        if c["away_at_end"] and since[k] is not None:
            c["longest_s"] = max(c["longest_s"], round(time.time() - t0 - since[k], 2))
    with open(TOUCH_FILE, "w") as f:
        json.dump({**seen, "made": input_check().made_here()}, f, indent=1)
    print("RECORD SERVO_CAL_INPUTS=" + " ".join(f"{k.lower()}:{c['pulses']}" for k, c in seen.items())
          + f" (ended by {ended})")
    for line, _ in inputs.values():
        line.close()
    speak("factory_cal_stop", wait=False)      # "Stop. Fold my arm down..."
    out, problems, short = judge(rows)
    if problems or short:
        return fail("; ".join(problems + short))
    for i, (off, lo, hi) in out.items():
        if read(i, 40, 1):
            return fail(f"{NAMES[i]}: torque came on")
        write(i, 55, [0]); write16(i, 31, sm_put(off)); write16(i, 9, lo); write16(i, 11, hi); write(i, 55, [1])
        time.sleep(0.05)
    back = {i: (sm_get(read(i, 31, 2)), read(i, 9, 2), read(i, 11, 2)) for i in range(1, 6)}
    if back != out:
        return fail(f"read back {back}, wrote {out}")
    os.remove(BEGUN_FILE)
    speak("factory_cal_done")                  # "Calibration saved..."
    print("RECORD SERVO_CAL=" + " ".join(f"{i}:{o}/{a}-{b}" for i, (o, a, b) in out.items())
          + f" ({time.strftime('%F %T %z')})")
    return 0


def release():
    """lamp-body, stopped, leaves all five holding by design."""
    if [read(i, 40, 1) for i in range(1, 6)] == [0] * 5:
        print("servo-calibrate: torque off already on all five")
        return 0
    for _ in range(3):
        for i in range(1, 6):
            xfer(i, 3, [40, 0], 0)
        left = [NAMES[i] for i in range(1, 6) if read(i, 40, 1) != 0]
        if not left:
            print("servo-calibrate: torque off on all five")
            return 0
    print("servo-calibrate: torque not read off on " + ", ".join(left))
    return 5


def fail(why):
    print(f"RECORD SERVO_CAL=FAIL {why}")
    speak("factory_cal_fail")
    return 1


cmd = sys.argv[1] if len(sys.argv) > 1 else "check"
if cmd == "release":                           # asks for no names: it works whatever else is missing
    sys.exit(release())
if cmd in ("check", "run"):
    lampos = lamp_names()
    PART, VOICE = lampos["PRE"], lampos["VOICE"].split()
    ENV_FILE, PINS = ENV_FILE or lampos["ENV_FILE"], PINS or lampos["PINS"]
if cmd == "check":
    sys.exit(check())
if cmd == "run":
    sys.exit(run(float(sys.argv[2]) if len(sys.argv) > 2 else 300))
sys.exit(f"usage: {sys.argv[0]} check | release | run [SECONDS]")
