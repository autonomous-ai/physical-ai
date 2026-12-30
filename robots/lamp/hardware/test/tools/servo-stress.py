#!/usr/bin/env python3
# servo-stress.py — the factory run's arm stress test (kyle-aus, 30 Nov: lamp-74ff's
# elbow jumped under load on 27 Nov; lamp-a786's shoulder reached 60 C at rest
# after 16 min). The arm cycles between folded and its measured stand for
# MINUTES (default 25): stand, hold 4 s, base yaw +-250, wrist roll +-300, fold, hold 1 s, then
# torque off 1.5 s to read every servo's temperature clean (with torque on the
# temperature register reads 60-99 C at random) and torque back on.
#
#   servo-stress.py [MINUTES]    exit 0 pass, 1 fail, 2 could not start
#
# Poses come from the lamp's lamp.env (BODY_POSES --home, --folded-arm,
# --stand; lamp-names.sh says where it is). Servo IDs: 1 base yaw, 2 shoulder, 3 elbow, 4 wrist roll, 5 head
# pitch. Two things fail it. Heat (kyle-aus, 3 Dec: "i only care servo heat"):
# a servo at TEMP_MAX C at rest, confirmed by a median of four clean reads (one
# read gave lamp-2871's elbow 61 C after 12 min flat at 52 C). And a servo that
# loses its 12 V for a moment while the others have it (28 Dec: "count as fail,
# need replace, since they not stable"; servo-stress-sim-test.py). It also stops
# when heat can no longer be watched: a servo unread for READ_LOST s, or no
# clean rest temperature for REST_LOST s. Missed reads, load over LOAD_MAX for
# LOAD_SECS, goals not reached in MOVE_TIMEOUT s, position jumps of more than
# 400 counts in under 0.5 s and the supply are counted and recorded, never a
# stop. On a stop the arm folds slowly, then torque off; torque stays on if the
# arm did not fold, so it does not drop. Peak load, peak temperature and the
# lowest supply are recorded: lamp-dbda passed 25 min at 20/30/28/4/25 %,
# 46 C, 11.6 V; lamp-a786 failed at 23/40/40/3/29 %, 60 C, 10.6 V.
# The CPU heats at the same time (kyle-aus, 3 Dec: "stress test heat cpu while
# it move servo"): every core spins at nice 19 for the whole run, the servo
# loop at nice -10 so its reads keep their timing. A guard reads the hottest
# zone every 0.2 s and holds the SoC hot but safe on its 1 s average: the load
# pauses at 83 C, resumes at 78 C, and stops for good at 88 C (critical trip is
# 110 C). The average, not one read: lampOS alone swings lamp-66a9's SoC 74 to
# 85 C within 0.1 s, and single 89 C reads stopped the load twice in 2 min. SoC peak, time under load and a guard stop
# are recorded (SERVO_STRESS_CPU). From 23 Dec the CPU part has its own verdict (kyle-aus: "need test
# fan, fan speed, cpu stress test, pass, before ship"), SERVO_STRESS_CPU_RESULT: FAIL when the load was
# stopped at 88 C or was on less than SERVO_STRESS_CPU_MIN_PCT (80) % of the run; 0304 held 84 % and
# 8b63 92 % of 25 min, 01c0 (its fan standing still) was stopped after 5 min. Exit 3: the arm passed,
# the CPU did not.
# SERVO_STRESS_CPU=0 runs the arm alone; --cpu-only SECONDS runs the CPU load
# alone (no servo moves), to check it.
# The head ring is lit at the same time (kyle-aus, 23 Dec: "rgb light 7 color
# while it stress test"): red, orange, yellow, green, cyan, blue, purple, 5 s
# each, for the whole run, at lampOS's brightest (each channel at most 120 of
# 255), in lampOS's own frame (os/crates/ring: 32 GRB pixels on /dev/spidev3.0,
# mode 0, 6.4 MHz, 0xC0/0xFC bits, under its advisory lock), then off. It runs
# after the inputs are read: a lit ring makes the touch chips blink. Recorded
# (SERVO_STRESS_RING), never a failure. SERVO_STRESS_RING=0 leaves it dark;
# --ring-only SECONDS lights it alone, to check it.
# Lamp body v2 (kyle-aus, 14 Dec, posed by hand on lamp-f76a): BODY_V2=yes cycles
# rest -> lower stand -> high stand -> rest: at each stand a 4 s hold, then base
# yaw +-250 and wrist roll +-300 (kyle-aus: servos 1 and 4 move too), in place
# of the measured stand. It cycles for BODY_V2_MOVE_MIN (5) minutes, then holds
# the lower stand, the lamp's everyday v2 stand, for the rest of MINUTES (20 of
# 25): on v2 the elbow carries almost no load, so the shoulder (servo 2) is the
# one to heat (kyle-aus, 18 Dec). Standing, torque stays on and the
# temperature register reads high at random, so every HOLD_CHECK s the lowest
# of five reads is kept; at TEMP_MAX the arm folds for a clean read
# (rest_check) and stops on a clean TEMP_MAX, as in the cycle, else stands
# again. The hold ends folded with a clean read.
# The lower stand keeps the elbow (servo 3) folded, so it does almost no work
# (many servo 3s overheat at the old stand): shoulder +431, elbow +1, head
# pitch -994 from this lamp's rest. The high stand moves servos 2, 3 and 5:
# shoulder +701, elbow +342, head pitch -810. Yaw and roll stay at home. On
# f76a (rest 2042/2049, pitch 2012): lower 2473/2050/1018, high 2743/2391/1202.
# BODY_V2_LOWER and BODY_V2_HIGH (SHOULDER,ELBOW,PITCH offsets) replace them.
# Servo benchmark (kyle-aus, 24 Dec 2026, lamp-a024: "full range of servo 1 4 5, keep 2 3 as normal ...
# record movement, log everything"): SERVO_STRESS_FULL=1,4,5 swings those servos over their whole
# calibrated range (registers 9-12, FULL_INSET inside, so no stop is pushed) in place of the +-250 and
# +-300 swings, and goes on swinging them through the v2 hold. The shoulder and elbow do what they
# always do. The head's full nod is for the high stand only: at the lower stand it stops at
# home-216 (LOW_NOD), where the CAD gives 30 mm to the lower arm; past home-30 it would touch it.
# SERVO_STRESS_ALL=1 (kyle-aus, 24 Dec: "run all servo at [once] while movement, and also max its speed") moves
# all five at the same time instead, each going to and fro on its own at SERVO_STRESS_SPEED (600; 3400 is all
# the servo has) and SERVO_STRESS_ACCEL (40): yaw and roll over their full range, the head from its upper end to
# home-216. The shoulder and elbow go together, up and down through ALL_ARM: just over the fold, the high stand, and
# all the way up (kyle-aus: "need a movement where it stand up high"): +881/+1100 puts its top about 49 cm over the
# desk, then on to the pose set by hand, 2 s there. From the CAD every mix and every way there and back, a stop half
# way too, keeps 28 mm between all parts, and the arm never comes near its stops at speed. Every ALL_SECS it
# goes to the lower stand, folds and lets go for clean temperatures. By the lamp's mass model a lamp without its
# base plate stays on its feet at 600, but not much over it (800 comes within 5 mm of tipping): clamp the base or put 3 kg on it first.
# SERVO_STRESS_TALL=hold (kyle-aus, 28 Dec: "max speed and max range, suggest value of resting time for each servo"): the arm goes up to the high stand and
# stays there, and yaw, roll and the head's whole nod swing without a break. By the mass model that keeps an unclamped lamp on its feet at full
# speed: the pressure point comes to 25 mm of the 76 to the edge; the same model gives 45 for all five at 600, and 120 for the arm at full speed.
# SERVO_STRESS_SHARE=0.5 (kyle-aus, 28 Dec: "moving half angle motion, with speed above average"): the swings of SERVO_STRESS_FULL take this share of the
# whole range, round the place the servo has at the high stand and never past the ends of the whole one.
# SERVO_STRESS_CSV=FILE logs every goal, read, clean temperature and torque change of all five
# (position, speed, load, volt, temperature, current), for the servo life estimate.
# Prints RECORD KEY=value lines for factory-run.sh. Run as root, with
# lamp-body stopped (it owns the servo port otherwise).
import atexit, collections, glob, os, re, select, signal, subprocess, sys, termios, threading, time

MINUTES = float(sys.argv[1]) if len(sys.argv) > 1 and not sys.argv[1].startswith("--") else 25
CPU_ON = os.environ.get("SERVO_STRESS_CPU", "1") != "0"
RING_ON = os.environ.get("SERVO_STRESS_RING", "1") != "0"
# Supply is recorded, not a stop (kyle-aus, 3 Dec): lamp-ac2d ran 25 min clean at
# 10.4 V, and several arms on one bench pull it there together.
TEMP_MAX, LOAD_MAX, LOAD_SECS, MOVE_TIMEOUT, VOLT_MIN = 60, 500, 1.0, 12.0, 0.0
SPEED, ACCEL, HOLD = 600, 40, 4.0
# How near its goal a joint counts as there: the shoulder and elbow carry the
# arm and sag under gravity, most at the 30 % rise (lamp-6baf, 30 Nov: 32 and
# 33 counts short at 28 % load, a healthy arm); 20 short is usual standing.
# Head pitch holds the head up against gravity at the stand goal (1772):
# lamp-340d and lamp-ac2d stop 31 short at 28 % load, cool and healthy.
NEAR = {1: 30, 2: 60, 3: 60, 4: 30, 5: 60}
YAW_SWING = 250
READ_LOST, REST_LOST = 30.0, 300.0
V2_MOVE_MIN, HOLD_CHECK = float(os.environ.get("BODY_V2_MOVE_MIN", "5")), 30.0
ROLL_SWING = 300
FULL = tuple(int(x) for x in os.environ.get("SERVO_STRESS_FULL", "").split(",") if x.strip())
FULL_INSET, LOW_NOD = 60, 216
SHARE = float(os.environ.get("SERVO_STRESS_SHARE") or 1)
if not 0.1 <= SHARE <= 1:
    sys.exit("servo-stress: SERVO_STRESS_SHARE is a share of the whole range, 0.1 to 1")
ALL = os.environ.get("SERVO_STRESS_ALL", "0") == "1"
ALL_SPEED, ALL_ACCEL = int(os.environ.get("SERVO_STRESS_SPEED", "600")), int(os.environ.get("SERVO_STRESS_ACCEL", "40"))
ALL_SECS, ALL_TALL_HOLD = 150.0, 2.0
# FAST, over 600: "load" is how hard the servo is driven, near 100 % at full speed with nothing wrong. So a strain is a high
# load on a servo that does not get on (40 counts in 0.3 s), the low step keeps 150 counts off the stops, the first
# minute goes up in steps and stays under a step that pulls the supply below 9 V, and a servo that reads hot on the move
# ends the swing early for a clean read.
FAST = ALL and ALL_SPEED > SPEED; STUCK_SECS, RAMP_SECS, RAMP_VOLT = 0.5, 20.0, 9.0
# shoulder, elbow over the fold: low, high stand, full height, the pose kyle-aus set by hand on 24 Dec (+1406/+1890,
# the lamp stood there by itself; 40 counts short of it, so nothing presses on a stop), and back
ALL_ARM = ((150, 150) if FAST else (60, 60), (701, 342), (881, 1100), (1366, 1850), (881, 1100), (701, 342))
ALL_TOP = {3}
ALL_STILL = {int(x) for x in os.environ.get("SERVO_STRESS_STILL", "").split(",") if x}   # of 1, 4, 5: held at home, for a wire that opens when it turns
if ALL_STILL - {1, 4, 5}:
    sys.exit("servo-stress: SERVO_STRESS_STILL is for servos 1, 4 and 5 only")
if os.environ.get("SERVO_STRESS_TALL", "1") == "0":   # the arm no higher than the high stand: the elbow opens 30 degrees at most
    ALL_ARM, ALL_TOP = ALL_ARM[:2], {1}
elif os.environ.get("SERVO_STRESS_TALL") == "straight":   # both arms upright, the highest the camera gets: its head 50 cm over the desk (kyle-aus, 28 Dec: "missing movement of standing up straight"), 2 s there, then the pose set by hand
    ALL_ARM, ALL_TOP = (ALL_ARM[0], (701, 342), (1064, 1239), (1366, 1850), (1064, 1239), (701, 342)), {2, 3}
ARM_STILL = ALL and os.environ.get("SERVO_STRESS_TALL", "1") == "hold"
if ARM_STILL:   # one step of the lift, the high stand, sent again and again: it stays there
    ALL_ARM, ALL_TOP = ((701, 342),), {0}
if ALL and not (set(FULL) == {1, 4, 5} and os.environ.get("BODY_V2", "no") == "yes" and 100 <= ALL_SPEED <= 3400 and 1 <= ALL_ACCEL <= 254):
    sys.exit("servo-stress: SERVO_STRESS_ALL needs SERVO_STRESS_FULL=1,4,5, BODY_V2=yes, a speed of 100-3400 and an acceleration of 1-254")
if any(sid not in (1, 4, 5) for sid in FULL):
    sys.exit("servo-stress: SERVO_STRESS_FULL takes servos 1, 4 and 5 only (2 and 3 carry the arm)")
if 5 in FULL and os.environ.get("BODY_V2", "no") != "yes":
    sys.exit("servo-stress: the head's full nod was checked against the CAD for the v2 arm's stands only (BODY_V2=yes)")
CSV = os.environ.get("SERVO_STRESS_CSV", "")
PORT = os.environ.get("SERVO_PORT", "/dev/ttyACM0")
LOG = "/var/lib/lamp-test/servo-stress.log"


def lamp_names():
    """The names lampOS goes by on this lamp (units, folders, bus): what lamp-names.sh says."""
    at = os.path.join(os.path.dirname(os.path.abspath(__file__)), "lamp-names.sh")
    said = subprocess.run(["bash", at], stdout=subprocess.PIPE, universal_newlines=True)
    if said.returncode:
        sys.exit("lamp-names.sh does not say which lampOS this lamp has (its reason is above): copy the kit again")
    return dict(line.split("=", 1) for line in said.stdout.splitlines())


def record(**kv):
    for k, v in kv.items():
        print(f"RECORD SERVO_STRESS{'_' + k if k else ''}={v}", flush=True)


CPU_PAUSE_C, CPU_RESUME_C, CPU_ABORT_C, CPU_GUARD_S = 83, 78, 88, 0.2
CPU_MIN_PCT = float(os.environ.get("SERVO_STRESS_CPU_MIN_PCT", "80"))


def soc_temp():
    """Hottest thermal zone in C, or None."""
    hot = None
    for z in glob.glob("/sys/class/thermal/thermal_zone*/temp"):
        try:
            t = int(open(z).read()) / 1000
        except (OSError, ValueError):
            continue
        if 0 < t < 150:
            hot = t if hot is None else max(hot, t)
    return hot


def _soak_child():
    os.setpriority(os.PRIO_PROCESS, 0, 19)
    try:  # die with this script, even on SIGKILL (PR_SET_PDEATHSIG)
        import ctypes
        ctypes.CDLL("libc.so.6").prctl(1, signal.SIGKILL)
    except OSError:
        pass


class CpuSoak:
    """Every core busy at nice 19 under burn-in.sh's thermal guard."""

    def __init__(self, log=print):
        self.log, self.procs, self.state = log, [], "off"
        self.start_c = soc_temp(); self.peak = self.start_c; self.paused = 0.0; self.pause_t = 0.0
        self.t_on = self.t_off = None; self.recent = []; self.raw_peak = self.start_c
        self.running = False

    def start(self):
        for _ in range(os.cpu_count() or 1):
            self.procs.append(subprocess.Popen([sys.executable, "-c", "while True: pass"],
                                               preexec_fn=_soak_child))
        self.state, self.running = "on", True; self.t_on = time.time()
        threading.Thread(target=self._guard, daemon=True).start()

    def _send(self, sig):
        for p in self.procs:
            try:
                p.send_signal(sig)
            except OSError:
                pass

    def _guard(self):
        while self.running:
            raw = soc_temp()
            if raw is not None:
                self.raw_peak = raw if self.raw_peak is None else max(self.raw_peak, raw)
                self.recent = (self.recent + [raw])[-round(1 / CPU_GUARD_S):]
                t = sum(self.recent) / len(self.recent)
                self.peak = t if self.peak is None else max(self.peak, t)
                if t >= CPU_ABORT_C and self.state != "stopped":
                    self._end(); self.state = "stopped"; self.t_off = time.time()
                    self.log(f"CPU load stopped for good: SoC {t:.0f} C on its 1 s average")
                elif self.state == "on" and t >= CPU_PAUSE_C:
                    self._send(signal.SIGSTOP); self.state = "paused"; self.pause_t = time.time()
                elif self.state == "paused" and t <= CPU_RESUME_C:
                    self._send(signal.SIGCONT); self.state = "on"; self.paused += time.time() - self.pause_t
            time.sleep(CPU_GUARD_S)

    def _end(self):
        if self.state == "paused":
            self.paused += time.time() - self.pause_t
        self._send(signal.SIGCONT); self._send(signal.SIGKILL)
        for p in self.procs:
            try:
                p.wait(timeout=2)
            except Exception:
                pass

    def stop(self):
        if self.running:
            self.running = False; self.t_off = self.t_off or time.time()
            if self.state != "stopped":
                self._end(); self.state = "done"

    def loaded(self):
        ran = ((self.t_off or time.time()) - self.t_on) if self.t_on else 0
        return ran, (100 * (ran - self.paused) / ran if ran > 0 else 0)

    def verdict(self):
        ran, load = self.loaded()
        if not self.procs or ran <= 0:
            return "FAIL: the CPU load did not run"
        if self.state == "stopped":
            return (f"FAIL: SoC {CPU_ABORT_C} C on its 1 s average, load stopped for good after "
                    f"{(self.t_off - self.t_on) / 60:.0f} min: check the fan and the heatsink")
        if load < CPU_MIN_PCT:
            return (f"FAIL: loaded {load:.0f} % of {ran / 60:.0f} min (needs {CPU_MIN_PCT:.0f} %): "
                    f"the SoC kept reaching {CPU_PAUSE_C} C, check the fan and the heatsink")
        return f"PASS: loaded {load:.0f} % of {ran / 60:.0f} min, SoC peak {'?' if self.peak is None else f'{self.peak:.0f}'} C"

    def summary(self):
        f = lambda t: "?" if t is None else f"{t:.0f}"
        ran, load = self.loaded()
        return (f"{len(self.procs)} cores at nice 19, SoC {f(self.start_c)} to {f(self.peak)} C "
                f"(1 s average; single reads to {f(self.raw_peak)} C), "
                f"loaded {load:.0f} % of {ran / 60:.0f} min (held {CPU_RESUME_C}-{CPU_PAUSE_C} C)"
                + (f", load stopped at {CPU_ABORT_C} C" if self.state == "stopped" else ""))


RING_DEV, RING_LEVEL, RING_STEP_S, RING_PIXELS = "/dev/spidev3.0", 120, 5.0, 32
RING_COLOURS = [("red", (255, 0, 0)), ("orange", (255, 80, 0)), ("yellow", (255, 200, 0)),
                ("green", (0, 255, 0)), ("cyan", (0, 255, 255)), ("blue", (0, 0, 255)),
                ("purple", (160, 0, 255))]


class RingCycle:
    """The head ring through seven colours at lampOS's brightest, for the whole run."""

    def __init__(self, log=print):
        self.log, self.fd, self.running, self.why = log, None, False, None
        self.frames = self.errors = self.shown = 0; self.t_on = self.t_off = None

    @staticmethod
    def frame(rgb):
        """lampOS's frame: 10 low bytes, 32 GRB pixels MSB first (1 = 0xFC, 0 = 0xC0), 250 low."""
        bits = lambda v: bytes(0xFC if v & (0x80 >> i) else 0xC0 for i in range(8))
        r, g, b = (round(c * RING_LEVEL / 255) for c in rgb)
        return bytes(10) + (bits(g) + bits(r) + bits(b)) * RING_PIXELS + bytes(250)

    @staticmethod
    def holder():
        """Who else has the ring's device open: lampOS's waking face or its voice (factory-run.sh, free_ring)."""
        import glob
        who = set()
        for link in glob.glob("/proc/[0-9]*/fd/*"):
            pid = link.split("/")[2]
            try:
                if pid != str(os.getpid()) and os.readlink(link) == RING_DEV:
                    who.add(open(f"/proc/{pid}/comm").read().strip())
            except OSError:
                pass
        return ", ".join(sorted(who)) or "another writer"

    def start(self):
        import fcntl, struct
        try:
            fd = os.open(RING_DEV, os.O_RDWR)
        except OSError as e:
            self.why = f"not lit: {RING_DEV}: {e.strerror}"; return
        try:
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)     # lampOS's ring writers take it too
        except OSError:
            os.close(fd); self.why = f"not lit: {self.holder()} holds the ring"; return
        try:
            fcntl.ioctl(fd, 0x40016b01, struct.pack("B", 0))          # SPI_IOC_WR_MODE: mode 0
            fcntl.ioctl(fd, 0x40016b03, struct.pack("B", 8))          # SPI_IOC_WR_BITS_PER_WORD
            fcntl.ioctl(fd, 0x40046b04, struct.pack("I", 6_400_000))  # SPI_IOC_WR_MAX_SPEED_HZ
        except OSError as e:
            os.close(fd); self.why = f"not lit: SPI setup: {e.strerror}"; return
        self.fd, self.running, self.t_on = fd, True, time.time()
        self.log(f"ring: {len(RING_COLOURS)} colours, {RING_STEP_S:g} s each, at {RING_LEVEL}/255")
        threading.Thread(target=self._loop, daemon=True).start()

    def _show(self, rgb):
        try:
            os.write(self.fd, self.frame(rgb)); self.frames += 1
        except OSError:
            self.errors += 1

    def _loop(self):
        while self.running:
            name, rgb = RING_COLOURS[self.shown % len(RING_COLOURS)]
            end = time.time() + RING_STEP_S
            while self.running and time.time() < end:
                self._show(rgb); time.sleep(0.5)                 # written again twice a second
            self.shown += 1

    def stop(self):
        if self.fd is None:
            return
        self.running = False
        time.sleep(0.6)                                          # the loop's last write done
        self._show((0, 0, 0))
        os.close(self.fd); self.fd = None; self.t_off = time.time()

    def summary(self):
        if self.why:
            return self.why
        mins = ((self.t_off or time.time()) - self.t_on) / 60
        return (f"{len(RING_COLOURS)} colours, {RING_STEP_S:g} s each, at {RING_LEVEL}/255 for {mins:.0f} min: "
                f"{self.shown} colours shown, {self.frames} frames, {self.errors} write errors; off at the end")


if len(sys.argv) > 2 and sys.argv[1] == "--ring-only":
    ring = RingCycle(); ring.start(); atexit.register(ring.stop)
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(0))
    end = time.time() + float(sys.argv[2])
    while ring.running and time.time() < end:
        time.sleep(5)
    ring.stop(); record(RING=ring.summary()); sys.exit(0)


if len(sys.argv) > 2 and sys.argv[1] == "--cpu-only":
    soak = CpuSoak(); soak.start(); atexit.register(soak.stop)
    end = time.time() + float(sys.argv[2])
    while time.time() < end:
        time.sleep(5); print(f"SoC {soc_temp()} C, state {soak.state}", flush=True)
    soak.stop(); v = soak.verdict(); record(CPU=soak.summary(), CPU_RESULT=v)   # the same verdict as in a run
    sys.exit(3 if v.startswith("FAIL") else 0)


ENV_FILE = os.environ.get("ENV_FILE") or lamp_names()["ENV_FILE"]
env = open(ENV_FILE).read() if os.path.exists(ENV_FILE) else ""


def arg(name):
    m = re.search(r"--%s ([0-9,]+)" % name, env)
    return [int(x) for x in m.group(1).split(",")] if m else None


home, folded, stand = arg("home"), arg("folded-arm"), arg("stand")
if not (home and folded and stand and len(home) == 3 and len(folded) == 2 and len(stand) == 5):
    record(**{"": "FAIL no --home, --folded-arm and --stand in " + ENV_FILE})
    sys.exit(2)
# per servo id: goal folded, goal standing
FOLD = {1: home[2], 2: folded[0], 3: folded[1], 4: home[1], 5: home[0]}
STAND = {1: stand[2], 2: stand[3], 3: stand[4], 4: stand[1], 5: stand[0]}
BODY_V2 = os.environ.get("BODY_V2", "no") == "yes"


def v2_stand(name, default):
    """A body v2 stand: SHOULDER,ELBOW,PITCH offsets from this lamp's rest."""
    sh, el, pi = (int(x) for x in os.environ.get(name, default).split(","))
    return {1: FOLD[1], 2: FOLD[2] + sh, 3: FOLD[3] + el, 4: FOLD[4], 5: FOLD[5] + pi}


V2_STANDS = [v2_stand("BODY_V2_LOWER", "431,1,-994"), v2_stand("BODY_V2_HIGH", "701,342,-810")] if BODY_V2 else []
if any(not 0 <= g <= 4095 for p in V2_STANDS for g in p.values()) or (ALL and any(FOLD[s] + a[i] > 4095 for a in ALL_ARM for i, s in enumerate((2, 3)))):
    record(**{"": f"FAIL body v2 stand outside 0-4095: {V2_STANDS}"})
    sys.exit(2)

fd = os.open(PORT, os.O_RDWR | os.O_NOCTTY)
t = termios.tcgetattr(fd)
t[0] = 0; t[1] = 0; t[2] = termios.CS8 | termios.CREAD | termios.CLOCAL; t[3] = 0
t[4] = t[5] = termios.B1000000
termios.tcsetattr(fd, termios.TCSANOW, t)


def tx(sid, ins, params):
    p = [0xFF, 0xFF, sid, len(params) + 2, ins] + params
    p.append((~sum(p[2:])) & 0xFF)
    termios.tcflush(fd, termios.TCIOFLUSH)
    os.write(fd, bytes(p))


def rx(sid, n):
    b = b""; end = time.time() + 0.05
    while len(b) < 6 + n and time.time() < end:
        if select.select([fd], [], [], 0.01)[0]:
            b += os.read(fd, 64)
    k = b.find(b"\xff\xff")
    if k < 0 or len(b) < k + 6 + n:
        return None
    f = b[k:k + 6 + n]
    # only this servo's own, complete, checksummed reply
    if f[2] != sid or f[3] != n + 2 or ((~sum(f[2:-1])) & 0xFF) != f[-1]:
        return None
    return f[5:5 + n]


def write(sid, addr, data):
    tx(sid, 3, [addr] + data); rx(sid, 0)


def read(sid, addr, n):
    for _ in range(3):
        tx(sid, 2, [addr, n]); d = rx(sid, n)
        if d is not None:
            return d
    return None


def state(sid):
    d = read(sid, 56, 6)  # position, speed, load
    v = read(sid, 62, 2)  # volt, temp: on its own, the 8-byte read gave garbage temps mid-move
    if d is None or v is None or v[1] > 100 or not 50 <= v[0] <= 160:
        return None
    return d[0] | d[1] << 8, (d[4] | d[5] << 8) & 0x3FF, v[0] / 10, v[1]


trace = open(CSV, "a", buffering=1 << 16) if CSV else None
if trace:
    trace.write("t,kind,phase,cycle,servo,goal,pos,speed,load,volt,temp,current\n")
T0, phase, cyc, goals_now = time.time(), ["start"], [0], {}


def row(kind, sid, *v):
    """One line of the benchmark log: g goal, s read, t clean temperature, q torque. Nothing without SERVO_STRESS_CSV."""
    if trace:
        trace.write(f"{time.time() - T0:.3f},{kind},{phase[0]},{cyc[0]},{sid},{goals_now.get(sid, '')}," + ",".join(str(x) for x in v) + "\n")


def signed(v, bit):
    return -(v & (bit - 1)) if v & bit else v


def full_state(sid):
    """state() with the speed and the current as well, logged."""
    d = read(sid, 56, 6); v = read(sid, 62, 2); c = read(sid, 69, 2)
    if d is None or v is None or v[1] > 100 or not 50 <= v[0] <= 160:
        return None
    pos, load = d[0] | d[1] << 8, d[4] | d[5] << 8
    row("s", sid, pos, signed(d[2] | d[3] << 8, 0x8000), signed(load, 0x400), v[0] / 10, v[1],
        "" if c is None else signed(c[0] | c[1] << 8, 0x8000))
    return pos, load & 0x3FF, v[0] / 10, v[1]


def torque(sid, on):
    torque_on[sid] = bool(on); write(sid, 40, [on]); row("q", sid, "", "", on, "", "", "")
    for _ in range(2 if on else 0):   # a write that got lost must not look like a servo that lost its power (limp)
        q = read(sid, 40, 1)
        if q is None or q[0]:
            break
        write(sid, 40, [on])


def goal(sid, pos, speed=SPEED, accel=ACCEL):
    write(sid, 41, [accel]); write(sid, 42, [pos & 0xFF, pos >> 8, 0, 0, speed & 0xFF, speed >> 8])
    goals_now[sid] = pos; row("g", sid, "", speed, "", "", "", "")


log = open(LOG, "a")


def say(s):
    line = time.strftime("%H:%M:%S ") + s
    log.write(line + "\n"); log.flush()
    try:
        print(line, flush=True)
    except (OSError, ValueError):  # the terminal gone (a dropped ssh): the log has it, the arm still folds
        pass


peak_load = {i: 0 for i in range(1, 6)}; peak_temp = {i: 0 for i in range(1, 6)}
vmin = [99.0]; over = {i: 0.0 for i in range(1, 6)}; last_pos = {}; prev_pos = {}
# The supply's last read and its lowest since the last cycle line, for a
# trace of it through the run (kyle-aus 7 Dec, the first HAT v2 lamp's report).
vnow, vwin = [None], [99.0]
CUT_VOLT, CUT_REST = 8.0, 11.0; supply, torque_on, cut_at, lows = {}, {}, [0.0], {}
events = {"missed reads": 0, "s over load": 0, "goals missed": 0, "position jumps": 0, "power cuts": 0}
last_read = {i: time.time() for i in range(1, 6)}; last_temp = dict(last_read)
fatal = [None]; logged = [0]
folding = [False]   # fold_and_release has begun: what stopped the run is often still so while the arm comes down, and ends nothing more
# systemctl stop, Ctrl-C or a dropped ssh: fold the arm and torque off on the
# way out, not left standing (review #12331 A5: only SIGTERM was caught).
# systemd sends SIGTERM twice when the unit's own script is gone first.
for _sig in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
    signal.signal(_sig, lambda n, _f: fatal.__setitem__(0, fatal[0] or (None if folding[0] else f"stopped ({signal.Signals(n).name})")))


def note(text):
    if logged[0] < 20:  # the first ones in the log, all of them in the counts
        say(text); logged[0] += 1


def limp(sid):
    """Torque off that nobody switched off: a servo that lost its 12 V starts again so. Read twice."""
    return bool(torque_on.get(sid)) and all(q is not None and q[0] == 0 for q in (read(sid, 40, 1), read(sid, 40, 1)))


def others_ok(sid):
    """Another servo has its 12 V right now. All of them low together is the supply, which only gets recorded."""
    return any(q is not None and q[2] > CUT_REST for q in (state(i) for i in FOLD if i != sid))


def low_again(sid):
    """After a read under CUT_VOLT: low or silent twice more at once, or back with its torque gone, and another one has its
    12 V now. A servo is changed for this, and one was once changed for a single false read (lamp-2871, 3 Dec)."""
    again = [state(sid) for _ in range(2)]
    return (all(q is None or q[2] < CUT_VOLT for q in again) or limp(sid)) and others_ok(sid)


def power_cut(sid, how):
    """A servo without its 12 V while the others have it: its wire or plug, not the supply. It comes back limp, so the
    arm can drop (lamp-a024, 24 Dec: 3 and 5 fell to 5 V together, three times, with the arm raised; 1, 2 and 4 kept
    12.1 V). It ends the benchmark and fails a factory run: "count as fail, need replace, since they not stable"
    (kyle-aus, 28 Dec). While a factory run's arm comes down it is only counted: whoever has power still folds."""
    if time.time() - cut_at[0] > 2.0:
        events["power cuts"] += 1; note(f"servo {sid}: power lost, {how}, at {last_pos}: its wire or plug")
    cut_at[0] = time.time()
    if not fatal[0] and (FULL or ALL or not folding[0]):
        fatal[0] = f"servo {sid}: power lost, {how}: " + ("its wire or plug" if FULL or ALL else "change the servo and its cable, then test again")


# How hard this lamp normally pushes, in % of all a servo has (kyle-aus, 28 Dec: the arm gets "just enough force to move lamp
# body"). From the cycles' own moves, so it takes no time: the highest 0.1 s average of the load, in a whole cycle ("move": what it
# needs at most to move itself) and in the rise from the fold ("up": what a lamp at home can compare its own rises with), and the
# average while it stands. The middle one of all cycles is recorded, so one push by a hand does not count. On lamp-4b27 (28 Dec)
# the middle of 160 to 450 moves was the same within 0.2 points from one 25 min block to the next.
push = {k: {i: [] for i in range(1, 6)} for k in ("move", "up", "stand")}
pwin, ptop = {i: collections.deque() for i in range(1, 6)}, {k: {i: 0.0 for i in range(1, 6)} for k in ("move", "up")}
psum = {i: [0.0, 0] for i in range(1, 6)}


def push_from(kind):
    ptop[kind].update({i: 0.0 for i in range(1, 6)})
    if kind == "up":
        for w in pwin.values():
            w.clear()


def push_keep(kind):
    for i, v in ptop[kind].items():
        push[kind][i].append(v)


def push_middle(kind):
    return "/".join(str(round(sorted(v)[len(v) // 2] / 10)) if v else "-" for v in (push[kind][i] for i in range(1, 6)))


felt = {}
mark, hot_run = {}, {}   # FAST: where a servo last got on, its last temperatures


def sample(sid, dt):
    """One read of sid into the peaks and counts; its position, or None."""
    s = full_state(sid) if trace else state(sid); now = time.time()
    if s is None:
        events["missed reads"] += 1
        if (FULL or ALL) and now - last_read[sid] > 0.5 and any(now - at < 1.5 for i, (_, at) in supply.items() if i != sid):   # a silent read takes 0.2 s
            power_cut(sid, "silent for half a second while the others answer")
        if now - last_read[sid] >= READ_LOST and not fatal[0]:
            fatal[0] = f"servo {sid}: no read for {READ_LOST:g} s"
        return None
    gap = now - last_read[sid]; last_read[sid] = now; pos, load, volt, _ = s
    peak_load[sid] = max(peak_load[sid], load); vmin[0] = min(vmin[0], volt)
    w = pwin[sid]; w.append((now, load)); psum[sid][0] += load; psum[sid][1] += 1
    while now - w[0][0] > 0.1:
        w.popleft()
    if len(w) >= 3:
        top = sum(v for _, v in w) / len(w)
        for k in ptop:
            ptop[k][sid] = max(ptop[k][sid], top)
    vnow[0] = volt; vwin[0] = min(vwin[0], volt)
    supply[sid] = (volt, now)
    if volt < CUT_VOLT and any(v > CUT_REST and now - at < 0.2 for v, at in supply.values()):
        lows[sid] = lows.get(sid, 0) + 1
        if low_again(sid) or lows[sid] > 1 and others_ok(sid):   # once and never again is a false read, twice in a run is a loose wire
            power_cut(sid, f"{volt} V while another has {max(v for v, _ in supply.values())} V")
        else:
            note(f"servo {sid}: one read of {volt} V, not low again on its own")
    elif gap > 0.15 and limp(sid):
        power_cut(sid, f"it came back limp after {gap:.1f} s")
    if FAST:
        if sid not in mark or abs(pos - mark[sid][0]) > 40:
            mark[sid] = (pos, now)
        hot_run.setdefault(sid, collections.deque(maxlen=201)).append(s[3])
    stuck = not FAST or now - mark[sid][1] > 0.3
    if ALL and ALL_SPEED <= 200 and not folding[0]:   # feeling its way through a place nobody has seen: a light touch ends it, before anything goes fast
        felt[sid] = felt.get(sid, 0.0) + min(dt, 0.1) if load > (450 if sid in (2, 3) else 350) else 0.0
        if felt[sid] >= 0.2 and not fatal[0]:
            fatal[0] = f"servo {sid}: something is in its way at {pos}, load {load}"
    over[sid] = over[sid] + dt if load > LOAD_MAX and stuck else 0.0
    if over[sid] >= (STUCK_SECS if FAST else LOAD_SECS):
        events["s over load"] += 1; over[sid] = 0.0
        note(f"servo {sid}: load {load} for {LOAD_SECS:g} s")
        if (sid in FULL or ALL) and not fatal[0]:   # a wide swing may meet a hand, a cable or the desk's things
            fatal[0] = f"servo {sid}: load {load} for {LOAD_SECS:g} s on a full-range swing at {pos}"
    p, pt = prev_pos.get(sid, (None, 0.0))
    if p is not None and now - pt < 0.5 and abs(pos - p) > 400 + (ALL_SPEED * (now - pt) if FAST else 0):
        events["position jumps"] += 1
        note(f"servo {sid}: position jumped {p} to {pos} in {now - pt:.2f} s (load {load})")
    prev_pos[sid] = (pos, now); last_pos[sid] = pos
    return pos


def watch(goals, timeout):
    """Wait for goals: True when reached, False when not in time (counted) or on a stop."""
    end = time.time() + timeout; last = time.time()
    while not fatal[0]:
        now = time.time(); dt = now - last; last = now; done = True
        for sid, g in goals.items():
            pos = sample(sid, dt)
            if pos is None or abs(pos - g) > NEAR[sid]:
                done = False
        if trace:   # the benchmark logs the ones that hold still as well
            for sid in FOLD:
                if sid not in goals:
                    sample(sid, dt)
        if done:
            return True
        if now > end:
            events["goals missed"] += 1
            note("goal not reached: " + ", ".join(
                f"servo {sid} at {last_pos.get(sid)} for {g}" for sid, g in goals.items()
                if abs(last_pos.get(sid, -999) - g) > NEAR[sid]))
            return False
    return False


def hold(goals, secs):
    end = time.time() + secs; last = time.time()
    while time.time() < end and not fatal[0]:
        now = time.time(); dt = now - last; last = now
        for sid in goals:
            sample(sid, dt)


def temp_clean(sid):
    v = read(sid, 62, 2)
    return v[1] if v is not None and v[1] <= 100 else None


def rest_check():
    """Folded on its stops: torque off 1.5 s, temperatures read clean, torque on."""
    for sid in range(1, 6):
        torque(sid, 0)
    time.sleep(1.5)
    for sid in range(1, 6):
        t = temp_clean(sid)
        if t is not None and t >= TEMP_MAX:
            # confirm: the median of four clean reads, 0.2 s apart
            reads = [t]
            for _ in range(3):
                time.sleep(0.2); r = temp_clean(sid)
                if r is not None:
                    reads.append(r)
            t = sorted(reads)[len(reads) // 2]
            if t < TEMP_MAX:
                note(f"servo {sid}: one read {reads[0]} C, median {t} C of {reads}")
        if t is None:
            continue
        last_temp[sid] = time.time(); peak_temp[sid] = max(peak_temp[sid], t); row("t", sid, "", "", "", "", t, "")
        if t >= TEMP_MAX and not fatal[0]:
            fatal[0] = f"servo {sid}: {t} C at rest"
    for sid in FOLD:
        goal(sid, FOLD[sid])
    for sid in range(1, 6):
        torque(sid, 1)
    stale = [sid for sid in range(1, 6) if time.time() - last_temp[sid] >= REST_LOST]
    if stale and not fatal[0]:
        fatal[0] = f"no clean temperature for {REST_LOST / 60:g} min from servo {stale[0]}"


def still(speed=300):
    """Every servo that answers holds where it is now, so nothing goes on pressing."""
    for sid in FOLD:
        q = state(sid)
        if q:
            goal(sid, q[0], speed)


def fold_after_cut():
    """The arm down after a servo lost its 12 V. Nothing moves until all five have power, and all stop where they are when
    one loses it again: on lamp-a024, 24 Dec 21:27, the elbow was deaf for 5.7 s, missed its goal, and the shoulder folded
    alone and laid the head on the desk. False when it is not down: whoever has power holds, so the arm stays as it is."""
    for _ in range(6):
        still(); good, end = 0, time.time() + 20.0
        while good < 10 and time.time() < end:
            good = good + 1 if all(q is not None and q[2] > CUT_REST for q in [state(sid) for sid in FOLD]) else 0
            time.sleep(0.05)
        if good < 10:
            say("no power for 20 s at " + ", ".join(f"servo {sid}" for sid in FOLD if (state(sid) or (0, 0, 0))[2] <= CUT_REST)); return False
        still(); time.sleep(0.3)      # the limp ones hold again, where they are
        way = {sid: abs((state(sid) or (FOLD[sid],))[0] - FOLD[sid]) for sid in FOLD}; far = max(max(way.values()), 1)
        for sid in FOLD:              # all arrive together, so the shoulder is never down before the elbow
            goal(sid, FOLD[sid], max(60, int(200 * way[sid] / far)))
        gone, end = {}, time.time() + 25.0
        while time.time() < end:
            home = True
            for sid in FOLD:
                q = state(sid)
                if q is None:
                    gone.setdefault(sid, time.time()); home = False
                elif q[2] < CUT_VOLT:
                    gone[sid] = 0.0
                else:
                    gone.pop(sid, None); home = home and abs(q[0] - FOLD[sid]) <= NEAR[sid]
            if any(time.time() - at > 0.12 for at in gone.values()):
                still(); say(f"power lost again on the way down: {sorted(gone)}; all stand still"); break
            if home:
                return True
    return False


def fold_and_release(reason):
    """Down, slowly, and let go. Only what is new on the way ends that: a servo that loses its 12 V (the benchmark: then as after
    any cut) or strains for LOAD_SECS on something under the arm. A light touch, or a load that takes 0.3 s to fall after the turn
    back, used to end it at the first read, with the arm still coming down and nobody reading its load (25 Dec, lamp-a024's traces
    in a simulator). An arm that does not get down stands still."""
    folding[0] = True
    say(f"STOP: {reason}; folding slowly")
    if time.time() - cut_at[0] < 5.0 or any(state(sid) is None and state(sid) is None for sid in FOLD):
        if fold_after_cut():
            for sid in range(1, 6):
                torque(sid, 0)
            say("folded; torque off on all five")
            return
        if FULL or ALL:      # the benchmark: nothing lets go of the arm after it, so whoever has power holds it up
            still(); say("NOT folded: all stand still, torque left on so the arm does not drop")
            return
        # A factory run lets all five go right after this, and the arm would come down all at once: those that answer fold, slowly.
    if ARM_STILL:      # the head may be all the way down in its nod: up first, or it meets the lower arm on the way down
        up, end = V2_STANDS[1][5], time.time() + 4.0; goal(5, up, SPEED)
        while time.time() < end and (state(5) or (9999,))[0] > up + NEAR[5]:
            time.sleep(0.02)
    for sid in FOLD:
        goal(sid, FOLD[sid], 300)
    fatal[0], why = None, fatal[0]  # let watch run while the arm folds
    # A servo that no longer answers (a loose lead) must not end this wait at its first read, with the arm still up: factory-run.sh
    # lets all five go right after. Its goal is sent as well, and it has as long as the others, 5 s at least (994 counts at 300 a
    # second is the longest way).
    lost = [sid for sid in FOLD if state(sid) is None]
    began = time.time(); last_read.update({sid: began for sid in FOLD})
    folded = watch({sid: g for sid, g in FOLD.items() if sid not in lost}, 15.0) and len(lost) < len(FOLD); fatal[0] = why
    if not folded and (FULL or ALL) and cut_at[0] > began:
        folded = fold_after_cut()
    if lost:
        say(f"no answer from servo {', '.join(map(str, lost))}: told to fold, not seen to")
        time.sleep(max(0.0, began + 5.0 - time.time()))
    if not folded:
        still(); say("NOT folded: all stand still, torque left on so the arm does not drop")
        return
    for sid in range(1, 6):
        torque(sid, 0)
    say("folded; torque off on all five")


def pct(d):
    return "/".join(str(round(d[i] / 10)) for i in range(1, 6))


for sid in range(1, 6):
    # five tries: servo 1 on a flexing base cable misses some reads (lamp-5188)
    if all(state(sid) is None for _ in range(5)):
        record(**{"": f"FAIL servo {sid} did not answer"}); sys.exit(2)
say(f"start: {MINUTES} min; fold {FOLD}; " + (f"body v2: lower stand {V2_STANDS[0]}, high stand {V2_STANDS[1]}" if BODY_V2 else f"stand {STAND}"))
# Every stand is checked against this lamp's own servo limits (registers 9-12, as servo-calibrate.py wrote them) before anything
# moves: past a limit the servo would only stop there and strain. The v2 stands are offsets measured on one lamp, and a head not
# moved all the way up in the calibration has too short a range for them. lamp.env's own stand can be another arm's: a v1 arm in a
# lamp that had a v2 one never gets to it, and would press its head servo against its end for the whole run (the hardware lead, 30
# Dec, as body v2 became the default: "ensure it wont harm any issue to servo of body v1").
out = []
for sid in range(1, 6):
    d = read(sid, 9, 4) or read(sid, 9, 4)
    if d is None:
        record(**{"": f"FAIL servo {sid}: limits not read, the stands not checked"}); sys.exit(2)
    lo, hi = d[0] | d[1] << 8, d[2] | d[3] << 8
    side = {1: YAW_SWING, 4: ROLL_SWING}.get(sid, 0)
    asked = [FOLD[sid]] + [g for p in V2_STANDS or [STAND] for g in (p[sid] - side, p[sid] + side)]
    if min(asked) < lo or max(asked) > hi:
        out.append(f"servo {sid} asked {min(asked)}-{max(asked)}, its limits {lo}-{hi}")
if out:
    record(**{"": f"FAIL {'body v2 stands' if BODY_V2 else 'the stand in lamp.env'} outside this lamp's limits: " + "; ".join(out)}); sys.exit(2)
if BODY_V2:
    record(BODY=f"v2: rest -> lower {V2_STANDS[0][2]}/{V2_STANDS[0][3]}/{V2_STANDS[0][5]} -> high {V2_STANDS[1][2]}/{V2_STANDS[1][3]}/{V2_STANDS[1][5]} (shoulder/elbow/pitch)")
SPAN = {}
for sid in FULL:
    d = read(sid, 9, 4)
    lo, hi = (d[0] | d[1] << 8, d[2] | d[3] << 8) if d else (0, 4095)
    if d is None or (lo, hi) == (0, 4095) or hi - lo < 600:
        record(**{"": f"FAIL servo {sid}: no calibrated limits ({lo}-{hi}), its full range is not known"}); sys.exit(2)
    SPAN[sid] = (lo + FULL_INSET, hi - FULL_INSET)
    if SHARE < 1:
        lo, hi = SPAN[sid]; half = (hi - lo) * SHARE / 2; mid = min(max((V2_STANDS[1] if BODY_V2 else FOLD)[sid], lo + half), hi - half)
        SPAN[sid] = (round(mid - half), round(mid + half))
if FULL and SHARE < 1:
    record(SHARE=f"{SHARE:g} of the whole range")
if FULL:
    say("full range: " + ", ".join(f"servo {sid} {lo}-{hi} ({(hi - lo) * 360 / 4096:.0f} degrees)" for sid, (lo, hi) in SPAN.items())
        + (f"; at the lower stand servo 5 to {FOLD[5] - LOW_NOD} at most" if 5 in SPAN else ""))
    record(FULL=" ".join(f"{sid}:{lo}-{hi}" for sid, (lo, hi) in SPAN.items()))
# Temperatures at the start, read clean (torque off) only when the arm already
# rests folded, so nothing drops; a lamp already warm (lamp-a786 started at
# 48-53 C) shows here.
start_temp = {sid: None for sid in range(1, 6)}
now_pos = {sid: (state(sid) or (None,))[0] for sid in (2, 3)}
if all(p is not None and abs(p - FOLD[sid]) <= 60 for sid, p in now_pos.items()):
    for sid in range(1, 6):
        write(sid, 40, [0])
    time.sleep(1.5)
    for sid in range(1, 6):
        v = read(sid, 62, 2); start_temp[sid] = v[1] if v and v[1] <= 100 else None
        if start_temp[sid] is not None:
            row("t", sid, "", "", "", "", start_temp[sid], "")
# Each goal set to where the joint stands before torque comes on (review #12331
# A5): a goal left from an earlier run would snap the arm there at full speed.
for sid in range(1, 6):
    p = (state(sid) or (None,))[0]
    if p is None:
        record(**{"": f"FAIL servo {sid}: position not read, torque not turned on"}); sys.exit(2)
    goal(sid, p)
for sid in range(1, 6):
    torque(sid, 1)
finished = [False]


def early_exit():
    """An error or a stop the loop did not see: fold and let go before the script dies."""
    if finished[0]:
        return
    try:
        why = fatal[0] or "the script stopped early (an error: see the log)"
        fold_and_release(why)
        record(**{"": f"FAIL {why}"})
    except Exception as e:  # the port itself may be gone
        say(f"could not fold on the way out: {e}")


atexit.register(early_exit)  # registered before the soak's stop, so that one runs first
try:
    os.setpriority(os.PRIO_PROCESS, 0, -10)  # the servo loop ahead of the CPU load
except OSError:
    pass
soak = CpuSoak(say)
if CPU_ON:
    soak.start(); atexit.register(soak.stop)
ring = RingCycle(say)
if RING_ON:
    ring.start(); atexit.register(ring.stop)


def swing(at):
    """Base yaw +-YAW_SWING, then wrist roll +-ROLL_SWING, back to where they stood; with
    SERVO_STRESS_FULL those servos, and the head's nod, over their whole range."""
    def to(sid, g):
        if fatal[0]:
            return
        goal(sid, g)
        if not watch({sid: g}, MOVE_TIMEOUT) and sid in FULL and not fatal[0]:
            fatal[0] = f"servo {sid}: stopped at {last_pos.get(sid)} on its way to {g} on a full-range swing"

    lo, hi = SPAN.get(1, (at[1] - YAW_SWING, at[1] + YAW_SWING))
    for y in (hi, lo, at[1]):
        to(1, y)
    # wrist roll turns too (kyle-aus, 3 Dec): folded and standing share its goal,
    # so without this swing servo 4 only ever held still
    lo, hi = SPAN.get(4, (at[4] - ROLL_SWING, at[4] + ROLL_SWING))
    for r in (hi, lo, at[4]):
        to(4, r)
    if 5 in SPAN:
        lo, hi = SPAN[5]
        if at[3] - FOLD[3] < 300:   # the lower stand: the head would meet the lower arm
            hi = min(hi, FOLD[5] - LOW_NOD)
        for p in (hi, lo, at[5]):
            to(5, p)


ramp = [s for s in (600, 1200, 2000) if s < ALL_SPEED] + [ALL_SPEED] if FAST else [ALL_SPEED]
# SERVO_STRESS_RAMP=1000:15,1400:20,...: speed:acceleration steps of one's own, SERVO_STRESS_RAMP_SECS each (kyle-aus, 28 Dec: "increase speed slowly
# from mid speed to max speed, i will hold and watch")
STEPS = [tuple(int(v) for v in x.split(":")) for x in os.environ.get("SERVO_STRESS_RAMP", "").split(",") if x] if FAST else []
if STEPS:
    ramp[:] = [s for s, _ in STEPS]; RAMP_SECS = float(os.environ.get("SERVO_STRESS_RAMP_SECS", "20"))
ACC_AT = dict(STEPS)
ramp_was = [ramp[0]]


def all_at_once(secs):
    """All five at the same time: yaw, roll and nod each turn round as they arrive; the shoulder and
    elbow go up and down together, one step of ALL_ARM when both are there."""
    span = {1: SPAN[1], 4: SPAN[4], 5: SPAN[5] if ARM_STILL else (SPAN[5][0], min(SPAN[5][1], FOLD[5] - LOW_NOD))}
    span = {sid: ends for sid, ends in span.items() if sid not in ALL_STILL}
    to, since, was = {}, {}, {}
    step, there = [0], {}
    stepped = time.time()

    def lift():
        step[0] = (step[0] + 1) % len(ALL_ARM); there.clear()
        for sid, up in zip((2, 3), ALL_ARM[step[0]]):
            to[sid] = FOLD[sid] + up; goal(sid, to[sid], ramp[0], ACC_AT.get(ramp[0], ALL_ACCEL)); since[sid] = time.time(); was[sid] = (None, 0.0)

    def turn(sid):
        lo, hi = span[sid]; to[sid] = lo if to.get(sid) == hi else hi
        goal(sid, to[sid], ramp[0], ACC_AT.get(ramp[0], ALL_ACCEL)); since[sid] = time.time(); was[sid] = (None, 0.0)
    if ARM_STILL and 5 in span:    # up first: the way down is long, and the arm is at the high stand already
        to[5] = span[5][1]
    if cyc[0] % 2 and 1 in span:   # every other round the base starts to the other side, so the arm is up on both
        to[1] = span[1][1]
    for sid in span:
        turn(sid)
    lift()
    end = time.time() + secs; last = time.time()
    while not fatal[0] and time.time() < end:
        now = time.time(); dt = now - last; last = now
        if len(ramp) > 1 and now - stepped > RAMP_SECS:
            stepped = now
            if vwin[0] < RAMP_VOLT:
                note(f"supply {vwin[0]} V at speed {ramp[0]}: it stays at {ramp_was[0]}"); ramp[:] = [ramp_was[0]]
            else:
                ramp_was[0] = ramp.pop(0); say(f"supply {vwin[0]} V at speed {ramp_was[0]}; now {ramp[0]}")
            vwin[0] = 99.0
        if any(len(q) > 100 and sorted(q)[len(q) // 2] >= TEMP_MAX for q in hot_run.values()):
            say("hot on the move: " + ", ".join(f"servo {i} {sorted(q)[len(q) // 2]} C" for i, q in sorted(hot_run.items())) + "; folding for a clean read")
            hot_run.clear(); return
        for sid in ALL_STILL:
            sample(sid, dt)
        for sid in (*span, 2, 3):
            pos = sample(sid, dt)
            if pos is not None and (was[sid][0] is None or abs(pos - was[sid][0]) > 6):
                was[sid] = (pos, time.time())
            # there, or as near as the arm's weight lets it: at rest for 0.3 s inside NEAR (the shoulder and elbow sag)
            if pos is not None and (abs(pos - to[sid]) <= 20 or (abs(pos - to[sid]) <= NEAR[sid] and time.time() - was[sid][1] > 0.3)):
                if sid in span:
                    turn(sid)
                else:
                    there.setdefault(sid, time.time())
                    if len(there) == 2 and time.time() - max(there.values()) >= (ALL_TALL_HOLD if step[0] in ALL_TOP else 0.0):
                        lift()
            elif time.time() - since[sid] > max(MOVE_TIMEOUT, 2400 / ramp[0] + 5) and not fatal[0]:
                fatal[0] = f"servo {sid}: stopped at {last_pos.get(sid)} on its way to {to[sid]} with all five moving"


def stand_up(pose, first=True):
    """To this pose, all joints at once, and still for HOLD s; its push is kept when it came from the fold (first)."""
    push_from("up")
    for sid in FOLD:
        goal(sid, pose[sid])
    there = watch(pose, MOVE_TIMEOUT)
    if there and first:
        push_keep("up")
    hold(pose, HOLD / 4)   # it settles
    psum.update({i: [0.0, 0] for i in range(1, 6)})
    hold(pose, HOLD * 3 / 4)
    if there and first and not fatal[0]:
        for i, (total, n) in psum.items():
            if n:
                push["stand"][i].append(total / n)


t0 = time.time(); cycles = 0
for sid in FOLD:
    goal(sid, FOLD[sid], 300)
folded = watch(FOLD, 15.0)
if folded:
    # a first rise to 30 %, as the factory stand does
    rise = V2_STANDS[0] if BODY_V2 else STAND
    part = {sid: FOLD[sid] + int(0.3 * (rise[sid] - FOLD[sid])) for sid in FOLD}
    for sid, g in part.items():
        goal(sid, g)
    watch(part, MOVE_TIMEOUT); hold(part, 2)
    for sid in FOLD:
        goal(sid, FOLD[sid])
    folded = watch(FOLD, MOVE_TIMEOUT)
MOVE_MIN = min(MINUTES, V2_MOVE_MIN) if BODY_V2 and not ALL else MINUTES
if ALL:
    say(f"all five at once: speed {ALL_SPEED} counts a second, acceleration {ALL_ACCEL}")
    record(ALL=f"all five at once, speed {ALL_SPEED}, acceleration {ALL_ACCEL}" + (", the arm still at the high stand" if ARM_STILL else "" if len(ALL_ARM) > 2 else ", no higher than the high stand") + (", straight up on the way" if len(ALL_TOP) > 1 else "") + (f", servo {', '.join(map(str, sorted(ALL_STILL)))} held still" if ALL_STILL else ""))
while not fatal[0] and time.time() - t0 < MOVE_MIN * 60:
    push_from("move")
    if ALL:
        low = V2_STANDS[0]
        high = V2_STANDS[1]        # the head's whole nod is for the high stand only: it is there before the first nod, and the head is up again before it leaves
        for pose, name in ((low, "lower"), (high, "high"), (None, "all"), (high, "high"), (low, "lower")) if ARM_STILL else ((low, "lower"), (None, "all"), (low, "lower")):
            if fatal[0]:
                break
            phase[0] = name
            if pose is None:
                all_at_once(min(ALL_SECS, max(5.0, t0 + MOVE_MIN * 60 - time.time())))
            else:
                for sid in FOLD:
                    goal(sid, pose[sid])
                watch(pose, MOVE_TIMEOUT)
    elif BODY_V2:
        for pose in V2_STANDS:
            if fatal[0]:
                break
            phase[0] = "lower" if pose is V2_STANDS[0] else "high"
            stand_up(pose, first=pose is V2_STANDS[0])
            swing(pose)
    else:
        stand_up(STAND)
        swing(STAND)
    if fatal[0]:   # nothing more is sent: fold_and_release brings the arm down (24 Dec: the shoulder folded without its elbow)
        break
    phase[0] = "fold"
    for sid in FOLD:
        goal(sid, FOLD[sid])
    folded = watch(FOLD, MOVE_TIMEOUT)
    if folded:
        hold(FOLD, 1.0); rest_check()  # torque off only on the stops, so nothing drops
    elif not fatal[0] and any(time.time() - last_temp[sid] >= REST_LOST for sid in range(1, 6)):
        fatal[0] = f"arm not folded for {REST_LOST / 60:g} min: no clean temperature"
    cycles += 1; cyc[0] = cycles
    if folded and not fatal[0]:
        push_keep("move")
    if cycles % 5 == 0:  # about a minute
        say(f"cycle {cycles} at {int((time.time() - t0) / 60)} min: peak load {peak_load} "
            f"peak temp {peak_temp} min supply {vmin[0]} V; {events}; SoC {soc_temp()} C CPU {soak.state}; "
            f"supply now {vnow[0]} V, lowest since the last line {vwin[0]} V")
        vwin[0] = 99.0
held = 0.0; hold_peak = {i: 0 for i in range(1, 6)}
if BODY_V2 and folded and not fatal[0] and MINUTES > MOVE_MIN:
    lower = V2_STANDS[0]; end = t0 + MINUTES * 60
    say(f"hold: the lower stand {lower} until {MINUTES:g} min, the shoulder loaded")
    for sid in FOLD:
        goal(sid, lower[sid])
    phase[0] = "hold"
    watch(lower, MOVE_TIMEOUT); h0 = time.time(); last_say = h0
    while not fatal[0] and time.time() < end:
        check = time.time() + min(HOLD_CHECK, end - time.time())
        if FULL:
            swing(lower)   # 2 and 3 hold the stand, the others go on over their range
        hold(lower, max(0.0, check - time.time()))
        hot = []
        for sid in range(1, 6):
            reads = [r for r in (temp_clean(sid) for _ in range(5)) if r is not None]
            if reads:
                hold_peak[sid] = max(hold_peak[sid], min(reads)); row("t", sid, "", "", "", "", min(reads), "")
                if min(reads) >= TEMP_MAX:
                    hot.append(f"servo {sid} {min(reads)} C")
        if hot and not fatal[0]:
            # standing reads can be wrong: fold and read clean, as the cycle does
            note("standing " + ", ".join(hot) + ": folding for a clean read")
            for sid in FOLD:
                goal(sid, FOLD[sid])
            if watch(FOLD, MOVE_TIMEOUT):
                hold(FOLD, 1.0); rest_check()
            if not fatal[0]:
                for sid in FOLD:
                    goal(sid, lower[sid])
                watch(lower, MOVE_TIMEOUT)
        if time.time() - last_say >= 60:
            last_say = time.time()
            say(f"hold {int((time.time() - h0) / 60)} min: peak load {peak_load} standing temp (lowest of 5) "
                f"{hold_peak} min supply {vmin[0]} V; {events}; SoC {soc_temp()} C CPU {soak.state}")
    held = time.time() - h0; phase[0] = "fold"
    if not fatal[0]:
        for sid in FOLD:
            goal(sid, FOLD[sid])
        folded = watch(FOLD, MOVE_TIMEOUT)
    if folded and not fatal[0]:
        hold(FOLD, 1.0); rest_check()  # the shoulder's heat after the hold, read clean
elif BODY_V2 and MINUTES > MOVE_MIN and not fatal[0]:
    # a hold left out is never a pass
    fatal[0] = "the lower stand hold did not start: the arm was not folded after the cycling"
soak.stop()
never = [sid for sid in range(1, 6) if not peak_temp[sid]]
if never and not fatal[0]:
    fatal[0] = f"servo {never[0]}: no clean temperature read in the whole run"
finished[0] = True  # from here this ending folds and records itself
phase[0] = "end"
reason = fatal[0]
if reason or not folded:
    fold_and_release(reason or "end with the arm not folded")
else:
    for sid in range(1, 6):
        torque(sid, 0)
mins = int((time.time() - t0) / 60)
st = "/".join(str(start_temp[i]) for i in range(1, 6))
summary = (f"{cycles} cycles in {mins} min" + (f" ({MOVE_MIN:g} min cycling, then the lower stand held "
           f"{held / 60:.0f} min, standing temp C {'/'.join(str(hold_peak[i]) for i in range(1, 6))})" if held else "")
           + f"; peak load % {pct(peak_load)}; "
           f"temp C {st} to {'/'.join(str(peak_temp[i]) for i in range(1, 6))}; min supply {vmin[0]} V; "
           + ", ".join(f"{v} {k}" for k, v in events.items()))
say(f"RESULT: {'FAIL ' + reason if reason else 'PASS'}; {summary}")
record(**{"": f"{'FAIL ' + reason if reason else 'PASS'}; {summary} (asked {MINUTES:g} min)"})
if not ALL and len(push["move"][2]) >= 5 and not reason:   # fewer say nothing, and a lamp that failed is not how one normally pushes
    record(PUSH_MOVE=push_middle("move"), PUSH_UP=push_middle("up"), PUSH_STAND=push_middle("stand"), PUSH_CYCLES=len(push["move"][2]))
record(CPU=soak.summary() if CPU_ON else "off (SERVO_STRESS_CPU=0)")
cpu = soak.verdict() if CPU_ON else "NOT RUN (SERVO_STRESS_CPU=0)"
record(CPU_RESULT=cpu)
ring.stop()
if trace:
    trace.close()
record(RING=ring.summary() if RING_ON else "off (SERVO_STRESS_RING=0)")
sys.exit(1 if reason else 3 if cpu.startswith("FAIL") else 0)
