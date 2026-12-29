#!/usr/bin/env python3
# Host test for arm-zero.sh: the whole script against five stand-in servos on a pseudo terminal, with stand-ins for systemctl, journalctl, fuser
# and sleep. No lamp, no servo. An owner runs it alone, so what matters most is what it must NOT do: write to a servo when the arm lies otherwise
# than it asks for, touch any other servo, or leave the lamp's body program stopped.
#
#   python3 arm-zero-test.py
import concurrent.futures, os, pty, random, select, signal, subprocess, sys, tempfile, threading, time, tty

HERE = os.path.dirname(os.path.abspath(__file__))
# A lamp as its factory calibration left it: the raw count of each servo folded, and its stored zero.
ZERO = {1: -661, 2: -1740, 3: 1488, 4: -1765, 5: -383}; READS = {1: 2025, 2: 2067, 3: 2047, 4: 2027, 5: 2004}
POSES = 'BODY_POSES="--home 2004,2027,2025 --folded-arm 2067,2047 --stand 1010,2027,2025,2498,2048 --pitch-window 1740,2030 --torque on --body v2"\n'
put = lambda v: 0x800 | -v if v < 0 else v
got = lambda v: -(v & 0x7FF) if v & 0x800 else v


class Bus(threading.Thread):
    def __init__(self, reads, zero=None, fault=""):
        super().__init__(daemon=True)
        self.zero = dict(zero or ZERO); self.raw = {i: (reads[i] + self.zero[i]) % 4096 for i in reads}; self.fault = fault
        self.torque = {i: 1 for i in reads}; self.lock = {i: 1 for i in reads}; self.writes = []; self.rnd = random.Random(7); self.t0 = time.time()
        self.master, slave = pty.openpty(); tty.setraw(slave); self.port = os.ttyname(slave); self.slave = slave; self.on = True

    def value(self, i, a):
        if a == 40: return self.torque[i]
        if a == 55: return self.lock[i]
        if a == 31: return put(self.zero[i])
        if a == 56:
            wave = int((time.time() - self.t0) * 40) if self.fault == "hand" and i == 2 else 0
            return (self.raw[i] - self.zero[i] + wave) % 4096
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
                if i not in self.raw or (self.fault == "silent" and i == 4):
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


def go(reads=READS, zero=None, fault="", answer="yes", poses=POSES, names="pai", body="active", journal="", files=(), interrupt=0):
    """One run of the script. What it said, its exit code, the bus after it, and what it asked of systemctl."""
    bus = Bus({**READS, **reads}, zero, fault); bus.start()
    with tempfile.TemporaryDirectory() as d:
        etc = d + ("/etc/pai/body" if names == "pai" else "/etc/lampOS/body"); os.makedirs(etc); os.makedirs(d + "/var/lib/lampos-update"); os.makedirs(d + "/var/lib/lamp-test"); os.makedirs(d + "/bin")
        open(etc + "/lamp.env", "w").write(poses); open(d + "/var/lib/lamp-test/factory.env", "w").write("LAMP_ID=0000\nRESULT_UNSET=PASS\n")
        open(d + "/var/lib/lampos-update/state.json", "w").write('{"installed": {"sequence": 28786}}')
        for f in files: open(d + f, "w").write("{}")
        if answer is not None: open(d + "/tty", "w").write(answer + "\n")
        stub = {"systemctl": f'echo "$@" >> {d}/calls\n[ "$1" = is-active ] || exit 0\ncase $2 in *-body) echo {body} ;; *) echo inactive; exit 3 ;; esac',
                "journalctl": f'case "$*" in *list-boots*) date "+ 0 abc x %F %T Z" ;; *) printf "%s\\n" "{journal}" ;; esac', "fuser": "exit 1", "sleep": "exit 0"}
        for n, text in stub.items():
            open(f"{d}/bin/{n}", "w").write("#!/bin/bash\n" + text + "\n"); os.chmod(f"{d}/bin/{n}", 0o755)
        # as its owner runs it: the script itself on the standard input
        r = subprocess.Popen(["bash"], stdin=open(HERE + "/arm-zero.sh"), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, universal_newlines=True, start_new_session=True,
                             env={"PATH": d + "/bin:" + os.environ["PATH"], "LAMP_ROOT": d, "ARM_ZERO_PORT": bus.port, "ARM_ZERO_TTY": d + "/tty", "ARM_ZERO_WAIT": "30"})
        if interrupt:
            time.sleep(interrupt); os.killpg(r.pid, signal.SIGINT)      # Ctrl-C goes to all of it
        out = r.communicate(timeout=120)[0]
        calls = open(d + "/calls").read() if os.path.exists(d + "/calls") else ""
        record = open(d + "/var/lib/lamp-test/factory.env").read(); log = d + "/var/lib/lamp-test/arm-zero.log"; log = open(log).read() if os.path.exists(log) else ""
    bus.on = False; bus.join(); os.close(bus.master); os.close(bus.slave)
    return dict(out=out, code=r.returncode, bus=bus, calls=calls, record=record, log=log, eeprom=[w for w in bus.writes if w[1] in (31, 55)])


bad = []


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
    "the body still waits": dict(reads={2: 1057}, journal="pai-body: found shoulder 2067 elbow 2047 head pitch 2004: x: it holds its arm and waits for a hand to bring it back"),
    "the body fails": dict(reads={2: 1057}, body="failed", journal="pai-body failed: no answer"),
}
with concurrent.futures.ThreadPoolExecutor(8) as ex:
    R = dict(zip(CASES, ex.map(lambda k: go(**k), CASES.values())))

r = R["shoulder a quarter turn off"]
check("lamp's shoulder, 1057 for 2067: its zero goes from -1740 to 1346 and it reads 2067", r["code"] == 0 and r["bus"].zero == {**ZERO, 2: 1346} and r["bus"].value(2, 56) == 2067 and "It reads 2067 again" in r["out"] and "DONE" in r["out"], r)
check("only the shoulder was written to, and it is locked again", {w[0] for w in r["eeprom"]} == {2} and [w[1] for w in r["eeprom"]] == [55, 31, 55] and r["bus"].lock[2] == 1, r)
check("the number before is kept twice", "zero -1740 to 1346" in r["log"] and 'SERVO_ZERO_SET="' in r["record"] and r["record"].startswith("LAMP_ID=0000\nRESULT_UNSET=PASS\n"), r)
check("the body was stopped first and started after", r["calls"].index("stop pai-body") < r["calls"].index("start --no-block pai-body"), r)
check("the line for support says what we need", "For support: build 28786, 1 starts in 48 hours, base 2099 (zero -661), shoulder 1057 for 2067 (zero -1740), elbow 2049 for 2047 (zero 1488), wrist 2027 (zero -1765), head 2007 for 2004 (zero -383), shoulder set to 1346" in r["out"], r)
r = R["elbow a quarter turn off"]; check("the elbow the same way", r["code"] == 0 and r["bus"].zero == {**ZERO, 3: 1488 - 1046} and r["bus"].value(3, 56) == 2047, r)
r = R["shoulder off to the other side"]; check("a quarter turn to the other side", r["code"] == 0 and r["bus"].value(2, 56) == 2067 and {i: z for i, z in r["bus"].zero.items() if i != 2} == {i: z for i, z in ZERO.items() if i != 2}, r)
r = R["bad line"]; check("a third of the answers lost or changed: still right", r["code"] == 0 and r["bus"].zero == {**ZERO, 2: 1346}, r)
r = R["old names"]; check("a lamp with the old names", r["code"] == 0 and r["bus"].zero == {**ZERO, 2: 1346} and "stop lamp-body" in r["calls"] and "start --no-block lamp-body" in r["calls"], r)
r = R["already right"]; check("an arm that reads right is left alone", r["code"] == 10 and r["eeprom"] == [] and "nothing to change" in r["out"] and "start --no-block pai-body" in r["calls"], r)
for k in ("arm raised 10 degrees", "arm raised 90 degrees, reads folded", "elbow not folded", "both off", "a third of a turn", "head not down", "a hand on the arm", "a servo silent", "a servo holds", "folded numbers changed by hand", "no folded numbers"):
    check(f"{k}: nothing changed, the body started again", untouched(R[k]), R[k])
for k in ("the owner says no", "no keyboard", "an update under way"):
    check(f"{k}: nothing changed, the body not even stopped", untouched(R[k], False) and "stop pai-body" not in R[k]["calls"] and R[k]["bus"].writes == [], R[k])
r = R["Ctrl-C while it looks"]; check("Ctrl-C while it looks: nothing written, the body started again", r["eeprom"] == [] and r["bus"].zero == ZERO and r["code"] != 0 and "start --no-block pai-body" in r["calls"] and r["out"].count("Stopped. You can run it again") == 1 and "Traceback" not in r["out"] and "DONE" not in r["out"], r)
r = R["the servo keeps its old number"]; check("a number that isn't taken: said so, the old one still there", r["code"] == 3 and r["bus"].zero == ZERO and "its old one" in r["out"] and "DONE" not in r["out"] and "start --no-block pai-body" in r["calls"], r)
r = R["the body still waits"]; check("the body still waits for a hand: not DONE", r["code"] == 4 and "DONE" not in r["out"] and "did not start (waits)" in r["out"], r)
r = R["the body fails"]; check("the body fails: not DONE", r["code"] == 4 and "DONE" not in r["out"] and "did not start (failed)" in r["out"], r)
cut = open(HERE + "/arm-zero.sh").read(); cut = cut[:cut.rindex('main "$@"')]
c = subprocess.run(["bash"], input=cut, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, universal_newlines=True)
check("a download cut before its last line runs nothing", c.stdout == "", dict(out=c.stdout, code=c.returncode, bus=Bus(READS), eeprom=[], calls=""))
if "-v" in sys.argv:
    print("\n--- what the owner sees ---\n" + R["shoulder a quarter turn off"]["out"]); print("--- and when the arm is not all the way down ---\n" + R["arm raised 10 degrees"]["out"])
print(f"\n{'all passed' if not bad else str(len(bad)) + ' FAILED: ' + '; '.join(bad)}"); sys.exit(bool(bad))
