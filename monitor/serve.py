#!/usr/bin/env python3
"""serve.py: Robot Monitor's server, on this computer: it reads one robot over SSH and serves one page.

    pai monitor lamp-XXXX                         # the way to start it, from a checkout
    python3 monitor/serve.py lamp-XXXX --open     # the same, without the pai command
    python3 monitor/serve.py --replay FILE.jsonl  # no robot: recorded lines
    python3 monitor/serve.py --record FOLDER      # no robot: a copy of a day's record, a moment at a time

The page is at http://127.0.0.1:8770/ (this computer only). What it is served:
  /events       server-sent events: every message kept (the last 10 minutes), then each newer one
  /kept.json    the same at once (a test)
  /media...     the pictures, the sound's level and the words (media.py)
  /say          a line typed on the page, handed to pai-mind on the robot

The robot is reached the way os/tools/lamp-lock.sh reaches it: PAI_SSH (the ssh command; default ssh with
BatchMode, a 15 s connect timeout and a keepalive), PAI_SSH_OPTS (extra options, such as -J for a jump host),
PAI_USER (default orangepi), and the host <robot>.local; or --ssh, a whole command that ends with the host.
The login user needs `sudo -n` on the robot, as the bench's does. Nothing is installed there: one SSH
session runs lamp_loop.py (sent on standard input, as the `pai` user, the bus's group) and journal_filter.py
(its source text given to python3 -c, as the login user), another runs media_loop.py. Every message is read
whole but mind/thread, the sound streams and private services' asks; of voice/, only the lines heard and said.
All of it is held 10 minutes in memory, here alone, and never written down. See README.md for what leaves the
robot and what never does.

The sessions run only while a page is open and watching (its event stream), and end 60 s after the last one
closes: with nobody watching, nothing runs on the robot. If one drops, it connects again with backoff (2 s
doubling to 60 s). When lamp_loop.py or journal_filter.py changes, the session is renewed with the new code;
it needs no restart of this server.

Its log, serve.log, goes in --state, by default ~/.cache/robot-monitor/<robot>; nothing else is written down.
"""
import argparse
import collections
import glob
import http.server
import json
import os
import re
import shlex
import signal
import socketserver
import subprocess
import sys
import threading
import time
import webbrowser

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:        # `python3 -I serve.py` leaves the script's folder off the path: its own modules
    sys.path.insert(0, HERE)    # (kept, media) are imported from here all the same
import kept  # noqa: E402
import media  # noqa: E402
import record_loop  # noqa: E402

REPO = os.path.dirname(HERE)
HOST_ADDR = "127.0.0.1"
LOOP_PY = os.path.join(HERE, "lamp_loop.py")
LOCK_SCRIPT = os.path.join(REPO, "os", "tools", "lamp-lock.sh")
LOCK_WAIT_S = 60        # while another holds the lamp, ask again this often
FILTER_PY = os.path.join(HERE, "journal_filter.py")
GRACE_S = 60            # the session outlives the last watching page by this long
STALL_S = 20            # no line for this long: the session is taken for dead
# The listener leaves the voice's topics alone: with it on them, the first answer audio was 181 ms slower over
# 30 turns each way, so they are judged by their publisher entries instead (README: "The listener").
EXCLUDE = ("voice/", "mic2/")
A_LAMP = r"^lamp-[0-9a-z]+$"
# Typing to the lamp (the PM's 15:14 on #12464): a typed line handed to pai-mind on the lamp itself, which puts it
# on hearing/line marked typed (contract 0.272). Only from this page (Handler.from_this_page),
# one at a time. The command ends with the line as JSON; it prints one line, pai-mind's answer.
# It is the running mind's own program that is asked, not the installed one: on a trial build they differ, and the
# installed one may not know `type`. It answers {accepted, line, why} (#12673).
SAY_COMMAND = ("v=/proc/$(systemctl show -p MainPID --value pai-mind.service)/exe; case \"$(sudo -n readlink $v)\" in "
               "*/pai-mind|*/pai-mind' (deleted)') ;; *) echo 'pai-mind is not running' >&2; exit 3;; esac; exec sudo -n $v type")
SAY_MOST = 300
SAY_TIMEOUT_S = 15
SAY_LOCK = threading.Lock()
# The day's record (contract 0.124), one thing at a time, for the moment a person opened (the PM's 15:41 on #12857). It
# passes through here to the page and is not kept. The loop comes on standard input after a line with its length.
RECORD_PY = os.path.join(HERE, "record_loop.py")
RECORD_COMMAND = ("exec sudo -n nice -n 19 ionice -c 3 /usr/bin/python3 -B -c "
                  "'import sys; i = sys.stdin.buffer; exec(compile(i.read(int(i.readline())), \"record_loop\", \"exec\"))'")
RECORD_TIMEOUT_S = 30
RECORD_SEARCH_S = 120   # for an id without its time: every file of the day may be gone through
RECORD_ID = r"^[A-Za-z0-9_.:-]{1,128}$"
RECORD_LOCK = threading.Lock()
DEFAULT_SSH = "ssh -o BatchMode=yes -o ConnectTimeout=15 -o ServerAliveInterval=5 -o ServerAliveCountMax=3"

STATE = None            # this lamp's folder of kept files (--state)
REPLAY = None           # --replay FILE: lines recorded from lamp_loop.py, played again (a test, no lamp)
RECORD = None           # --record FOLDER: a copy of a day's record, read here (no lamp)
LAMP = None
SSH = None              # the ssh command, as a list, the host last
KEPT = None             # the last 10 minutes, in memory only (kept.Kept)
BESIDE_LOCK = False     # --beside-the-lock: watch even while another holds the lamp
PORT = 8770
_redact = []            # strings never written to a log or a page (the lamp's host as ssh is given it)


def redact(text):
    for s in _redact:
        if s:
            text = text.replace(s, "<lamp>")
    return text


def log(msg):
    line = "%s %s\n" % (time.strftime("%Y-%m-%d %H:%M:%S"), redact(msg))
    if REPLAY or not STATE:
        sys.stderr.write(line)
        return
    path = os.path.join(STATE, "serve.log")
    try:
        if os.path.exists(path) and os.path.getsize(path) > 1_000_000:
            os.replace(path, path + ".1")
        with open(path, "a") as f:
            f.write(line)
    except OSError:
        pass


def ssh_argv(lamp, given=None, env=None):
    """The ssh command to the lamp, as a list: --ssh as given (its last word the host), or lamp-lock.sh's
    settings: PAI_SSH, PAI_SSH_OPTS, PAI_USER and <lamp>.local."""
    env = os.environ if env is None else env
    if given:
        argv = shlex.split(given)
    else:
        ssh = env.get("PAI_SSH") or DEFAULT_SSH
        opts = env.get("PAI_SSH_OPTS") or ""
        user = env.get("PAI_USER") or "orangepi"
        argv = shlex.split(ssh) + shlex.split(opts) + ["%s@%s.local" % (user, lamp)]
    host = argv[-1]
    _redact.extend([host, host.split("@")[-1]])
    return argv


def lock_state(lamp):
    """lamp-lock.sh's answer for the lamp: "free", "held" or "unknown" (it could not ask). Who holds it is not
    kept: it is the lock's business, not the page's."""
    try:
        rc = subprocess.run(["bash", LOCK_SCRIPT, lamp, "status"], capture_output=True, timeout=60).returncode
    except (OSError, subprocess.SubprocessError):
        return "unknown"
    return {0: "free", 1: "held"}.get(rc, "unknown")


def private_folder(path):
    """The state folder and its files are this user's only: they say when a person talked to the lamp."""
    os.makedirs(path, mode=0o700, exist_ok=True)
    os.chmod(path, 0o700)
    os.umask(0o077)


def now_ms():
    return int(time.time() * 1000)


def named_topic(repo, of, name):
    """The one topic `impl of` in pai_msgs gives its constant `name`; None when it gives none, or two."""
    found = set()
    for path in glob.glob(os.path.join(repo, "os", "crates", "msgs", "src", "**", "*.rs"), recursive=True):
        with open(path, encoding="utf-8") as f:
            for body in re.findall(r"^impl %s \{\n(.*?)^\}" % of, f.read(), re.S | re.M):
                found.update(re.findall(r'pub const %s: &(?:\'static )?str = "([a-z0-9_/]+)";' % name, body))
    return found.pop() if len(found) == 1 else None


def missing(repo=REPO):
    """What of the checkout this page reads beside its own folder and isn't there: the message types, the tool that
    reads them, and the contract that tool goes by."""
    needs = ("os/crates/msgs/src", "os/tools/brain-v3-design", "os/docs", "os/tools/lamp-lock.sh")
    return [path for path in needs if not os.path.exists(os.path.join(repo, *path.split("/")))]


def stays_on_the_lamp(repo=REPO):
    """pai_msgs' STAYS_ON_THE_LAMP, read from this checkout: each `Type::TOPIC` in the list, by the topic
    brain_design reads for the type (its impl's `const TOPIC`), and a type's second topic by its own constant. The topics are not named in any tool file, as
    the crates' stay-home tests require; the loop takes them as `--stay` and never listens to one. Raises when
    any entry can't be read: the loop never runs without the whole list."""
    with open(os.path.join(repo, "os", "crates", "msgs", "src", "lib.rs"), encoding="utf-8") as f:
        src = f.read()
    m = re.search(r"pub const STAYS_ON_THE_LAMP: &\[&str\] = &\[(.*?)\];", src, re.S)
    if not m:
        raise ValueError("no STAYS_ON_THE_LAMP in pai_msgs")
    sys.path.insert(0, os.path.join(repo, "os", "tools", "brain-v3-design"))
    try:
        import brain_design
        by_type = {ty: topic for topic, tys in brain_design.topic_types(repo).items() for ty in tys}
    finally:
        sys.path.pop(0)
    out = []
    for entry in [e.strip() for e in m.group(1).split(",") if e.strip()]:
        t = re.fullmatch(r"([A-Z][A-Za-z0-9_]*)::([A-Z][A-Z0-9_]*)", entry)
        q = re.fullmatch(r'"([a-z0-9_/]+)"', entry)
        if t:
            topic = by_type.get(t.group(1)) if t.group(2) == "TOPIC" else named_topic(repo, *t.groups())
        else:
            topic = q.group(1) if q else None
        if not topic:
            raise ValueError("a STAYS_ON_THE_LAMP entry not read: %s" % entry[:60])
        out.append(topic)
    if not out:
        raise ValueError("STAYS_ON_THE_LAMP read empty")
    # A person's own topic is below this one, by memory's id for them (people_topics.rs): no list can name it.
    with open(os.path.join(repo, "os", "crates", "msgs", "src", "people_topics.rs"), encoding="utf-8") as f:
        people = re.search(r'pub const PEOPLE_TOPICS: &str = "([a-z0-9_/]+)";', f.read())
    if not people:
        raise ValueError("no PEOPLE_TOPICS in pai_msgs")
    out.append(people.group(1) + "/")
    return out


STAYS = []              # stays_on_the_lamp(), read in main()


def remote_command():
    """The journal filter for the login user, as its own source text, beside the loop for pai (with the topic
    families its listener leaves alone, and the topics that stay on the lamp)."""
    with open(FILTER_PY) as f:
        filt = f.read()
    if not STAYS:
        raise ValueError("no stays-on-the-lamp list: the loop is not sent without it")
    loop = ("exec sudo -n -u pai /usr/bin/python3 -u -" + "".join(" --exclude " + shlex.quote(x) for x in EXCLUDE)
            + "".join(" --stay " + shlex.quote(x) for x in STAYS) + " --debug")
    return "python3 -u -c %s 1>&2 & %s" % (shlex.quote(filt), loop)


def mtimes(names):
    out = []
    for n in names:
        try:
            out.append(os.path.getmtime(os.path.join(HERE, n)))
        except OSError:
            out.append(None)
    return out


class Hub:
    """The lamp's session, who is watching, and the connection the page shows."""

    def __init__(self):
        self.cond = threading.Condition()
        self.conn = {"state": "starting", "since": now_ms(), "error": None, "attempt": 0, "retry_at": None}
        self.conn_n = 0                  # counts each change of the connection, for the page's stream
        self.stopping = False
        self.proc = None
        self.viewers = 0                 # open event streams
        self.watched_at = 0.0            # when a page last watched
        self.units = None                # {name: [active, sub, restarts, pid]}, the lamp's services last seen
        self.units_at = 0
        self.units_since = None          # when this server first saw them, and each one's restart count then
        self.nr0 = {}
        self.clocks, self.clocks_at = None, 0     # the lamp's wall clock less its monotonic one, in ms

    # -- who is watching ---------------------------------------------------------------------------------
    def watch(self, delta=0):
        with self.cond:
            self.viewers += delta
            self.watched_at = time.time()
            self.cond.notify_all()

    def watched(self):
        return self.viewers > 0 or time.time() - self.watched_at < GRACE_S

    def event(self, level, kind, text, **extra):
        log("%s: %s" % (kind, redact(text)))

    def set_conn(self, state, error=None, retry_at=None, at=None):
        """`at`: when the session went live, on the robot's clock. In any other state a forget isn't heard, so
        everything kept goes first. Why the last try failed stays until the robot answers: told only between two
        tries, a page with a wrong way to the robot said "connecting" for ever."""
        if state == "live":
            KEPT.hear(at or 0)
        else:
            KEPT.let_go(now_ms())
        with self.cond:
            before = self.conn["error"] if state == "connecting" else None
            self.conn = {"state": state, "since": now_ms(), "error": redact(error) if error else before,
                         "attempt": self.conn.get("attempt", 0), "retry_at": retry_at}
            self.conn_n += 1
            self.cond.notify_all()

    # -- lines from the lamp -------------------------------------------------------------------------------
    def line(self, raw):
        if raw.get("k") == "m":
            if raw.get("w"):
                KEPT.wire(raw["w"], now_ms())
                for w in raw["w"]:
                    if MEDIA and isinstance(w, list) and len(w) > 1 and w[0] in kept.FORGOT:
                        MEDIA.line({"k": "forgot", "t": w[1]})      # its own session may be slower
        elif raw.get("k") == "s":
            at = raw.get("t") if isinstance(raw.get("t"), int) else now_ms()
            if isinstance(raw.get("mono_ms"), int):
                self.take_clocks(at - raw["mono_ms"], at)
            if isinstance(raw.get("units"), list):
                self.take_units(raw["units"], at)

    def take_clocks(self, less, at):
        """What to add to the lamp's monotonic clock (each message's `at_us`) for its wall clock (each message's
        send time), so a moment finds the picture it was shown. Sent when it moves by 50 ms, and once a minute."""
        if self.clocks is None or abs(less - self.clocks) >= 50 or at - self.clocks_at >= 60000:
            self.clocks, self.clocks_at = less, at
            KEPT.clocks({"unix_less_mono_ms": less}, at, now_ms())

    def take_units(self, rows, at):
        """The done bar's restarts: each service's state, restart count and main pid, as an item when any
        changes and once a minute (so the last 10 minutes always hold one)."""
        units = {r["id"]: [r.get("a"), r.get("s"), r.get("nr"), r.get("pid")] for r in rows
                 if isinstance(r, dict) and isinstance(r.get("id"), str) and r["id"].endswith(".service")}
        if self.units_since is None:
            self.units_since = at
        for name, u in units.items():
            if name not in self.nr0 and isinstance(u[2], int):
                self.nr0[name] = u[2]
        if units != self.units or at - self.units_at >= 60000:
            self.units, self.units_at = units, at
            KEPT.units({"units": units, "since": self.units_since, "nr0": dict(self.nr0)}, at, now_ms())

    def journal_line(self, text):
        if text.startswith("J {") and text != "J {}":
            try:
                KEPT.journal(json.loads(text[2:]), now_ms())
            except Exception as e:
                log("journal line error: %s" % type(e).__name__)

    def replay(self):
        """Play recorded lamp lines again, one every 2 s, as if they came now (a test of the pages)."""
        with open(REPLAY) as f:
            lines = [json.loads(x) for x in f if x.strip()]
        self.set_conn("live")
        n = 0
        while not self.stopping:
            for raw in lines:
                if self.stopping:
                    return
                if not self.watched():                 # as the lamp: nothing plays while nobody watches
                    self.set_conn("idle")
                    with self.cond:
                        while not self.stopping and not self.watched():
                            self.cond.wait(timeout=5)
                    self.set_conn("live")
                n += 1
                old_t = raw.get("t")
                raw = dict(raw, t=now_ms(), n=n)
                shift = raw["t"] - old_t if isinstance(old_t, int) else 0
                if raw.get("k") == "m" and isinstance(raw.get("b"), int):
                    raw["b"] += shift                  # a recorded batch, played as if it came now
                    raw["f"] = [[f[0], f[1] + shift] + f[2:] for f in raw.get("f") or []]
                    if raw.get("w"):
                        raw["w"] = [[w[0], w[1] + shift] + w[2:] for w in raw["w"]]
                if raw.get("k") == "J" and isinstance(raw.get("e"), dict):
                    ev = dict(raw["e"])
                    if isinstance(ev.get("at"), int):
                        ev["at"] += shift              # a recorded journal event, as if it came now
                    KEPT.journal(ev, now_ms())
                    continue
                try:
                    self.line(raw)
                except Exception as e:
                    log("replay error: %s: %s" % (type(e).__name__, e))
                time.sleep(1 if raw.get("k") == "m" else 0)

    # -- the SSH session ----------------------------------------------------------------------------------
    def run(self):
        if REPLAY:
            return self.replay()
        if RECORD:
            return self.set_conn("record")
        backoff = 2
        while not self.stopping:
            if not self.watched():
                self.set_conn("idle")
                log("nobody watching: no session")
                with self.cond:
                    while not self.stopping and not self.watched():
                        self.cond.wait(timeout=5)
                if self.stopping:
                    break
            # A shared lamp is taken in turns (os/docs/joining.md, "Sharing a lamp"): while another holds it, a
            # test may be measuring, and this listener beside it would change what it measures. Wait.
            lock = "free" if BESIDE_LOCK else lock_state(LAMP)
            if lock == "held":
                log("the lamp is held under lamp-lock.sh: waiting")
                self.set_conn("locked", retry_at=now_ms() + LOCK_WAIT_S * 1000)
                with self.cond:
                    self.cond.wait(timeout=LOCK_WAIT_S)
                continue
            if lock == "unknown":
                log("lamp-lock.sh could not ask the lamp; connecting anyway (the session says if the lamp is down)")
            self.conn["attempt"] = self.conn.get("attempt", 0) + 1
            self.set_conn("connecting")
            log("connecting (attempt %d)" % self.conn["attempt"])
            started = time.time()
            got = 0
            renewed = False
            err_tail = collections.deque(maxlen=6)
            try:
                code = mtimes(("lamp_loop.py", "journal_filter.py"))
                with open(LOOP_PY, "rb") as f:
                    script = f.read()
                self.proc = subprocess.Popen(SSH + [remote_command()], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                             stderr=subprocess.PIPE, bufsize=0)
                proc = self.proc

                def read_err():
                    for line in iter(proc.stderr.readline, b""):
                        text = line.decode("utf-8", "replace").rstrip("\n")
                        if text.startswith("J "):
                            if self.proc is proc:       # none of an ended session's
                                self.journal_line(text)
                        else:
                            err_tail.append(text.strip()[:300])
                err_reader = threading.Thread(target=read_err, daemon=True)
                err_reader.start()
                proc.stdin.write(script)
                proc.stdin.close()
                last_line = [time.time()]

                def guard():
                    nonlocal renewed
                    while proc.poll() is None:
                        time.sleep(2)
                        if time.time() - last_line[0] > STALL_S:
                            log("no line for %d s: ending the session" % STALL_S)
                            proc.kill()
                            return
                        if mtimes(("lamp_loop.py", "journal_filter.py")) != code:
                            log("the lamp-side code changed: renewing the session")
                            renewed = True
                            proc.terminate()
                            return
                        if not self.watched():
                            log("nobody watching for %d s: ending the session" % GRACE_S)
                            renewed = True
                            proc.terminate()
                            return
                threading.Thread(target=guard, daemon=True).start()
                for line in iter(proc.stdout.readline, b""):
                    last_line[0] = time.time()
                    try:
                        raw = json.loads(line)
                    except ValueError:
                        continue
                    if got == 0:                # its first line comes once it listens to every topic
                        self.set_conn("live", at=raw.get("t") if isinstance(raw.get("t"), int) else now_ms())
                        self.event("good", "conn", "connected to %s" % LAMP)
                        log("live")
                    got += 1
                    try:
                        self.line(raw)
                    except Exception as e:  # a bad line must not end the session
                        log("process error: %s: %s" % (type(e).__name__, e))
                proc.wait(timeout=10)
                why = "the session ended (exit %s)" % proc.returncode
            except BrokenPipeError:             # ssh ended before it took the script: it says itself why, below
                why = "no session"
            except Exception as e:
                why = "%s: %s" % (type(e).__name__, e)
            finally:
                if self.proc and self.proc.poll() is None:
                    self.proc.kill()
                self.proc = None
                self.set_conn("connecting")
            if self.stopping:
                break
            if renewed:
                backoff = 2
                continue          # new code: connect again at once
            tail = " | ".join(x for x in err_tail if x)
            if tail:
                why += ": " + tail
            if got and time.time() - started > 60:
                backoff = 2
            retry_at = now_ms() + backoff * 1000
            self.event("bad", "conn", "lamp unreachable: %s · retry in %d s" % (why, backoff))
            log("down: %s; retry in %d s" % (why, backoff))
            self.set_conn("down", error=why, retry_at=retry_at)
            deadline = time.time() + backoff
            while time.time() < deadline and not self.stopping:
                time.sleep(0.25)
            backoff = min(60, backoff * 2)

    def stop(self):
        self.stopping = True
        with self.cond:
            self.cond.notify_all()
        p = self.proc
        if p and p.poll() is None:
            p.terminate()


HUB = None
MEDIA = None            # media.Media: the pictures, the sound's level and the words (/media, media.py)
# Every file the page is made of; nothing else of this folder is served
PAGE = {"/": ("page.html", "text/html"), "/page.css": ("page.css", "text/css")}
PAGE.update({"/" + n: (n, "text/javascript") for n in ("moments.js", "sources.js", "sent.js", "page.js", "input.js", "record.js", "sections.js", "media.js")})


class Handler(http.server.BaseHTTPRequestHandler):
    server_version = "robot-monitor"
    protocol_version = "HTTP/1.1"

    def log_message(self, fmt, *args):
        pass

    def send_body(self, code, ctype, body, headers=None):
        self.send_response(code)
        for name, value in (headers or {}).items():
            self.send_header(name, value)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        # Only this computer's own names: a page on another site can't reach this server by a name of its own
        # that resolves to 127.0.0.1 (DNS rebinding).
        if self.headers.get("Host") not in ("127.0.0.1:%d" % PORT, "localhost:%d" % PORT):
            self.send_body(403, "text/plain", b"only http://127.0.0.1:%d/ or http://localhost:%d/" % (PORT, PORT))
            return
        path = self.path.split("?", 1)[0]
        if path.startswith("/media/") and MEDIA.handle(self, path):
            return
        if path in PAGE:
            with open(os.path.join(HERE, PAGE[path][0]), "rb") as f:
                self.send_body(200, PAGE[path][1] + "; charset=utf-8", f.read())
        elif path == "/events":
            self.event_stream()
        elif path == "/kept.json":                      # everything kept at once (a test)
            items, _ = KEPT.since(0)
            self.send_body(200, "application/json; charset=utf-8",
                           ("[" + ",".join("[%d,%s]" % (k, t) for k, t in items) + "]").encode())
        else:
            self.send_body(404, "text/plain", b"not found")

    # -- typing to the lamp ----------------------------------------------------------------------------------
    def from_this_page(self):
        """A POST from this page itself: our own Origin, and a header a plain form or a page elsewhere can't
        send without the browser asking first (which this server never answers), so no other site can type."""
        origins = ("http://127.0.0.1:%d" % PORT, "http://localhost:%d" % PORT)
        return self.headers.get("Origin") in origins and self.headers.get("X-Robot-Monitor") == "1" \
            and (self.headers.get("Content-Type") or "").startswith("application/json")

    def say(self, text):
        """pai-mind's typed line, run once over SSH; its one line back, as a dict. In a replay: a made-up answer."""
        if REPLAY:
            return {"accepted": True, "line": "typed-%d" % now_ms(), "why": None, "replay": True}
        if not BESIDE_LOCK and lock_state(LAMP) == "held":
            return {"error": "the lamp is held under lamp-lock.sh: a test is measuring"}
        cmd = SAY_COMMAND + " " + shlex.quote(json.dumps({"text": text}, ensure_ascii=False, separators=(",", ":")))
        try:
            p = subprocess.run(SSH + [cmd], capture_output=True, timeout=SAY_TIMEOUT_S)
        except subprocess.TimeoutExpired:
            return {"error": "no answer in %d s" % SAY_TIMEOUT_S}
        lines = [x for x in p.stdout.decode("utf-8", "replace").splitlines() if x.startswith("{")]
        if p.returncode != 0 or not lines:
            err = p.stderr.decode("utf-8", "replace").strip().splitlines()
            return {"error": redact((err[-1] if err else "exit %d" % p.returncode)[:200])}
        try:
            out = json.loads(lines[-1])
        except ValueError:
            return {"error": "an answer that isn't JSON"}
        return out if isinstance(out, dict) else {"error": "an answer that isn't an object"}

    # -- the day's record --------------------------------------------------------------------------------------
    def record(self, ask):
        """One thing of the day's record, as record_loop.py printed it, or {"why": code}. Never logged."""
        if REPLAY:
            return {"why": "no_record"}
        if RECORD:
            return record_loop.read(RECORD, ask)
        # Only while the robot is heard: the page lets go of what it shows on a forget, so it must hear one.
        if HUB.conn.get("state") != "live":
            return {"why": "not_live"}
        if not BESIDE_LOCK and lock_state(LAMP) == "held":
            return {"why": "held"}
        with open(RECORD_PY, "rb") as f:
            script = f.read()
        forgets = KEPT.forgets
        try:
            p = subprocess.run(SSH + [RECORD_COMMAND], input=b"%d\n%s%s\n" % (len(script), script, json.dumps(ask).encode()),
                               capture_output=True, timeout=RECORD_TIMEOUT_S if "at_ms" in ask else RECORD_SEARCH_S)
            out = json.loads(p.stdout)
        except (subprocess.TimeoutExpired, OSError, ValueError):
            return {"why": "failed"}
        if KEPT.forgets != forgets or HUB.conn.get("state") != "live":
            return {"why": "forget" if KEPT.forgets != forgets else "not_live"}
        return out if isinstance(out, dict) else {"why": "failed"}

    def post_record(self, ask):
        at, i = (ask.get("at_ms"), ask.get("id")) if isinstance(ask, dict) else (None, None)
        if not (type(at) is int and 0 < at < 1 << 53 or at is None and i) or not (i is None or isinstance(i, str) and re.match(RECORD_ID, i)):
            self.send_body(400, "application/json", b'{"why":"failed"}')
            return
        if not RECORD_LOCK.acquire(blocking=False):
            self.send_body(429, "application/json", b'{"why":"busy"}')
            return
        try:
            out = self.record({k: v for k, v in (("at_ms", at), ("id", i)) if v})
        finally:
            RECORD_LOCK.release()
        log("a moment's record: %s" % (out.get("why") if out.get("why") in ("forget", "no_record", "not_there", "too_much", "not_live", "held", "failed") else "shown"))
        self.send_body(200, "application/json; charset=utf-8", json.dumps(out).encode())

    def do_POST(self):
        if self.headers.get("Host") not in ("127.0.0.1:%d" % PORT, "localhost:%d" % PORT):
            self.send_body(403, "text/plain", b"only http://127.0.0.1:%d/ or http://localhost:%d/" % (PORT, PORT))
            return
        path = self.path.split("?", 1)[0]
        if path not in ("/say", "/record"):
            self.send_body(404, "text/plain", b"not found")
            return
        if not self.from_this_page():
            self.send_body(403, "text/plain", b"only from Robot Monitor")
            return
        try:
            n = int(self.headers.get("Content-Length") or 0)
            ask = json.loads(self.rfile.read(min(n, 4096)) or b"{}")
        except ValueError:
            ask = None
        if path == "/record":
            self.post_record(ask)
            return
        text = ask.get("text").strip() if isinstance(ask, dict) and isinstance(ask.get("text"), str) else ""
        if not text or len(text) > SAY_MOST or any(ord(c) < 32 for c in text):
            self.send_body(400, "application/json", b'{"error":"one line of words, at most 300 characters"}')
            return
        if not SAY_LOCK.acquire(blocking=False):
            self.send_body(429, "application/json", b'{"error":"one line at a time: the last one is still being sent"}')
            return
        try:
            out = self.say(text)
            # the words stay out of the log, as every word does; only that a line was typed, and the answer
            log("a typed line: %s" % ("accepted" if out.get("accepted") else (out.get("why") or out.get("error"))))
        finally:
            SAY_LOCK.release()
        self.send_body(200 if "error" not in out else 502, "application/json", json.dumps(out).encode())

    def event_stream(self):
        """The page's stream: everything kept (the last 10 minutes) at once, then each newer item; each event
        is a list of [number, [kind, topic, at_ms, body, pid]]."""
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.close_connection = True
        seen = 0
        conn_seen = -1
        HUB.watch(+1)
        try:
            self.wfile.write(b"retry: 1000\n\n")
            while not HUB.stopping:
                if HUB.conn_n != conn_seen:      # the lamp's session: live, idle, held by a test, down
                    conn_seen = HUB.conn_n
                    self.wfile.write(("event: lamp\ndata: %s\n\n" % json.dumps(dict(HUB.conn, lamp=LAMP))).encode())
                items, newest = KEPT.since(seen, wait=2)
                for i in range(0, len(items), 400):
                    part = items[i:i + 400]
                    self.wfile.write(("data: [" + ",".join("[%d,%s]" % (k, t) for k, t in part) + "]\n\n").encode())
                if not items:
                    self.wfile.write(b"event: ping\ndata: {}\n\n")
                seen = max(seen, newest if not items else items[-1][0])
                self.wfile.flush()
        except (BrokenPipeError, ConnectionResetError, OSError):
            pass
        finally:
            HUB.watch(-1)


class Server(socketserver.ThreadingMixIn, http.server.HTTPServer):
    daemon_threads = True
    allow_reuse_address = True


def main(argv=None):
    global STATE, REPLAY, RECORD, LAMP, SSH, HUB, BESIDE_LOCK, PORT, STAYS, KEPT, MEDIA
    ap = argparse.ArgumentParser(description="Robot Monitor: one page to see how a robot works (see README.md).")
    ap.add_argument("robot", nargs="?", help="the robot's name, e.g. lamp-XXXX")
    ap.add_argument("--port", type=int, default=8770)
    ap.add_argument("--state", help="this lamp's folder, for the log (default ~/.cache/robot-monitor/<robot>)")
    ap.add_argument("--ssh", help="the whole ssh command to the lamp, its last word the host "
                                  "(default: PAI_SSH, PAI_SSH_OPTS, PAI_USER and <lamp>.local, as lamp-lock.sh)")
    ap.add_argument("--media-replay", help="play recorded media_loop.py lines again in the camera and audio panes")
    ap.add_argument("--beside-the-lock", action="store_true",
                    help="watch even while another holds the lamp under lamp-lock.sh (only where the PM said so)")
    ap.add_argument("--replay", help="play recorded lamp lines again (a test of the pages; no lamp, no files)")
    ap.add_argument("--record", metavar="FOLDER", help="open moments of a copy of a day's record on this computer (no robot)")
    ap.add_argument("--open", action="store_true", help="open the page in your browser once it is served")
    args = ap.parse_args(argv)
    KEPT = kept.Kept()
    if args.replay:
        REPLAY = os.path.abspath(args.replay)
        LAMP = args.robot or "replay"
    elif args.record:
        RECORD = os.path.abspath(args.record)
        LAMP = args.robot or "a kept record"
    else:
        if not args.robot or not re.match(A_LAMP, args.robot):
            ap.error("name the robot, such as lamp-XXXX (pai robots lists those near you)")
        LAMP = args.robot
        SSH = ssh_argv(LAMP, args.ssh)
    BESIDE_LOCK, PORT = args.beside_the_lock, args.port
    if not REPLAY and not RECORD:
        if missing():
            sys.exit("Robot Monitor needs the whole repository, not its own folder alone. Not found beside %s: %s. "
                     "Start it in a checkout: python3 monitor/serve.py %s --open" % (HERE, ", ".join(missing()), LAMP))
        try:
            STAYS = stays_on_the_lamp()
        except (OSError, ValueError) as e:
            sys.exit("serve.py: pai_msgs' STAYS_ON_THE_LAMP can't be read from this checkout (%s): "
                     "not reading the lamp without it" % e)
    STATE = os.path.abspath(os.path.expanduser(args.state or os.path.join("~/.cache/robot-monitor", LAMP)))
    private_folder(STATE)
    HUB = Hub()
    # The camera and the microphone: a session of their own, also only while watched
    MEDIA = media.Media(ssh=SSH, lamp=LAMP, lock_state=lock_state, beside_lock=BESIDE_LOCK, log=log,
                        tell=lambda topic, at, body: KEPT.told(topic, at, body, now_ms()),
                        replay=os.path.abspath(args.media_replay) if args.media_replay else None)
    server = None
    err = None
    for _ in range(25):             # a restart's new process may come up while the old one still holds the port
        try:
            server = Server((HOST_ADDR, args.port), Handler)
            break
        except OSError as e:
            err = e
            time.sleep(0.2)
    if server is None:
        sys.exit("serve.py: cannot listen on %s:%d (%s); is it already running?" % (HOST_ADDR, args.port, err))

    def stop(signum, frame):
        log("stopping (signal %d)" % signum)
        HUB.stop()
        MEDIA.stop()
        threading.Thread(target=server.shutdown, daemon=True).start()

    signal.signal(signal.SIGTERM, stop)
    signal.signal(signal.SIGINT, stop)
    threading.Thread(target=HUB.run, daemon=True).start()
    log("serving http://%s:%d/ for %s (pid %d)" % (HOST_ADDR, args.port, LAMP, os.getpid()))
    address = "http://%s:%d/" % (HOST_ADDR, args.port)
    print("Robot Monitor for %s: %s  (Ctrl-C ends it; its log: %s)"
          % (LAMP, address, "stderr" if REPLAY else os.path.join(STATE, "serve.log")), flush=True)
    if args.open:
        webbrowser.open(address)
    try:
        server.serve_forever(poll_interval=0.5)
    finally:
        HUB.stop()
        time.sleep(0.3)
        log("stopped")


if __name__ == "__main__":
    main()
