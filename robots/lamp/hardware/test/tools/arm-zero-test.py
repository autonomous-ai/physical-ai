#!/usr/bin/env python3
# Host test for arm-zero.sh: the whole script against five stand-in servos on a pseudo terminal, with stand-ins for systemctl, journalctl, fuser
# and sleep. No lamp, no servo. An owner runs it alone, so what matters most is what it must NOT do: write to a servo when the arm lies otherwise
# than it asks for, touch any other servo, or leave the lamp's body program stopped. For calibrating, a stand-in hand moves the joints. The cases
# "for a program" run it with --json, as lampOS does for the app: they read its lines and write finish and cancel.
#
#   python3 arm-zero-test.py
import concurrent.futures, hashlib, json, os, pty, random, select, signal, socket, subprocess, sys, tempfile, threading, time, tty

HERE = os.path.dirname(os.path.abspath(__file__))
# A lamp as its factory calibration left it: the raw count of each servo folded, and its stored zero.
ZERO = {1: -661, 2: -1740, 3: 1488, 4: -1765, 5: -383}; READS = {1: 2025, 2: 2067, 3: 2047, 4: 2027, 5: 2004}
POSES = 'BODY_POSES="--home 2004,2027,2025 --folded-arm 2067,2047 --stand 1010,2027,2025,2498,2048 --pitch-window 1740,2030 --torque on --body v2"\n'
LIMITS = {1: (818, 3270), 2: (0, 4095), 3: (0, 4095), 4: (767, 3383), 5: (778, 2447)}
# How far a hand can turn each joint from where the folded lamp has it: the ends the factory stored, 20 counts wider than it found them.
ENDS = {**{i: (LIMITS[i][0] + 20 - READS[i], LIMITS[i][1] - 20 - READS[i]) for i in (1, 4, 5)}, 2: (0, 2225), 3: (0, 1300)}      # the elbow only until it is straight, as in the video
NAMES = {1: "base", 2: "shoulder", 3: "elbow", 4: "wrist", 5: "head"}
put = lambda v: 0x800 | -v if v < 0 else v
got = lambda v: -(v & 0x7FF) if v & 0x800 else v


class Bus(threading.Thread):
    def __init__(self, reads, zero=None, fault="", limits=LIMITS):
        super().__init__(daemon=True); self.limits = limits
        self.zero = dict(zero or ZERO); self.raw = {i: (reads[i] + self.zero[i]) % 4096 for i in reads}; self.fault = fault
        self.torque = {i: int(fault != "limp") for i in reads}; self.lock = {i: 1 for i in reads}; self.writes = []; self.rnd = random.Random(7); self.t0 = time.time()
        self.angle = {i: 0 for i in reads}; self.asked = threading.Event(); self.gone = threading.Event(); self.slip = 0
        self.master, slave = pty.openpty(); tty.setraw(slave); self.port = os.ttyname(slave); self.slave = slave; self.on = True

    def value(self, i, a):
        if a == 40: return self.torque[i]
        if a == 55: return self.lock[i]
        if a == 31: return put(self.zero[i])
        if a == 56:
            wave = int((time.time() - self.t0) * 40) if self.fault == "hand" and i == 2 else 0
            return int(self.raw[i] + self.angle[i] + (self.slip if i == 2 else 0) - self.zero[i] + wave) % 4096
        if a == 9: return self.limits[i][0]
        if a == 11:
            if i == 5: self.asked.set()                                       # the script is about to ask for the moves
            return self.limits[i][1]
        return 0

    def run(self):
        buf = b""
        while self.on:
            if not select.select([self.master], [], [], .05)[0]:
                continue
            try:
                buf += os.read(self.master, 256)
            except OSError:
                return
            while True:
                k = buf.find(b"\xff\xff")
                if k < 0 or len(buf) < k + 4 or len(buf) < k + 4 + buf[k + 3]:
                    break
                p = buf[k:k + 4 + buf[k + 3]]; buf = buf[k + len(p):]
                assert ~sum(p[2:-1]) & 0xFF == p[-1], "the script sent a packet with a wrong checksum"
                i, inst, par = p[2], p[4], list(p[5:-1])
                if i not in self.raw or (self.fault == "silent" and i == 4) or (self.fault == "locked" and inst == 3 and par[0] == 55):
                    continue
                if self.fault == "bad line" and self.rnd.random() < .3:      # a third of the answers lost, cut or changed on the way
                    os.write(self.master, bytes([[0xFF], [0xFF, 0xFF, i, 4, 0, 9, 9, 9], []][self.rnd.randrange(3)])); continue
                data = []
                if inst == 2:
                    v = self.value(i, par[0]); data = [v & 0xFF, v >> 8][:par[1]]
                elif inst == 3:
                    self.writes.append((i, par[0], par[1:]))
                    if par[0] == 40 and not (self.fault == "holds" and i == 2): self.torque[i] = par[1]
                    if par[0] == 55: self.lock[i] = par[1]
                    if par[0] == 31 and not self.lock[i] and self.fault != "keeps":
                        assert not self.torque[i], "the zero of a servo that still holds"; self.zero[i] = got(par[1] | par[2] << 8)
                a = [i, len(data) + 2, 0] + data
                os.write(self.master, bytes([0xFF, 0xFF] + a + [~sum(a) & 0xFF]))


def move(bus, i, to, speed=3500):
    """A hand turns joint i to this many counts from its folded place."""
    while abs(bus.angle[i] - to) > .5:
        step = min(speed * .004, abs(to - bus.angle[i])); bus.angle[i] += step if to > bus.angle[i] else -step; time.sleep(.004)


def let_go(bus):
    """Waits until the arm gives way."""
    end = time.time() + 60
    while any(bus.torque.values()) and time.time() < end: time.sleep(.01)


def video(bus, enter, joints=(3, 2, 1, 4, 5), start={}, end={}, before_enter=lambda b: None):
    """The moves of the video: every joint to both ends and back, then the arm folded, hands off, Enter."""
    if not bus.asked.wait(60): return
    time.sleep(.6)
    for i in joints:
        lo, hi = ENDS[i]; move(bus, i, hi - start.get(i, 0)); time.sleep(.15); move(bus, i, lo - start.get(i, 0)); time.sleep(.15); move(bus, i, end.get(i, 0) - (start.get(i, 0) if i in end else 0))
    before_enter(bus); time.sleep(.5); enter()


def ends(bus, enter, ways):
    """A slow hand that goes to each place in turn and rests there: [(joint, counts from the folded place), ...]. Then the arm folded, hands off, Enter."""
    if not bus.asked.wait(60): return
    time.sleep(.6)
    for i, to in ways: move(bus, i, to, 1800); time.sleep(.5)
    for i in NAMES: move(bus, i, 0)
    time.sleep(.5); enter()


def mouth(path, how, heard):
    """The lamp's say service: it takes one JSON line a connection, says it has begun, then how it ended."""
    door = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM); door.bind(path); door.listen(8)

    def one(c):
        try:
            line = json.loads(c.makefile().readline()); heard.append(line)
            if how == "speaks": c.sendall(b'{"begun":true}\n'); time.sleep(.25); c.sendall(b'{"outcome":"spoken"}\n')
            elif how == "refuses": c.sendall(b'{"outcome":"refused","why":"muted"}\n')
            else: time.sleep(40)                                              # takes it, and never answers
        except (OSError, ValueError): pass
        finally: c.close()

    def serve():
        while True:
            try: c = door.accept()[0]
            except OSError: return
            threading.Thread(target=one, args=(c,), daemon=True).start()
    threading.Thread(target=serve, daemon=True).start(); return door


def go(reads=READS, zero=None, fault="", answer="yes", poses=POSES, names="pai", body="active", journal="", files=(), interrupt=0, hand=None, seconds="60", say="", records=(), limits=LIMITS, app=False, term=0, hangup=0, mark="", remind=""):
    """One run of the script. What it said, its exit code, the bus after it, and what it asked of systemctl. app: it is run for a program (--json),
    and `enter` writes finish, or the word it is given; term: SIGTERM to all of it after so many seconds; hangup: the program is gone after so many,
    or once it has said finish; mark: a calibration by hand was cut short, and this is where the arm lay before it."""
    bus = Bus({**READS, **reads}, zero, fault, limits); bus.start(); when = {}
    with tempfile.TemporaryDirectory() as d:
        etc = d + ("/etc/pai/body" if names == "pai" else "/etc/lampOS/body"); os.makedirs(etc); os.makedirs(d + "/var/lib/lampos-update"); os.makedirs(d + "/var/lib/lamp-test"); os.makedirs(d + "/bin")
        open(etc + "/lamp.env", "w").write(poses); open(d + "/var/lib/lamp-test/factory.env", "w").write("LAMP_ID=0000\nRESULT_UNSET=PASS\n")
        open(d + "/var/lib/lampos-update/state.json", "w").write('{"installed": {"sequence": 28786}}')
        for f in files: open(d + f, "w").write("{}")
        if mark: os.makedirs(d + "/run", exist_ok=True); open(d + "/run/arm-zero.loose", "w").write(mark + "\n")
        keyboard = d + "/tty"
        if hand:                      # calibrating reads the keyboard while the joints move: a terminal of its own
            km, ks = pty.openpty(); keyboard = os.ttyname(ks); os.write(km, (answer + "\n").encode())
            def echo():               # what a terminal shows is read, or macOS lets nobody leave it
                try:
                    while os.read(km, 256): pass
                except OSError: pass
            threading.Thread(target=echo, daemon=True).start()
            def enter(word="finish"):
                try: os.write(r.stdin.fileno(), (word + "\n").encode()) if app else os.write(km, b"\n")
                except (OSError, ValueError): pass      # the script has ended already
            threading.Thread(target=hand, args=(bus, enter), daemon=True).start()
        elif answer is not None: open(keyboard, "w").write(answer + "\n")
        stub = {"systemctl": f'echo "$@" >> {d}/calls\n[ "$1" = is-active ] || exit 0\ncase $2 in *-body) echo {body} ;; *) echo inactive; exit 3 ;; esac',
                "journalctl": f'case "$*" in *list-boots*) date "+ 0 abc x %F %T Z" ;; *) printf "%s\\n" "{journal}" ;; esac', "fuser": "exit 1", "sleep": "exit 0"}
        for n, text in stub.items():
            open(f"{d}/bin/{n}", "w").write("#!/bin/bash\n" + text + "\n"); os.chmod(f"{d}/bin/{n}", 0o755)
        # as its owner runs it: the script itself on the standard input
        heard = []; door = None
        if say: os.makedirs(d + "/run/pai-say"); door = mouth(d + "/run/pai-say/say.sock", say, heard)
        os.makedirs(d + "/var/lib/lamp-test/prompts")
        for t in records: open(d + "/var/lib/lamp-test/prompts/say-%s.wav" % hashlib.sha1(t.encode()).hexdigest()[:12], "w").write(t)
        open(d + "/bin/aplay", "w").write(f'#!/bin/bash\nshift 3; for f; do cat "$f"; echo; done >> {d}/played\n'); os.chmod(d + "/bin/aplay", 0o755)
        bus.env = {"PATH": d + "/bin:" + os.environ["PATH"], "LAMP_ROOT": d, "ARM_ZERO_PORT": bus.port, "ARM_ZERO_TTY": d + "/none" if app else keyboard, "ARM_ZERO_WAIT": "30", "ARM_ZERO_MOVE_S": seconds, "ARM_ZERO_REMIND_S": remind}; bus.calls = d + "/calls"
        how = ["bash", HERE + "/arm-zero.sh"] + (["calibrate"] if hand else ["quick"] if app == "quick" else []) + ["--json"] if app else ["bash"] + (["-s", "calibrate"] if hand else [])
        r = subprocess.Popen(how, stdin=subprocess.PIPE if app else open(HERE + "/arm-zero.sh"), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, universal_newlines=True, start_new_session=True,
                             preexec_fn=lambda: signal.signal(signal.SIGINT, signal.SIG_DFL),      # a test started in the background ignores Ctrl-C
                             env=bus.env)
        if interrupt:
            time.sleep(interrupt); os.killpg(r.pid, signal.SIGINT)      # Ctrl-C goes to all of it
        if term:
            def terminate():
                if r.poll() is None: os.killpg(r.pid, signal.SIGTERM)
            threading.Timer(term, terminate).start()
        stuck = threading.Timer(120, r.kill); stuck.start(); out = ""
        if hangup:                                                         # both its ends closed: nobody reads it, and nobody says anything more
            bus.gone.wait(60) if hangup == "finish" else time.sleep(hangup); out = os.read(r.stdout.fileno(), 65536).decode(); r.stdin.close(); r.stdout.close()
        for line in () if hangup else r.stdout:                            # and where the hand had each joint when it was said
            out += line; when[line.strip()] = dict(bus.angle)
        r.wait(); stuck.cancel()
        if door: door.close()
        played = open(d + "/played").read().splitlines() if os.path.exists(d + "/played") else []
        calls = open(d + "/calls").read() if os.path.exists(d + "/calls") else ""
        record = open(d + "/var/lib/lamp-test/factory.env").read(); log = d + "/var/lib/lamp-test/arm-zero.log"; log = open(log).read() if os.path.exists(log) else ""
        kept = open(d + "/run/arm-zero.loose").read().strip() if os.path.exists(d + "/run/arm-zero.loose") else None
    bus.on = False; bus.join(); os.close(bus.master); os.close(bus.slave)
    if app: bus.said = [json.loads(line) for line in out.splitlines()]     # every line of it, or this fails
    return dict(when=when, heard=heard, played=played, out=out, code=r.returncode, bus=bus, calls=calls, record=record, log=log, mark=kept, eeprom=[w for w in bus.writes if w[1] in (31, 55)])


def loose(r):
    """Calibrating did not come to its end: nothing written, and the lamp's body stays off, as the arm may be in somebody's hands."""
    return r["eeprom"] == [] and r["bus"].zero == ZERO and "stop pai-body" in r["calls"] and "start --no-block" not in r["calls"] and "The arm stays loose and the lamp does not move it." in r["out"] and "SERVO_ZERO_SET" not in r["record"] and not any(r["bus"].torque.values())


bad = []


def second(bus, enter):
    """While the arm is loose in somebody's hands, a second phone starts the quick repair: it must not start the lamp's body under those hands."""
    if not bus.asked.wait(60): return
    time.sleep(1); move(bus, 3, 700)
    r = subprocess.run(["bash", HERE + "/arm-zero.sh", "--json"], env=bus.env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, universal_newlines=True)
    bus.second = (r.returncode, r.stdout, open(bus.calls).read()); move(bus, 3, 0); video(bus, enter)


def check(name, ok, r):
    print(("ok   " if ok else "FAIL ") + name)
    if not ok:
        bad.append(name); print("     " + r["out"].replace("\n", "\n     ")); print("    ", r["code"], r["bus"].zero, r["eeprom"], r["calls"].split("\n"))


def untouched(r, asked=True):
    """No stored number of any servo was written, and the body program runs again if it was stopped."""
    stops, starts = r["calls"].count("stop pai-body"), r["calls"].count("start --no-block pai-body")
    return r["eeprom"] == [] and r["bus"].zero == ZERO and r["code"] == 2 and "Nothing was changed" in r["out"] and (starts >= 1 if stops else not asked) and "SERVO_ZERO_SET" not in r["record"]


CASES = {
    "shoulder a quarter turn off": dict(reads={2: 1057, 3: 2049, 5: 2007, 1: 2099}),
    "elbow a quarter turn off": dict(reads={3: 1001}),
    "shoulder off to the other side": dict(reads={2: 3085}),
    "bad line": dict(reads={2: 1057}, fault="bad line"),
    "old names": dict(reads={2: 1057}, names="lamp"),
    "already right": dict(reads={2: 2080}),
    "arm raised 10 degrees": dict(reads={2: 1057 + 114}),
    "arm raised 90 degrees, reads folded": dict(reads={2: 2067, 3: 2047 + 300}),
    "elbow not folded": dict(reads={2: 1057, 3: 2400}),
    "both off": dict(reads={2: 1057, 3: 1023}),
    "a third of a turn": dict(reads={2: 2067 - 1365}),
    "head not down": dict(reads={2: 1057, 5: 1700}),
    "a hand on the arm": dict(reads={2: 1057}, fault="hand"),
    "a servo silent": dict(reads={2: 1057}, fault="silent"),
    "a servo holds": dict(reads={2: 1057}, fault="holds"),
    "the servo keeps its old number": dict(reads={2: 1057}, fault="keeps"),
    "the owner says no": dict(reads={2: 1057}, answer="no"),
    "no keyboard": dict(reads={2: 1057}, answer=None),
    "an update under way": dict(reads={2: 1057}, files=["/var/lib/lampos-update/journal.json"]),
    "folded numbers changed by hand": dict(reads={2: 1057}, poses=POSES.replace("--folded-arm 2067", "--folded-arm 1000")),
    "no folded numbers": dict(reads={2: 1057}, poses="# nothing\n"),
    "Ctrl-C while it looks": dict(reads={2: 1057}, interrupt=2.5),
    "a servo stays locked": dict(reads={2: 1057}, fault="locked"),
    "after one cut short, where it lay": dict(reads={2: 1057, 3: 2049}, mark="1060,2047"),
    "after one cut short, held up": dict(reads={}, mark="1043,2047"),
    "after one cut short, the mark says nothing": dict(reads={}, mark=" "),
    "by hand: shoulder a quarter turn off": dict(reads={2: 1057, 3: 2049, 5: 2007}, hand=video),
    "by hand: shoulder off to the other side": dict(reads={2: 3085}, answer="yes\ndown", hand=video),
    "by hand: shoulder off to the other side, motors off": dict(reads={2: 3085}, fault="limp", hand=video),
    "the arm stands": dict(reads={2: 2967, 3: 2747}),
    "by hand: the arm stands": dict(reads={2: 2967, 3: 2747}, answer="yes\nno", hand=video),
    "by hand: a servo silent": dict(reads={2: 1057}, fault="silent", hand=video),
    "by hand: it speaks": dict(reads={2: 1057}, hand=video, say="speaks"),
    "by hand: muted": dict(reads={2: 1057}, hand=video, say="refuses"),
    "by hand: the voice hangs": dict(reads={2: 1057}, hand=video, say="hangs"),
    "by hand: from recordings": dict(reads={2: 1057}, hand=video, records=["My arm is loose now.", "Hold my head all the time, and move every joint slowly to both ends, until I say that it is done.", "Done.", "I can move my arm again.", "Every joint is done."]),
    "one line, with a voice": dict(reads={2: 1057}, say="speaks"),
    "by hand: shoulder off by 600": dict(reads={2: 1467}, hand=video),
    "by hand: both arm joints off": dict(reads={2: 1057, 3: 3071}, answer="yes\ndown", hand=video),
    "by hand: base off by 500": dict(reads={1: 2525}, hand=video),
    "by hand: head off by a quarter turn": dict(reads={5: 980}, hand=video),
    "by hand: nothing off": dict(reads={}, hand=video),
    "by hand: base turned 74 at the start": dict(reads={1: 2099, 2: 1057}, hand=lambda b, e: video(b, e, start={1: 74}, end={1: 74})),
    "by hand: bad line": dict(reads={2: 1057}, fault="bad line", hand=video),
    "by hand: not folded at the start, nor at the end": dict(reads={2: 1057 + 300}, hand=lambda b, e: (video(b, e, start={2: 300}, end={2: 300}), time.sleep(5), move(b, 2, -300), e())),
    "by hand: folded at the end only": dict(reads={2: 1057 + 300}, hand=lambda b, e: video(b, e, start={2: 300}, end={2: 0})),
    "by hand: nothing off, folded a little less well both times": dict(reads={2: 2067 + 70}, hand=lambda b, e: video(b, e, start={2: 70}, end={2: 75})),
    "by hand: head never moved": dict(reads={2: 1057}, seconds="14", hand=lambda b, e: video(b, e, joints=(3, 2, 1, 4))),
    "by hand: Enter too early, then all": dict(reads={2: 1057}, hand=lambda b, e: (video(b, e, joints=(3, 2)), time.sleep(1), video(b, e, joints=(1, 4, 5)))),
    "by hand: arm not folded at the end": dict(reads={2: 1057}, hand=lambda b, e: (video(b, e, end={2: 400}), time.sleep(5), move(b, 2, 0), e())),
    "by hand: base left to the side": dict(reads={2: 1057}, hand=lambda b, e: (video(b, e, end={1: 700}), time.sleep(5), move(b, 1, 0), e())),
    "by hand: the shoulder slips": dict(reads={2: 1057}, hand=lambda b, e: (video(b, e, before_enter=lambda b: setattr(b, "slip", 164)), [(time.sleep(5), e()) for _ in range(4)])),
    "by hand: the shoulder's number jumps": dict(reads={2: 1057}, hand=lambda b, e: (b.asked.wait(60), time.sleep(1), setattr(b, "slip", 1024), video(b, e))),
    "by hand: base 100 short of its second end": dict(reads={2: 1057}, seconds="16", hand=lambda b, e: ends(b, e, [(3, 1250), (2, 2225), (1, ENDS[1][1]), (1, ENDS[1][0] + 100), (4, ENDS[4][1]), (4, ENDS[4][0]), (5, ENDS[5][1]), (5, ENDS[5][0])])),
    "by hand: base 40 short, and resting there": dict(reads={2: 1057}, hand=lambda b, e: (ends(b, lambda: 0, [(1, ENDS[1][1]), (1, ENDS[1][0] + 40)] + [(1, ENDS[1][0] + 40)] * 3), video(b, e, joints=(3, 2, 4, 5)))),
    "by hand: the arm only lifted": dict(reads={2: 1057}, seconds="16", hand=lambda b, e: ends(b, e, [(3, 1241), (2, 1064), (1, ENDS[1][1]), (1, ENDS[1][0]), (4, ENDS[4][1]), (4, ENDS[4][0]), (5, ENDS[5][1]), (5, ENDS[5][0])])),
    "by hand: slowly, one end after the other": dict(reads={2: 1057}, hand=lambda b, e: ends(b, e, [(2, 1064), (3, 1241), (1, ENDS[1][1]), (1, ENDS[1][0]), (2, 2225), (4, ENDS[4][1]), (4, ENDS[4][0]), (5, ENDS[5][1]), (5, ENDS[5][0])])),
    "by hand: the factory stopped short of the head's end": dict(reads={2: 1057}, limits={**LIMITS, 5: (LIMITS[5][0] + 270, LIMITS[5][1])}, hand=video),
    "by hand: a wrist that the factory turned further": dict(reads={2: 1057}, limits={**LIMITS, 4: (380, 3727)}, hand=video),
    "by hand: Ctrl-C": dict(reads={2: 1057}, interrupt=9, hand=video),
    "by hand: a hand still on it": dict(reads={2: 1057}, seconds="22", hand=lambda b, e: (video(b, e), [move(b, 2, k % 2 * 40, 60) for k in range(40)])),
    "for a program: the quick repair": dict(reads={2: 1057}, app=True),
    "for a program: quick, by its name": dict(reads={2: 1057}, app="quick"),
    "for a program: quick, already right": dict(app=True),
    "for a program: quick, the arm not down": dict(reads={2: 1057 + 114}, app=True),
    "for a program: quick, the arm stands": dict(reads={2: 2967, 3: 2747}, app=True),
    "for a program: by hand, the arm stands": dict(reads={2: 2967, 3: 2747}, app=True, hand=video),
    "for a program: an update under way": dict(reads={2: 1057}, app=True, files=["/var/lib/lampos-update/journal.json"]),
    "for a program: the servo keeps its old number": dict(reads={2: 1057}, fault="keeps", app=True),
    "for a program: the body fails": dict(reads={2: 1057}, body="failed", journal="pai-body failed: no answer", app=True),
    "for a program: by hand": dict(reads={2: 1057, 3: 2049, 5: 2007}, hand=video, app=True, say="speaks"),
    "for a program: by hand, nothing off": dict(hand=video, app=True),
    "for a program: finish too early": dict(reads={2: 1057}, app=True, hand=lambda b, e: (video(b, e, joints=(3, 2)), time.sleep(1), video(b, e, joints=(1, 4, 5)))),
    "for a program: not folded, then to the side, then right": dict(reads={2: 1057}, app=True, hand=lambda b, e: (video(b, e, end={2: 400}), time.sleep(5), move(b, 2, 0), move(b, 1, 700), e(), time.sleep(5), move(b, 1, 0), e())),
    "for a program: cancel": dict(reads={2: 1057}, app=True, hand=lambda b, e: (b.asked.wait(60), time.sleep(1), move(b, 3, 800), e("cancel"))),
    "for a program: cancel before it is loose": dict(reads={2: 1057}, app=True, hand=lambda b, e: (time.sleep(1), e("cancel"))),
    "for a program: taken before the word": dict(reads={2: 1057}, app=True, hand=lambda b, e: (let_go(b), move(b, 3, 400), e("cancel"))),
    "after one cut short, further down than it lay": dict(reads={}, mark="2167,2140"),
    "for a program: nobody says finish": dict(reads={2: 1057}, app=True, seconds="24", remind="2", hand=lambda b, e: video(b, lambda: 0)),
    "for a program: not folded, and nobody corrects it": dict(reads={2: 1057}, app=True, seconds="30", remind="2", hand=lambda b, e: video(b, e, end={2: 400})),
    "for a program: after one cut short, held up": dict(reads={}, app=True, mark="1043,2047"),
    "for a program: cancel while it looks": dict(reads={2: 1057}, app=True, hand=lambda b, e: (video(b, e), time.sleep(1), e("cancel"))),
    "for a program: SIGTERM": dict(reads={2: 1057}, app=True, term=9, hand=video),
    "for a program: it is gone": dict(reads={2: 1057}, app=True, hangup=6, seconds="12", hand=lambda b, e: video(b, lambda: 0)),
    "for a program: it is gone after finish": dict(reads={2: 1057}, app=True, hangup="finish", hand=lambda b, e: (video(b, e), time.sleep(.5), b.gone.set())),
    "for a program: a second one": dict(reads={2: 1057}, app=True, hand=second),
    "the body still waits": dict(reads={2: 1057}, journal="pai-body: found shoulder 2067 elbow 2047 head pitch 2004: x: it holds its arm and waits for a hand to bring it back"),
    "the body fails": dict(reads={2: 1057}, body="failed", journal="pai-body failed: no answer"),
}
with concurrent.futures.ThreadPoolExecutor(8) as ex:
    R = dict(zip(CASES, ex.map(lambda k: go(**k), CASES.values())))

again = lambda r: r["eeprom"] == [] and r["bus"].zero == ZERO and "start --no-block pai-body" in r["calls"]
r = R["shoulder a quarter turn off"]
check("lamp's shoulder, 1057 for 2067: its zero goes from -1740 to 1346 and it reads 2067", r["code"] == 0 and r["bus"].zero == {**ZERO, 2: 1346} and r["bus"].value(2, 56) == 2067 and "It reads 2067 again" in r["out"] and "DONE" in r["out"], r)
check("only the shoulder was written to, and it is locked again", {w[0] for w in r["eeprom"]} == {2} and [w[1] for w in r["eeprom"]] == [55, 31, 55] and r["bus"].lock[2] == 1, r)
check("the number before is kept twice", "zero -1740 to 1346" in r["log"] and 'SERVO_ZERO_SET="' in r["record"] and r["record"].startswith("LAMP_ID=0000\nRESULT_UNSET=PASS\n"), r)
check("the body was stopped first and started after", r["calls"].index("stop pai-body") < r["calls"].index("start --no-block pai-body"), r)
check("the line for support says what we need", "For support: build 28786, 1 starts in 48 hours, base 2099 (zero -661), shoulder 1057 for 2067 (zero -1740), elbow 2049 for 2047 (zero 1488), wrist 2027 (zero -1765), head 2007 for 2004 (zero -383), shoulder set to 1346" in r["out"], r)
r = R["elbow a quarter turn off"]; check("the elbow the same way", r["code"] == 0 and r["bus"].zero == {**ZERO, 3: 1488 - 1046} and r["bus"].value(3, 56) == 2047, r)
r = R["by hand: shoulder off to the other side"]; check("a quarter turn to the other side, by hand", r["code"] == 0 and r["bus"].value(2, 56) == 2067 and {i: z for i, z in r["bus"].zero.items() if i != 2} == {i: z for i, z in ZERO.items() if i != 2}, r)
r = R["by hand: shoulder off to the other side, motors off"]; check("the same with its motors off: nothing more is asked", r["code"] == 0 and r["bus"].value(2, 56) == 2067 and "By its numbers" not in r["out"], r)
stands = lambda r: again(r) and r["code"] == 2 and r["bus"].writes == [] and all(r["bus"].torque.values()) and r["mark"] is None and "the arm is standing. Restart the lamp" in r["out"]
for k in ("the arm stands", "by hand: the arm stands", "for a program: quick, the arm stands", "for a program: by hand, the arm stands"):
    check(f"{k} and holds itself: it keeps its power, and nothing is written", stands(R[k]) and "shoulder 2967 for 2067" in R[k]["out"], R[k])
for k in ("quick", "by hand"):
    r = R[f"for a program: {k}, the arm stands"]; check(f"for a program, {k}: a standing arm is refused, and is not loose", [e["event"] for e in r["bus"].said] == ["numbers", "refused"] and r["bus"].said[-1]["loose"] is False, r)
r = R["a servo stays locked"]; check("a servo that stays locked: no zero is written, as it would be gone with the power", r["code"] == 3 and not [w for w in r["eeprom"] if w[1] == 31] and "did not take its new number" in r["out"], r)
r = R["after one cut short, where it lay"]; check("after a calibration cut short: an arm that lies where it lay is folded", r["code"] == 0 and r["bus"].zero == {**ZERO, 2: 1346} and r["mark"] is None and "start --no-block pai-body" in r["calls"], r)
for k in ("held up", "the mark says nothing"):
    r = R["after one cut short, " + k]; check(f"after a calibration cut short, {k}: it reads folded, and still counts as loose", loose(r) and r["code"] == 2 and "is not all the way down" in r["out"] and r["mark"] is not None, r)
r = R["bad line"]; check("a third of the answers lost or changed: still right", r["code"] == 0 and r["bus"].zero == {**ZERO, 2: 1346}, r)
r = R["old names"]; check("a lamp with the old names", r["code"] == 0 and r["bus"].zero == {**ZERO, 2: 1346} and "stop lamp-body" in r["calls"] and "start --no-block lamp-body" in r["calls"], r)
r = R["already right"]; check("an arm that reads right is left alone", r["code"] == 10 and r["eeprom"] == [] and "nothing to change" in r["out"] and "start --no-block pai-body" in r["calls"], r)
for k in ("shoulder off to the other side", "by hand: a servo silent", "arm raised 10 degrees", "arm raised 90 degrees, reads folded", "elbow not folded", "both off", "a third of a turn", "head not down", "a hand on the arm", "a servo silent", "a servo holds", "folded numbers changed by hand", "no folded numbers"):
    check(f"{k}: nothing changed, the body started again", untouched(R[k]), R[k])
for k in ("the owner says no", "no keyboard", "an update under way"):
    check(f"{k}: nothing changed, the body not even stopped", untouched(R[k], False) and "stop pai-body" not in R[k]["calls"] and R[k]["bus"].writes == [], R[k])
r = R["Ctrl-C while it looks"]; check("Ctrl-C while it looks: nothing written, the body started again", r["eeprom"] == [] and r["bus"].zero == ZERO and r["code"] != 0 and "start --no-block pai-body" in r["calls"] and r["out"].count("Stopped. You can run it again") == 1 and "Traceback" not in r["out"] and "DONE" not in r["out"], r)
r = R["the servo keeps its old number"]; check("a number that isn't taken: said so, the old one still there", r["code"] == 3 and r["bus"].zero == ZERO and "its old one" in r["out"] and "DONE" not in r["out"] and "start --no-block pai-body" in r["calls"], r)
quarter = lambda r: r["code"] == 0 and r["bus"].zero == {**ZERO, 2: 1346} and r["bus"].value(2, 56) == 2067 and "The shoulder read" in r["out"] and "DONE" in r["out"]
r = R["by hand: shoulder a quarter turn off"]; check("calibrating by hand: only the shoulder's zero is set, to the same number as the first way", quarter(r) and {w[0] for w in r["eeprom"]} == {2} and "(arm-zero.sh calibrate)" in r["record"] and all(f"  {n}: done" in r["out"] for n in ("base", "shoulder", "elbow", "wrist", "head")), r)
r = R["by hand: it speaks"]; words = [h["text"] for h in r["heard"]]
check("by hand: the lamp says what to do, what is done and what is left, and the end", quarter(r) and words[0] == "My arm is loose now. Hold my head all the time, and move every joint slowly to both ends, until I say that it is done." and any("Still to move: " in w and "base" in w for w in words)
      and "Every joint is done. Turn my base and my head straight, and lay my arm all the way down. Then take your hands off, and press Enter." in words and words[-2:] == ["My arm reads right again. Keep your hands away, I start it now.", "Done. I can move my arm again."], {**r, "out": "\n".join(words)})
check("by hand: asked word for word, as the say service takes it", all(h["skill"] == "arm-calibrate" and h["exact"] is True and h["priority"] == 8 and 0 < h["expires_in_ms"] <= 3600000 and len(h["text"]) <= 900 and set(h) == {"skill", "text", "exact", "priority", "expires_in_ms"} for h in r["heard"]), r)
for k in ("muted", "the voice hangs"): check(f"by hand, {k}: silent, and all the same", quarter(R["by hand: " + k]), R["by hand: " + k])
r = R["by hand: from recordings"]; check("by hand: without a voice program it plays the recordings it has", quarter(r) and r["played"][:2] == ["My arm is loose now.", "Hold my head all the time, and move every joint slowly to both ends, until I say that it is done."] and r["played"][-2:] == ["Done.", "I can move my arm again."] and "Every joint is done." not in r["played"], {**r, "out": "\n".join(r["played"])})
r = R["one line, with a voice"]; check("the first way stays silent", r["code"] == 0 and r["heard"] == [], r)
r = R["by hand: shoulder off by 600"]; check("by hand: any angle", r["code"] == 0 and r["bus"].zero == {**ZERO, 2: ZERO[2] - 600 + 4096 if ZERO[2] - 600 < -2047 else ZERO[2] - 600} and r["bus"].value(2, 56) == 2067, r)
r = R["by hand: both arm joints off"]; check("by hand: both arm joints", r["code"] == 0 and (r["bus"].value(2, 56), r["bus"].value(3, 56)) == (2067, 2047) and {i: r["bus"].zero[i] for i in (1, 4, 5)} == {i: ZERO[i] for i in (1, 4, 5)}, r)
r = R["by hand: base off by 500"]; check("by hand: the base, found by its two ends", r["code"] == 0 and abs(r["bus"].value(1, 56) - 2025) <= 25 and {w[0] for w in r["eeprom"]} == {1}, r)
r = R["by hand: head off by a quarter turn"]; check("by hand: the head, found by its two ends", r["code"] == 0 and abs(r["bus"].value(5, 56) - 2004) <= 25 and {w[0] for w in r["eeprom"]} == {5}, r)
r = R["by hand: nothing off"]; check("by hand: a lamp that is right is left alone", r["code"] == 10 and r["eeprom"] == [] and "All five joints already read right" in r["out"] and "start --no-block pai-body" in r["calls"], r)
r = R["by hand: base turned 74 at the start"]; check("by hand: a base a little to the side is no fault", quarter(r) and {w[0] for w in r["eeprom"]} == {2}, r)
r = R["by hand: bad line"]; check("by hand: a third of the answers lost or changed", quarter(r) and {w[0] for w in r["eeprom"]} == {2}, r)
r = R["by hand: Enter too early, then all"]; check("by hand: Enter too early is said, and it goes on", quarter(r) and "not yet. Still to move, to both ends: base, wrist, head" in r["out"], r)
r = R["by hand: arm not folded at the end"]; check("by hand: the arm has to be folded again at the end", quarter(r) and "does not lie as it did at the start" in r["out"], r)
r = R["by hand: base left to the side"]; check("by hand: the base has to be straight at the end", quarter(r) and "The base is turned to the side" in r["out"], r)
r = R["by hand: not folded at the start, nor at the end"]; check("by hand: an arm that went lower than it lies is not folded, as at the start", quarter(r) and r["out"].count("the shoulder is not all the way down") == 1, r)
r = R["by hand: folded at the end only"]; check("by hand: how the arm lay at the start is no matter, once it is folded", quarter(r) and "all the way down. Lay it down" not in r["out"], r)
r = R["by hand: nothing off, folded a little less well both times"]; check("by hand: an arm folded a little less well the second time is not set to that", r["code"] == 10 and r["eeprom"] == [], r)
for k, why in (("head never moved", "the time is up"), ("the shoulder slips", "does not come back to its number"), ("the shoulder's number jumps", "jumped from"), ("a hand still on it", "the time is up")):
    r = R["by hand: " + k]; check(f"by hand, {k}: nothing changed, it says why, and the arm stays loose", loose(r) and r["code"] == 2 and "Nothing was changed" in r["out"] and why in r["out"], r)
r = R["by hand: slowly, one end after the other"]; w = r["when"]; at = lambda n, i: w.get("%s: done" % n, {}).get(i, 1e9)
check("by hand: 'done' is said at the end of the way: base, wrist and head at their second end, the shoulder laid over, the elbow straight", quarter(r) and all(abs(at(NAMES[i], i) - ENDS[i][0]) <= 60 for i in (1, 4, 5)) and at("shoulder", 2) >= 2150 and at("elbow", 3) >= 1200, {**r, "out": r["out"] + repr({n: w.get(n + ": done") for n in NAMES.values()})})
for k, n in (("base 100 short of its second end", "base"), ("the arm only lifted", "shoulder")):
    r = R["by hand: " + k]; check(f"by hand, {k}: the {n} is not done, and nothing is changed", loose(r) and f"{n}: done" not in r["out"] and r["out"].count(": done") == 4 and "the time is up" in r["out"], r)
r = R["by hand: base 40 short, and resting there"]; check("by hand: a hand that stops a little short of the end is done once it rests", quarter(r) and "base: done" in r["out"], r)
r = R["by hand: the factory stopped short of the head's end"]; check("by hand: a head that goes further than the factory took it is no fault", quarter(r) and {w[0] for w in r["eeprom"]} == {2}, r)
r = R["by hand: a wrist that the factory turned further"]; check("by hand: a wrist that the factory turned further is no fault", quarter(r) and {w[0] for w in r["eeprom"]} == {2}, r)
r = R["by hand: Ctrl-C"]; check("by hand, Ctrl-C with the arm in the hands: nothing written, and the arm stays loose", loose(r) and r["code"] == 130 and r["out"].count("Stopped. You can run it again") == 1, r)
# --- run by a program, as lampOS does it for the app (--json)
events = lambda r: [e["event"] for e in r["bus"].said]; last = lambda r: r["bus"].said[-1]
put_right = lambda r: r["code"] == 0 and r["bus"].zero == {**ZERO, 2: 1346} and r["bus"].value(2, 56) == 2067 and {w[0] for w in r["eeprom"]} == {2} and last(r) == {"event": "up"}
held = lambda r: r["eeprom"] == [] and r["bus"].zero == ZERO and "stop pai-body" in r["calls"] and "start --no-block" not in r["calls"] and "SERVO_ZERO_SET" not in r["record"] and not any(r["bus"].torque.values())
SET = {"event": "set", "joint": "shoulder", "was": 1057, "now": 2067}
for k in ("the quick repair", "quick, by its name"):
    r = R["for a program: " + k]; check(f"for a program, {k}: nothing asked, a line for each step", put_right(r) and events(r) == ["set", "numbers", "starting", "up"] and r["bus"].said[0] == SET and r["bus"].said[1]["text"].startswith("For support: build 28786, 1 starts in 48 hours, base "), r)
r = R["for a program: quick, already right"]; check("for a program: nothing to do is the last line, and the body runs again", r["code"] == 10 and events(r) == ["numbers", "nothing_to_do"] and again(r), r)
r = R["for a program: quick, the arm not down"]; check("for a program: a refusal says why, and that the arm is not loose", r["code"] == 2 and events(r) == ["numbers", "refused"] and "does not read as one that lies folded" in last(r)["why"] and last(r)["loose"] is False and again(r), r)
r = R["for a program: an update under way"]; check("for a program: an update under way, and no servo is touched", r["code"] == 2 and r["bus"].said == [{"event": "refused", "why": "The lamp is updating itself. Please try again in 15 minutes.", "loose": False}] and r["bus"].writes == [] and "stop pai-body" not in r["calls"], r)
r = R["for a program: the servo keeps its old number"]; check("for a program: a number that isn't taken", r["code"] == 3 and events(r) == ["numbers", "refused"] and last(r)["why"] == "The servo did not take its new number, and has its old one again." and last(r)["loose"] is False and "start --no-block pai-body" in r["calls"], r)
r = R["for a program: the body fails"]; check("for a program: set, but the arm did not start", r["code"] == 4 and events(r) == ["set", "numbers", "starting", "refused"] and last(r) == {"event": "refused", "why": "The number is set, but the arm did not start (failed).", "loose": False}, r)
r = R["for a program: by hand"]; dones = [e for e in r["bus"].said if e["event"] == "done"]; words = " ".join(h["text"] for h in r["heard"])
check("for a program: by hand, from loose to up", put_right(r) and r["bus"].said[0] == {"event": "loose"} and r["mark"] is None and [e for e in events(r) if e != "waiting"][1:] == ["done"] * 5 + ["all_done", "set", "numbers", "starting", "up"], r)
check("for a program: each joint once, with what is left", sorted(e["joint"] for e in dones) == sorted(NAMES.values()) and all(e["joint"] not in e["left"] for e in dones) and dones[-1]["left"] == [] and [len(e["left"]) for e in dones] == sorted((len(e["left"]) for e in dones), reverse=True), r)
check("for a program: the lamp speaks of Done in the app, not of Enter or the screen", "Then take your hands off, and tap Done in the app." in words and "Enter" not in words and "screen" not in words, {**r, "out": words})
r = R["for a program: by hand, nothing off"]; check("for a program: by hand, nothing off", r["code"] == 10 and events(r)[-3:] == ["all_done", "numbers", "nothing_to_do"] and again(r), r)
r = R["for a program: finish too early"]; check("for a program: finish too early names what is left, and it goes on", put_right(r) and {"event": "again", "why": "not_done", "left": ["base", "wrist", "head"]} in r["bus"].said, r)
r = R["for a program: not folded, then to the side, then right"]; w = [{k: v for k, v in e.items() if k != "event"} for e in r["bus"].said if e["event"] == "again"]
check("for a program: not folded and not straight are said, and it goes on", put_right(r) and w == [{"why": "not_folded", "joint": ["shoulder"]}, {"why": "not_straight", "joint": ["base"]}], r)
r = R["for a program: cancel before it is loose"]; check("for a program: cancelled before the arm was loose, it was in nobody's hands: the body starts again", r["code"] == 2 and events(r) == ["numbers", "refused"] and last(r)["loose"] is False and again(r) and r["mark"] is None, r)
r = R["for a program: taken before the word"]; check("for a program: an arm taken before the word stays loose, also when it is cancelled then", held(r) and r["code"] == 2 and last(r)["loose"] is True and r["mark"] == "1057,2047" and "loose" not in events(r), r)
r = R["after one cut short, further down than it lay"]; check("after a calibration cut short: an arm further down than it lay is folded, too", r["code"] == 10 and r["mark"] is None and "start --no-block pai-body" in r["calls"], r)
r = R["for a program: nobody says finish"]; check("for a program: what is left to do is said again, so nobody takes it for gone", held(r) and events(r).count("all_done") >= 3, r)
r = R["for a program: not folded, and nobody corrects it"]; w = [e for e in r["bus"].said if e["event"] == "again"]; check("for a program: what is wrong stands, and is said again", held(r) and len(w) >= 3 and all(e == {"event": "again", "why": "not_folded", "joint": ["shoulder"]} for e in w), r)
r = R["for a program: after one cut short, held up"]; check("for a program, after one cut short, held up: refused, loose, and the body stays off", held(r) and r["code"] == 2 and last(r)["loose"] is True and "not all the way down" in last(r)["why"], r)
for k, code in (("cancel", 2), ("cancel while it looks", 2), ("SIGTERM", 130)):
    r = R["for a program: " + k]; check(f"for a program, {k}: nothing written, the arm stays loose and the body off", held(r) and r["code"] == code and last(r) == {"event": "refused", "why": "cancelled.", "loose": True}, r)
r = R["for a program: it is gone"]; check("for a program: it is gone with the arm in the hands: no finish, no cancel, and the body stays off when the time is up", held(r) and r["code"] == 2, r)
r = R["for a program: it is gone after finish"]; check("for a program: it is gone after finish: the number is set and the body runs again", r["code"] == 0 and r["bus"].zero == {**ZERO, 2: 1346} and "start --no-block pai-body" in r["calls"], r)
r = R["for a program: a second one"]; two = getattr(r["bus"], "second", (None, "{}", "start"))
check("for a program: a second one is refused, and does not start the body under the hands of the first", two[0] == 2 and json.loads(two[1]) == {"event": "refused", "why": "A calibration is already under way.", "loose": True} and "start" not in two[2] and put_right(r), {**r, "out": r["out"] + repr(two)})
r = R["the body still waits"]; check("the body still waits for a hand: not DONE", r["code"] == 4 and "DONE" not in r["out"] and "did not start (waits)" in r["out"], r)
r = R["the body fails"]; check("the body fails: not DONE", r["code"] == 4 and "DONE" not in r["out"] and "did not start (failed)" in r["out"], r)
cut = open(HERE + "/arm-zero.sh").read(); cut = cut[:cut.rindex('main "$@"')]
c = subprocess.run(["bash"], input=cut, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, universal_newlines=True)
check("a download cut before its last line runs nothing", c.stdout == "", dict(out=c.stdout, code=c.returncode, bus=Bus(READS), eeprom=[], calls=""))
if "-v" in sys.argv:
    print("\n--- a program reads ---\n" + R["for a program: by hand"]["out"]); print("\n--- what the owner sees ---\n" + R["shoulder a quarter turn off"]["out"]); print("--- calibrating by hand ---\n" + R["by hand: shoulder a quarter turn off"]["out"])
print(f"\n{'all passed' if not bad else str(len(bad)) + ' FAILED: ' + '; '.join(bad)}"); sys.exit(bool(bad))
