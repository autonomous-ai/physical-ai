"""reply_times.py: the Reply time view. Where a spoken reply's time goes, stage by stage, for every turn the
lamp answered, from the journal lines journal_filter.py already cuts to numbers (no words reach it):

  words     the voice's speech to text came back       (pai-voice: "request N heard W words, the last X ms
                                                         after the line ended": the turn's end is X ms before)
  verdict   the voice's verdict on the call             (pai-voice: "request N: its answer is ...")
  mind      the line came to the mind                   (pai-mind: "line L: ...; the end E ms after it came")
  token     the mind's model began its answer           (pai-mind's first model round: "begun at B ms")
  sound     the voice's first answer audio              (pai-voice: "request N first answer audio ...")

Each stage is ms after the turn's end, so a turn reads left to right as one clock. A stage whose line is not in
the journal stays empty; the medians count only turns that have it.

The route: "composed" when the mind asked its model for the line; "habit" when the mind answered with no model
round, or the voice said its fixed line; "voice" when no line at the mind joins the turn (an answer the voice
made itself). The mind's line and the voice's request don't share an id on every build, so they are joined by
time: the latest heard words at most 8 s before the line came to the mind, and at most 1 s after.

Medians and the 90th percentile (nearest rank) per hour, per route, per stage.
"""
import collections
import time

STAGES = ("words", "verdict", "mind", "token", "sound")
KEEP_MS = 26 * 3_600_000      # a day of turns, and the evening before
KEEP_EVENTS = 20_000
PAIR_MS = 120_000             # a request's verdict and first audio come within this of its words
MIND_BEFORE_MS = 8_000        # a line comes to the mind at most this long after its words
MIND_AFTER_MS = 1_000         # ... or this long before them (clocks of two programs)
KINDS = ("heard", "verdict", "first", "mline")


def _key(ev):
    return (ev.get("k"), ev.get("at"), ev.get("request"), ev.get("line"))


def pct(values, p):
    """The p-th percentile by nearest rank, or None."""
    v = sorted(values)
    if not v:
        return None
    k = max(1, -(-len(v) * p // 100))
    return v[int(k) - 1]


class Replies:
    def __init__(self):
        self.events = collections.deque(maxlen=KEEP_EVENTS)
        self.keys = set()
        self.day_done = False         # the filter sent the day's history once: serve.py asks for it no more

    def journal(self, ev):
        """Any journal event: the stage lines are kept once each, live, read again or from the day's history."""
        if ev.get("k") == "day_done":
            self.day_done = True
            return
        if ev.get("k") not in KINDS or not isinstance(ev.get("at"), int):
            return
        key = _key(ev)
        if key in self.keys:
            return
        if len(self.events) == self.events.maxlen:
            self.keys.discard(_key(self.events[0]))
        self.events.append({k: ev.get(k) for k in ("k", "at", "request", "last_ms", "played", "reason", "ms", "fixed",
                                                    "line", "ended", "first_ms", "end_ms", "rounds")})
        self.keys.add(key)

    def turns(self, now=None):
        """Each answered turn: its stages in ms after the turn's end, its route and its hour."""
        now = now or int(time.time() * 1000)
        evs = sorted((e for e in self.events if now - e["at"] <= KEEP_MS), key=lambda e: e["at"])
        heard = [e for e in evs if e["k"] == "heard" and isinstance(e.get("last_ms"), int)]
        later = collections.defaultdict(list)      # request -> its verdicts and first audios, in time order
        for e in evs:
            if e["k"] in ("verdict", "first"):
                later[e.get("request")].append(e)
        # the lines at the mind in the order they came, walked with a moving start: heard words are in time order
        lines = sorted(((e["at"] - e["end_ms"], e) for e in evs if e["k"] == "mline" and isinstance(e.get("end_ms"), int)),
                       key=lambda x: x[0])
        out = []
        taken = set()
        start = 0
        for h in heard:
            while start < len(lines) and lines[start][0] < h["at"] - MIND_AFTER_MS:
                start += 1
            end = h["at"] - h["last_ms"]
            mine = [e for e in later.get(h.get("request"), []) if h["at"] <= e["at"] <= h["at"] + PAIR_MS]
            first = next((e for e in mine if e["k"] == "first"), None)
            if not first:
                continue                            # no answer was said: not a spoken reply
            verdict = next((e for e in mine if e["k"] == "verdict" and e["at"] <= first["at"]), None)
            t = {"at": end, "request": h.get("request"), "words": h["last_ms"],
                 "verdict": verdict["at"] - end if verdict else None, "mind": None, "token": None,
                 "sound": first["at"] - end, "fixed": bool(first.get("fixed")), "route": "voice"}
            # the line at the mind: the first one that came after these words, before the answer sounded
            for i in range(start, len(lines)):
                came, m = lines[i]
                if came > h["at"] + MIND_BEFORE_MS or came > first["at"]:
                    break
                if i in taken:
                    continue
                taken.add(i)
                t["mind"] = came - end
                rounds = m.get("rounds") or []
                begun = next((r[1] for r in rounds if isinstance(r, list) and len(r) > 1 and r[1] is not None), None)
                t["token"] = came + begun - end if begun is not None else None
                t["route"] = "composed" if rounds else "habit"
                break
            if t["fixed"] and t["route"] != "composed":
                t["route"] = "habit"
            out.append(t)
        return out

    def snapshot(self, now=None, tz_s=None):
        """The view's numbers: per hour (local), per route, per stage, the count, median and p90; the day's
        totals per route; and the newest turns, each with its stages."""
        ts = self.turns(now)
        if tz_s is None:
            tz_s = -time.timezone if not time.localtime().tm_isdst else -time.altzone
        hour = lambda at: (at + tz_s * 1000) // 3_600_000 * 3_600_000 - tz_s * 1000

        def stats(group):
            return {"n": len(group), "stages": {s: {"n": len([t[s] for t in group if t[s] is not None]),
                                                    "median": pct([t[s] for t in group if t[s] is not None], 50),
                                                    "p90": pct([t[s] for t in group if t[s] is not None], 90)}
                                                for s in STAGES}}
        hours = collections.defaultdict(lambda: collections.defaultdict(list))
        for t in ts:
            hours[hour(t["at"])][t["route"]].append(t)
            hours[hour(t["at"])]["all"].append(t)
        routes = collections.defaultdict(list)
        for t in ts:
            routes[t["route"]].append(t)
            routes["all"].append(t)
        return {"stages": list(STAGES), "tz_s": tz_s,
                "hours": [{"at": h, "routes": {r: stats(g) for r, g in sorted(v.items())}} for h, v in sorted(hours.items())],
                "day": {r: stats(g) for r, g in sorted(routes.items())},
                "turns": [{k: t[k] for k in ("at", "route") + STAGES} for t in ts[-40:]][::-1]}
