"""The Stream view's model: Brain v3's stream of thought (the Dec 22 design) as it runs on the lamp.

A step of `pai-thought` comes from its journal, cut on the lamp to codes (journal_filter: `tstep`, `tend`): its
id, its cause (an event or the clock), its actions' count and its time, or how it ended when it never finished
(cut by a new moment, failed, refused) with a fixed code. pai-choice's journal says, per step and per action,
what it passed over or had refused (`cact`). Each action's outcome is `robot/outcome` whose `ask` is the
action's id (the step's id, "-", its place in the step). `thought/step` itself stays on the lamp
(pai_msgs::STAYS_ON_THE_LAMP) but for the lamp's own words the listener lets through (lamp_loop.CURIOUS), which
feed the curious panel only; a forget (`memory/forgot`) clears that panel.
The state is `mood/state`: asleep or awake, and its needs; the feeling, when a step's is ever read, is the step's
`answers.mood` when it is one of the four.

Nothing here is saved: like the Turns rows, the steps stay in the server's memory, and a restart starts empty.
"""
import collections
import re

KEEP_MS = 30 * 60 * 1000     # steps are kept for the last 30 minutes, which the counts cover
KEEP_STEPS = 2500            # and never more than this (a step a second for 40 minutes)
ROWS = 80                    # the newest steps the page draws
STATE_STALE_MS = 10 * 1000   # pai-mood says its state at least once a second: older than this is not known
FEELING_MS = 90 * 1000       # how long pai-mood holds a feeling a step named
FEELINGS = ("glad", "lively", "low", "calm")
CURIOUS_MOST = 60            # the curious panel's newest items kept, in memory only (serve.py never saves them)
# A talk of the lamp's own reads as a question when it asks one: a question mark, or an ask said as a wish to ask.
ASKING = re.compile(r"\?|^(ask|find out|wonder)\b", re.I)
# robot/outcome's word -> the page's
OUTCOME_WORD = {"did": "did", "dropped": "dropped", "failed": "failed", "cut": "cut"}


def median(values):
    values = sorted(values)
    if not values:
        return None
    mid = len(values) // 2
    return values[mid] if len(values) % 2 else (values[mid - 1] + values[mid]) // 2


class Stream:
    def __init__(self):
        self.steps = collections.OrderedDict()          # step id -> its facts
        self.loose = collections.OrderedDict()          # an action or outcome whose step is not known yet
        self.state = {"asleep": None, "needs": None, "at": None}   # from mood/state, while pai-mood runs
        self.thought_state = (None, None, None)                     # (asleep, since_us, at) from thought/state
        self.world_needs = (None, None)                             # (needs, at) from world/state
        self.feeling = None                             # (mood, at) from the newest step that named one
        self.last_step_at = None
        self.curious = collections.deque(maxlen=CURIOUS_MOST)   # {at, step, kind: noticed|asked|said|learned, text}
        self.last_seeing = None

    # -- joining ------------------------------------------------------------------------------------------
    def _step(self, sid, at):
        step = self.steps.get(sid)
        if step is None:
            step = self.steps[sid] = {"id": sid, "at": at, "cause": None, "ms": None, "count": None, "end": None,
                                      "why": None, "said": {}, "acts": {}, "mood": None}
            while self.steps and (len(self.steps) > KEEP_STEPS
                                  or at - next(iter(self.steps.values()))["at"] > KEEP_MS):
                self.steps.popitem(last=False)
            for key in [k for k in self.loose if k == sid or k.startswith(sid + "-")]:
                for kind, item in self.loose.pop(key):
                    self._attach(step, key, kind, item)
        return step

    def _owner(self, aid):
        """The step an id belongs to, and the action's place: (step, place) or (step, None) for the step itself."""
        if aid in self.steps:
            return self.steps[aid], None
        head, _, tail = aid.rpartition("-")
        if head in self.steps and tail.isdigit():
            return self.steps[head], tail
        return None, None

    def _attach(self, step, aid, kind, item):
        place = aid[len(step["id"]) + 1:] if aid != step["id"] else None
        if place is None:
            if kind == "said":
                step["said"][item["kind"]] = {"how": item["how"], "code": item["code"]}
            return
        act = step["acts"].setdefault(place, {"place": place, "kind": None, "what": None, "choice": None,
                                              "outcome": None})
        if kind == "said":
            act["choice"] = {"how": item["how"], "code": item["code"]}
            if item.get("kind"):
                act["kind"] = act["kind"] or item["kind"]
        elif kind == "outcome":
            act["outcome"] = item
            act["kind"] = act["kind"] or item.get("who")
            act["what"] = act["what"] or item.get("what")

    def _put(self, aid, kind, item):
        step, _ = self._owner(aid)
        if step is not None:
            self._attach(step, aid, kind, item)
            return
        self.loose.setdefault(aid, []).append((kind, item))
        while len(self.loose) > 300:
            self.loose.popitem(last=False)

    # -- what comes in --------------------------------------------------------------------------------------
    def journal(self, ev):
        """One journal event, cut on the lamp (journal_filter.reduce)."""
        k, at, sid = ev.get("k"), ev.get("at"), ev.get("id")
        if not isinstance(at, int) or not isinstance(sid, str) or not sid:
            return
        if k == "tstep":
            step = self._step(sid, at)
            step.update(cause=ev.get("cause"), ms=ev.get("ms"), count=ev.get("actions"), end="done", at=at)
            self.last_step_at = max(self.last_step_at or 0, at)
        elif k == "tend":
            step = self._step(sid, at)
            if step["end"] != "done":
                step.update(end=ev.get("how"), why=ev.get("why"), at=at)
            self.last_step_at = max(self.last_step_at or 0, at)
        elif k == "cact":
            self._put(sid, "said", {"kind": ev.get("kind"), "how": ev.get("how"), "code": ev.get("code"), "at": at})

    def field(self, topic, at, f):
        """One message's whole-read fields (lamp_loop.FIELDS), as the listener sends them."""
        if not isinstance(f, dict) or not isinstance(at, int):
            return
        if topic == "robot/outcome" and isinstance(f.get("ask"), str):
            item = {"outcome": OUTCOME_WORD.get(f.get("outcome"), f.get("outcome")), "why": f.get("why"),
                    "by": f.get("by"), "who": f.get("who"), "what": f.get("what"), "took_ms": f.get("took_ms"),
                    "at": at}
            self._put(f["ask"], "outcome", item)
        elif topic == "mood/state":
            needs = f.get("needs") if isinstance(f.get("needs"), dict) else None
            self.state = {"asleep": f.get("asleep") if isinstance(f.get("asleep"), bool) else None,
                          "needs": {k: v for k, v in (needs or {}).items()
                                    if k in ("company", "rest", "curiosity") and isinstance(v, (int, float))} or None,
                          "at": at}
        elif topic == "thought/state" and isinstance(f.get("asleep"), bool):
            # pai-thought's own sleep (the one rule: 15 minutes with nobody), which replaces mood/state's.
            since = f.get("since_us") if isinstance(f.get("since_us"), int) else None
            self.thought_state = (f["asleep"], since, at)
        elif topic == "world/state":
            # While mood/state isn't read, the needs the stream itself is shown (world/state's self.needs).
            needs = (f.get("self") or {}).get("needs") if isinstance(f.get("self"), dict) else None
            if isinstance(needs, dict):
                self.world_needs = ({k: v for k, v in needs.items()
                                     if k in ("company", "rest", "curiosity") and isinstance(v, (int, float))}
                                    or None, at)
        elif topic == "memory/forgot":
            self.curious.clear()                    # "forget" reaches the panel: the lamp's notes are often about
            self.last_seeing = None                 # a person, and none is tied to one here, so all go
        elif topic == "thought/step" and isinstance(f.get("id"), str):
            # The curious panel: only what the listener lets leave (lamp_loop.CURIOUS), the lamp's own words.
            sid = f["id"]
            seeing = (f.get("answers") or {}).get("seeing") if isinstance(f.get("answers"), dict) else None
            if isinstance(seeing, str) and seeing and seeing != self.last_seeing:
                self.last_seeing = seeing           # what it sees, told again only when it changes
                self.curious.append({"at": at, "step": sid, "kind": "noticed", "text": seeing})
            for action in f.get("actions") or []:
                if not isinstance(action, dict) or not isinstance(action.get("what"), str):
                    continue
                if action.get("kind") == "note":
                    self.curious.append({"at": at, "step": sid, "kind": "learned", "text": action["what"]})
                elif action.get("kind") == "talk":
                    kind = "asked" if ASKING.search(action["what"]) else "said"
                    self.curious.append({"at": at, "step": sid, "kind": kind, "text": action["what"]})

    # -- what the page shows ---------------------------------------------------------------------------------
    def state_at(self, t):
        """The state as known at `t`: what is older than its window is not known (None), so a lamp that stopped
        saying it never shows as awake."""
        fresh = lambda at, window: isinstance(at, int) and isinstance(t, int) and t - at <= window
        asleep, needs = None, None
        if fresh(self.state["at"], STATE_STALE_MS):
            asleep, needs = self.state["asleep"], self.state["needs"]
        elif fresh(self.world_needs[1], STATE_STALE_MS):
            needs = self.world_needs[0]
        if fresh(self.thought_state[2], STATE_STALE_MS):
            asleep = self.thought_state[0]          # the stream's own, once pai-thought says it
        feeling = self.feeling if self.feeling and fresh(self.feeling[1], FEELING_MS) and asleep is not True else None
        return {"asleep": asleep, "needs": needs, "at": self.state["at"],
                "feeling": feeling[0] if feeling else None, "feeling_at": feeling[1] if feeling else None}

    def snapshot(self, t):
        steps = list(self.steps.values())
        recent = [s for s in steps if isinstance(t, int) and t - s["at"] <= KEEP_MS]
        counts = collections.Counter(s["end"] or "running" for s in recent)
        rows = []
        for s in reversed(steps[-ROWS:]):
            acts = [s["acts"][k] for k in sorted(s["acts"], key=lambda k: int(k) if k.isdigit() else 0)]
            rows.append(dict(s, acts=acts))
        return {
            "steps": rows,
            "last_30_min": {"steps": len(recent), "done": counts.get("done", 0), "cut": counts.get("cut", 0),
                            "failed": counts.get("failed", 0), "refused": counts.get("refused", 0),
                            "median_ms": median([s["ms"] for s in recent if isinstance(s["ms"], int)])},
            "state": self.state_at(t),
            "last_step_at": self.last_step_at,
            "curious": list(reversed(self.curious)),
            "curious_30_min": dict(collections.Counter(c["kind"] for c in self.curious
                                                       if isinstance(t, int) and t - c["at"] <= KEEP_MS)),
        }
