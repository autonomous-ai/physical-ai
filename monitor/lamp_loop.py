# lamp_loop.py: the loop serve.py runs on the lamp, as the `pai` user, over one SSH session.
#
# It is sent on standard input (`sudo -n -u pai /usr/bin/python3 -u -`), so nothing is installed on the
# lamp. Every 2 s it prints one JSON line: the bus's topics with their publishers and subscribers, the
# pai-*/lamp-* units, and a small status. Every 1 s it prints the real messages of that second: for each
# topic, the time each message was sent (the kernel's stamp), its size and which process sent it (the
# kernel's credentials). Names, states, counts, rates, ids and times only.
#
# The listener: one subscriber socket per topic, named `dash`, made the way the bus library makes one
# (bound as `.new`, then linked to `.sock`) and removed when the loop ends. Each message is taken with a
# 1-byte buffer and MSG_TRUNC: the kernel says its length, its send time and its sender's pid, and its
# payload is never copied in. A few topics that carry no words are read whole, on the lamp, for a fixed
# list of fields each (numbers, true or false, fixed words, ids, as `pai_msgs` checks them): see FIELDS.
# Nothing else of any message leaves the lamp. Never listened to at all: the topics that stay on the lamp
# (pai_msgs::STAYS_ON_THE_LAMP), the mind's private thread, audio streams, and private services' asks
# (their folder holds a `.private` mark: only their server may listen there).
#
# What it reads, and how:
#   - the bus root /run/pai-bus: directory listings, file times, each publisher's entry (drop counts),
#     each topic's declaration, and the HEADER line of each kept value (source, seq, time). A subscriber
#     is "listening" when connecting to its socket is not refused (connect sends nothing; it is how
#     the bus itself tells). It never removes an entry. It makes one folder only: a private service's
#     `<name>/done/subs`, where the bus's content-free receipts of its calls go (caller's unit, status,
#     sizes, time), when nobody listens there yet; it removes that folder again as it ends, if empty.
#   - a few kept values are parsed for closed fields, and only values from fixed lists leave the lamp:
#     the voice's state, mute and privacy, the build, the room, the light, the speaker, the voice link,
#     and Brain v3's gate, posture, turn, memory ahead and impulses (ids, codes and numbers).
#   - systemd over its D-Bus API, the same calls systemctl makes (ListUnitsByPatterns, Properties.Get),
#     and each unit's cgroup files for memory and CPU. Running `systemctl show` for every unit costs about
#     0.4 s of CPU on this board, so it is not used.
#   - /proc/<pid>/cgroup, comm and stat of the bus's processes, to know each one's unit; and the program
#     path (the first word of /proc/<pid>/cmdline) of each unit's main process: which build it runs.
#   - each runtime drop-in and runtime unit under /run/systemd/system (the Brain v3 trial installs its
#     "B arm" there): its program path and its PAI_* switches (or their spelling before the rename)
#     whose value is a short plain word.
# It exits when its output can't be written for 30 s, when its parent goes, or after 6 hours (serve.py
# then connects again).
import collections
import json
import os
import re
import select
import signal
import socket
import stat
import struct
import sys
import threading
import time

ROOT = "/run/pai-bus"
TRIAL = "/opt/pai-brain-trial/"   # where the Brain v3 trial's programs run from
TICK_S = 2.0             # a full snapshot
BATCH_S = 0.5            # a batch of real messages: the page is to be less than a second behind the robot
# The listener empties its sockets twice a second, in the main loop: the kernel's stamps keep each
# message's exact send time, and what the busiest topic sends meanwhile (~45) is well under a socket's 512.
DASH = "dash"            # this listener's name on the bus
# --exclude PREFIX (repeatable): topic families the listener leaves alone (serve.py's latency rule may ask it)
EXCLUDE = tuple(sys.argv[i + 1] for i, a in enumerate(sys.argv[:-1]) if a == "--exclude")
LEASE_MS = 3000          # the bus's lease: a publisher entry older than this is not live
SLOW_EVERY = 5           # ticks between looks at the subscriber folders (dead subscribers: every tick)
WALK_EVERY = 15          # ticks between walks of the whole topic tree (new or removed topics)
UNITS_EVERY = 4          # ticks between reads of the units
KEPT_EVERY = 5           # ticks between reads of kept values' headers (the listener has every message's time)
STATUS_TOPICS = {"voice/state", "voice/mute", "voice/privacy", "update/status", "room/presence", "room/state",
                 "light/state", "speaker/state", "voice/link",
                 # Brain v3's kept values, read for closed fields (Status.brain)
                 "gate/hold", "gate/senses", "body/posture", "hearing/turn", "memory/ahead", "skills/impulses",
                 "mood/impulses"}
STATIC_EVERY = 15        # ticks between full sends of declarations and unit descriptions
LIFETIME_S = 6 * 3600
HZ = os.sysconf("SC_CLK_TCK")
MARKERS = {"subs", "pubs", "latest", "declaration"}
# Never listened to, never read: what pai_msgs keeps on the lamp (STAYS_ON_THE_LAMP: a person's body sounds,
# what the lamp did and why, how a face seems and its marks, mouth and gaze, what the person is doing), given
# by serve.py as `--stay TOPIC`, each read from pai_msgs' own list in the checkout it runs from (so no tool
# names them, and a topic added there is left alone here at once); and the mind's thread of the talk, the one
# Brain v3 topic with words. Without the list the loop does not run.
STAYS = {sys.argv[i + 1] for i, a in enumerate(sys.argv[:-1]) if a == "--stay"} | {"mind/thread"}


def stays(name):
    """A topic given as `--stay`, or one below a name given with a `/` at its end (each person's own topic)."""
    return name in STAYS or any(name.startswith(x) for x in STAYS if x.endswith("/"))


# --debug (serve.py always gives it): every message of every topic but the sound streams and private services' asks is
# also sent whole, up to WHOLE_MOST bytes, in the batch's "w"; the topics that stay on the lamp too, in this mode only.
# serve.py holds them in memory for 10 minutes, on loopback, and never writes them down. Without it none of that is sent.
DEBUG = "--debug" in sys.argv
# The thread of the talk is private to pai-memory and pai-learn by name (the contract): never read, --debug too.
PRIVATE_THREAD = "mind/thread"
WHOLE_MOST = 16384
SILENT_TYPES = ("/Audio",)   # sound streams: never listened to (the voice's real-time path)
# a service's or an action's own topics: <name>/request, /reply, /done, and an action's goal, cancel, feedback,
# result and status
SERVICE_PART = re.compile(r"/(request|reply|done|feedback|result)$")

VOICE_STATES = {"resting", "listening", "thinking", "speaking"}
MUTED_BY = {"sleep", "button", "restart_guard", "unreadable"}
MUTE_REASONS = {"sleep"}
WORD = re.compile(r"^[a-z][a-z_]{0,23}$")
HEX = re.compile(r"^[0-9a-f]{7,64}$")
SWITCH = re.compile(r"^Environment=\"?((?:PAI|LAMP)_[A-Z0-9_]{1,48})=([A-Za-z0-9_.:-]{1,24})\"?\s*$")
PATH = re.compile(r"^/[A-Za-z0-9_.@+/-]{1,160}$")
UNITNAME = re.compile(r"^[a-z0-9][a-z0-9@_.-]{0,80}\.(service|scope)$")
# pai_msgs's own alphabets (crates/msgs/src/brain_v3.rs): a sentence cannot pass for one of these
ID = re.compile(r"^[A-Za-z0-9_.:@-]{1,64}$")
CODE = re.compile(r"^[a-z0-9_:.-]{1,64}$")
NAME = re.compile(r"^[a-z0-9_./:-]{1,64}$")
SKILL = re.compile(r"^[a-z0-9-]{1,64}$")
TOPICNAME = re.compile(r"^[a-z][a-z0-9_]{0,31}(/[a-z][a-z0-9_]{0,31}){1,8}$")


def same_type(declared, wanted):
    """A type named before the rename (its old prefix) or after it (pai_msgs/X)."""
    return isinstance(declared, str) and declared.split("/", 1)[-1] == wanted.split("/", 1)[-1]

_writing_since = [None]
LISTENER = [None]


def leave(code):
    """End the loop: remove this listener's sockets first (publishers would remove them later anyway)."""
    try:
        if LISTENER[0] is not None:
            LISTENER[0].cleanup()
    finally:
        os._exit(code)


def watchdog():
    parent = os.getppid()
    started = time.monotonic()
    while True:
        time.sleep(5)
        since = _writing_since[0]
        if since is not None and time.monotonic() - since > 30:
            leave(3)
        if os.getppid() != parent:
            leave(4)
        if time.monotonic() - started > LIFETIME_S + 60:
            leave(5)


threading.Thread(target=watchdog, daemon=True).start()


def emit(obj):
    line = json.dumps(obj, separators=(",", ":"))
    _writing_since[0] = time.monotonic()
    try:
        sys.stdout.write(line + "\n")
        sys.stdout.flush()
    except (BrokenPipeError, OSError):
        leave(0)
    _writing_since[0] = None


def read_small(path, most=4096):
    """A whole small file, or None."""
    try:
        fd = os.open(path, os.O_RDONLY)
    except OSError:
        return None
    try:
        data = os.read(fd, most + 1)
    except OSError:
        return None
    finally:
        os.close(fd)
    return data if len(data) <= most else None


def header_line(path):
    """The header (first line) of a message file. The payload after it is never parsed and is dropped."""
    try:
        fd = os.open(path, os.O_RDONLY)
    except OSError:
        return None
    try:
        buf = os.read(fd, 128)
        while b"\n" not in buf and len(buf) < 2048:
            more = os.read(fd, 32)
            if not more:
                break
            buf += more
    except OSError:
        return None
    finally:
        os.close(fd)
    end = buf.find(b"\n")
    if end < 0:
        return None
    head = buf[:end]
    del buf
    try:
        h = json.loads(head)
    except ValueError:
        return None
    if not isinstance(h, dict):
        return None
    return {"src": h.get("source") if isinstance(h.get("source"), str) else None,
            "seq": h.get("seq") if isinstance(h.get("seq"), int) else None,
            "at": h.get("at_unix_ms") if isinstance(h.get("at_unix_ms"), int) else None,
            "exp": h.get("expires_ms") if isinstance(h.get("expires_ms"), int) else None,
            "boot": h.get("boot")[:8] if isinstance(h.get("boot"), str) else None}


def closed_value(path, type_name):
    """Header and parsed payload of a kept value of a closed type, for the whitelisted reads in status()."""
    data = read_small(path, 60000)
    if not data:
        return None, None
    end = data.find(b"\n")
    if end < 0:
        return None, None
    try:
        head = json.loads(data[:end])
        body = json.loads(data[end + 1:])
    except ValueError:
        return None, None
    if not isinstance(head, dict) or not same_type(head.get("type"), type_name) or not isinstance(body, dict):
        return None, None
    return head, body


def probe(path):
    """True when a process holds the subscriber's socket, False when the kernel refuses, None if unknown."""
    s = socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM)
    try:
        s.connect(path)
        return True
    except ConnectionRefusedError:
        return False
    except OSError:
        return None
    finally:
        s.close()


class Alive:
    """Whether a pid exists, asked at most once a tick."""

    def __init__(self):
        self.seen = {}

    def reset(self):
        self.seen = {}

    def __call__(self, pid):
        v = self.seen.get(pid)
        if v is None:
            try:
                os.stat("/proc/%d" % pid)
                v = True
            except OSError:
                v = False
            self.seen[pid] = v
        return v


class Bus:
    def __init__(self):
        self.topics = {}          # name -> (path, set of marker names present)
        self.decl = {}            # name -> dict
        self.subs = {}            # name -> {"m": subs mtime, "socks": {file: [inode, listening, name, pid, n]},
        #                                     "live": [...], "stale": {...}, "pids": set}
        self.pubs = {}            # name -> {"m": pubs mtime, "e": [(path, name, pid)]}
        self.latest = {}          # name -> ((ino, mtime_ns, size), header)
        self.drop_files = {}      # entry path -> ((mtime_ns, size), {subscriber: count})
        self.ticks = 0
        self.decl_changed = True
        self.quiet = {}           # a service topic -> (its last picture, its pids), between slow ticks

    def walk(self):
        found = {}

        def look(d, prefix):
            try:
                with os.scandir(d) as it:
                    entries = [(e.name, e.path, e.is_dir(follow_symlinks=False)) for e in it]
            except OSError:
                return
            names = {n for n, _, _ in entries}
            if prefix and names & MARKERS:
                found[prefix[:-1]] = (d, names & MARKERS)
            for n, p, isdir in entries:
                if isdir and not (prefix and n in MARKERS):
                    look(p, prefix + n + "/")

        look(ROOT, "")
        for gone in [t for t in self.topics if t not in found]:
            for cache in (self.subs, self.pubs, self.latest, self.quiet):
                cache.pop(gone, None)
        old = self.decl
        self.decl = {}
        for name, (p, has) in found.items():
            d = None
            if "declaration" in has:
                data = read_small(p + "/declaration", 4096)
                try:
                    v = json.loads(data) if data else None
                except ValueError:
                    v = None
                if isinstance(v, dict):
                    d = {"ty": v.get("type") if isinstance(v.get("type"), str) else None,
                         "k": v.get("kind") if v.get("kind") in ("latest", "event") else None,
                         "p": v.get("period_ms") if isinstance(v.get("period_ms"), int) else None,
                         "ls": v.get("lifespan_ms") if isinstance(v.get("lifespan_ms"), int) else None}
            self.decl[name] = d
        if old != self.decl:
            self.decl_changed = True
        self.topics = found
        paths = {p for p, _ in found.values()}
        for path in [k for k in self.drop_files if k.rsplit("/pubs/", 1)[0] not in paths]:
            del self.drop_files[path]

    @staticmethod
    def summarize(c):
        live, stale, pids = [], {}, set()
        for ino, listening, sname, pid, n in c["socks"].values():
            if sname == DASH:
                continue          # this dashboard's own listener: not a part of the lamp
            if listening is False:
                stale[sname] = stale.get(sname, 0) + 1
            else:
                live.append([sname, pid, n] if listening else [sname, pid, n, None])
                if pid:
                    pids.add(pid)
        c["live"], c["stale"], c["pids"] = live, stale, pids

    def subscribers(self, name, p, alive, budget, slow):
        """The topic's subscriber sockets: the folder is listed again only when it changed (looked at on
        slow ticks); each tick only asks whether the listening ones' processes are still there."""
        d = p + "/subs"
        c = self.subs.get(name)
        if c is None or slow:
            try:
                m = os.stat(d).st_mtime_ns
            except OSError:
                self.subs.pop(name, None)
                return None
            if c is None or c["m"] != m:
                old = c["socks"] if c else {}
                socks = {}
                try:
                    with os.scandir(d) as it:
                        for e in it:
                            if not e.name.endswith(".sock"):
                                continue
                            try:
                                ino = e.inode()
                                prev = old.get(e.name)
                                if prev and prev[0] == ino:
                                    socks[e.name] = prev
                                    continue
                                if not stat.S_ISSOCK(e.stat(follow_symlinks=False).st_mode):
                                    continue
                            except OSError:
                                continue
                            parts = e.name[:-5].rsplit(".", 2)
                            if len(parts) == 3 and parts[1].isdigit() and parts[2].isdigit():
                                sname, pid, n = parts[0], int(parts[1]), int(parts[2])
                            else:
                                sname, pid, n = e.name[:-5], 0, 0
                            socks[e.name] = [ino, probe(e.path), sname, pid, n]
                except OSError:
                    pass
                c = {"m": m, "socks": socks}
                self.summarize(c)
                self.subs[name] = c
            elif slow and budget[0] > 0:
                # now and then ask the kernel again about a listening socket
                for file, s in c["socks"].items():
                    if s[1] and (s[0] + self.ticks) % 7 == 0 and budget[0] > 0:
                        budget[0] -= 1
                        v = probe(d + "/" + file)
                        if v != s[1]:
                            s[1] = v
                            self.summarize(c)
                            break
        if any(not alive(pid) for pid in c["pids"]):
            for s in c["socks"].values():
                if s[1] and s[3] and not alive(s[3]):
                    s[1] = False          # its process is gone: the kernel would refuse it now
            self.summarize(c)
        return c

    def publishers(self, name, p, now_ms, alive):
        """Each publisher entry with its age; the folder is listed again only when its time changed (an
        entry came, went, or was rewritten with drop counts); a refresh only touches the entry."""
        d = p + "/pubs"
        try:
            m = os.stat(d).st_mtime_ns
        except OSError:
            self.pubs.pop(name, None)
            return [], {}
        c = self.pubs.get(name)
        if c is None or c["m"] != m:
            entries = []
            try:
                for file in os.listdir(d):
                    parts = file.split(".")
                    if len(parts) == 3 and parts[0] and parts[1].isdigit() and len(parts[2]) == 16:
                        entries.append((d + "/" + file, parts[0], int(parts[1])))
            except OSError:
                pass
            c = self.pubs[name] = {"m": m, "e": entries}
        out, drops = [], {}
        for path, sname, pid in c["e"]:
            try:
                st = os.stat(path)
            except OSError:
                continue
            age = now_ms - st.st_mtime_ns // 1_000_000
            out.append([sname, pid, int(age), 1 if alive(pid) else 0])
            if st.st_size > 0 and age <= LEASE_MS:
                key = (st.st_mtime_ns, st.st_size)
                cached = self.drop_files.get(path)
                if cached and cached[0] == key:
                    counts = cached[1]
                else:
                    counts = {}
                    data = read_small(path, 16384) or b""
                    for line in data.decode("ascii", "replace").splitlines():
                        w = line.split(" ")
                        if len(w) == 2 and w[0] and w[1].isdigit() and not w[0].startswith(DASH + "."):
                            counts[w[0]] = int(w[1])
                    self.drop_files[path] = (key, counts)
                for sub, n in counts.items():
                    drops[sub] = drops.get(sub, 0) + n
        out.sort(key=lambda r: r[2])
        return out[:10], drops

    def kept(self, name, p):
        path = p + "/latest"
        try:
            st = os.stat(path)
        except OSError:
            self.latest.pop(name, None)
            return None, None
        key = (st.st_ino, st.st_mtime_ns, st.st_size)
        cached = self.latest.get(name)
        if cached and cached[0] == key:
            return cached[1], key
        h = header_line(path)
        self.latest[name] = (key, h)
        return h, key

    def snapshot(self, now_ms, alive, with_static):
        slow = self.ticks % SLOW_EVERY == 0
        if self.ticks % WALK_EVERY == 0:
            self.walk()
        self.ticks += 1
        budget = [6]
        topics, pids, keys = {}, set(), {}
        static = with_static or self.decl_changed
        for name in sorted(self.topics):
            p, has = self.topics[name]
            # a service's or an action's own topics (about half the bus) change seldom: looked at on slow ticks
            if not slow and not static and SERVICE_PART.search(name) and name in self.quiet:
                t, tp = self.quiet[name]
                topics[name] = t
                pids |= tp
                continue
            t = {}
            tp = set()
            if "pubs" in has:
                pubs, drops = self.publishers(name, p, now_ms, alive)
                if pubs:
                    t["pub"] = pubs
                    for r in pubs:
                        if r[3]:
                            tp.add(r[1])
                if drops:
                    t["dr"] = drops
            if "subs" in has:
                c = self.subscribers(name, p, alive, budget, slow)
                if c is not None:
                    if c["live"]:
                        t["sub"] = c["live"]
                        tp |= c["pids"]
                    if c["stale"]:
                        t["st"] = c["stale"]
            pids |= tp
            if "latest" in has and (name in STATUS_TOPICS or (self.ticks - 1) % KEPT_EVERY == 0 or name not in self.latest):
                lat, key = self.kept(name, p)
            elif "latest" in has:
                cached = self.latest.get(name)
                lat, key = (cached[1], cached[0]) if cached else (None, None)
            if "latest" in has:
                if lat is not None:
                    t["lat"] = [lat["src"], lat["seq"], lat["at"], lat["exp"], lat["boot"]]
                    keys[name] = key
            if static:
                d = self.decl.get(name)
                if d:
                    t.update(d)
            topics[name] = t
            if SERVICE_PART.search(name):
                self.quiet[name] = ({k: v for k, v in t.items() if k not in ("ty", "k", "p", "ls")}, tp)
        self.decl_changed = False
        return topics, pids, keys, static



# ---- the listener ----------------------------------------------------------------------------------------
SO_TIMESTAMP = getattr(socket, "SO_TIMESTAMP", 29)
SO_PASSCRED = getattr(socket, "SO_PASSCRED", 16)
SCM_CREDENTIALS = getattr(socket, "SCM_CREDENTIALS", 2)
STAMP = struct.Struct("qq").unpack_from
CRED = struct.Struct("iII").unpack_from
VOICE = ("resting", "listening", "thinking", "speaking")
ACTORS = ("voice", "body", "light", "actions", "skills", "tasks")
# world/events' kinds (pai_msgs::WorldEventKind)
WORLD_EVENTS = ("arrived", "left", "paused", "touch", "outcome", "hand_on", "hand_off", "face_came", "face_gone",
                "known", "facing", "facing_away", "near", "moved_back", "talking", "talking_over", "conversation",
                "conversation_over", "room_quiet", "room_busy", "air", "task_began", "task_ended", "muted", "unmuted",
                "slide_shut", "slide_open", "quiet_hours", "quiet_hours_over", "health",
                "laughed", "called", "faced_line", "hand_raised", "sudden_sound")
OPENINGS = ("away", "busy", "settled", "arrived", "paused", "to_me")


def _enum(*values):
    return lambda v: v if isinstance(v, str) and v in values else None


def _number(lo, hi, integer=False):
    def check(v):
        if isinstance(v, bool) or not isinstance(v, (int, float)) or (integer and not isinstance(v, int)):
            return None
        if not lo <= v <= hi:
            return None
        return v if isinstance(v, int) else round(v, 3)
    return check


def _boolean(v):
    return v if isinstance(v, bool) else None


def _ident(v):
    return v if isinstance(v, str) and re.match(r"^[a-z_]{1,32}$", v) else None


def _match(rx):
    return lambda v: v if isinstance(v, str) and rx.match(v) else None


_id, _code, _name, _unit, _topic = _match(ID), _match(CODE), _match(NAME), _match(UNITNAME), _match(TOPICNAME)
_us = _number(0, 2 ** 63, True)


def _obj(rules):
    """A nested object: only its allowed fields."""
    return lambda v: (pick(rules, v) or None) if isinstance(v, dict) else None


def _list(most, check):
    """A list of at most `most` items, each checked (an item that fails is dropped)."""
    def run(v):
        if not isinstance(v, list):
            return None
        out = [x for x in (check(i) for i in v[:most]) if x is not None]
        return out
    return run


def pick(rules, body):
    out = {}
    for key, check in rules.items():
        if key in body:
            v = check(body[key])
            if v is not None:
                out[key] = v
    return out


OUTCOME = {"ask": _id, "cause": _id, "who": _enum(*ACTORS), "what": _name,
           "outcome": _enum("did", "dropped", "failed", "cut"), "why": _code, "by": _name, "at_us": _us,
           "took_ms": _number(0, 10 ** 9, True)}
# Topic -> {field: check}. Only these fields of these topics leave the lamp; everything else of a message is
# dropped here. Brain v3's are the contract's (docs/brain-v3-contract.md: "no topic carries a person's words
# or a name, except the private mind/thread"), taken as pai_msgs checks them: ids, codes, names, numbers.
# Left out on purpose: hearing/line's `who` (a person's slot), world/state's people's tracks, world/events'
# `ref` (a face's track, for most kinds; an outcome's ask is in robot/outcome already) and the
# feeling it carries (`self.mood.felt` stays on the lamp, pai_msgs::FIELDS_STAY_ON_THE_LAMP).
FIELDS = {
    "voice/state": {"state": _enum(*VOICE)},
    "voice/timing": {"state": _enum(*VOICE), "event": _enum("state", "scheduled", "interrupted", "cancelled", "finished"),
                     "request": _number(0, 10 ** 12, True), "first_audio_us": _number(0, 10 ** 12, True)},
    "voice/turn": {"request": _number(0, 10 ** 12, True), "verdict": _enum("answered", "held_back")},
    "name/heard": {"score": _number(0, 1)},
    "policy/decisions": {"about": _ident, "choice": _ident, "probability": _number(0, 1), "by": _ident,
                         "took_ms": _number(0, 600000, True),
                         "impulse": _id, "verdict": _enum("go", "wait", "dropped"), "why": _code,
                         "to": _enum("skill", "mind"), "opening": _enum(*OPENINGS), "deadline_ms": _number(0, 10 ** 7, True)},
    "world/state": {"people_in_view": _number(0, 255, True), "known_in_view": _number(0, 255, True),
                    "facing_lamp": _number(0, 255, True), "someone_talking": _boolean,
                    "talking_to": _enum("lamp", "each_other", "unknown"), "voices_recent": _number(0, 2, True),
                    "lamp_last_spoke_ms_ago": _number(0, 10 ** 12, True),
                    "lamp_last_spoke_kind": _enum("answer", "reminder", "greeting", "other"),
                    "conversation_open": _boolean, "window_left_ms": _number(0, 20000, True),
                    "tasks_running": _number(0, 65535, True), "privacy": _enum("open", "closed", "unknown"),
                    "muted": _boolean, "quiet_hours": _boolean, "room": _enum("unknown", "quiet", "busy"),
                    # Brain v3's world view (contract: "No words")
                    "here": _obj({"someone": _boolean, "since_us": _us}),
                    "turn": _obj({"state": _enum("speaking", "pausing", "ended", "resumed"), "since_us": _us}),
                    "people": _list(4, _obj({"known": _boolean, "near": _boolean, "facing": _boolean,
                                             "speaking": _boolean, "here_s": _number(0, 10 ** 7, True)})),
                    "self": _obj({"posture": _obj({"stand": _enum("folded", "rising", "standing", "folding"),
                                                   "share": _number(0, 100, True)}),
                                  "health": _code,
                                  "needs": _obj({"company": _number(0, 1), "rest": _number(0, 1), "curiosity": _number(0, 1)}),
                                  "mood": _obj({"awake": _number(-1, 1), "energy": _number(-1, 1), "warmth": _number(-1, 1)}),
                                  "last": _list(8, _obj({"ask": _id, "cause": _id, "act": _name,
                                                         "outcome": _enum("did", "dropped", "failed", "cut"), "why": _code})),
                                  "doing": _list(8, _obj({"who": _enum(*ACTORS), "what": _name, "since_us": _us})),
                                  "waiting": _list(8, _obj({"kind": _code, "since_us": _us}))}),
                    "hold": _list(16, _obj({"scope": _code, "why": _code}))},
    # Brain v3's events: the chain of one line, by id (the why tool's links)
    "hearing/line": {"line": _id, "final": _boolean,
                     "called": _obj({"open": _boolean, "why": _enum("name", "window", "touch", "computer")}),
                     "start_us": _us},
    "mind/decision": {"id": _id, "cause": _enum("line", "moment", "repair"), "cause_id": _id,
                      "acts": _list(8, _obj({"actor": _enum(*ACTORS), "verb": _name, "setting": _code})),
                      "said": _boolean, "quiet": _code},
    "robot/outcome": OUTCOME,
    # The stream's state for the Stream view: asleep or awake, and the lamp's needs. Never `felt`, which stays on
    # the lamp (pai_msgs::FIELDS_STAY_ON_THE_LAMP): only the fields named here leave it.
    "mood/state": {"asleep": _boolean,
                   "needs": _obj({"company": _number(0, 1), "rest": _number(0, 1), "curiosity": _number(0, 1)})},
    # pai-thought's own sleep, which replaces mood/state's (the one rule: asleep after 15 minutes with nobody):
    # asleep or awake, and since when. thought/mood's `felt` is not listed: a feeling stays on the lamp, as
    # mood/state's does, until the contract says otherwise.
    "thought/state": {"asleep": _boolean, "since_us": _us},
    "world/events": {"kind": _enum(*WORLD_EVENTS), "at_us": _us},
    "learn/notes": {"after": _id, "what": _enum("repeated", "corrected", "cut_in", "left", "thanked", "went_on"),
                    "within_ms": _number(0, 10 ** 8, True)},
}
# A private service's receipt (`<name>/done`, pai_bus::service: "never copy error text, ids or application
# data into receipts"): which unit called, how it went, the sizes and the time.
RECEIPT = {"service": _topic, "unit": _unit, "status": _enum("ok", "refused", "error", "dropped"),
           "request_bytes": _number(0, 10 ** 8, True), "reply_bytes": _number(0, 10 ** 8, True),
           "elapsed_us": _number(0, 10 ** 11, True)}


# What pai-act said to each ask, and what holds each part now. No program needs to hear either, and without them no act
# shows what became of it, so this listens there as to a receipt topic: pai-act then sends each to one listener.
# And a forget is always heard, whoever else listens: the page and its server let go of all they hold.
FOR_THE_PAGE = ("act/turns", "act/now", "memory/forgot", "memory/forgot_one")


def is_receipt(name, decl):
    """A private service's receipt topic: `<name>/done`, declared as pai_msgs/ServiceDone."""
    return name.endswith("/done") and bool(decl) and same_type(decl.get("ty"), "pai_msgs/ServiceDone")


# The Stream screen's curious panel (the PM's 10:35 on #12464): what the lamp noticed, asked and learned, in its
# own words. `thought/step` stays on the lamp otherwise (STAYS_ON_THE_LAMP); this listener alone reads it, on the
# lamp, and only these leave: the `seeing` answer, each `note` action's text, and each of the lamp's own talks (a
# `talk` answering nobody). Never `listening`, `people` or `habits` (what it heard and whom it saw), never a talk
# answering a person's line, a task (a person's ask), or anything else of the step. serve.py keeps none of it.
CURIOUS_TOPIC = "thought/step"
TEXT_MOST = 480


def _text(v):
    """The lamp's own short text: one line, at most TEXT_MOST bytes, control characters taken out."""
    if not isinstance(v, str):
        return None
    v = re.sub(r"[\x00-\x1f\x7f]+", " ", v).strip()
    if not v or len(v.encode()) > TEXT_MOST:
        return None
    return v


def _own_action(v):
    if not isinstance(v, dict):
        return None
    if v.get("kind") == "note":
        what = _text(v.get("what"))
        return {"kind": "note", "what": what} if what else None
    if v.get("kind") == "talk" and not v.get("answers"):
        what = _text(v.get("what"))
        return {"kind": "talk", "what": what} if what else None
    return None


CURIOUS = {"id": _id, "answers": _obj({"seeing": _text}), "actions": _list(8, _own_action)}
# A forget (`memory/forgot`, the contract's "every other part lets its own go too") clears the panel: only that it
# came leaves, never whose (a forget of everyone has no field at all, so the fact itself is the message).
FORGOT_TOPIC = "memory/forgot"
FORGOT = {}


def rules_for(topic, receipt):
    if topic == CURIOUS_TOPIC:
        return CURIOUS
    if topic == FORGOT_TOPIC:
        return FORGOT
    if topic in FIELDS:
        return FIELDS[topic]
    return RECEIPT if receipt else None


def parsed(payload):
    """One message's JSON object, or None."""
    try:
        body = json.loads(payload)
    except ValueError:
        return None
    return body if isinstance(body, dict) else None


def allowed(rules, body):
    """The allowed fields of one message, or None. Everything else is dropped here."""
    if rules is FORGOT:
        return {"forgot": True}
    return pick(rules, body)


class Listener:
    """One `dash` subscriber socket per topic; each message's send time, size and sender, never its payload
    (but for the fields above)."""

    def __init__(self):
        self.pid = os.getpid()
        self.ep = select.epoll()
        # re-entrant: a signal handled while the main loop drains runs cleanup on the same thread
        self.lock = threading.RLock()
        self.socks = {}          # topic -> (socket, path)
        self.by_fd = {}          # fd -> (topic, socket, rules)
        self.n = 0
        self.times = {}          # topic -> [ms, ...] this batch
        self.sizes = {}          # topic -> bytes this batch
        self.senders = {}        # topic -> {pid: messages} this batch
        self.fields = []         # [topic, ms, {fields}, pid] this batch
        self.wholes = []         # [topic, ms, {message}, pid] this batch, with --debug only
        self.last_wholes = []    # the batch take() last handed over
        self.tiny = bytearray(1)
        self.whole = bytearray(wire_most() + 1)
        self.failed = {}         # topic -> why it could not be subscribed
        self.skipped = {}        # topic -> why it is left alone (stays on the lamp, private, audio, nobody listens)
        self.made = set()        # `<name>/done/subs` folders this listener made, removed again if empty
        self.stopped = False

    def skip_reason(self, name, tpath, decl):
        if name == PRIVATE_THREAD:
            return "private"                    # private to its two readers by name, in every mode
        if stays(name) and name != CURIOUS_TOPIC and not DEBUG:
            return "stays_on_the_lamp"
        if EXCLUDE and name.startswith(EXCLUDE):
            return "excluded"
        if decl and isinstance(decl.get("ty"), str) and decl["ty"].endswith(SILENT_TYPES):
            return "audio"
        # a private service: only its server may listen to its asks; its replies go to the caller alone
        stem = name.rsplit("/", 1)
        if len(stem) == 2 and stem[1] in ("request", "reply"):
            if os.path.exists(ROOT + "/" + stem[0] + "/request/subs/.private"):
                return "private"
        return None

    def subscribe(self, topic, tpath, receipt=False, opens=False):
        subs = tpath + "/subs"
        made = False
        if not os.path.isdir(subs):
            if not (receipt or opens):
                self.skipped[topic] = "nobody_listens"     # nothing is sent to a topic nobody listens to
                return
            try:                                            # listen as `pai-bus tap` would
                os.mkdir(subs, 0o770)
                os.chmod(subs, 0o770 | (os.stat(tpath).st_mode & 0o2000))
                made = True
            except FileExistsError:
                pass
            except OSError as e:
                self.failed[topic] = type(e).__name__
                return
        self.skipped.pop(topic, None)
        stem = "%s.%d.%d" % (DASH, self.pid, self.n)
        self.n += 1
        birth, path = "%s/%s.new" % (subs, stem), "%s/%s.sock" % (subs, stem)
        s = socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM)
        try:
            s.setsockopt(socket.SOL_SOCKET, SO_PASSCRED, 1)     # before the bind: every message says its sender
            s.bind(birth)
            os.chmod(birth, 0o660)
            s.setsockopt(socket.SOL_SOCKET, SO_TIMESTAMP, 1)
            s.setblocking(False)
            os.link(birth, path)
        except OSError as e:
            s.close()
            try:
                os.unlink(birth)
            except OSError:
                pass
            self.failed[topic] = type(e).__name__
            if made:
                self.rmdir(subs)
            return
        finally:
            try:
                os.unlink(birth)
            except OSError:
                pass
        if made:
            self.made.add(subs)
        self.socks[topic] = (s, path)
        self.by_fd[s.fileno()] = (topic, s, rules_for(topic, receipt))
        self.ep.register(s.fileno(), select.EPOLLIN)
        self.failed.pop(topic, None)

    @staticmethod
    def others_listen(tpath):
        """Some program other than a dashboard has a socket in the topic's `subs/`."""
        try:
            return any(f.endswith(".sock") and not f.startswith(DASH + ".") for f in os.listdir(tpath + "/subs"))
        except OSError:
            return False

    @staticmethod
    def rmdir(d):
        try:
            os.rmdir(d)          # only when empty: a subscriber that came meanwhile keeps it
        except OSError:
            pass

    def unsubscribe(self, topic):
        s, path = self.socks.pop(topic)
        self.by_fd.pop(s.fileno(), None)
        try:
            self.ep.unregister(s.fileno())
        except OSError:
            pass
        try:
            os.unlink(path)
        except OSError:
            pass
        s.close()

    def sync(self, topics, decl):
        """Listen to every topic on the bus it may listen to, and stop listening to ones gone from it."""
        with self.lock:
            if self.stopped:
                return
            for name, (tpath, has) in topics.items():
                why = self.skip_reason(name, tpath, decl.get(name))
                if why:
                    self.skipped[name] = why
                    if name in self.socks:
                        self.unsubscribe(name)
                    continue
                receipt, opens = is_receipt(name, decl.get(name)), name in FOR_THE_PAGE
                if not (receipt or opens) and not self.others_listen(tpath):
                    # nobody but this view would read it: listening would only make its publisher send more
                    self.skipped[name] = "nobody_listens"
                    if name in self.socks:
                        self.unsubscribe(name)
                    continue
                s = self.socks.get(name)
                if s is not None and not os.path.exists(s[1]):
                    self.unsubscribe(name)          # a publisher took it for dead: listen again
                    s = None
                if s is None and len(self.socks) < 400:
                    self.subscribe(name, tpath, receipt, opens)
            for name in [t for t in self.socks if t not in topics]:
                self.unsubscribe(name)
            for name in [t for t in self.skipped if t not in topics]:
                del self.skipped[name]

    def drain(self):
        with self.lock:
            if self.stopped:
                return
            for fd, _ in self.ep.poll(0):
                entry = self.by_fd.get(fd)
                if entry is None:
                    continue
                topic, s, rules = entry
                whole = rules is not None or DEBUG
                times = self.times.setdefault(topic, [])
                senders = self.senders.setdefault(topic, {})
                add = times.append
                recv = s.recvmsg_into
                bufs, flag = ([self.whole], 0) if whole else ([self.tiny], socket.MSG_TRUNC)
                total = 0
                while True:
                    try:
                        n, anc, flags, _ = recv(bufs, 128, flag)
                    except (BlockingIOError, InterruptedError):
                        break
                    except OSError:
                        break
                    ms, pid = None, 0
                    for level, kind, data in anc:
                        if level != socket.SOL_SOCKET:
                            continue
                        if kind == SO_TIMESTAMP and len(data) >= 16:
                            sec, usec = STAMP(data)
                            ms = sec * 1000 + usec // 1000
                        elif kind == SCM_CREDENTIALS and len(data) >= 12:
                            pid = CRED(data)[0]
                    if ms is None:
                        ms = int(time.time() * 1000)
                    add(ms)
                    senders[pid] = senders.get(pid, 0) + 1
                    total += n
                    if whole and n <= len(self.whole):
                        raw = bytes(self.whole[:n])
                        cut = raw.find(b"\n")
                        sent = DEBUG and (n - cut - 1 <= WHOLE_MOST or topic == Happened.TOPIC)
                        body = parsed(raw[cut + 1:]) if cut >= 0 and (sent or rules is not None) else None
                        f = allowed(rules, body) if body is not None and rules is not None else None
                        if sent and body is not None:
                            self.wholes.append([topic, ms, body, pid])
                        del raw, body
                        if f:
                            self.fields.append([topic, ms, f, pid])
                if total:
                    self.sizes[topic] = self.sizes.get(topic, 0) + total

    def take(self):
        """This batch's messages: {topic: [times]}, {topic: bytes}, {topic: {pid: n}}, [[topic, time, fields, pid]]."""
        with self.lock:
            times, sizes, senders, fields = self.times, self.sizes, self.senders, self.fields
            self.times, self.sizes, self.senders, self.fields = {}, {}, {}, []
            self.last_wholes, self.wholes = self.wholes, []
        return ({t: v for t, v in times.items() if v}, sizes,
                {t: {str(p): n for p, n in v.items()} for t, v in senders.items() if v}, fields)

    def cleanup(self):
        with self.lock:
            self.stopped = True
            for topic in list(self.socks):
                try:
                    self.unsubscribe(topic)
                except Exception:
                    pass
            for d in list(self.made):
                self.rmdir(d)


class Happened:
    """world/state carries the whole list of what happened each time: every entry goes to the page once, by its number.
    One from before a forget never goes: a list sent before pai-world let go of it may come after the forget. Of the
    pages of memory beside it only their size goes: what a model was given of them is in the day's record. `signals` stays
    behind: each of them is a message of its own, which goes to the page as it was said."""
    TOPIC = "world/state"

    def __init__(self):
        self.last = self.forgot_us = 0

    def once(self, wholes, mono_less_unix_ms):
        """The batch's messages, each world with only the entries that are new in it, and with none when there are none."""
        for topic, ms, _, _ in wholes:
            if topic in ("memory/forgot", "memory/forgot_one"):
                self.forgot_us = max(self.forgot_us, (ms + mono_less_unix_ms) * 1000)
        out = []
        for topic, ms, body, pid in wholes:
            if topic == self.TOPIC and "signals" in body:
                body = {k: v for k, v in body.items() if k != "signals"}
            if topic == self.TOPIC and body.get("memory") is not None:
                body = dict(body, memory={"bytes": len(json.dumps(body["memory"], ensure_ascii=False).encode())})
            if topic == self.TOPIC and "happened" in body:
                told = body["happened"] if isinstance(body["happened"], dict) else {}
                all_ = [e for e in told.get("entries") or [] if isinstance(e, dict) and type(e.get("n")) is int]
                # the list's own number is the last one given: the newest entry's falls when a forget takes entries out
                newest = told["n"] if type(told.get("n")) is int else max((e["n"] for e in all_), default=self.last)
                if newest < self.last:
                    self.last = 0               # the robot started again, and its count with it
                new = [e for e in all_ if e["n"] > self.last and not (type(e.get("at_us")) is int and e["at_us"] <= self.forgot_us)]
                self.last = newest
                body = {k: v for k, v in body.items() if k != "happened"}
                if new:
                    body["happened"] = {"n": newest, "entries": new}
            out.append([topic, ms, body, pid])
        return out


def wire_most():
    return 60000


class Units:
    SD = "org.freedesktop.systemd1"

    def __init__(self):
        import dbus  # python3-dbus, on the image
        self.bus = dbus.SystemBus()
        self.static = {}     # unit -> slowly changing fields
        self.dynamic = {}    # unit -> {"pid", "nr"}
        self.cg = {}         # unit -> cgroup path
        self.state = {}      # unit -> (active, sub)
        self.procs = {}      # unit -> [pids], refreshed every few ticks
        self.rr = 0
        self.ticks = 0
        self.static_changed = True
        self.exe = {}        # main pid -> the program it runs (the first word of its command line)

    def exe_of(self, pid):
        """The program path a process runs, as its command line's first word: /opt/pai-brain-trial/bin/...
        for the Brain v3 trial, the product's own path otherwise. Never its arguments."""
        v = self.exe.get(pid)
        if v is None:
            data = read_small("/proc/%d/cmdline" % pid, 4096) or b""
            first = data.split(b"\0", 1)[0].decode("utf-8", "replace")
            v = first if PATH.match(first) else ""
            self.exe[pid] = v
        return v

    def get(self, path, iface, prop):
        try:
            return self.bus.call_blocking(self.SD, path, "org.freedesktop.DBus.Properties", "Get", "ss",
                                          (iface, prop), timeout=5)
        except Exception:
            return None

    def fetch_static(self, name, path, desc, load):
        iface = self.SD + ".Unit"
        ufs = self.get(path, iface, "UnitFileState")
        trig = self.get(path, iface, "TriggeredBy")
        cond = self.get(path, iface, "ConditionResult")
        d = {"desc": desc[:120], "load": load, "ufs": str(ufs) if ufs is not None else None,
             "trig": sorted(str(x) for x in trig) if trig is not None else [],
             "cond": bool(cond) if cond is not None else None}
        if name.endswith(".service"):
            ty = self.get(path, self.SD + ".Service", "Type")
            d["type"] = str(ty) if ty is not None else None
        if self.static.get(name) != d:
            self.static[name] = d
            self.static_changed = True

    def fetch_dynamic(self, name, path, with_cgroup):
        if not name.endswith(".service"):
            return
        iface = self.SD + ".Service"
        pid = self.get(path, iface, "MainPID")
        nr = self.get(path, iface, "NRestarts")
        self.dynamic[name] = {"pid": int(pid) if pid is not None else None,
                              "nr": int(nr) if nr is not None else None}
        if with_cgroup or name not in self.cg:
            cg = self.get(path, iface, "ControlGroup")
            self.cg[name] = str(cg) if cg else None

    def snapshot(self, alive, with_static):
        units = self.bus.call_blocking(self.SD, "/org/freedesktop/systemd1", self.SD + ".Manager",
                                       "ListUnitsByPatterns", "asas", ([], ["pai*", "lamp*"]), timeout=5)
        rows = []
        listed = [(str(u[0]), str(u[1]), str(u[2]), str(u[3]), str(u[4]), str(u[6])) for u in units]
        refresh = {}
        for name, desc, load, active, sub, path in listed:
            before = self.state.get(name)
            if name not in self.static or before != (active, sub):
                self.fetch_static(name, path, desc, load)
                refresh[name] = (path, True)
            elif name.endswith(".service"):
                pid = (self.dynamic.get(name) or {}).get("pid")
                if pid and not alive(pid):
                    refresh[name] = (path, True)      # its main process went: a restart or a stop
        svc = [(n, p) for n, _, _, _, _, p in listed if n.endswith(".service")]
        if svc:
            self.rr = (self.rr + 1) % len(svc)
            refresh.setdefault(svc[self.rr][0], (svc[self.rr][1], False))
        for name, (path, with_cgroup) in refresh.items():
            self.fetch_dynamic(name, path, with_cgroup)
        read_procs = self.ticks % 2 == 0
        self.ticks += 1
        for name, desc, load, active, sub, path in listed:
            self.state[name] = (active, sub)
            dy = self.dynamic.get(name, {})
            row = {"id": name, "a": active, "s": sub}
            if dy.get("pid") is not None:
                row["pid"] = dy["pid"]
            if dy.get("nr") is not None:
                row["nr"] = dy["nr"]
            if dy.get("pid"):
                exe = self.exe_of(dy["pid"])
                if exe:
                    row["exe"] = exe
            cg = self.cg.get(name)
            if cg and active in ("active", "activating", "deactivating", "reloading"):
                base = "/sys/fs/cgroup" + cg
                m = read_small(base + "/memory.current", 64)
                if m and m.strip().isdigit():
                    row["mem"] = int(m)
                c = read_small(base + "/cpu.stat", 2048)
                if c:
                    i = c.find(b"usage_usec ")
                    if i >= 0:
                        row["cpu_us"] = int(c[i + 11:].split(b"\n", 1)[0])
                if read_procs:
                    procs = read_small(base + "/cgroup.procs", 8192)
                    self.procs[name] = [int(x) for x in procs.split() if x.isdigit()][:32] if procs else []
                if self.procs.get(name):
                    row["procs"] = self.procs[name]
            if with_static or self.static_changed:
                row.update(self.static.get(name, {}))
            rows.append(row)
        sent_static = with_static or self.static_changed
        self.static_changed = False
        live = {d.get("pid") for d in self.dynamic.values()}
        for pid in [p for p in self.exe if p not in live]:
            del self.exe[pid]
        return rows, sent_static


class Procs:
    """pid -> unit, process name and start time, kept for the process's life."""

    def __init__(self):
        self.cache = {}
        self.btime = 0
        try:
            for line in open("/proc/stat"):
                if line.startswith("btime "):
                    self.btime = int(line.split()[1])
        except OSError:
            pass

    def info(self, pid):
        v = self.cache.get(pid)
        if v is not None:
            return v
        unit = None
        try:
            for line in (read_small("/proc/%d/cgroup" % pid, 4096) or b"").decode().splitlines():
                path = line.strip().split(":", 2)[-1]
                for part in reversed(path.split("/")):
                    if part.endswith((".service", ".scope")):
                        unit = part
                        break
                if unit:
                    break
            comm = (read_small("/proc/%d/comm" % pid, 64) or b"").decode().strip()[:32]
            raw = (read_small("/proc/%d/stat" % pid, 4096) or b"").decode()
            rest = raw[raw.rindex(")") + 2:].split()
            start = int((self.btime + int(rest[19]) / HZ) * 1000)
        except (OSError, ValueError, IndexError, UnicodeDecodeError):
            return None
        v = [unit, comm, start]
        self.cache[pid] = v
        return v

    def prune(self, keep):
        for pid in [p for p in self.cache if p not in keep]:
            del self.cache[pid]


class Status:
    def __init__(self):
        self.keys = {}
        self.values = {}
        self.overrides = []
        self.ticks = 0

    def closed(self, slot, topic, type_name, key, read):
        if key is not None and self.keys.get(slot) == key:
            return
        self.keys[slot] = key
        head, body = closed_value(ROOT + "/" + topic + "/latest", type_name)
        if body is None:
            self.values.pop(slot, None)
            return
        at = head.get("at_unix_ms") if isinstance(head.get("at_unix_ms"), int) else None
        v = read(body, at, head)
        if v is None:
            self.values.pop(slot, None)
        else:
            self.values[slot] = v

    @staticmethod
    def runtime_units():
        """The runtime drop-ins and units under /run/systemd/system (the Brain v3 trial's "B arm" is installed
        there): for each, the program its ExecStart runs (its first word only) and its PAI_* switches (or their old spelling)
        whose value is a short plain word. Nothing else of the file leaves the lamp."""
        out = []
        base = "/run/systemd/system"
        try:
            names = sorted(os.listdir(base))
        except OSError:
            return out

        def read(path):
            data = read_small(path, 16384)
            if data is None:
                return None
            o = {"exec": None, "env": {}, "user": None}
            for line in data.decode("utf-8", "replace").splitlines():
                line = line.strip()
                if line.startswith("ExecStart="):
                    first = line[len("ExecStart="):].lstrip("@-:+!").split()
                    o["exec"] = first[0][:160] if first and PATH.match(first[0]) else None
                elif line.startswith("User="):
                    u = line[5:].strip()
                    o["user"] = u if re.match(r"^[a-z_][a-z0-9_-]{0,31}$", u) else None
                mm = SWITCH.match(line)
                if mm:
                    o["env"][mm.group(1)] = mm.group(2)
            return o

        for d in names:
            if d.endswith(".d") and UNITNAME.match(d[:-2] if d[:-2].endswith((".service", ".scope")) else "x"):
                try:
                    confs = sorted(f for f in os.listdir(base + "/" + d) if f.endswith(".conf"))
                except OSError:
                    continue
                for f in confs:
                    o = read("%s/%s/%s" % (base, d, f))
                    if o is not None and re.match(r"^[A-Za-z0-9_.@-]{1,64}\.conf$", f):
                        o.update({"unit": d[:-2], "file": f, "runtime": False})
                        out.append(o)
            elif d.endswith(".service") and UNITNAME.match(d):
                o = read(base + "/" + d)
                if o is not None:
                    o.update({"unit": d, "file": None, "runtime": True})
                    out.append(o)
        return out

    def snapshot(self, keys):
        def voice(body, at, head):
            v = body.get("state")
            return {"state": v if v in VOICE_STATES else "unknown", "at": at}

        def mute(body, at, head):
            m = {"muted": body.get("muted") is True, "control": body.get("control") is True,
                 "hears_name": body.get("hears_name") is True, "at": at,
                 "exp": head.get("expires_ms") if isinstance(head.get("expires_ms"), int) else None}
            if body.get("muted_by") in MUTED_BY:
                m["by"] = body["muted_by"]
            if body.get("reason") in MUTE_REASONS:
                m["reason"] = body["reason"]
            return m

        def privacy(body, at, head):
            pm = body.get("physical_muted")
            return {"permitted": body.get("permitted") is True,
                    "physical_muted": pm if isinstance(pm, bool) else None,
                    "no_slide": body.get("no_slide") is True, "at": at}

        def build(body, at, head):
            b = {"at": at}
            running = body.get("running")
            if isinstance(running, dict):
                if isinstance(running.get("sequence"), int):
                    b["seq"] = running["sequence"]
                c = running.get("commit")
                if isinstance(c, str) and HEX.match(c):
                    b["commit"] = c[:9]
            now = body.get("now")
            if isinstance(now, str) and WORD.match(now):
                b["now"] = now
            return b

        self.closed("voice", "voice/state", "pai_msgs/VoiceState", keys.get("voice/state"), voice)
        self.closed("mute", "voice/mute", "pai_msgs/VoiceMute", keys.get("voice/mute"), mute)
        self.closed("privacy", "voice/privacy", "pai_msgs/MicrophonePrivacy", keys.get("voice/privacy"), privacy)
        self.closed("build", "update/status", "pai_msgs/UpdateStatus", keys.get("update/status"), build)

        def fixed(rules):
            def read(body, at, head):
                out = pick(rules, body)
                out["at"] = at
                exp = head.get("expires_ms")
                if isinstance(exp, int):
                    out["exp"] = exp
                return out
            return read
        self.closed("presence", "room/presence", "pai_msgs/RoomPresence", keys.get("room/presence"), fixed({"someone": _boolean}))
        self.closed("room", "room/state", "pai_msgs/RoomState", keys.get("room/state"), fixed({"state": _enum("unknown", "quiet", "busy")}))
        self.closed("light", "light/state", "pai_msgs/Light", keys.get("light/state"), fixed({"on": _boolean, "level": _number(0, 255, True)}))
        self.closed("speaker", "speaker/state", "pai_msgs/SpeakerState", keys.get("speaker/state"), fixed({"muted": _boolean}))
        self.closed("link", "voice/link", "pai_msgs/VoiceLink", keys.get("voice/link"),
                    fixed({"state": _enum("ready", "unavailable"),
                           "reason": _enum("timeout", "authentication", "limited", "server", "transport", "protocol", "local")}))
        # Brain v3's kept values (contract: no words), for closed fields
        self.closed("gate_hold", "gate/hold", "pai_msgs/GateHold", keys.get("gate/hold"),
                    fixed({"scopes": _list(16, _code), "why": _code}))
        self.closed("gate_senses", "gate/senses", "pai_msgs/GateSenses", keys.get("gate/senses"),
                    fixed({"open": _boolean, "why": _code}))
        self.closed("posture", "body/posture", "pai_msgs/BodyPosture", keys.get("body/posture"),
                    fixed({"stand": _enum("folded", "rising", "standing", "folding"), "share": _number(0, 100, True),
                           "moving": _boolean}))
        self.closed("turn", "hearing/turn", "pai_msgs/HearingTurn", keys.get("hearing/turn"),
                    fixed({"line": _id, "state": _enum("speaking", "pausing", "ended", "resumed"), "since_us": _us}))
        self.closed("ahead", "memory/ahead", "pai_msgs/MemoryAhead", keys.get("memory/ahead"),
                    fixed({"line": _id, "known": _boolean, "state": _enum("recalling", "ready", "none"),
                           "entries": _number(0, 10 ** 6, True), "took_ms": _number(0, 10 ** 7, True)}))
        impulses = fixed({"impulses": _list(16, _obj({"id": _id, "skill": _match(SKILL),
                                                      "kind": _enum("owed", "moment", "own"), "words": _boolean,
                                                      "plain": _boolean, "since_us": _us, "until_us": _us}))})
        self.closed("impulses", "skills/impulses", "pai_msgs/Impulses", keys.get("skills/impulses"), impulses)
        # the lamp's own needs' impulses: the same shape, on pai-mood's own topic (contract: mood/impulses)
        self.closed("mood_impulses", "mood/impulses", "pai_msgs/Impulses", keys.get("mood/impulses"), impulses)
        if self.ticks % 5 == 0:
            self.overrides = self.runtime_units()
        self.ticks += 1
        out = dict(self.values)
        out["overrides"] = self.overrides
        out["root"] = ROOT
        return out


def main():
    if len(STAYS) < 2:
        sys.stderr.write("lamp_loop: no --stay list from serve.py: not listening without it\n")
        sys.exit(2)
    alive = Alive()
    bus = Bus()
    units = Units()
    procs = Procs()
    status = Status()
    happened = Happened()
    listener = Listener()
    LISTENER[0] = listener
    for sig in (signal.SIGTERM, signal.SIGHUP, signal.SIGINT):
        signal.signal(sig, lambda *_: leave(0))
    host = socket.gethostname()[:40]
    started = time.monotonic()
    cpu_start = time.process_time()
    n = 0
    beat = 0
    next_at = time.monotonic()
    sent_pids = set()
    recent = {}          # pid -> when it last sent a message the listener took
    sent_skipped = None
    sec = {}
    synced_walk = -1
    while time.monotonic() - started < LIFETIME_S:
        beat += 1
        # every batch: the real messages since the last one
        try:
            listener.drain()
        except Exception:
            pass
        times, sizes, senders, fields = listener.take()
        if times or fields:
            base = min(min(v) for v in times.values()) if times else int(time.time() * 1000)
            batch = {"k": "m", "t": int(time.time() * 1000), "b": base,
                     "m": {t: [ms - base for ms in v] for t, v in times.items()},
                     "z": sizes, "s": senders, "f": fields}
            if DEBUG and listener.last_wholes:
                batch["w"] = happened.once(listener.last_wholes, time.monotonic_ns() // 1000000 - int(time.time() * 1000))
            emit(batch)
            now_m = time.monotonic()
            for v in senders.values():
                for p in v:
                    if p != "0":
                        recent[int(p)] = now_m            # a sender's unit is told on the next snapshot
        if beat % int(TICK_S / BATCH_S) == 1:
            c0 = time.process_time()
            now_ms = int(time.time() * 1000)
            alive.reset()
            with_static = n % STATIC_EVERY == 0
            topics, pids, keys, bus_static = bus.snapshot(now_ms, alive, with_static)
            if bus.ticks != synced_walk and (bus.ticks - 1) % WALK_EVERY == 0:
                synced_walk = bus.ticks
                listener.sync(bus.topics, bus.decl)  # listen to every topic the walk found
            c1 = time.process_time()
            unit_rows, unit_static, uerr = None, False, None
            if n % UNITS_EVERY == 0:
                try:
                    unit_rows, unit_static = units.snapshot(alive, n % (UNITS_EVERY * 8) == 0)
                except Exception as e:  # systemd unreachable for a moment: send the bus anyway
                    uerr = type(e).__name__
            c2 = time.process_time()
            for d in units.dynamic.values():
                if d.get("pid"):
                    pids.add(d["pid"])
            for pid in [p for p, at in recent.items() if time.monotonic() - at > 120]:
                del recent[pid]
            pids |= {p for p in recent if alive(p)}
            # Each process's unit, name and start: all of them now and then, else only the new ones.
            pinfo = {}
            for pid in pids:
                v = procs.info(pid)
                if v and (with_static or pid not in sent_pids):
                    pinfo[str(pid)] = v
                    sent_pids.add(pid)
            procs.prune(pids)
            sent_pids &= pids
            st = status.snapshot(keys)
            c3 = time.process_time()
            n += 1
            try:
                rss_kb = int(open("/proc/self/statm").read().split()[1]) * os.sysconf("SC_PAGE_SIZE") // 1024
            except (OSError, ValueError):
                rss_kb = None
            total = time.process_time() - cpu_start
            snap = {"v": 1, "k": "s", "n": n, "t": now_ms, "mono_ms": now_ms - int(time.time() * 1000)
                    + time.monotonic_ns() // 1000000, "host": host, "tick_s": TICK_S,
                    "static": {"topics": bus_static, "units": unit_static, "procs": with_static},
                    "loop": {"cpu_s": round(total, 3), "up_s": round(time.monotonic() - started, 2),
                             "rss_kb": rss_kb, "pid": os.getpid(), "sec_ms": sec,
                             "listening": len(listener.socks), "not_listening": len(listener.failed),
                             "left_alone": dict(collections.Counter(listener.skipped.values())),
                             "failed": dict(collections.Counter(listener.failed.values()))},
                    "topics": topics, "procs": pinfo, "alive": sorted(pids), "status": st}
            if unit_rows is not None:
                snap["units"] = unit_rows
            sk = dict(listener.skipped)
            if sk != sent_skipped or with_static:
                snap["skipped"] = sk                 # which topics the listener leaves alone, and why
                sent_skipped = sk
            if uerr:
                snap["units_error"] = uerr
            emit(snap)
            c4 = time.process_time()
            # last tick's cost by section, in ms of CPU: bus, units, procs+status, json+write
            sec = {"bus": round((c1 - c0) * 1000, 1), "units": round((c2 - c1) * 1000, 1),
                   "status": round((c3 - c2) * 1000, 1), "emit": round((c4 - c3) * 1000, 1)}
            try:
                listener.drain()             # keep the sockets short after the slower work
            except Exception:
                pass
        next_at += BATCH_S
        delay = next_at - time.monotonic()
        if delay < 0.05:
            next_at = time.monotonic() + BATCH_S
            delay = BATCH_S
        time.sleep(delay)
    leave(0)

if __name__ == "__main__":     # also from standard input, as serve.py sends it
    main()
