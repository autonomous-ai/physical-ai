"""No event journal. Identities, text hashes and intermediate states never leave RAM."""

import collections as C
import json
import os
import subprocess
import threading
import time


class Meter:
    def __init__(self, root, topics, pid, smoke):
        self.pid, self.root = pid, root
        self.lock = threading.Lock()
        self.stats = {t: C.Counter(n=0) for t in topics}
        self.last, self.stream, self.state, self.best = {}, {}, {}, {}
        self.matches, self.old, self.timers = set(), set(), set()
        self.visits = C.defaultdict(C.Counter)
        self.pids, self.rss, self.peak, self.starts = {}, {}, C.Counter(), C.Counter()
        self.alerted = set()
        self.start = time.monotonic()
        self.reading = True
        self.present = None

    def alert(self, reason):
        if reason not in self.alerted:
            self.alerted.add(reason)
            print("ALERT", round(time.monotonic() - self.start), reason, flush=True)

    def consume(self, pipe):
        try:
            for raw in pipe:
                parts = raw.rstrip(b"\n").split(b"\t", 9)
                t = parts[1].decode().removesuffix("/done")
                with self.lock:
                    s = self.stats[t]
                    try:
                        if parts[0] == b"S":
                            (
                                s["nonincreasing"],
                                s["expired"],
                                s["malformed"],
                                s["declared"],
                            ) = map(int, parts[2:])
                        else:
                            self.event(t, s, parts)
                    except Exception as e:
                        s["meter_errors"] += 1
                        self.alert(
                            t
                            + " counter "
                            + type(e).__name__
                            + " "
                            + str(
                                e.__traceback__.tb_next.tb_lineno
                                if e.__traceback__.tb_next
                                else 0
                            )
                        )
        finally:
            self.reading = False

    def event(self, t, s, p):
        now = time.monotonic()
        elapsed = max(0, now - self.start)
        v = self.visits[int(elapsed // 600)]
        seq, stamp, _, gap, restart = map(int, p[4:9])
        key = t, p[2], p[3]
        digest = hash(p[9])
        if t in self.last:
            prev, h = self.last[t]
            s["gap_ms"] = max(s["gap_ms"], round((now - prev) * 1000))
            s["same"] += h == digest
        else:
            s["first_ms"] = round(elapsed * 1000)
        self.last[t] = now, digest
        if key in self.stream:
            n, at = self.stream[key]
            s["back"] += stamp < at
            s["seq_back"] += seq <= n
            s["producer_gap_ms"] = max(s["producer_gap_ms"], round((stamp - at) / 1000))
        self.stream[key] = seq, stamp
        s["lost"] += gap
        s["publisher_change"] += restart
        s["n"] += 1
        s["last_ms"] = round(elapsed * 1000)
        if t == "name/heard":
            v["names"] += 1
        if not p[9].startswith(b"{"):
            return
        d = json.loads(p[9])
        line = d.get("line")
        if t in ("hearing/line", "call/verdict") and line:
            final = d.get("final") if t == "hearing/line" else d.get("settled")
            value = hash(d.get("words")) if t == "hearing/line" else d["called"]["open"]
            k = t, line
            if k in self.best:
                _, before, over = self.best[k]
                if over and (not final or before != value):
                    s["regressed"] += 1
                if not over and final:
                    s["settles"] += 1
                if before != value:
                    s["changed"] += 1
            if final:
                v["lines" if t == "hearing/line" else "settled"] += 1
            self.best[k] = now, value, final
        elif t == "world/state":
            present = bool(d.get("people_in_view"))
            if present != self.present:
                if present:
                    v["arrivals"] += 1
                elif self.present:
                    v["departures"] += 1
                self.present = present
            for e in (d.get("happened") or {}).get("entries", []):
                ref = e.get("ref")
                if e.get("kind") == "heard" and e.get("heard"):
                    self.check(
                        ("hearing/line", ref), hash(e["heard"].get("words")), now
                    )
                elif e.get("kind") == "judged" and isinstance(e.get("judged"), dict):
                    self.check(("call/verdict", ref), e["judged"].get("open"), now)
        elif t == "schedule/due":
            k = t, d["store_id"]
            if d["revision"] < self.state.get(k, 0):
                s["regressed"] += 1
            self.state[k] = d["revision"]
            due = d.get("oldest") or {}
            if due and due.get("id") not in self.timers:
                self.timers.add(due.get("id"))
                v["due"] += 1
            if d.get("pending") and 110 < elapsed % 600 < 580:
                v["late_pending"] += 1
        elif t == "voice/line":
            v["replies"] += 1
            if "timer is done" in d.get("text", "").lower():
                v["rings"] += 1
            if d.get("cut"):
                v["cut"] += 1
        elif t in ("memory/week", "memory/today"):
            day = d.get("day") or max(
                (x.get("day", "") for x in d.get("days", [])), default=""
            )
            if day:
                if day < self.state.get(t, day):
                    s["regressed"] += 1
                self.state[t] = day
        elif t in (
            "act/progress",
            "tasks/progress",
            "act/turns",
            "mind/decision",
            "hearing/turn",
        ):
            ident = d.get("id") or line
            if not isinstance(ident, (str, int)):
                return
            k = t, ident
            phase = d.get("status") or d.get("turn") or d.get("over") or d.get("ended")
            if (
                self.state.get(k)
                in ("done", "stopped", "failed", "given", "passed", True)
                and phase != self.state[k]
            ):
                s["regressed"] += 1
            self.state[k] = phase

    def check(self, k, value, now):
        if k not in self.best:
            return
        at, best, final = self.best[k]
        if not final:
            return
        if value == best:
            if k not in self.matches:
                self.matches.add(k)
                self.stats[k[0]]["matched"] += 1
        elif now - at > 1 and k not in self.old:
            self.old.add(k)
            self.stats[k[0]]["stale"] += 1
            self.alert(k[0] + " stale in world")

    def sample(self, scene):
        rows = subprocess.check_output(
            ["/bin/ps", "-A", "-o", "pid=,ppid=,rss=,comm="]
        ).splitlines()
        byparent = C.defaultdict(list)
        for row in rows:
            fields = row.split(None, 3)
            if len(fields) != 4:
                continue
            pid, parent, rss, cmd = fields
            byparent[int(parent)].append(
                (int(pid), int(rss), os.path.basename(os.fsdecode(cmd)))
            )
        todo = [self.pid, scene.pid]
        found = {}
        for parent in todo:
            for pid, rss, name in byparent[parent]:
                todo.append(pid)
                if name.startswith(("pai-", "lamp-")):
                    found["pai-sim-voice" if name == "pai-sim" else name] = (pid, rss)
        for children in byparent.values():
            for pid, rss, name in children:
                if pid == self.pid:
                    found["pai-sim"] = (pid, rss)
                if pid == scene.pid:
                    found["scene"] = (pid, rss)
        self.rss = {}
        for name, (pid, rss) in found.items():
            if name in self.pids and pid != self.pids[name]:
                self.starts[name] += 1
                self.alert("restart " + name)
            self.pids[name] = pid
            self.rss[name] = rss
            self.peak[name] = max(self.peak[name], rss)
        for name in self.pids.keys() - found.keys() - {"scene"}:
            self.alert("missing " + name)

    def save(self, elapsed, name, scene, lamp, pipe):
        with self.lock:
            result = dict(
                elapsed=round(elapsed, 3),
                started=self.utc,
                topics=self.stats,
                servo=dict(self.servo),
                visits=self.visits,
                rss_kib=self.rss,
                peak_kib=self.peak,
                restarts=self.starts,
                alerts=sorted(self.alerted),
                scene=scene.poll(),
                lamp=lamp.poll(),
                pipe=pipe.poll(),
            )
            data = json.dumps(result, sort_keys=True)
        temp = self.root / (name + ".tmp")
        temp.write_text(data)
        temp.replace(self.root / (name + ".json"))

    def monitor(self, scene, lamp, pipe, seconds):
        self.start = time.monotonic()
        self.utc = time.strftime("%FT%TZ", time.gmtime())
        hour = visit = 0
        while True:
            now = time.monotonic()
            elapsed = now - self.start
            try:
                self.sample(scene)
            except (OSError, ValueError, subprocess.SubprocessError):
                self.alert("ps sampling error")
            with self.lock:
                for t in ("schedule/due", "voice/state", "world/state"):
                    if now - self.last.get(t, (self.start,))[0] > 10:
                        self.alert(t + " silent over 10s")
                if elapsed >= visit * 600 + 98:
                    v = self.visits[visit]
                    if any(
                        v[k] != n
                        for k, n in dict(
                            lines=4, names=4, due=1, rings=1, replies=5
                        ).items()
                    ):
                        self.alert("visit " + str(visit + 1) + " " + str(dict(v)))
                    visit += 1
            if elapsed >= hour * 3600:
                self.save(elapsed, "h" + str(hour), scene, lamp, pipe)
                print("hour", hour, self.utc, len(self.rss), "programs", flush=True)
                hour += 1
            self.save(elapsed, "current", scene, lamp, pipe)
            if lamp.poll() != None or pipe.poll() != None or not self.reading:
                self.alert("lamp or meter exited")
                break
            if scene.poll() != None:
                if elapsed < seconds - 1 or scene.returncode:
                    self.alert("scene ended early")
                if elapsed >= seconds or elapsed < seconds - 1:
                    break
            if elapsed > seconds + 45:
                self.alert("scene did not finish")
                break
            time.sleep(
                max(
                    0.1,
                    min(
                        5,
                        hour * 3600 - elapsed,
                        seconds - elapsed if elapsed < seconds else 0.5,
                    ),
                )
            )
        self.save(elapsed, "final", scene, lamp, pipe)
        print("end", round(elapsed, 2), flush=True)
