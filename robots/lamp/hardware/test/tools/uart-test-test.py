#!/usr/bin/env python3
# Host test for bench/uart-test.sh, the UART step of a lamp pro: a lamp of its own on a pseudo terminal, a real tmux session and a real tio, no lamp, no
# adapter, no network. Needs tmux and tio.      python3 uart-test-test.py
import os, pty, re, select, shutil, subprocess, sys, tempfile, threading, time, tty

HERE = os.path.dirname(os.path.abspath(__file__)); TEST = os.path.join(HERE, "../bench/uart-test.sh")
os.environ["PATH"] = "/opt/homebrew/bin:" + os.environ["PATH"]
if not (shutil.which("tmux") and shutil.which("tio")): sys.exit("needs tmux and tio")
ok = True
W = tempfile.mkdtemp(); os.makedirs(W + "/bin")
open(W + "/bin/sha256sum", "w").write("#!/bin/sh\nexec shasum -a 256\n"); os.chmod(W + "/bin/sha256sum", 0o755)


class Lamp(threading.Thread):
    """The other end of the cable: a login line, a password, and a shell that is this computer's bash."""
    def __init__(self, name="lamp-aa01", password="orangepi", drop=0, silent=False, logged_in=False):
        super().__init__(daemon=True); self.m, self.s = pty.openpty(); tty.setraw(self.s); self.dev = os.ttyname(self.s); os.close(self.s)     # only tio has it open, as an adapter
        self.name_, self.password, self.drop, self.silent, self.state = name, password, drop, silent, "shell" if logged_in else "login"; self.n = 0; self.alive = True
        self.logged_out = 0

    def say(self, text):
        if self.silent: return
        out = b""
        for c in text.encode():
            self.n += 1
            if not (self.drop and self.n % self.drop == 0): out += bytes([c])         # a bad line loses a character now and then
        for i in range(0, len(out), 256):
            try: os.write(self.m, out[i:i + 256])
            except OSError: return
            time.sleep(0.002)

    def run(self):
        buf = b""
        while self.alive:
            if not select.select([self.m], [], [], 0.1)[0]: continue
            try: got = os.read(self.m, 1024)
            except OSError: got = b""
            if not got: time.sleep(0.1); continue         # nobody has opened it yet
            for c in got:
                c = bytes([c])
                if c not in (b"\r", b"\n"):
                    buf += c
                    if self.state != "password": self.say(c.decode(errors="replace"))
                    continue
                line = buf.decode(errors="replace").strip(); buf = b""; self.say("\r\n")
                if self.state == "login":
                    if line: self.state = "password"; self.say("Password: "); continue
                    self.say(f"\r\nOrange Pi 1.0.6 Bookworm ttyS7 \r\n\r\n{self.name_} login: "); continue
                if self.state == "password":
                    if line != self.password: self.state = "login"; self.say(f"\r\nLogin incorrect\r\n{self.name_} login: "); continue
                    self.state = "shell"; self.say("Welcome\r\n")
                elif line == "exit": self.state = "login"; self.logged_out += 1; self.say(f"logout\r\n\r\n{self.name_} login: "); continue
                elif line: self.say(subprocess.run(["bash", "-c", line.replace("stty cols 180;", "")], capture_output=True, text=True, env=dict(os.environ, PATH=W + "/bin:" + os.environ["PATH"])).stdout.replace("\n", "\r\n"))
                self.say(f"orangepi@{self.name_}:~$ ")


def check(name, cond, detail=""):
    global ok
    ok &= bool(cond); print(f"{'ok  ' if cond else 'FAIL'} {name}{'' if cond else ': ' + str(detail)}", flush=True)


def test(lamp, wait=6, dev=None):
    s = f"uart-selftest-{os.getpid()}"; calls = f"{W}/calls"; open(calls, "w").close()
    open(W + "/bin/sshpass", "w").write(f"#!/bin/bash\necho \"$*\" >> {calls}\necho NOTED; echo RUN-ON\n"); os.chmod(W + "/bin/sshpass", 0o755)
    if lamp: lamp.start()
    env = dict(os.environ, UART_SESSION=s, UART_DEV=dev or lamp.dev, UART_LOG=W + "/uart.log", UART_WAIT_S=str(wait), UART_QUIET="yes", STATE=W + "/state")
    # the kit's bench/sshpass goes first in uart-test.sh's PATH: the test runs a copy of the two scripts beside a stand-in
    b = W + "/bench"; os.makedirs(b, exist_ok=True)
    for f in ("uart-test.sh", "uart-read.sh"): shutil.copy(os.path.join(HERE, "../bench", f), b)
    shutil.copy(W + "/bin/sshpass", b)
    try: r = subprocess.run(["bash", b + "/uart-test.sh", "aa01", "192.0.2.1"], capture_output=True, text=True, env=env, timeout=120)
    finally: subprocess.run(["tmux", "kill-session", "-t", s], capture_output=True)
    if lamp: lamp.alive = False
    m = re.search(r"^UART_TEST=(.*)$", r.stdout, re.M); return r.returncode, (m[1] if m else r.stdout + r.stderr), open(calls).read()


l = Lamp(); rc, out, calls = test(l)
check("the right lamp: PASS", rc == 0 and out.startswith("PASS: logged in to lamp-aa01"), out); check("   its record gets it", "note" in calls and "UART_TEST=PASS" in calls, calls); check("   and nobody stays logged in", l.logged_out == 1 and l.state == "login", l.state)
l = Lamp(logged_in=True); rc, out, calls = test(l); check("somebody is logged in already: PASS, and stays logged in", rc == 0 and l.logged_out == 0, out)
rc, out, calls = test(Lamp(name="lamp-bb02")); check("the cable on another lamp: FAIL, and says which", rc == 1 and "the cable is on lamp-bb02" in out, out)
rc, out, calls = test(Lamp(silent=True)); check("nothing comes through: FAIL", rc == 1 and "nothing comes through the cable" in out, out)
rc, out, calls = test(None, dev=W + "/no-adapter"); check("no adapter: FAIL, and says so", rc == 1 and "no USB serial adapter" in out, out)
rc, out, calls = test(Lamp(drop=997)); check("a line that loses characters: FAIL", rc == 1 and "UART" not in out and out.startswith("FAIL"), out)
rc, out, calls = test(Lamp(password="other")); check("the login refused: FAIL", rc == 1 and "the login did not end at a prompt" in out, out)
shutil.rmtree(W, ignore_errors=True); print("PASS" if ok else "FAILED"); sys.exit(0 if ok else 1)
