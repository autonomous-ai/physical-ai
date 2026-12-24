"""kept.py: Robot Monitor's memory, the last WINDOW_MS of what the robot said, newest last.

The robot's listener sends every message whole (lamp_loop.py, the batch's "w"), and the journal filter each step's
time and end. Both are kept in this server's memory only: never written down, served on loopback only (serve.py's
Host check), and gone on a restart. A page asks for everything kept when it opens (so it can step back at once) and
then for what is newer.
"""
import collections
import json
import threading

WINDOW_MS = 10 * 60 * 1000       # what the page can step back through
MOST_BYTES = 96 * 1024 * 1024    # and never more than this in memory, the oldest going first
FORGOT = ("memory/forgot", "memory/forgot_one")      # a forget: everything kept before it goes


class Kept:
    def __init__(self):
        self.cond = threading.Condition()
        self.items = collections.deque()     # (n, at_ms, size, json text of [kind, topic|null, at_ms, body, pid])
        self.n = 0
        self.bytes = 0
        self.forgets = 0                     # how many forgets came: what was read across one is not shown

    def _add(self, kind, topic, at, body, pid):
        text = json.dumps([kind, topic, at, body, pid], separators=(",", ":"))
        self.n += 1
        self.items.append((self.n, at, len(text), text))
        self.bytes += len(text)

    def _trim(self, now):
        while self.items and (self.bytes > MOST_BYTES or now - self.items[0][1] > WINDOW_MS):
            self.bytes -= self.items.popleft()[2]

    def wire(self, wholes, now):
        """One batch of whole messages: [[topic, at_ms, message, pid], ...]. A forget (`memory/forgot`) lets go of
        everything kept before it, as every other part lets its own go: the page clears its copy on the same
        message."""
        with self.cond:
            for w in wholes or []:
                if isinstance(w, list) and len(w) >= 3 and isinstance(w[0], str) and isinstance(w[1], int) \
                        and isinstance(w[2], dict):
                    if w[0] in FORGOT:
                        self.items.clear()
                        self.bytes = 0
                        self.forgets += 1
                    self._add("m", w[0], w[1], w[2], w[3] if len(w) > 3 else None)
            self._trim(now)
            self.cond.notify_all()

    def clocks(self, body, at, now):
        """What takes the robot's monotonic clock to its wall clock: {"unix_less_mono_ms": n}."""
        with self.cond:
            self._add("o", None, at, body, None)
            self._trim(now)
            self.cond.notify_all()

    def units(self, body, at, now):
        """The lamp's services as the session saw them: {"units": {name: [active, sub, restarts, pid]}, "since":
        when this server first saw them, "nr0": each one's restart count then}. Restarts are counted against it."""
        with self.cond:
            self._add("u", None, at, body, None)
            self._trim(now)
            self.cond.notify_all()

    def journal(self, ev, now):
        """One journal event, as the filter cut it (a step's time, how it ended, an action's fate)."""
        if not isinstance(ev, dict) or not isinstance(ev.get("at"), int):
            return
        with self.cond:
            self._add("j", None, ev["at"], ev, None)
            self._trim(now)
            self.cond.notify_all()

    def since(self, n, wait=0):
        """The items newer than number `n`, as (number, JSON text), and the newest number."""
        with self.cond:
            if wait and (not self.items or self.items[-1][0] <= n):
                self.cond.wait(timeout=wait)
            return [(k, t) for k, _, _, t in self.items if k > n], self.n
