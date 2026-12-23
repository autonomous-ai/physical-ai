#!/usr/bin/env python3
"""serve.py: Brain v3's live dashboard for one lamp, served on this computer and read from the lamp over SSH.

    python3 os/tools/brain-dash/serve.py --lamp lamp-XXXX [--port 8770] [--state DIR] [--ssh CMD]
    python3 os/tools/brain-dash/serve.py --replay FILE.jsonl [--port 8779]      # no lamp: recorded lines

Then open http://127.0.0.1:8770/ (loopback only). It serves live.html, plus:
  /live.json   the latest processed snapshot of the lamp's machine
  /events      server-sent events: the snapshot every ~2 s, and every ~1 s a batch of real messages ("msgs")

The lamp is reached the way os/tools/lamp-lock.sh reaches it: PAI_SSH (the ssh command; default ssh with
BatchMode, a 15 s connect timeout and a keepalive), PAI_SSH_OPTS (extra options, such as -J for a jump host),
PAI_USER (default orangepi), and the host <lamp>.local; or --ssh, a whole command that ends with the host.
The login user needs `sudo -n` on the lamp, as the bench's does. Nothing is installed on the lamp: one SSH
session runs lamp_loop.py (sent on standard input, as the `pai` user, the bus's group) and journal_filter.py
(its source text given to python3 -c, as the login user). Names, states, counts, rates, ids and times only;
see README.md for what leaves the lamp and what never does.

The session runs only while a page is open and watching (its event stream), and ends 60 s after the last one
closes: with nobody watching, nothing runs on the lamp. If it drops, it connects again with backoff (2 s
doubling to 60 s). When lamp_loop.py or journal_filter.py changes, the session is renewed with the new code;
when collect.py, turns.py, boxes.py or programs.py changes, they are reloaded. Neither needs a restart of this server.

At its start it makes the design as data (brain-v3-design.json, by os/tools/brain-v3-design/brain_design.py)
from this checkout's os/docs/brain-v3-contract.md and os/docs/brain-v3.md, so the page draws the design of the
branch you run it from. Its kept files (that design, the last snapshot, and which program was seen sending
which topic) go in --state, by default ~/.cache/brain-dash/<lamp>.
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
RELOADED = ("collect.py", "turns.py", "boxes.py", "programs.py")
GRACE_S = 60            # the session outlives the last watching page by this long
STALL_S = 20            # no line for this long: the session is taken for dead
# The listener leaves the voice's topics alone: with it on them, the first answer audio was 181 ms slower over
# 30 turns each way, so they are judged by their publisher entries instead (README: "The listener").
EXCLUDE = ("voice/", "mic2/")
A_LAMP = r"^lamp-[0-9a-z]+$"
DEFAULT_SSH = "ssh -o BatchMode=yes -o ConnectTimeout=15 -o ServerAliveInterval=5 -o ServerAliveCountMax=3"

STATE = None            # this lamp's folder of kept files (--state)
REPLAY = None           # --replay FILE: lines recorded from lamp_loop.py, played again (a test, no lamp)
LAMP = None
SSH = None              # the ssh command, as a list, the host last
DEBUG = None            # --debug: the visual debugger's memory (debug.Debug), and the listener sends messages whole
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


def make_design(state, repo=REPO):
    """brain-v3-design.json in the state folder, from this checkout's contract and design. A failure is said
    in the log and on the page (the Brain v3 view then says it has no design); the other views go on."""
    sys.path.insert(0, os.path.join(repo, "os", "tools", "brain-v3-design"))
    try:
        import brain_design
        d = brain_design.design(repo)
        d["generated_at"] = now_ms()
        # The Brain view's drawing: the design's own diagram, its boxes holding the design's programs
        # (boxes.py). Without it that view says why; the others go on.
        try:
            import boxes
            with open(os.path.join(repo, "os", "docs", "brain-v3.md")) as f:
                d["diagram"] = boxes.drawing(f.read(), list(d["programs"]))
            if d["diagram"]["unplaced"]:
                log("the Brain view: programs in no box: %s" % ", ".join(d["diagram"]["unplaced"]))
        except Exception as e:
            d["diagram"], d["diagram_error"] = None, "%s: %s" % (type(e).__name__, e)
            log("the Brain view has no drawing: %s" % d["diagram_error"])
        # The Programs view's columns: from the contract's own links, so it follows any drawing (programs.py)
        try:
            import programs
            d["layout"] = programs.layout(d)
        except Exception as e:
            d["layout"], d["layout_error"] = None, "%s: %s" % (type(e).__name__, e)
            log("the Programs view has no layout: %s" % d["layout_error"])
        tmp = os.path.join(state, "brain-v3-design.json.tmp")
        with open(tmp, "w") as f:
            json.dump(d, f, separators=(",", ":"))
        os.replace(tmp, os.path.join(state, "brain-v3-design.json"))
        log("the design: contract %s, commit %s, %d warnings" % (d["source"].get("contract_version"),
                                                                 (d["source"].get("commit") or "?")[:10], len(d["warnings"])))
        return None
    except Exception as e:
        log("no design: %s: %s" % (type(e).__name__, e))
        return "%s: %s" % (type(e).__name__, e)
    finally:
        sys.path.pop(0)


collect = None          # imported in main(), once BRAIN_DASH_STATE is set


def hand_over():
    """What collect.py takes from here: the topics the listener never listens to, so the Brain view shows
    them as not listened, never as silent."""
    collect.PRIVATE = list(EXCLUDE) + list(STAYS) + ["mind/thread"]


def mtimes(names):
    out = []
    for n in names:
        try:
            out.append(os.path.getmtime(os.path.join(HERE, n)))
        except OSError:
            out.append(None)
    return out


class Hub:
    """What every page is served: the last snapshot, the events, the connection, and the message batches."""

    def __init__(self):
        self.cond = threading.Condition()
        self.version = 0
        self.snapshot = None
        self.conn = {"state": "starting", "since": now_ms(), "error": None, "attempt": 0, "retry_at": None}
        self.events = collections.deque(maxlen=300)
        self.msgs = collections.deque(maxlen=8)     # (number, batch) for the streams
        self.msg_n = 0
        self.saved_at = 0
        self.stopping = False
        self.proc = None
        self.model = collect.Model(self)
        self.code_seen = mtimes(RELOADED)
        self.viewers = 0                 # open event streams
        self.watched_at = 0.0            # when a page last watched (or asked for /live.json)
        self.load_last()

    # -- who is watching ---------------------------------------------------------------------------------
    def watch(self, delta=0):
        with self.cond:
            self.viewers += delta
            self.watched_at = time.time()
            self.cond.notify_all()

    def watched(self):
        return self.viewers > 0 or time.time() - self.watched_at < GRACE_S

    # -- the last picture, kept across a restart ----------------------------------------------------
    def last_file(self):
        return os.path.join(STATE, "last.json") if STATE and not REPLAY else None

    def load_last(self):
        path = self.last_file()
        if not path:
            return
        try:
            if time.time() - os.path.getmtime(path) > 6 * 3600:
                return
            with open(path) as f:
                snap = json.load(f)
        except (OSError, ValueError):
            return
        if isinstance(snap, dict) and snap.get("topics"):
            snap["conn"] = self.conn
            snap["restored"] = True
            self.snapshot = snap
            self.version = 1

    def save_last(self, force=False):
        path = self.last_file()
        if not path or (not force and time.time() - self.saved_at < 30):
            return
        with self.cond:
            snap = self.snapshot
        if not snap or not snap.get("topics"):
            return
        snap = {k: v for k, v in snap.items() if k != "turns"}   # when a person talked to the lamp stays in memory
        if isinstance(snap.get("stream"), dict):                 # the lamp's own words (the curious panel) are
            snap["stream"] = {k: v for k, v in snap["stream"].items() if k != "curious"}   # never written down
        self.saved_at = time.time()
        try:
            with open(path + ".tmp", "w") as f:
                json.dump(snap, f, separators=(",", ":"))
            os.replace(path + ".tmp", path)
        except OSError:
            pass

    def event(self, level, kind, text, **extra):
        e = {"t": now_ms(), "level": level, "kind": kind, "text": redact(text)}
        e.update(extra)
        self.events.appendleft(e)

    def publish(self, snap):
        snap["lamp_name"] = LAMP
        with self.cond:
            self.snapshot = snap
            self.version += 1
            self.cond.notify_all()
        self.save_last()

    def publish_msgs(self, batch):
        with self.cond:
            self.msg_n += 1
            self.msgs.append((self.msg_n, batch))
            self.cond.notify_all()

    def set_conn(self, state, error=None, retry_at=None):
        with self.cond:
            self.conn = {"state": state, "since": now_ms(), "error": redact(error) if error else None,
                         "attempt": self.conn.get("attempt", 0), "retry_at": retry_at}
            base = self.snapshot if self.snapshot is not None else {"v": 1}
            self.snapshot = dict(base, conn=self.conn, events=list(self.events)[:200], lamp_name=LAMP)
            self.version += 1
            self.cond.notify_all()

    def reload_model(self):
        """collect.py or turns.py changed: load them again; the pages keep the last snapshot meanwhile."""
        seen = mtimes(RELOADED)
        if seen == self.code_seen:
            return
        self.code_seen = seen
        try:
            importlib.reload(collect.turns)
            importlib.reload(collect.boxes)
            importlib.reload(collect.programs)
            importlib.reload(collect)
            hand_over()
            old = self.model
            self.model = collect.Model(self)
            for keep in ("journey", "decisions", "world"):
                if hasattr(old, keep):
                    setattr(self.model, keep, getattr(old, keep))
            if hasattr(old, "brain") and hasattr(self.model, "brain"):
                # Brain v3's history (who sent what, the lines, the asks) carries over into the new code
                keep = {k: v for k, v in vars(old.brain).items() if k not in ("design", "design_mtime")}
                vars(self.model.brain).update(keep)
            if hasattr(old, "turns") and hasattr(self.model, "turns"):
                vars(self.model.turns).update(vars(old.turns))
            log("collect.py reloaded")
            self.event("info", "dashboard", "dashboard logic reloaded")
        except Exception as e:
            log("collect.py reload failed: %s: %s" % (type(e).__name__, e))

    # -- lines from the lamp -------------------------------------------------------------------------------
    def line(self, raw):
        if raw.get("k") == "m":
            if DEBUG and raw.get("w"):
                DEBUG.wire(raw["w"], now_ms())
            self.model.process_msgs(raw)
        else:
            self.model.process(raw)

    def journal_line(self, text):
        if text.startswith("J {") and text != "J {}":
            try:
                ev = json.loads(text[2:])
                if DEBUG:
                    DEBUG.journal(ev, now_ms())
                self.model.journal(ev)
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
                self.reload_model()
                n += 1
                old_t = raw.get("t")
                raw = dict(raw, t=now_ms(), n=n)
                shift = raw["t"] - old_t if isinstance(old_t, int) else 0
                if raw.get("k") == "m" and isinstance(raw.get("b"), int):
                    raw["b"] += shift                  # a recorded batch, played as if it came now
                    raw["f"] = [[f[0], f[1] + shift] + f[2:] for f in raw.get("f") or []]
                    if raw.get("w"):
                        raw["w"] = [[w[0], w[1] + shift] + w[2:] for w in raw["w"]]
                if n == 1:
                    self.model.reset_session()
                    raw["static"] = {"topics": True, "units": True, "procs": True}
                if raw.get("k") == "J" and isinstance(raw.get("e"), dict):
                    ev = dict(raw["e"])
                    if isinstance(ev.get("at"), int):
                        ev["at"] += shift              # a recorded journal event, as if it came now
                    if DEBUG:
                        DEBUG.journal(ev, now_ms())
                    self.model.journal(ev)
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
                        self.reload_model()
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
                        self.model.reset_session()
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
                continue          # new code: connect again at once; the pages keep their map meanwhile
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
        if path in ("/", "", "/live.html"):
            with open(os.path.join(HERE, "live.html"), "rb") as f:
                self.send_body(200, "text/html; charset=utf-8", f.read())
        elif path == "/live.json":
            HUB.watch(0)
            with HUB.cond:
                snap = HUB.snapshot or {"v": 1, "conn": HUB.conn, "events": [], "lamp_name": LAMP}
            self.send_body(200, "application/json; charset=utf-8", json.dumps(snap, separators=(",", ":")).encode())
        elif path == "/events":
            self.stream()
        elif path == "/debug" and DEBUG:
            with open(os.path.join(HERE, "debug.html"), "rb") as f:
                self.send_body(200, "text/html; charset=utf-8", f.read())
        elif path == "/debug/events" and DEBUG:
            self.debug_stream()
        elif path == "/debug/kept.json" and DEBUG:       # everything kept at once (a screenshot, a test)
            items, _ = DEBUG.since(0)
            self.send_body(200, "application/json; charset=utf-8",
                           ("[" + ",".join("[%d,%s]" % (k, t) for k, t in items) + "]").encode())
        elif path == "/brain-v3-design.json":
            try:
                with open(os.path.join(collect.STATE, "brain-v3-design.json"), "rb") as f:
                    self.send_body(200, "application/json; charset=utf-8", f.read())
            except OSError:
                self.send_body(404, "text/plain", b"no design")
        else:
            self.send_body(404, "text/plain", b"not found")

    def debug_stream(self):
        """The debugger's stream: everything kept (the last 10 minutes) at once, then each newer item; each event
        is a list of [number, [kind, topic, at_ms, body, pid]]."""
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.close_connection = True
        seen = 0
        HUB.watch(+1)
        try:
            self.wfile.write(b"retry: 1000\n\n")
            while not HUB.stopping:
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

    def stream(self):
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Cache-Control", "no-store")
        self.send_header("Connection", "keep-alive")
        self.end_headers()
        self.close_connection = True
        seen = -1
        with HUB.cond:
            msg_seen = HUB.msg_n
        HUB.watch(+1)
        try:
            # a page whose stream drops asks again after 1 s; a ping every 3 s tells it the server is there
            self.wfile.write(b"retry: 1000\n\n")
            while not HUB.stopping:
                with HUB.cond:
                    if HUB.version == seen and HUB.msg_n == msg_seen:
                        HUB.cond.wait(timeout=3)
                    version, snap = HUB.version, HUB.snapshot
                    batches = [b for n, b in HUB.msgs if n > msg_seen]
                    msg_seen = HUB.msg_n
                wrote = False
                for b in batches:
                    self.wfile.write(("event: msgs\ndata: " + json.dumps(b, separators=(",", ":")) + "\n\n").encode())
                    wrote = True
                if version != seen and snap is not None:
                    seen = version
                    self.wfile.write(("data: " + json.dumps(snap, separators=(",", ":")) + "\n\n").encode())
                    wrote = True
                if not wrote:
                    self.wfile.write(b"event: ping\ndata: {}\n\n")
                self.wfile.flush()
        except (BrokenPipeError, ConnectionResetError, OSError):
            return
        finally:
            HUB.watch(-1)


class Server(socketserver.ThreadingMixIn, http.server.HTTPServer):
    daemon_threads = True
    allow_reuse_address = True


def main(argv=None):
    global STATE, REPLAY, LAMP, SSH, HUB, collect, BESIDE_LOCK, PORT, STAYS, DEBUG
    ap = argparse.ArgumentParser(description="Brain v3's live dashboard for one lamp (see the top of this file).")
    ap.add_argument("--lamp", help="the lamp, e.g. lamp-XXXX")
    ap.add_argument("--port", type=int, default=8770)
    ap.add_argument("--state", help="this lamp's kept files (default ~/.cache/brain-dash/<lamp>)")
    ap.add_argument("--ssh", help="the whole ssh command to the lamp, its last word the host "
                                  "(default: PAI_SSH, PAI_SSH_OPTS, PAI_USER and <lamp>.local, as lamp-lock.sh)")
    ap.add_argument("--media-replay", help="play recorded media_loop.py lines again in the camera and audio panes")
    ap.add_argument("--beside-the-lock", action="store_true",
                    help="watch even while another holds the lamp under lamp-lock.sh (only where the PM said so)")
    ap.add_argument("--replay", help="play recorded lamp lines again (a test of the pages; no lamp, no files)")
    ap.add_argument("--debug", action="store_true",
                    help="the visual debugger at /debug: every message whole, the lamp-only topics too, kept "
                         "10 minutes in memory only (the owner's ask)")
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
    os.environ["BRAIN_DASH_STATE"] = STATE
    sys.path.insert(0, HERE)
    collect = importlib.import_module("collect")
    hand_over()
    design_error = make_design(STATE)
    HUB = Hub()
    global MEDIA
    # The camera and audio panes are the visual debugger's: only with --debug (#12590's flag) or a media replay.
    # Without either, /media answers 404 and no session reaches the lamp.
    if vars(args).get("debug") or args.media_replay:
        MEDIA = importlib.import_module("media").Media(
            ssh=SSH, lamp=LAMP, lock_state=lock_state, beside_lock=BESIDE_LOCK, log=log,
            replay=os.path.abspath(args.media_replay) if args.media_replay else None)
    if design_error:
        HUB.event("bad", "dashboard", "no design for the Brain v3 view: " + design_error)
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
        HUB.save_last(force=True)
        time.sleep(0.3)
        log("stopped")


if __name__ == "__main__":
    main()
