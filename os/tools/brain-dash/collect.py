"""collect.py: what serve.py makes of the lamp's lines. serve.py reloads it when it changes, so a fix here
needs no restart of the server. Names, states, counts, rates, ids and times only.

Brain v3 (the page's first view): the class Brain at the end compares the design (brain-v3-design.json, which
serve.py makes at its start with os/tools/brain-v3-design/brain_design.py from this checkout's contract and
design) with what the lamp does, link by link, ask by ask, and puts the newest heard line together step by
step. The Turns view's rows come from turns.py."""
import collections
import json
import os
import re
import time

import boxes
import programs
import reply_times
import turns

# Where this lamp's kept files go (serve.py's --state): the design as data and who was seen sending what.
STATE = os.environ.get("BRAIN_DASH_STATE") or os.path.dirname(os.path.abspath(__file__))
# Topics always drawn bright, whatever their rate: what a person would call the lamp's thinking and doing.
ALWAYS_BRIGHT = ("voice/heard", "voice/said", "voice/line", "policy/decisions", "world/state", "name/heard")
BRIGHT_FAMILIES = ("actions/", "skills/", "tasks/")

LEASE_MS = 3000


def now_ms():
    return int(time.time() * 1000)



# The voice's answered / held-back reasons, as the old Inside view words them (codes come from the lamp).
REASON_WORDS = {
    "held": {"not_called": "not called “Hey Lamp”, and no conversation going on", "nobody_spoke": "nobody spoke to the lamp",
             "short_sound": "just a short sound", "own_echo": "its own echo",
             "busy_new": "a busy room, and nothing showed it was called", "talked_about": "talked about, not to",
             "someone_else": "someone else's line", "asleep": "asleep for the night", "day_used": "its day is nearly used",
             "other_answer": "someone else's answer", "no_words": "no words heard", "other": "another reason"},
    "played": {"hey_lamp": "“Hey Lamp” at its start, or a tap", "within_20s": "within 20 s of its last answer",
               "after_call": "within 15 s of “Hey Lamp”",
               "name_near": "its name, close to the lamp", "name_room": "its name, heard in the room",
               "text_called": "the words show it was called", "going_on": "a conversation is going on",
               "lamp_began": "the lamp began this turn", "not_busy": "the room is not busy",
               "trusted": "a trusted conversation", "other": "another reason"},
}


class Journey:
    """The latest voice turn, step by step (woke, listening, heard, thinking, first, speaking, resting), from the
    voice's states on the bus and the journal's codes, with the lamp's own times. Numbers and fixed words only."""
    ORDER = ["woke", "listening", "heard", "thinking", "first", "speaking", "resting"]

    def __init__(self, keep=8):
        self.keep, self.current, self.recent, self.voice, self.serial = keep, None, [], None, 0

    def _open(self, at):
        if self.current and not self.current.get("ended"):
            self._close()
        self.serial += 1
        self.current = {"id": self.serial, "startedAt": at, "request": None, "steps": {}, "verdict": None, "ended": False}

    def _close(self):
        if self.current:
            self.current["ended"] = True
            self.recent.insert(0, self.current)
            del self.recent[self.keep:]
            self.current = None

    def _step(self, kind, at, **extra):
        if self.current and kind not in self.current["steps"]:
            self.current["steps"][kind] = dict({"at": at}, **extra)

    def _stale(self, at):
        cur = self.current
        if not cur:
            return False
        last = max([st["at"] for st in cur["steps"].values()] + [cur["startedAt"]])
        return at - last > 30000

    def on_voice_state(self, state, at):
        if state == self.voice:
            return
        self.voice = state
        if self.current and self._stale(at):
            self._close()
        if state == "listening" and (not self.current or self.current.get("ended")):
            self._open(at)
        if not self.current:
            return
        if state in ("listening", "thinking", "speaking"):
            self._step(state, at)
        elif state == "resting" and self.current["steps"]:
            self._step("resting", at)
            self._close()

    def on_event(self, ev):
        kind, at = ev["k"], ev["at"]
        if self.current and self._stale(at):
            self._close()
        if kind == "woke":
            last = self.recent[0] if self.recent and not self.current else None
            if last and "woke" not in last["steps"]:
                times = [st["at"] for st in last["steps"].values()] + [last["startedAt"]]
                if min(times) - 3000 <= at <= max(times):
                    last["steps"]["woke"] = {"at": at, "score": ev.get("score")}
                    return
            if not self.current or self.current["steps"].get("heard") or "resting" in self.current["steps"]:
                self._open(at)
            self._step("woke", at, score=ev.get("score"))
            return
        request = ev.get("request")
        if self.current is None:
            if self.recent and self.recent[0].get("request") in (None, request):
                turn = self.recent[0]
            else:
                return
        else:
            turn = self.current
        if turn.get("request") is None:
            turn["request"] = request
        elif request is not None and turn["request"] != request:
            if turn is self.current:
                self._open(at)
                turn = self.current
                turn["request"] = request
            else:
                return
        steps = turn["steps"]
        if kind == "heard" and "heard" not in steps:
            steps["heard"] = {"at": at, "words": ev["words"], "lastMs": ev["last_ms"]}
        elif kind == "first" and "first" not in steps:
            steps["first"] = {"at": at, "ms": ev["ms"], "fixed": ev.get("fixed", False)}
        elif kind == "stt":
            turn["sttMs"] = ev["ms"]
        elif kind == "verdict":
            words = REASON_WORDS["played" if ev["played"] else "held"]
            turn["verdict"] = {"played": ev["played"], "reason": words.get(ev.get("reason"), words["other"]), "at": at}
            # One "Hey Lamp" can open a line the voice splits in two: it lets the second out as called by the same
            # name. Its woke step is that name hearing, carried from the line before.
            if ev.get("played") and ev.get("reason") in ("hey_lamp", "after_call") and "woke" not in steps:
                for prev in self.recent:
                    w = prev.get("steps", {}).get("woke")
                    if w and 0 <= at - w["at"] <= 15000:
                        steps["woke"] = dict(w, carried=True)
                        break

    def on_turn(self, fields, at):
        for turn in [self.current] + self.recent:
            if turn and turn.get("request") == fields.get("request"):
                if not turn.get("verdict") and fields.get("verdict"):
                    turn["verdict"] = {"played": fields["verdict"] == "answered", "reason": None, "at": at}
                return

    def snapshot(self):
        def view(turn):
            if not turn:
                return None
            return {k: turn.get(k) for k in ("id", "request", "startedAt", "ended", "steps", "verdict", "sttMs")}
        return {"current": view(self.current), "recent": [view(t) for t in self.recent], "voice": self.voice}

class Model:
    def __init__(self, hub):
        self.hub = hub
        self.reset_session()

    def reset_session(self):
        self.msg_hist = {}        # topic -> deque of (lamp ms of a batch, messages, bytes): real counts
        self.minute = {}          # topic -> the last 60 batches' (lamp ms, messages): is it a steady stream?
        self.msg_last = {}        # topic -> lamp ms of its last real message
        self.journey = getattr(self, "journey", None) or Journey()
        self.decisions = getattr(self, "decisions", None) or collections.deque(maxlen=12)
        self.world = getattr(self, "world", None)
        self.listening = False    # the lamp's listener has sent at least one batch
        self.decl = {}            # topic -> {"ty","k","p","ls"}
        self.unit_static = {}     # unit -> static fields
        self.units = []           # last unit rows, merged
        self.unit_prev_cpu = {}   # unit -> (lamp t ms, cpu_us)
        self.unit_cpu_pct = {}
        self.unit_since = {}      # unit -> lamp ms of the last state change seen
        self.procs = {}           # pid -> [unit, comm, start_ms]
        self.samples = {}         # topic -> deque of (t, src, boot, seq)
        self.drops_prev = {}      # topic -> total
        self.drop_flash = {}      # topic -> (until ms, last delta, subscribers)
        self.drop_note_at = {}    # topic -> last drop event ms
        self.active_until = {}    # topic -> lamp ms until which it counts as active
        self.first_seen = {}      # topic -> mac ms
        self.changed = {}         # topic -> (mac ms, what)
        self.prev = None          # previous processed topics, by name
        self.prev_units = None
        self.pub_live_since = {}  # (topic, pid) -> lamp ms
        self.announced_gone = {}  # topic -> True when a "gone/quiet" was said
        self.alive_pids = set()   # pids the lamp loop saw alive this tick (on the bus, or a unit's main)
        self.quiet_pending = {}   # (topic, pid) -> (lamp ms it went quiet, bus name), not yet said
        self.visitor_seen = {}    # shell tool name -> {"at": last said, "topics": since then}
        self.last_live = {}       # topic -> pids that last published it live
        self.lost_since = {}      # topic -> lamp ms it lost every publisher while being read
        self.seen_sub_pids = set()
        self.cpu_hist = collections.deque(maxlen=40)   # (up_s, cpu_s)
        self.loop_first = None
        self.last_status = None
        self.ticks = 0
        self.brain = getattr(self, "brain", None) or Brain()      # kept across sessions, like the voice turns
        self.turns = getattr(self, "turns", None) or turns.Turns()  # the Turns view's lines and own starts
        self.replies = getattr(self, "replies", None) or reply_times.Replies()  # the Reply time view's stage lines
        self.skipped = {}         # topic -> why the lamp's listener leaves it alone

    def process(self, raw):
        t = raw["t"]
        self.ticks += 1
        recv = now_ms()
        static = raw.get("static") or {}
        topics_raw = raw.get("topics") or {}
        if static.get("topics"):
            for name, tr in topics_raw.items():
                self.decl[name] = {"ty": tr.get("ty"), "k": tr.get("k"), "p": tr.get("p"), "ls": tr.get("ls")}
        if static.get("procs"):
            self.procs = {}
        for pid, v in (raw.get("procs") or {}).items():
            self.procs[int(pid)] = v
        if "alive" in raw:
            self.alive_pids = set(raw["alive"])
            for pid in [p for p in self.procs if p not in self.alive_pids]:
                del self.procs[pid]
        # units
        if "units" in raw:
            rows = raw["units"]
            prev_units = {u["id"]: u for u in self.units} if self.units else {}
            merged = []
            for r in rows:
                uid = r["id"]
                if "desc" in r or "ufs" in r:
                    self.unit_static[uid] = {k: r.get(k) for k in ("desc", "load", "ufs", "trig", "cond", "type")}
                m = dict(self.unit_static.get(uid, {}))
                m.update(r)
                cpu = r.get("cpu_us")
                if cpu is not None:
                    pc = self.unit_prev_cpu.get(uid)
                    if pc and t > pc[0] and cpu >= pc[1]:
                        self.unit_cpu_pct[uid] = round((cpu - pc[1]) / 1000.0 / (t - pc[0]) * 100, 2)
                    self.unit_prev_cpu[uid] = (t, cpu)
                else:
                    self.unit_prev_cpu.pop(uid, None)
                    self.unit_cpu_pct.pop(uid, None)
                if uid in self.unit_cpu_pct:
                    m["cpu_pct"] = self.unit_cpu_pct[uid]
                old = prev_units.get(uid)
                if old is None or (old.get("a"), old.get("s")) != (r.get("a"), r.get("s")):
                    self.unit_since[uid] = t if old is not None else None
                m["since"] = self.unit_since.get(uid)
                merged.append(m)
            if self.units:
                self.unit_events(prev_units, merged)
            self.units = merged
        # topics
        out = {}
        for name, tr in topics_raw.items():
            d = self.decl.get(name) or {}
            kind = d.get("k") or ("latest" if "lat" in tr else None)
            pubs = []
            for sname, pid, age, alive in tr.get("pub", []):
                state = "live" if age <= LEASE_MS else ("dormant" if alive else "gone")
                pi = self.procs.get(pid) if alive else None
                pubs.append({"name": sname, "pid": pid, "age": age, "state": state,
                             "unit": pi[0] if pi else None})
            subs = []
            for s in tr.get("sub", []):
                pi = self.procs.get(s[1])
                subs.append({"name": s[0], "pid": s[1], "n": s[2], "unit": pi[0] if pi else None,
                             "unknown": len(s) > 3})
            live_pub = any(p["state"] == "live" for p in pubs)
            state = "live" if live_pub else ("dormant" if any(p["state"] == "dormant" for p in pubs) else "nopub")
            # lost: it was live this session, every process that published it is gone, and someone still reads it
            if live_pub:
                self.last_live[name] = {p["pid"] for p in pubs if p["state"] == "live"}
                self.lost_since.pop(name, None)
            elif (state == "nopub" and subs and name in self.last_live
                    and not (self.last_live[name] & self.alive_pids)):
                self.lost_since.setdefault(name, t)
            else:
                self.lost_since.pop(name, None)
            topic = {"name": name, "kind": kind, "type": d.get("ty"), "period_ms": d.get("p"),
                     "lifespan_ms": d.get("ls"), "state": state, "pubs": pubs, "subs": subs,
                     "stale": tr.get("st", {}), "lost_since": self.lost_since.get(name)}
            # the kept value: last message, rate from its sequence numbers
            lat = tr.get("lat")
            dseq = None
            rate = None
            if lat:
                src, seq, at, exp, boot = lat
                age = (t - at) if isinstance(at, int) else None
                topic["lat"] = {"src": src, "seq": seq, "age": age, "exp": exp, "boot": boot,
                                "expired": bool(exp is not None and age is not None and age > exp + 50)}
                q = self.samples.setdefault(name, collections.deque(maxlen=12))
                if q and q[-1][0] == t:
                    pass
                else:
                    if q and (q[-1][1] != src or q[-1][2] != boot or (seq or 0) < (q[-1][3] or 0)):
                        q.clear()       # another publisher instance: its count starts again
                    if q and isinstance(seq, int) and isinstance(q[-1][3], int):
                        dseq = seq - q[-1][3]
                    q.append((t, src, boot, seq))
                if len(q) >= 2 and isinstance(q[-1][3], int) and isinstance(q[0][3], int) and q[-1][0] > q[0][0]:
                    rate = round((q[-1][3] - q[0][3]) * 1000.0 / (q[-1][0] - q[0][0]), 3)
                if dseq:
                    self.active_until[name] = t + 10_000
            if self.listening:
                topic["steady"] = self.steady(name, t)
                rr = self.real_rate(name, t)
                rate = rr if rr is not None else 0.0
                last = self.msg_last.get(name)
                topic["last_msg_age"] = (t - last) if last else None
                if last and t - last < 10_000:
                    self.active_until[name] = last + 10_000
                q = self.msg_hist.get(name)
                topic["bytes_s"] = round(sum(x[2] for x in q if t - x[0] <= 10_500) / 10.0) if q else 0
            topic["dseq"] = dseq
            topic["rate"] = rate
            if self.listening or kind == "latest" or lat:
                topic["active"] = self.active_until.get(name, 0) > t
            else:
                topic["active"] = live_pub
            # drops
            dr = tr.get("dr") or {}
            total = sum(dr.values())
            prevt = self.drops_prev.get(name)
            ddrops = total - prevt if prevt is not None and total >= prevt else 0
            self.drops_prev[name] = total
            topic["drops"] = total
            topic["drops_by"] = dr
            topic["ddrops"] = ddrops
            if ddrops > 0:
                self.drop_flash[name] = (t + 6000, ddrops, sorted(dr))
                if recv - self.drop_note_at.get(name, 0) > 30_000:
                    self.drop_note_at[name] = recv
                    self.hub.event("bad", "drops", "%d dropped on %s (a reader's queue was full)" % (ddrops, name), topic=name)
            fl = self.drop_flash.get(name)
            topic["drop_flash"] = bool(fl and fl[0] > t)
            if name not in self.first_seen:
                self.first_seen[name] = recv
                if self.prev is not None:
                    self.hub.event("info", "topic", "new topic: %s" % name, topic=name)
            topic["first_seen"] = self.first_seen[name]
            out[name] = topic
        if self.prev is not None:
            self.topic_events(self.prev, out, t)
            for name in self.prev:
                if name not in out:
                    self.hub.event("warn", "topic", "topic gone: %s" % name, topic=name)
        for name, topic in out.items():
            ch = self.changed.get(name)
            topic["changed_at"], topic["changed_what"] = (ch if ch else (None, None))
        self.prev = out
        # the loop's own cost on the lamp
        loop = raw.get("loop") or {}
        if "cpu_s" in loop and "up_s" in loop:
            self.cpu_hist.append((loop["up_s"], loop["cpu_s"]))
            if self.loop_first is None and loop["up_s"] > 5:
                self.loop_first = (loop["up_s"], loop["cpu_s"])
        cpu_pct = None
        if len(self.cpu_hist) >= 2 and self.cpu_hist[-1][0] > self.cpu_hist[0][0]:
            a, b = self.cpu_hist[0], self.cpu_hist[-1]
            cpu_pct = round((b[1] - a[1]) / (b[0] - a[0]) * 100, 2)
        cpu_session = None
        if self.loop_first and loop.get("up_s", 0) > self.loop_first[0] + 10:
            cpu_session = round((loop["cpu_s"] - self.loop_first[1]) / (loop["up_s"] - self.loop_first[0]) * 100, 2)
        st = raw.get("status") or {}
        self.status_events(st)
        if isinstance(raw.get("skipped"), dict):
            self.skipped = raw["skipped"]
        try:
            brain = self.brain.snapshot(t, out, self.units, st, self.procs, self.skipped)
        except Exception as e:  # the old views go on whatever happens here
            brain = {"error": "%s: %s" % (type(e).__name__, e)}
        try:
            self.turns.kept(st)
            turn_rows = self.turns.snapshot(t)
        except Exception as e:
            turn_rows = {"error": "%s: %s" % (type(e).__name__, e)}
        try:
            replies = self.replies.snapshot(t)
        except Exception as e:
            replies = {"error": "%s: %s" % (type(e).__name__, e)}
        snap = {
            "v": 1,
            "conn": self.hub.conn,
            "lamp": {"host": raw.get("host"), "t": t, "n": raw.get("n"), "tick_s": raw.get("tick_s", 2), "recv": recv},
            "loop": {"cpu_pct": cpu_pct, "cpu_pct_session": cpu_session, "rss_kb": loop.get("rss_kb"),
                     "sec_ms": loop.get("sec_ms"), "up_s": loop.get("up_s")},
            "status": st,
            "topics": [out[k] for k in sorted(out)],
            "units": self.units,
            "procs": {str(k): {"unit": v[0], "comm": v[1], "start": v[2]} for k, v in self.procs.items()},
            "units_error": raw.get("units_error"),
            "events": list(self.hub.events)[:200],
            "journey": self.journey.snapshot(),
            "decisions": list(self.decisions)[:6],
            "world": self.world,
            "listening": self.listening,
            "brain": brain,
            "turns": turn_rows,
            "replies": replies,
        }
        self.hub.publish(snap)

    def process_msgs(self, raw):
        """One second of real messages from the lamp's listener: {topic: [ms after base]}, sizes, fields."""
        lt, base = raw.get("t"), raw.get("b")
        if not isinstance(lt, int) or not isinstance(base, int):
            return
        self.listening = True
        sizes = raw.get("z") or {}
        for topic, offs in (raw.get("m") or {}).items():
            if not offs:
                continue
            q = self.msg_hist.setdefault(topic, collections.deque(maxlen=12))
            q.append((lt, len(offs), sizes.get(topic, 0)))
            m = self.minute.setdefault(topic, collections.deque(maxlen=60))
            m.append((lt, len(offs)))
            self.msg_last[topic] = base + max(offs)
        try:
            self.brain.msgs(raw, base)
        except Exception:
            pass
        for item in raw.get("f") or []:
            try:
                topic, at, fields = item[0], item[1], item[2]
            except (TypeError, ValueError, IndexError):
                continue
            if not isinstance(fields, dict):
                continue
            try:
                self.turns.field(topic, at, fields)
            except Exception:
                pass
            if topic == "voice/state" and fields.get("state"):
                self.journey.on_voice_state(fields["state"], at)
            elif topic == "voice/turn":
                self.journey.on_turn(fields, at)
            elif topic == "policy/decisions":
                self.decisions.appendleft(dict(fields, at=at, src="bus"))
            elif topic == "world/state":
                self.world = dict(fields, at=at)
        ws, asks = {}, []
        try:
            for topic, by in (raw.get("s") or {}).items():
                progs = sorted({self.brain.pid_prog.get(int(p)) or "pid " + p for p in by})
                ws[topic] = progs
                if topic.endswith("/request") and topic != "/request":
                    off = min((raw.get("m") or {}).get(topic) or [0])
                    for prog in progs:
                        asks.append([re.sub(r"/(goal/)?request$", "", topic), prog, base + off])
            for item in raw.get("f") or []:
                if isinstance(item, list) and len(item) >= 3 and str(item[0]).endswith("/done") and isinstance(item[2], dict) and item[2].get("unit"):
                    asks.append([re.sub(r"/goal$", "", item[2].get("service") or ""), program_of_unit(item[2]["unit"]), item[1]])
        except Exception:
            pass
        self.hub.publish_msgs({"lt": lt, "recv": now_ms(), "b": base, "m": raw.get("m") or {}, "ws": ws, "asks": asks})

    def journal(self, ev):
        """One journal event, cut on the lamp to numbers and fixed codes."""
        kind = ev.get("k")
        self.replies.journal(ev)      # live, read again, or the day's history: each stage line once
        if ev.get("day"):
            return                    # the day's history is for the Reply time view only
        self.brain.journal(ev)
        self.turns.journal(ev)
        if ev.get("back") or kind in ("mline", "mdecision"):
            return                # the last 15 minutes, read again at a session's start: for the trace only
        if ev.get("hist"):
            return
        if kind in ("woke", "heard", "first", "stt", "verdict"):
            self.journey.on_event(ev)
        elif kind == "decision":
            self.decisions.appendleft({"about": ev.get("about"), "choice": ev.get("choice"), "probability": ev.get("probability"),
                                       "by": ev.get("by"), "took_ms": ev.get("took_ms"), "number": ev.get("number"),
                                       "at": ev.get("at"), "src": "journal"})
        elif kind == "outcome":
            for d in self.decisions:
                if d.get("number") == ev.get("number"):
                    d["outcome"] = {"spoke": ev.get("spoke"), "spoke_after_ms": ev.get("spoke_after_ms")}
                    break

    def steady(self, name, t):
        """A topic that has run at 10 a second or more through the last minute, second by second."""
        if name in ALWAYS_BRIGHT or name.startswith(BRIGHT_FAMILIES):
            return False
        m = self.minute.get(name)
        if not m or len(m) < 50 or t - m[0][0] < 50_000:
            return False
        recent = [n for at, n in m if t - at <= 61_000]
        # 9.5: a 10-a-second stream measures 9.5 to 10.1 over a minute of one-second batches
        return len(recent) >= 50 and sum(recent) / 60.0 >= 9.5 and sum(1 for n in recent if n >= 5) >= len(recent) - 3

    def real_rate(self, name, t):
        q = self.msg_hist.get(name)
        if not q:
            return None
        window = [x for x in q if t - x[0] <= 10_500]
        if not window:
            return 0.0
        span = max(1.0, (t - window[0][0]) / 1000.0 + 1.0)
        return round(sum(x[1] for x in window) / span, 3)

    def unit_events(self, prev, rows):
        for r in rows:
            uid = r["id"]
            old = prev.get(uid)
            if old is None:
                self.hub.event("info", "unit", "new unit: %s (%s)" % (uid, r.get("a")), unit=uid)
                continue
            if (old.get("a"), old.get("s")) != (r.get("a"), r.get("s")):
                a = r.get("a")
                level = "bad" if a == "failed" or (a == "inactive" and old.get("a") == "active") else (
                    "warn" if a in ("activating", "deactivating", "reloading") else "good" if a == "active" else "info")
                self.hub.event(level, "unit", "%s: %s → %s" % (uid, old.get("s") if old.get("a") == "active" else old.get("a"), r.get("s") if a == "active" else a), unit=uid)
            op, np_ = old.get("pid"), r.get("pid")
            if op and np_ and op != np_:
                self.hub.event("warn", "unit", "%s restarted (pid %s → %s)" % (uid, op, np_), unit=uid)
            onr, nnr = old.get("nr"), r.get("nr")
            if isinstance(onr, int) and isinstance(nnr, int) and nnr > onr:
                self.hub.event("bad", "unit", "%s restarted by systemd (%d× since boot)" % (uid, nnr), unit=uid)

    def topic_events(self, prev, cur, t):
        gone, quiet, back, newsub, stale = {}, {}, {}, {}, {}
        for name, topic in cur.items():
            live_now = {p["pid"]: p for p in topic["pubs"] if p["state"] == "live"}
            old = prev.get(name)
            live_before = {p["pid"]: p for p in old["pubs"] if p["state"] == "live"} if old else {}
            for pid, p in live_now.items():
                self.pub_live_since.setdefault((name, pid), t)
                if pid not in live_before and self.announced_gone.pop(name, False):
                    back.setdefault((p["name"], pid), []).append(name)
            for pid, p in live_before.items():
                if pid in live_now:
                    continue
                since = self.pub_live_since.pop((name, pid), t)
                still = next((q for q in topic["pubs"] if q["pid"] == pid), None)
                # an entry can vanish while its process lives (a reader of the bus clears stale entries):
                # gone means the process itself is no longer there
                dead = (still["state"] == "gone") if still is not None else (pid not in self.alive_pids)
                if topic["state"] == "live":
                    continue          # another publisher carries it on
                if dead:
                    gone.setdefault((p["name"], pid), []).append(name)
                    self.announced_gone[name] = True
                elif t - since >= 30_000:
                    # a beat missed by a hair is not news: said only if it stays quiet for 6 s
                    self.quiet_pending[(name, pid)] = (t, p["name"])
        for (name, pid), (first, pname) in list(self.quiet_pending.items()):
            topic = cur.get(name)
            if topic is None or topic["state"] == "live":
                del self.quiet_pending[(name, pid)]
            elif t - first >= 6_000:
                del self.quiet_pending[(name, pid)]
                if pid in self.alive_pids:
                    quiet.setdefault((pname, pid), []).append(name)
                else:
                    gone.setdefault((pname, pid), []).append(name)
                self.announced_gone[name] = True
        for name, topic in cur.items():
            old = prev.get(name)
            if old is not None and (
                    {(p["name"], p["pid"]) for p in old["pubs"] if p["state"] == "live"} !=
                    {(p["name"], p["pid"]) for p in topic["pubs"] if p["state"] == "live"} or
                    {(s["name"], s["pid"]) for s in old["subs"]} != {(s["name"], s["pid"]) for s in topic["subs"]}):
                self.changed[name] = (now_ms(), self.describe_change(old, topic))
            subs_now = {(s["name"], s["pid"]) for s in topic["subs"]}
            subs_before = {(s["name"], s["pid"]) for s in old["subs"]} if old else set()
            for key in subs_now - subs_before:
                if key[1] not in self.seen_sub_pids:
                    newsub.setdefault(key, []).append(name)
            for key in subs_before - subs_now:
                if topic["stale"].get(key[0]):
                    stale.setdefault(key, []).append(name)
            for s in topic["subs"]:
                self.seen_sub_pids.add(s["pid"])
        if len(self.seen_sub_pids) > 50_000:
            self.seen_sub_pids = {s["pid"] for topic in cur.values() for s in topic["subs"]}

        def names(lst):
            lst = sorted(lst)
            return ", ".join(lst[:4]) + (" and %d more" % (len(lst) - 4) if len(lst) > 4 else "")

        for (pname, pid), lst in gone.items():
            self.hub.event("bad", "publisher", "%d without a publisher: %s gone (pid %s) · %s" % (len(lst), pname, pid, names(lst)),
                       topics=lst)
        for (pname, pid), lst in quiet.items():
            self.hub.event("warn", "publisher", "%s quiet on %s" % (pname, names(lst)), topics=lst)
        for (pname, pid), lst in back.items():
            self.hub.event("good", "publisher", "%s back on %s" % (pname, names(lst)), topics=lst)
        for (sname, pid), lst in stale.items():
            if self.visitor_note(sname, pid, lst, "stopped"):
                continue
            self.hub.event("warn", "subscriber", "%s stopped reading %s" % (sname, names(lst)), topics=lst)
        for (sname, pid), lst in newsub.items():
            if self.ticks > 2 and not self.visitor_note(sname, pid, lst, "subscribed"):
                self.hub.event("info", "subscriber", "%s reads %s" % (sname, names(lst)), topics=lst)

    @staticmethod
    def describe_change(old, new):
        bits = []
        op = {(p["name"], p["pid"]) for p in old["pubs"] if p["state"] == "live"}
        np_ = {(p["name"], p["pid"]) for p in new["pubs"] if p["state"] == "live"}
        for n, pid in sorted(np_ - op):
            bits.append("+pub %s.%s" % (n, pid))
        for n, pid in sorted(op - np_):
            bits.append("-pub %s.%s" % (n, pid))
        os_ = {(s["name"], s["pid"]) for s in old["subs"]}
        ns_ = {(s["name"], s["pid"]) for s in new["subs"]}
        for n, pid in sorted(ns_ - os_):
            bits.append("+sub %s.%s" % (n, pid))
        for n, pid in sorted(os_ - ns_):
            bits.append("-sub %s.%s" % (n, pid))
        return "; ".join(bits[:6])

    def status_events(self, st):
        prev = self.last_status
        self.last_status = st
        if prev is None:
            return
        pb, nb = (prev.get("build") or {}).get("seq"), (st.get("build") or {}).get("seq")
        if pb and nb and pb != nb:
            self.hub.event("info", "build", "build %s → %s" % (pb, nb))
        po = {o["unit"] for o in prev.get("overrides", [])}
        no = {o["unit"] for o in st.get("overrides", [])}
        for u in sorted(no - po):
            self.hub.event("info", "override", "core-loop A/B on %s" % u, unit=u)
        for u in sorted(po - no):
            self.hub.event("info", "override", "core-loop A/B off %s" % u, unit=u)
        pm, nm = (prev.get("mute") or {}).get("muted"), (st.get("mute") or {}).get("muted")
        if pm is not None and nm is not None and pm != nm:
            self.hub.event("info", "voice", "voice %s" % ("muted" if nm else "unmuted"))
        pp = (prev.get("privacy") or {}).get("permitted")
        np_ = (st.get("privacy") or {}).get("permitted")
        if pp is not None and np_ is not None and pp != np_:
            self.hub.event("info", "voice", "microphones %s" % ("permitted" if np_ else "closed by privacy"))

    VISITOR_NAMES = {"hz", "tap", "inside_view", "logs", "keep_logs", "lamp_bus_cli", "replay", "record"}

    def visitor_note(self, sname, pid, topics, what):
        """A shell tool on the bus (lamp-bus hz, tap...) comes and goes often: say it once per 5 minutes per
        tool name, with the topics it touched. True when the subscriber is such a tool."""
        info = self.procs.get(pid)
        visitor = sname in self.VISITOR_NAMES or bool(info and info[0] and info[0].endswith(".scope"))
        if not visitor:
            return False
        if what != "subscribed":
            return True
        acc = self.visitor_seen.setdefault(sname, {"at": 0, "topics": set()})
        acc["topics"].update(topics)
        now = now_ms()
        if now - acc["at"] >= 300_000:
            lst = sorted(acc["topics"])
            self.hub.event("info", "visitor", "shell tool %s reads %s" % (
                sname, ", ".join(lst[:5]) + (" and %d more" % (len(lst) - 5) if len(lst) > 5 else "")), topics=lst)
            acc["at"], acc["topics"] = now, set()
        return True


# ======================================================================================================
# Brain v3: the design (brain-v3-design.json, made by brain_design.py from the contract and the design's
# table of programs) against what the lamp does, link by link; and the newest heard line, step by step.
# ======================================================================================================
DESIGN_FILE = os.path.join(STATE, "brain-v3-design.json")
PRIVATE = []            # the topics, or families ending in "/", the listener never listens to (serve.py's)
SEEN_FILE = os.path.join(STATE, "brain-seen.json")       # which program was seen sending which topic, kept
TRIAL = "/opt/pai-brain-trial/"
FLOW_EVENT_MS = 10 * 60_000     # an event topic counts as flowing for 10 minutes after its last message
LEASE_LIVE_MS = 3000
# the bridge's bus names and other names that do not say their program
BUSNAME_HINT = {"lamp_world": "pai-world", "world_hearing": "pai-world", "world_outcomes": "pai-world"}


def program_of_unit(unit):
    if not unit:
        return None
    if unit.endswith(".service"):
        return unit[:-8]
    if unit.endswith(".scope"):
        return "shell"
    return None


class Brain:
    def __init__(self):
        self.design = None
        self.design_mtime = None
        self.load_design()
        self.sent = {}            # (topic, pid) -> {"n": session count, "last": lamp ms, "q": deque of (ms, n)}
        self.pid_prog = {}        # pid -> program, as last known (kept after the process ends)
        self.busname = dict(BUSNAME_HINT)   # bus name -> program, learned from publisher entries
        self.lines = collections.OrderedDict()   # hearing/line id -> its facts
        self.decisions = collections.deque(maxlen=40)
        self.outcomes = collections.deque(maxlen=80)
        self.notes = collections.deque(maxlen=80)
        self.choices = collections.deque(maxlen=40)
        self.receipts = collections.deque(maxlen=300)
        self.calls = {}           # (service, caller program) -> {"n", "last", "status": {..}, "elapsed_us"}
        self.mind_lines = collections.deque(maxlen=40)
        self.mind_decs = collections.deque(maxlen=40)
        self.voice = collections.deque(maxlen=80)
        self.world_events = collections.deque(maxlen=40)
        self.started = now_ms()
        self.seen = {"since": self.started, "pub": {}, "call": {}}
        try:
            s = json.load(open(SEEN_FILE))
            if isinstance(s, dict) and isinstance(s.get("pub"), dict):
                self.seen = {"since": s.get("since", self.started), "pub": s["pub"], "call": s.get("call", {})}
        except (OSError, ValueError):
            pass
        self.seen_saved = 0

    def load_design(self):
        try:
            m = os.path.getmtime(DESIGN_FILE)
        except OSError:
            self.design = None
            return
        if m == self.design_mtime:
            return
        try:
            self.design = json.load(open(DESIGN_FILE))
            self.design_mtime = m
        except (OSError, ValueError):
            self.design = None

    def save_seen(self):
        if now_ms() - self.seen_saved < 60_000:
            return
        self.seen_saved = now_ms()
        try:
            tmp = SEEN_FILE + ".tmp"
            with open(tmp, "w") as f:
                json.dump(self.seen, f, separators=(",", ":"))
            os.replace(tmp, SEEN_FILE)
        except OSError:
            pass

    # -- the lamp's lines ---------------------------------------------------------------------------------
    def msgs(self, raw, base):
        """One second of the listener: who sent what (the kernel's sender pid), and the whole-read fields."""
        for topic, by in (raw.get("s") or {}).items():
            offs = (raw.get("m") or {}).get(topic) or []
            last = base + max(offs) if offs else raw.get("t")
            for pid, n in by.items():
                try:
                    pid = int(pid)
                except ValueError:
                    continue
                e = self.sent.get((topic, pid))
                if e is None:
                    e = self.sent[(topic, pid)] = {"n": 0, "last": 0, "q": collections.deque(maxlen=12)}
                e["n"] += n
                e["last"] = max(e["last"], last or 0)
                e["q"].append((raw.get("t"), n))
        for item in raw.get("f") or []:
            if not isinstance(item, list) or len(item) < 3 or not isinstance(item[2], dict):
                continue
            topic, at, f = item[0], item[1], item[2]
            pid = item[3] if len(item) > 3 else None
            self.field(topic, at, f, pid)

    def field(self, topic, at, f, pid):
        if topic == "hearing/line" and f.get("line"):
            ln = self.lines.get(f["line"])
            if ln is None:
                ln = self.lines[f["line"]] = {"id": f["line"], "first_at": at, "final_at": None, "called": None,
                                              "start_us": f.get("start_us"), "pid": pid, "called_at": None}
                while len(self.lines) > 30:
                    self.lines.popitem(last=False)
            called = f.get("called") or {}
            if called.get("open") and not ln.get("called_at"):
                ln["called_at"] = at
            ln["called"] = called
            if f.get("final") and not ln["final_at"]:
                ln["final_at"] = at
        elif topic == "mind/decision" and f.get("id"):
            self.decisions.append(dict(f, at=at, pid=pid))
        elif topic == "robot/outcome" and f.get("ask"):
            self.outcomes.append(dict(f, at=at, pid=pid))
        elif topic == "learn/notes" and f.get("after"):
            self.notes.append(dict(f, at=at))
        elif topic == "policy/decisions":
            self.choices.append(dict(f, at=at))
        elif topic == "world/events":
            self.world_events.append(dict(f, at=at))
        elif topic.endswith("/done") and f.get("service") and f.get("unit"):
            r = dict(f, at=at, server_pid=pid)
            self.receipts.append(r)
            caller = program_of_unit(f["unit"])
            k = (re.sub(r"/goal$", "", f["service"]), caller)
            c = self.calls.setdefault(k, {"n": 0, "last": 0, "status": {}, "elapsed_us": None})
            c["n"] += 1
            c["last"] = max(c["last"], at)
            c["status"][f.get("status") or "?"] = c["status"].get(f.get("status") or "?", 0) + 1
            c["elapsed_us"] = f.get("elapsed_us")
            prev = self.seen["call"].get("%s|%s" % k)
            st = dict(prev.get("status", {})) if isinstance(prev, dict) else {}
            st[f.get("status") or "?"] = st.get(f.get("status") or "?", 0) + 1
            self.seen["call"]["%s|%s" % k] = {"last": at, "status": st}

    def journal(self, ev):
        k = ev.get("k")
        if k == "mline":
            self.mind_lines.append(ev)
        elif k == "mdecision":
            self.mind_decs.append(ev)
        elif k in ("heard", "first", "verdict", "stt", "woke"):
            self.voice.append(ev)

    # -- who is who -------------------------------------------------------------------------------------
    def learn_programs(self, procs, topics):
        for pid, v in procs.items():
            p = program_of_unit(v[0]) if v else None
            if p:
                self.pid_prog[pid] = p
        for t in topics.values():
            for p in t["pubs"]:
                prog = self.pid_prog.get(p["pid"]) or program_of_unit(p.get("unit"))
                if prog and p["name"] not in self.busname:
                    self.busname[p["name"]] = prog
        if len(self.pid_prog) > 5000:
            self.pid_prog = {k: v for k, v in self.pid_prog.items() if k in procs}

    def prog_of_busname(self, name):
        if not name:
            return None
        if name in self.busname:
            return self.busname[name]
        parts = name.replace("lamp_", "").split("_")
        cand = "pai-" + parts[0]
        return cand if self.design and cand in self.design.get("programs", {}) else None

    # -- the comparison ----------------------------------------------------------------------------------
    def snapshot(self, t, topics, units, status, procs, skipped):
        """The design against the lamp, at lamp time t (ms). topics: collect's processed topics by name."""
        self.load_design()
        d = self.design
        if not d:
            return {"error": "no brain-v3-design.json beside the page: run brain_design.py"}
        self.learn_programs(procs, topics)
        overrides = {}
        for o in (status or {}).get("overrides") or []:
            overrides.setdefault(o.get("unit"), []).append(o)
        unit_rows = {u["id"]: u for u in units}
        # the programs
        progs = {}
        names = list(d["programs"])
        for name in names:
            u = unit_rows.get(name + ".service")
            row = {"role": d["programs"][name]["role"], "status": d["programs"][name]["status"], "unit": None}
            if u:
                exe = u.get("exe") or ""
                ov = overrides.get(u["id"], [])
                row.update({"unit": u["id"], "a": u.get("a"), "s": u.get("s"), "pid": u.get("pid"), "nr": u.get("nr"),
                            "cpu": u.get("cpu_pct"), "mem": u.get("mem"), "since": u.get("since"), "exe": exe or None,
                            "build": "trial" if exe.startswith(TRIAL) else ("product" if exe else None),
                            "dropins": [{"file": o.get("file"), "runtime": o.get("runtime"), "exec": o.get("exec"),
                                         "env": o.get("env")} for o in ov]})
            progs[name] = row
        running = {n for n, r in progs.items() if r.get("a") == "active" and r.get("s") in ("running", "listening")}
        present = {n for n, r in progs.items() if r.get("unit")}
        # each topic: who sends it (by the kernel's sender pids), who reads it, what the bus says
        senders = {}                       # topic -> program -> {"n", "last", "rate"}
        for (topic, pid), e in self.sent.items():
            prog = self.pid_prog.get(pid) or "pid %d" % pid
            s = senders.setdefault(topic, {}).setdefault(prog, {"n": 0, "last": 0, "rate": 0.0})
            s["n"] += e["n"]
            s["last"] = max(s["last"], e["last"])
            recent = [n for at, n in e["q"] if at and t - at <= 10_500]
            s["rate"] = round(s["rate"] + sum(recent) / 10.0, 3)
            self.seen["pub"]["%s|%s" % (topic, prog)] = max(self.seen["pub"].get("%s|%s" % (topic, prog), 0), e["last"])
        for (topic, pid) in [k for k, e in self.sent.items() if t - e["last"] > 3_600_000]:
            del self.sent[(topic, pid)]

        def facts(name):
            tp = topics.get(name)
            f = {"on_bus": tp is not None}
            if tp is None:
                return f
            live_pub = {}
            for p in tp["pubs"]:
                prog = self.pid_prog.get(p["pid"]) or program_of_unit(p.get("unit")) or self.prog_of_busname(p["name"])
                if prog and p["state"] != "gone":
                    live_pub[prog] = min(live_pub.get(prog, 10 ** 12), p["age"])
            readers = set()
            for x in tp["subs"]:
                prog = self.pid_prog.get(x["pid"]) or program_of_unit(x.get("unit"))
                if prog:
                    readers.add(prog)
                elif x["name"] == "service":
                    readers.add("(service)")
            lat = tp.get("lat")
            f.update({"kind": tp.get("kind"), "type": tp.get("type"), "period_ms": tp.get("period_ms"),
                      "entries": live_pub, "readers": sorted(readers), "senders": senders.get(name, {}),
                      "rate": tp.get("rate"), "last_age": tp.get("last_msg_age"),
                      "lat": {"src": self.prog_of_busname(lat["src"]) or lat["src"], "age": lat["age"]} if lat else None,
                      "skip": skipped.get(name), "declared": bool(tp.get("type") or tp.get("kind"))})
            return f

        def window(f):
            p = f.get("period_ms")
            return max(5000, 5 * p) if p else FLOW_EVENT_MS

        def pub_state(name, f, w):
            """How program w puts out topic name: (state, age ms or None, how it is known)."""
            if w not in present:
                return "absent", None, "not on this lamp"
            if w not in running:
                return "stopped", None, "not running"
            s = (f.get("senders") or {}).get(w)
            win = window(f)
            if s and s["last"]:
                age = t - s["last"]
                return ("sending" if age <= win else "quiet"), age, "messages"
            if w in (f.get("entries") or {}):
                age = f["entries"][w]
                if f.get("skip"):       # not counted: its publisher's entry says whether it is sending
                    return ("sending" if age <= LEASE_LIVE_MS else "quiet"), age, "its publisher entry"
                return "quiet", None, "its publisher entry"
            lat = f.get("lat")
            if lat and lat["src"] == w:
                return ("sending" if lat["age"] is not None and lat["age"] <= win else "quiet"), lat["age"], "its kept value"
            seen = self.seen["pub"].get("%s|%s" % (name, w))
            if seen:
                return "quiet", t - seen, "seen before"
            return "none", None, None

        topic_out = {}
        links = []
        pins = {}
        counts = collections.Counter()
        for name, dt in d["topics"].items():
            f = facts(name)
            topic_out[name] = f
            for e in dt["links"]:
                w, r = e["w"], e["r"]
                ps, age, how = pub_state(name, f, w)
                pin = pins.setdefault((name, w), {"t": name, "w": w, "ps": ps, "age": age, "how": how,
                                                   "rate": ((f.get("senders") or {}).get(w) or {}).get("rate"),
                                                   "flags": set(), "states": set()})
                reads = r in (f.get("readers") or [])
                others = [p for p, s in (f.get("senders") or {}).items() if p != w and s["last"] and t - s["last"] <= window(f)]
                # and what was seen before, within a day, so a quiet hour does not hide who really sends it
                for key, last in self.seen["pub"].items():
                    tn, _, p = key.partition("|")
                    if tn == name and p != w and p not in others and not p.startswith("pid ") and t - last <= 86_400_000:
                        others.append(p)
                why = []
                kept = f.get("kind") == "latest" or dt.get("kind") == "kept"
                maybe = False
                if e["flag"] == "awaited" and not (ps == "sending" and reads):
                    state = "awaited"
                elif ps in ("absent", "stopped"):
                    state = "nopub"
                    why.append("%s is %s" % (w, "not on this lamp" if ps == "absent" else "not running"))
                elif ps == "none" and others:
                    state = "nopub"
                    why.append("not sent by %s; %s %s it instead" % (w, ", ".join(sorted(others)), "sends" if len(others) == 1 else "send"))
                elif ps == "none" and not f["on_bus"]:
                    state = "nopub"
                    why.append("no %s on the bus" % name)
                elif not reads:
                    state = "noreader"
                    if r not in present:
                        why.append("%s is not on this lamp" % r)
                    elif r not in running:
                        why.append("%s is not running" % r)
                    elif kept:
                        maybe = True
                        why.append("no socket on it: a kept value may be read when needed, which the bus does not show")
                    else:
                        why.append("not read: no socket on it")
                    if ps == "none":
                        why.append("nothing seen from %s yet" % w)
                elif ps == "sending":
                    state = "flowing"
                else:
                    state = "silent"
                    if ps == "none":
                        why.append("declared; nothing seen from %s yet" % w)
                if state == "nopub" and not reads and e["flag"] != "awaited" and r in present and not kept:
                    why.append("and no socket from the reader")
                if e["flag"] == "awaited" and state != "awaited":
                    why.append("arrived before the design said")
                if f.get("skip") and state in ("flowing", "silent"):
                    why.append("not counted (%s): judged by its publisher entry" % f["skip"].replace("_", " "))
                sender = (f.get("senders") or {}).get(w) or {}
                links.append({"t": name, "w": w, "r": r, "flag": e["flag"], "state": state, "why": "; ".join(why), "maybe": maybe,
                              "age": age, "rate": sender.get("rate"), "how": how, "today": e["flag"] == "today"})
                pin["flags"].add(e["flag"])
                pin["states"].add(state)
                if e["flag"] != "today":
                    counts[state + ("_maybe" if maybe else "")] += 1
            for fan in dt.get("fans") or []:
                ps, age, how = pub_state(name, f, fan["w"])
                pin = pins.setdefault((name, fan["w"]), {"t": name, "w": fan["w"], "ps": ps, "age": age, "how": how,
                                                          "rate": ((f.get("senders") or {}).get(fan["w"]) or {}).get("rate"),
                                                          "flags": set(), "states": set()})
                pin["flags"].add(fan["flag"])
                pin.setdefault("fans", []).append(fan["group"])
        # links the lamp has that the design does not (for topics of the design, or between its programs)
        designed = {(x["t"], x["w"], x["r"]) for x in links}
        extras = []
        for name, tp in topics.items():
            in_design = name in d["topics"]
            f = topic_out.get(name) or facts(name)
            for w, s in (f.get("senders") or {}).items():
                if not s["last"] or t - s["last"] > window(f):
                    continue
                for r in f.get("readers") or []:
                    if r in (w, "(service)", "shell") or w == "shell" or (name, w, r) in designed:
                        continue
                    if not in_design and not (w in d["programs"] and r in d["programs"]):
                        continue
                    extras.append({"t": name, "w": w, "r": r, "rate": s["rate"], "age": t - s["last"],
                                   "in_design": in_design})
        counts["extra"] = len(extras)
        # the asks
        asks = []
        for sname, ds in d["services"].items():
            req = topics.get(sname + "/request") or topics.get(sname + "/goal/request")
            served_by = set()
            for part in ("/reply", "/done", "/goal/reply", "/goal/done"):
                tp = topics.get(sname + part)
                if tp:
                    for p in tp["pubs"]:
                        prog = self.pid_prog.get(p["pid"]) or program_of_unit(p.get("unit"))
                        if prog and p["state"] != "gone":
                            served_by.add(prog)
            has_socket = bool(req and any(x["name"] == "service" for x in req["subs"]))
            callers_seen = set()
            if req:
                for p in req["pubs"]:
                    prog = self.pid_prog.get(p["pid"]) or program_of_unit(p.get("unit"))
                    if prog and p["state"] != "gone":
                        callers_seen.add(prog)
                for prog, s in (senders.get(req["name"]) or {}).items():
                    callers_seen.add(prog)
            for e in ds["links"]:
                c, p = e["c"], e["p"]
                call = self.calls.get((sname, c))
                public_calls = (senders.get((req or {}).get("name")) or {}).get(c)
                n = (call or {}).get("n", 0) + ((public_calls or {}).get("n", 0))
                last = max((call or {}).get("last", 0), (public_calls or {}).get("last", 0))
                st = dict((call or {}).get("status", {}))
                why = []
                earlier = self.seen["call"].get("%s|%s" % (sname, c))
                if isinstance(earlier, int):
                    earlier = {"last": earlier, "status": {}}
                if e["flag"] == "awaited" and not n:
                    state = "awaited"
                elif p and p not in present:
                    state = "notserved"
                    why.append("%s is not on this lamp" % p)
                elif p and p not in running:
                    state = "notserved"
                    why.append("%s is not running" % p)
                elif not req and not served_by:
                    state = "notserved"
                    why.append("%s is not served on the bus" % sname)
                elif n and st and not st.get("ok") and (st.get("refused") or st.get("error") or st.get("dropped")):
                    state = "refused"
                    why.append(", ".join("%d %s" % (v, k) for k, v in sorted(st.items())))
                elif n and last and t - last <= FLOW_EVENT_MS:
                    state = "called"
                elif not n and earlier and earlier.get("status") and not earlier["status"].get("ok") and t - earlier["last"] <= 86_400_000:
                    state = "refused"
                    why.append("earlier: %s, the last at %s" % (", ".join("%d %s" % (v, k) for k, v in sorted(earlier["status"].items())),
                                                                 time.strftime("%H:%M", time.localtime(earlier["last"] / 1000))))
                elif e.get("via") == "socket" and not n:
                    state = "socket"
                    why.append("by its own socket, not on the bus: not seen here")
                elif c not in present:
                    state = "nocaller"
                    why.append("%s is not on this lamp" % c)
                elif c not in running:
                    state = "nocaller"
                    why.append("%s is not running" % c)
                elif not has_socket and not served_by:
                    state = "notserved"
                    why.append("nothing serves %s on the lamp" % sname)
                else:
                    state = "idle"
                    why.append("registered to call it" if c in callers_seen else "no call seen")
                    if earlier and not n:
                        why.append("last call %s" % time.strftime("%H:%M", time.localtime(earlier["last"] / 1000)))
                if e["flag"] == "awaited" and state != "awaited":
                    why.append("arrived before the design said")
                asks.append({"s": sname, "c": c, "p": p, "flag": e["flag"], "via": e.get("via"), "state": state,
                             "why": "; ".join(why), "n": n, "age": (t - last) if last else None, "status": st,
                             "elapsed_ms": round(call["elapsed_us"] / 1000, 1) if call and call.get("elapsed_us") else None,
                             "today": e["flag"] == "today"})
                if e["flag"] != "today":
                    counts["ask_" + state] += 1
            # calls the design does not name
            for (s2, c2), call in self.calls.items():
                if s2 == sname and not any(a["s"] == sname and a["c"] == c2 for a in asks):
                    asks.append({"s": sname, "c": c2, "p": (ds["links"][0]["p"] if ds["links"] else None), "flag": "extra",
                                 "via": None, "state": "extra", "why": "a call the design does not name", "n": call["n"],
                                 "age": t - call["last"], "status": call["status"], "elapsed_ms": None, "today": False})
                    counts["ask_extra"] += 1
        self.save_seen()
        kept = {k: (status or {}).get(k) for k in ("gate_hold", "gate_senses", "posture", "turn", "ahead", "impulses")}
        pin_list = []
        for pin in pins.values():
            fl = pin.pop("flags")
            pin["flag"] = "design" if "design" in fl else ("awaited" if "awaited" in fl else "today")
            pin["states"] = sorted(pin["states"])
            pin_list.append(pin)
        out = {"design": {k: d["source"].get(k) for k in ("commit", "contract_version", "commit_date")} | {"generated_at": d.get("generated_at")},
                "programs": progs, "links": links, "pins": pin_list, "extras": sorted(extras, key=lambda x: (-(x["rate"] or 0), x["t"]))[:80],
                "asks": asks, "counts": dict(counts), "topics": {k: {kk: vv for kk, vv in v.items() if kk != "senders"} |
                                                                  {"senders": {p: {"rate": s["rate"], "age": t - s["last"] if s["last"] else None, "n": s["n"]}
                                                                               for p, s in (v.get("senders") or {}).items()}}
                                                                  for k, v in topic_out.items()},
                "kept": kept, "trace": self.trace(t), "since": self.seen.get("since"), "view_since": self.started,
                "world_events": list(self.world_events)[-6:]}
        # the Brain view: the design's diagram, live (boxes.py)
        try:
            out["boxes"] = boxes.live(d.get("diagram"), out, PRIVATE) if d.get("diagram") else \
                {"error": d.get("diagram_error") or "the design has no diagram"}
        except Exception as e:
            out["boxes"] = {"error": "%s: %s" % (type(e).__name__, e)}
        # the Programs view: every program of the design, live, laid out from the contract (programs.py)
        try:
            out["progs"] = programs.live(d, d.get("layout"), out, PRIVATE) if d.get("layout") else \
                {"error": d.get("layout_error") or "the design has no layout"}
        except Exception as e:
            out["progs"] = {"error": "%s: %s" % (type(e).__name__, e)}
        return out

    # -- the newest heard line, step by step -----------------------------------------------------------
    def trace(self, t):
        """The newest heard line's chain: heard, hearing/line, the choice, the mind, its asks, the outcome and
        what pai-learn noted. Ids join what carries them; what joins by time is said so."""
        lines = [ln for ln in self.lines.values() if ln.get("final_at")]
        missing = []
        steps = []
        line = None
        # the newest line said to the lamp, else the newest at all
        called = [ln for ln in lines if (ln.get("called") or {}).get("open")]
        if called:
            line = called[-1]
        elif lines:
            line = lines[-1]
        mind_line = None
        decision = None
        if line:
            t0 = line["first_at"]
            end = line["final_at"] or t0
            steps.append({"at": t0, "step": "line opened", "src": "hearing/line", "who": "pai-world" if self.pid_prog.get(line.get("pid")) == "pai-world" else (self.pid_prog.get(line.get("pid")) or "?"),
                          "ids": {"line": line["id"]}, "text": "a person began to speak"})
            if line.get("called_at"):
                c = line.get("called") or {}
                steps.append({"at": line["called_at"], "step": "called", "src": "hearing/line", "ids": {"line": line["id"]},
                              "text": "said to the lamp (%s)" % (c.get("why") or "open")})
            heard = [v for v in self.voice if v["k"] == "heard" and t0 - 2000 <= v["at"] <= end + 1500]
            if heard:
                h = heard[-1]
                steps.append({"at": h["at"], "step": "heard", "src": "pai-voice's journal", "ids": {"request": h.get("request")},
                              "text": "%d words heard, the last %d ms after the line ended" % (h.get("words", 0), h.get("last_ms", 0))})
                verdict = [v for v in self.voice if v["k"] == "verdict" and v.get("request") == h.get("request")]
                if verdict:
                    v = verdict[-1]
                    steps.append({"at": v["at"], "step": "answer or not", "src": "pai-voice's journal", "ids": {"request": v.get("request")},
                                  "text": ("answers" if v.get("played") else "holds back") + " (%s)" % (v.get("reason") or "other").replace("_", " ")})
            steps.append({"at": end, "step": "line final", "src": "hearing/line", "ids": {"line": line["id"]},
                          "text": "the line is over: %s" % ("said to the lamp" if (line.get("called") or {}).get("open") else "not said to the lamp")})
            # the mind's own line: joined by time (it names its own id, not hearing/line's)
            cands = [m for m in self.mind_lines if t0 - 1000 <= m["at"] - m["end_ms"] <= end + 5000]
            if cands:
                mind_line = cands[0]
                came = mind_line["at"] - mind_line["end_ms"]
                steps.append({"at": came, "step": "to the mind", "src": "pai-mind's journal", "ids": {"mind line": mind_line["line"]},
                              "text": "pai-mind took the line (chat door), %+d ms after it was final" % (came - end), "join": "time"})
                missing.append("The mind names the line %s, its own id; hearing/line calls it %s. They are joined by time: "
                               "the voice hands the line to the mind by its chat door, not by mind/hear with hearing/line's id."
                               % (mind_line["line"], line["id"]))
            elif (line.get("called") or {}).get("open"):
                missing.append("No line reached pai-mind's journal within 5 s of this one.")
            choice = [c for c in self.choices if t0 <= c["at"] <= end + 3000]
            for c in choice[-1:]:
                if c.get("verdict"):
                    text = "impulse %s: %s (%s)" % (c.get("impulse"), c.get("verdict"), c.get("why"))
                else:
                    text = "%s: %s%s%s" % (c.get("about") or "?", c.get("choice") or "?",
                                           " %d%%" % round(c["probability"] * 100) if c.get("probability") is not None else "",
                                           ", %d ms" % c["took_ms"] if c.get("took_ms") is not None else "")
                steps.append({"at": c["at"], "step": "the choice", "src": "policy/decisions", "ids": {"impulse": c.get("impulse")} if c.get("impulse") else {},
                              "text": text, "join": "time"})
            if mind_line:
                decision = next((x for x in self.decisions if x.get("cause_id") == mind_line["line"]), None)
                if decision is None:
                    jd = next((x for x in self.mind_decs if x.get("for") == mind_line["line"]), None)
                    if jd:
                        decision = {"id": jd["id"], "cause": "line", "cause_id": jd["for"], "said": jd.get("said"),
                                    "quiet": jd.get("quiet"), "acts": None, "at": jd["at"], "from_journal": True}
            if decision:
                acts = decision.get("acts")
                steps.append({"at": decision["at"], "step": "the mind decides", "src": "mind/decision" if not decision.get("from_journal") else "pai-mind's journal",
                              "ids": {"decision": decision["id"], "cause": decision.get("cause_id")},
                              "text": "%s%s" % ("says something" if decision.get("said") else "says nothing (%s)" % (decision.get("quiet") or "quiet"),
                                                "; asks: " + ", ".join("%s %s%s" % (a.get("actor"), a.get("verb"), " " + a["setting"] if a.get("setting") else "") for a in acts) if acts else ("; no acts" if acts is not None else "")),
                              "join": "id"})
                if mind_line and mind_line.get("first_ms") is not None:
                    came = mind_line["at"] - mind_line["end_ms"]
                    steps.append({"at": came + mind_line["first_ms"], "step": "first words", "src": "pai-mind's journal", "ids": {"mind line": mind_line["line"]},
                                  "text": "first words %d ms after the line came; whole answer %d ms (%s)" % (mind_line["first_ms"], mind_line["end_ms"], mind_line["ended"])})
                # its asks to actors: private services' receipts carry the caller's unit, never an id
                lo = (mind_line["at"] - mind_line["end_ms"]) if mind_line else decision["at"] - 3000
                hi = (mind_line["at"] + 1000) if mind_line else decision["at"] + 8000
                rec = [r for r in self.receipts if r.get("unit") == "pai-mind.service" and lo <= r["at"] <= hi]
                for r in rec:
                    steps.append({"at": r["at"], "step": "an ask", "src": r["service"] + "/done", "ids": {},
                                  "text": "pai-mind → %s: %s (%.1f ms)" % (r["service"], r.get("status"), (r.get("elapsed_us") or 0) / 1000.0),
                                  "join": "time", "bad": r.get("status") != "ok"})
                if rec:
                    missing.append("An ask's receipt names the caller's unit, never the ask's id: the asks are joined by time.")
                outs = [o for o in self.outcomes if o.get("cause") == decision["id"] or str(o.get("ask", "")).startswith(decision["id"] + "-")]
                for o in outs:
                    took = o.get("took_ms") or 0
                    steps.append({"at": o["at"] - took, "step": "an act begins", "src": "robot/outcome (its took_ms)", "ids": {"ask": o["ask"]},
                                  "text": "%s %s" % (o.get("who"), o.get("what"))})
                    steps.append({"at": o["at"], "step": "how it went", "src": "robot/outcome", "ids": {"ask": o["ask"], "cause": o.get("cause")},
                                  "text": "%s %s: %s%s, took %d ms%s" % (o.get("who"), o.get("what"), o.get("outcome"),
                                                                        " (%s)" % o["why"] if o.get("why") else "", took,
                                                                        " (by %s)" % o["by"] if o.get("by") else ""),
                                  "join": "id", "bad": o.get("outcome") in ("failed", "dropped"),
                                  "by_bridge": self.pid_prog.get(o.get("pid")) == "pai-world"})
                    for nt in self.notes:
                        if nt.get("after") == o["ask"]:
                            steps.append({"at": nt["at"], "step": "learned", "src": "learn/notes", "ids": {"after": nt["after"]},
                                          "text": "%s, within %d ms" % (str(nt.get("what")).replace("_", " "), nt.get("within_ms") or 0), "join": "id"})
                if outs and any(self.pid_prog.get(o.get("pid")) == "pai-world" for o in outs):
                    missing.append("robot/outcome comes from pai-world's bridge (who: voice), not from pai-voice itself.")
                if not outs:
                    missing.append("No robot/outcome names decision %s yet." % decision["id"])
            elif mind_line:
                missing.append("No mind/decision names the mind's line %s." % mind_line["line"])
            first = [v for v in self.voice if v["k"] == "first" and (line["first_at"] <= v["at"] <= end + 8000)]
            if first:
                v = first[-1]
                steps.append({"at": v["at"], "step": "first sound", "src": "pai-voice's journal", "ids": {"request": v.get("request")},
                              "text": "first answer audio %d ms after the words were heard" % v.get("ms", 0)})
            if self.pid_prog.get(line.get("pid")) == "pai-world":
                missing.append("hearing/line comes from pai-world's bridge (made from the voice's own topics), not from pai-voice.")
        else:
            # no line heard since this view started: what the journal kept of the last one
            if self.mind_lines:
                ml = self.mind_lines[-1]
                came = ml["at"] - ml["end_ms"]
                steps.append({"at": came, "step": "to the mind", "src": "pai-mind's journal", "ids": {"mind line": ml["line"]},
                              "text": "pai-mind took a line (chat door)"})
                jd = next((x for x in self.mind_decs if x.get("for") == ml["line"]), None)
                if jd:
                    steps.append({"at": jd["at"], "step": "the mind decides", "src": "pai-mind's journal",
                                  "ids": {"decision": jd["id"], "cause": jd["for"]},
                                  "text": "says something" if jd.get("said") else "says nothing (%s)" % (jd.get("quiet") or "quiet"), "join": "id"})
                if ml.get("first_ms") is not None:
                    steps.append({"at": came + ml["first_ms"], "step": "first words", "src": "pai-mind's journal", "ids": {"mind line": ml["line"]},
                                  "text": "first words %d ms after the line came; whole answer %d ms (%s)" % (ml["first_ms"], ml["end_ms"], ml["ended"])})
                heard = [v for v in self.voice if v["k"] == "heard" and came - 3000 <= v["at"] <= came + 300]
                if heard:
                    h = heard[-1]
                    steps.append({"at": h["at"], "step": "heard", "src": "pai-voice's journal", "ids": {"request": h.get("request")},
                                  "text": "%d words heard, the last %d ms after the line ended" % (h.get("words", 0), h.get("last_ms", 0)), "join": "time"})
                    for v in self.voice:
                        if v["k"] == "verdict" and v.get("request") == h.get("request"):
                            steps.append({"at": v["at"], "step": "answer or not", "src": "pai-voice's journal", "ids": {"request": v.get("request")},
                                          "text": ("answers" if v.get("played") else "holds back") + " (%s)" % (v.get("reason") or "other").replace("_", " ")})
                        if v["k"] == "first" and v.get("request") == h.get("request"):
                            steps.append({"at": v["at"], "step": "first sound", "src": "pai-voice's journal", "ids": {"request": v.get("request")},
                                          "text": "first answer audio %d ms after the words were heard" % v.get("ms", 0)})
                missing.append("Earlier than this view: only pai-mind's journal is kept from before; hearing/line, the asks and the "
                               "outcome are shown for lines heard while this page watches.")
        steps.sort(key=lambda s: s["at"])
        if steps:
            base = steps[0]["at"]
            prev = base
            for s in steps:
                s["since_start"] = s["at"] - base
                s["since_prev"] = s["at"] - prev
                prev = s["at"]
        older = [ln["id"] for ln in reversed(lines[:-1])][:5] if lines else []
        return {"line": line["id"] if line else None, "called": (line or {}).get("called"), "steps": steps,
                "missing": missing, "age": (t - steps[-1]["at"]) if steps else None, "older": older,
                "lines_seen": len(self.lines)}
