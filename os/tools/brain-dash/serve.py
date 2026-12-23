#!/usr/bin/env python3
"""serve.py: Brain v3's live dashboard for one lamp, served on this computer and read from the lamp over SSH.

    python3 os/tools/brain-dash/serve.py --lamp lamp-XXXX [--port 8770] [--state DIR] [--ssh CMD]
    python3 os/tools/brain-dash/serve.py --replay FILE.jsonl [--port 8779]      # no lamp: recorded lines

Then open http://127.0.0.1:8770/ (loopback only): Inside the lamp (inside.html), the one page. It reads the lamp
only with --debug (every message whole, the camera and microphone); without it the page says so. With it:
  /debug/events     server-sent events: every message kept (the last 10 minutes), then each newer one
  /debug/kept.json  the same at once (a screenshot, a test)
  /media...         the camera and the microphone (media.py)

The lamp is reached the way os/tools/lamp-lock.sh reaches it: PAI_SSH (the ssh command; default ssh with
BatchMode, a 15 s connect timeout and a keepalive), PAI_SSH_OPTS (extra options, such as -J for a jump host),
PAI_USER (default orangepi), and the host <lamp>.local; or --ssh, a whole command that ends with the host.
The login user needs `sudo -n` on the lamp, as the bench's does. Nothing is installed on the lamp: one SSH
session runs lamp_loop.py (sent on standard input, as the `pai` user, the bus's group) and journal_filter.py
(its source text given to python3 -c, as the login user). Every message is read whole (the owner's ask), but
mind/thread, the sound streams, voice/ and private services' asks; it is held 10 minutes in memory, never written
down. See README.md for what leaves the lamp and what never does.

The session runs only while a page is open and watching (its event stream), and ends 60 s after the last one
closes: with nobody watching, nothing runs on the lamp. If it drops, it connects again with backoff (2 s
doubling to 60 s). When lamp_loop.py or journal_filter.py changes, the session is renewed with the new code;
it needs no restart of this server.

Its log, serve.log, goes in --state, by default ~/.cache/brain-dash/<lamp>; nothing else is written down.
"""
import argparse
import collections
import http.server
import importlib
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

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:        # `python3 -I serve.py` leaves the script's folder off the path: its own modules
    sys.path.insert(0, HERE)    # (collect, debug, media and the rest) are imported from here all the same
REPO = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
HOST_ADDR = "127.0.0.1"
LOOP_PY = os.path.join(HERE, "lamp_loop.py")
LOCK_SCRIPT = os.path.join(os.path.dirname(HERE), "lamp-lock.sh")
LOCK_WAIT_S = 60        # while another holds the lamp, ask again this often
FILTER_PY = os.path.join(HERE, "journal_filter.py")
GRACE_S = 60            # the session outlives the last watching page by this long
STALL_S = 20            # no line for this long: the session is taken for dead
# The listener leaves the voice's topics alone: with it on them, the first answer audio was 181 ms slower over
# 30 turns each way, so they are judged by their publisher entries instead (README: "The listener").
EXCLUDE = ("voice/", "mic2/")
A_LAMP = r"^lamp-[0-9a-z]+$"
# Typing to the lamp (the PM's 15:14 on #12464): a typed line handed to pai-voice on the lamp itself, which puts it
# on hearing/line marked typed (Builder 2b's side). Only with --debug, only from this page (Handler.from_this_page),
# one at a time. The command ends with the line as JSON; it prints one line, pai-voice's answer.
SAY_COMMAND = "sudo -n /opt/pai/voice/current/pai-voice type"     # #12673; it answers {accepted, line, request, why}
SAY_MOST = 300
SAY_TIMEOUT_S = 15
SAY_LOCK = threading.Lock()
DEFAULT_SSH = "ssh -o BatchMode=yes -o ConnectTimeout=15 -o ServerAliveInterval=5 -o ServerAliveCountMax=3"

STATE = None            # this lamp's folder of kept files (--state)
REPLAY = None           # --replay FILE: lines recorded from lamp_loop.py, played again (a test, no lamp)
LAMP = None
SSH = None              # the ssh command, as a list, the host last
DEBUG = None            # --debug: Inside the lamp's memory (debug.Debug), and the listener sends every message whole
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


def stays_on_the_lamp(repo=REPO):
    """pai_msgs' STAYS_ON_THE_LAMP, read from this checkout: each `Type::TOPIC` in the list, by the topic
    brain_design reads for the type (its impl's `const TOPIC`). The topics are not named in any tool file, as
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
        t = re.fullmatch(r"([A-Z][A-Za-z0-9_]*)::TOPIC", entry)
        q = re.fullmatch(r'"([a-z0-9_/]+)"', entry)
        topic = by_type.get(t.group(1)) if t else (q.group(1) if q else None)
        if not topic:
            raise ValueError("a STAYS_ON_THE_LAMP entry not read: %s" % entry[:60])
        out.append(topic)
    if not out:
        raise ValueError("STAYS_ON_THE_LAMP read empty")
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
            + "".join(" --stay " + shlex.quote(x) for x in STAYS) + (" --debug" if DEBUG else ""))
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

    def set_conn(self, state, error=None, retry_at=None):
        with self.cond:
            self.conn = {"state": state, "since": now_ms(), "error": redact(error) if error else None,
                         "attempt": self.conn.get("attempt", 0), "retry_at": retry_at}
            self.conn_n += 1
            self.cond.notify_all()

    # -- lines from the lamp -------------------------------------------------------------------------------
    def line(self, raw):
        if raw.get("k") == "m":
            if DEBUG and raw.get("w"):
                DEBUG.wire(raw["w"], now_ms())
        elif DEBUG and raw.get("k") == "s" and isinstance(raw.get("units"), list):
            self.take_units(raw["units"], raw.get("t") if isinstance(raw.get("t"), int) else now_ms())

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
            DEBUG.units({"units": units, "since": self.units_since, "nr0": dict(self.nr0)}, at, now_ms())

    def journal_line(self, text):
        if text.startswith("J {") and text != "J {}":
            try:
                ev = json.loads(text[2:])
                if DEBUG:
                    DEBUG.journal(ev, now_ms())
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
                    if DEBUG:
                        DEBUG.journal(ev, now_ms())
                    continue
                try:
                    self.line(raw)
                except Exception as e:
                    log("replay error: %s: %s" % (type(e).__name__, e))
                time.sleep(1 if raw.get("k") == "m" else 0)

    # -- the SSH session ----------------------------------------------------------------------------------
    def run(self):
        if not DEBUG:
            # Inside the lamp reads the lamp's messages whole, the topics that stay on the lamp too: only when the
            # person running it chose that, with --debug (the PM's 11:52 on #12464). Without it, no session.
            self.set_conn("off")
            log("no --debug: Inside the lamp reads nothing from the lamp")
            return
        if REPLAY:
            return self.replay()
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
                            self.journal_line(text)
                        else:
                            err_tail.append(text.strip()[:300])
                threading.Thread(target=read_err, daemon=True).start()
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
                    if got == 0:
                        self.set_conn("live")
                        self.event("good", "conn", "connected to %s" % LAMP)
                        log("live")
                    got += 1
                    try:
                        self.line(raw)
                    except Exception as e:  # a bad line must not end the session
                        log("process error: %s: %s" % (type(e).__name__, e))
                proc.wait(timeout=10)
                why = "the session ended (exit %s)" % proc.returncode
            except Exception as e:
                why = "%s: %s" % (type(e).__name__, e)
            finally:
                if self.proc and self.proc.poll() is None:
                    self.proc.kill()
                self.proc = None
            if self.stopping:
                break
            if renewed:
                backoff = 2
                continue          # new code: connect again at once; the page keeps what it holds meanwhile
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
MEDIA = None            # media.Media: the camera and audio panes (/media, media.py)


class Handler(http.server.BaseHTTPRequestHandler):
    server_version = "brain-dash"
    protocol_version = "HTTP/1.1"

    def log_message(self, fmt, *args):
        pass

    def send_body(self, code, ctype, body):
        self.send_response(code)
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
        if path.startswith("/media") and MEDIA is not None and MEDIA.handle(self, path):
            return
        if path in ("/", "", "/inside.html"):
            with open(os.path.join(HERE, "inside.html"), "rb") as f:
                self.send_body(200, "text/html; charset=utf-8", f.read())
        elif path == "/debug/on" and DEBUG:           # the page asks: was this server started with --debug?
            self.send_body(200, "text/plain", b"on")
        elif path == "/debug/events" and DEBUG:
            self.debug_stream()
        elif path == "/debug/kept.json" and DEBUG:       # everything kept at once (a screenshot, a test)
            items, _ = DEBUG.since(0)
            self.send_body(200, "application/json; charset=utf-8",
                           ("[" + ",".join("[%d,%s]" % (k, t) for k, t in items) + "]").encode())
        else:
            self.send_body(404, "text/plain", b"not found")

    # -- typing to the lamp ----------------------------------------------------------------------------------
    def from_this_page(self):
        """A POST from Inside the lamp itself: our own Origin, and a header a plain form or a page elsewhere can't
        send without the browser asking first (which this server never answers), so no other site can type."""
        origins = ("http://127.0.0.1:%d" % PORT, "http://localhost:%d" % PORT)
        return self.headers.get("Origin") in origins and self.headers.get("X-Inside-The-Lamp") == "1" \
            and (self.headers.get("Content-Type") or "").startswith("application/json")

    def say(self, text):
        """pai-voice's typed line, run once over SSH; its one line back, as a dict. In a replay: a made-up answer."""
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

    def do_POST(self):
        if self.headers.get("Host") not in ("127.0.0.1:%d" % PORT, "localhost:%d" % PORT):
            self.send_body(403, "text/plain", b"only http://127.0.0.1:%d/ or http://localhost:%d/" % (PORT, PORT))
            return
        if self.path.split("?", 1)[0] != "/say" or not DEBUG:
            self.send_body(404, "text/plain", b"not found")
            return
        if not self.from_this_page():
            self.send_body(403, "text/plain", b"only from Inside the lamp")
            return
        try:
            n = int(self.headers.get("Content-Length") or 0)
            ask = json.loads(self.rfile.read(min(n, 4096)) or b"{}")
        except ValueError:
            ask = None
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

    def debug_stream(self):
        """The debugger's stream: everything kept (the last 10 minutes) at once, then each newer item; each event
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
                items, newest = DEBUG.since(seen, wait=2)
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
    global STATE, REPLAY, LAMP, SSH, HUB, BESIDE_LOCK, PORT, STAYS, DEBUG
    ap = argparse.ArgumentParser(description="Brain v3's live dashboard for one lamp (see the top of this file).")
    ap.add_argument("--lamp", help="the lamp, e.g. lamp-XXXX")
    ap.add_argument("--port", type=int, default=8770)
    ap.add_argument("--state", help="this lamp's folder, for the log (default ~/.cache/brain-dash/<lamp>)")
    ap.add_argument("--ssh", help="the whole ssh command to the lamp, its last word the host "
                                  "(default: PAI_SSH, PAI_SSH_OPTS, PAI_USER and <lamp>.local, as lamp-lock.sh)")
    ap.add_argument("--media-replay", help="play recorded media_loop.py lines again in the camera and audio panes")
    ap.add_argument("--beside-the-lock", action="store_true",
                    help="watch even while another holds the lamp under lamp-lock.sh (only where the PM said so)")
    ap.add_argument("--replay", help="play recorded lamp lines again (a test of the pages; no lamp, no files)")
    ap.add_argument("--debug", action="store_true",
                    help="read the lamp for Inside the lamp: every message whole, the lamp-only topics too, and the "
                         "camera and microphone, kept 10 minutes in memory only (the owner's visual debugger); "
                         "without it the page says so and nothing is read")
    args = ap.parse_args(argv)
    if args.debug:
        import debug
        DEBUG = debug.Debug()
    if args.replay:
        REPLAY = os.path.abspath(args.replay)
        LAMP = args.lamp or "replay"
    else:
        if not args.lamp or not re.match(A_LAMP, args.lamp):
            ap.error("--lamp lamp-XXXX is needed (a lamp's name: lamp- and letters or digits)")
        LAMP = args.lamp
        SSH = ssh_argv(LAMP, args.ssh)
    BESIDE_LOCK, PORT = args.beside_the_lock, args.port
    if not REPLAY:
        try:
            STAYS = stays_on_the_lamp()
        except (OSError, ValueError) as e:
            sys.exit("serve.py: pai_msgs' STAYS_ON_THE_LAMP can't be read from this checkout (%s): "
                     "not reading the lamp without it" % e)
    STATE = os.path.abspath(os.path.expanduser(args.state or os.path.join("~/.cache/brain-dash", LAMP)))
    private_folder(STATE)
    HUB = Hub()
    global MEDIA
    # The camera and the microphone (section 1 of the page): only with --debug or a media replay, their own
    # session, also only while watched. Without either, /media answers 404 and no session reaches the lamp.
    if args.debug or args.media_replay:
        MEDIA = importlib.import_module("media").Media(
            ssh=SSH, lamp=LAMP, lock_state=lock_state, beside_lock=BESIDE_LOCK, log=log,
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
        if MEDIA is not None:
            MEDIA.stop()
        threading.Thread(target=server.shutdown, daemon=True).start()

    signal.signal(signal.SIGTERM, stop)
    signal.signal(signal.SIGINT, stop)
    threading.Thread(target=HUB.run, daemon=True).start()
    log("serving http://%s:%d/ for %s (pid %d)" % (HOST_ADDR, args.port, LAMP, os.getpid()))
    print("brain-dash: http://%s:%d/ for %s; its log: %s" % (HOST_ADDR, args.port, LAMP,
                                                             "stderr" if REPLAY else os.path.join(STATE, "serve.log")),
          flush=True)
    try:
        server.serve_forever(poll_interval=0.5)
    finally:
        HUB.stop()
        time.sleep(0.3)
        log("stopped")


if __name__ == "__main__":
    main()
