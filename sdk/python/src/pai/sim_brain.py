"""A scripted Brain v3 story for the virtual lamp: the topics a brain view reads, with no brain behind them.

`python -m pai.sim_worker --brain-demo` plays one story of `LENGTH` seconds, again and again. Its shapes are the contract's
(os/docs/brain-v3-contract.md): `world/state` with `self`, `here` and `turn` (0.35), `skills/impulses`, `policy/decisions`,
`mind/decision`, `act/progress` (an act's end). No words and no names are on any of them. Times are microseconds on one monotonic
clock (`_us`); an id is an opaque string that the cause carries to its outcome.

The story is data and two pure functions (`events`, `world`), so a test can check every shape without a bridge. `Feed` plays it
on a bridge. When the real programs (pai-world, pai-policy, pai-mind) publish these topics on a lamp, this is not needed.
"""

from __future__ import annotations

import re
import threading
import time
from typing import Any

LENGTH = 60.0  # seconds of one story; the next begins at once, with new ids

# Which topics, and whether a late reader should find the latest value (the contract's kinds).
TOPICS = {
    "body/posture": "latest",
    "skills/impulses": "latest",
    "policy/decisions": "event",
    "mind/decision": "event",
    "act/progress": "event",
}

# Whether someone is here, from this second on (`world/state.here`): a fact, and never whether it is a good moment.
HERE = [(0, False), (4, True), (54, False)]
# Where the line a person is saying to the lamp is, from this second on (`world/state.turn`; None: no line is open).
TURN = [(0, None), (30, "speaking"), (31, "pausing"), (32, None)]
# The body's stand and its share, from this second on (`self.posture`).
POSTURE = [(0, "folded", 0), (5, "rising", 40), (8, "standing", 100), (55, "folding", 50), (58, "folded", 0)]
# How the lamp feels, from this second on: awake, energy and warmth, each 0 to 1 (`pai_msgs::SelfMood`). Its `felt`
# (glad, lively or low) is in FIELDS_STAY_ON_THE_LAMP: a bridge off the lamp takes it out, so the feed never sends it.
MOOD = [(0, 0.2, 0.5, 0.4), (5, 0.6, 0.5, 0.4), (8, 1.0, 0.8, 0.7), (44, 1.0, 0.8, 0.6), (55, 0.5, 0.7, 0.6), (58, 0.2, 0.7, 0.6)]
NEEDS = [(0, 0.3, 0.2, 0.4), (30, 0.1, 0.2, 0.5), (56, 0.4, 0.3, 0.4)]  # company, rest, curiosity

IMPULSES = {
    # id: skill, kind, needs words, its skill can say it plain (never the words: the skill keeps them), from, to
    "imp-1": ("reminders", "owed", True, True, 10, 21),
    "imp-2": ("stretch", "own", False, False, 35, 36),
}


def _until(table, t):
    """The newest row of a (from, ...) table whose `from` is not after t."""
    row = table[0]
    for each in table:
        if each[0] <= t:
            row = each
    return row


MIND_BEGINS_WITHIN_MS = 2000  # the choice's deadline for a go to the mind (`choice.rs`)


def _decision(impulse: str, verdict: str, why: str, to: str | None, opening: str) -> dict:
    """One `policy/decisions` message in the shape of `pai_msgs::ImpulseDecision` at the branch tip (its `check()`
    passed these on a box, 20 Dec): today's `Decision` fields (about `impulse`, the verdict as `choice`, no model,
    shadow off) plus `impulse`, `verdict`, `why`, `opening` and the impulse's `skill`. `to` and `deadline_ms` are
    there for a go and only a go. (#11808's choice says `deadline_ms: 0` and `to: null` for the others: the typed
    check refuses that, so the two disagree until one moves; the feed follows the type.)"""
    message = {"about": "impulse", "choice": verdict, "probability": 1.0 if verdict == "go" else 0.0, "answers": {},
               "by": "rule", "took_ms": 0, "shadow": False, "impulse": impulse, "verdict": verdict, "why": why,
               "opening": opening, "skill": IMPULSES[impulse][0]}
    if verdict == "go":
        message.update(to=to, deadline_ms=MIND_BEGINS_WITHIN_MS)
    return message


# An act's end as `act/progress` says it, in the words of `world/state.self.last` (`pai_msgs::ActProgress::end`).
OUTCOMES = {"done": "did", "failed": "failed", "stopped": "cut"}


def _end(ask: str, cause: str | None, kind: str, what: str, status: str, took_ms: int, **more: str) -> dict:
    """One `act/progress` message of an act that began and is over. What isn't known is left out."""
    return {"id": ask, "status": status, "kind": kind, "what": what, **({"cause": cause} if cause else {}), **more, "took_ms": took_ms}


def _plan() -> list[tuple[float, str, dict]]:
    """Every event of the story: (second, topic, message), the ids without the loop's prefix. Times in the
    messages are seconds here; `events` turns them into microseconds."""
    return [
        (11.0, "policy/decisions", _decision("imp-1", "wait", "talking", None, "busy")),
        (17.0, "policy/decisions", _decision("imp-1", "go", "open", "mind", "settled")),
        (18.0, "mind/decision", {"id": "mind-1", "cause": "moment", "cause_id": "imp-1", "said": True, "quiet": None,
                                 "acts": [{"actor": "light", "verb": "glow", "setting": "warm"},
                                          {"actor": "voice", "verb": "say", "setting": "reminder"},
                                          {"actor": "body", "verb": "nod", "setting": "small"}]}),
        (18.3, "act/progress", _end("ask-1", "mind-1", "light", "glow", "done", 120)),
        (19.9, "act/progress", _end("ask-2", "mind-1", "speech", "say", "done", 1500)),
        (20.4, "act/progress", _end("ask-3", "mind-1", "move", "nod", "stopped", 600, why="person_touch", by="person")),
        (32.0, "mind/decision", {"id": "mind-2", "cause": "line", "cause_id": "line-1", "said": True, "quiet": None,
                                 "acts": [{"actor": "voice", "verb": "say", "setting": "answer"}]}),
        (34.0, "act/progress", _end("ask-4", "mind-2", "speech", "say", "done", 2000)),
        (36.0, "policy/decisions", _decision("imp-2", "dropped", "expired", None, "to_me")),
        (44.0, "act/progress", _end("ask-5", None, "move", "stretch", "failed", 900, why="reach_limit")),
    ]


def _doing() -> list[tuple[str, str, float, float]]:
    """Acts under way, as (actor, act, from, to) in seconds: from the decision to the outcome."""
    return [("voice", "say", 18.0, 19.9), ("body", "nod", 18.0, 20.4), ("voice", "say", 32.0, 34.0)]


def events(n: int, base_us: int) -> list[tuple[float, str, dict]]:
    """The story's events for the n-th loop, whose second 0 is `base_us`: ids carry the loop's number, times are in us."""
    def at(second: float) -> int:
        return base_us + int(second * 1_000_000)

    def named(value: Any) -> Any:
        return f"L{n}-{value}" if isinstance(value, str) and re.fullmatch(r"(imp|mind|ask|line)-\d+", value) else value

    found = []
    for second, topic, message in _plan():
        message = {key: named(value) for key, value in message.items()}
        if topic == "act/progress":
            message["at_us"] = at(second)
        if topic == "policy/decisions":
            message["impulse"] = named(message["impulse"])
        if topic == "mind/decision":
            message["acts"] = [dict(each) for each in message["acts"]]
            if message.get("quiet") is None:  # pai-mind leaves `quiet` out when it spoke (checked on the box, 20 Dec)
                message.pop("quiet", None)
        found.append((second, topic, message))
    return found


def impulses(n: int, t: float, base_us: int) -> dict | None:
    """`skills/impulses` at second t: the impulses held, or None when none is (nothing is renewed)."""
    held = []
    for name, (skill, kind, words, plain, since, until) in IMPULSES.items():
        if since <= t < until:
            each = {"id": f"L{n}-{name}", "skill": skill, "kind": kind, "words": words, "person": 1 if words else None,
                    "since_us": base_us + int(since * 1_000_000), "until_us": base_us + int((until + 9) * 1_000_000),
                    "facts": {"minutes": 10} if words else {}}
            if plain:  # `plain` is a yes or no and left out when no: the words never travel here
                each["plain"] = True
            held.append(each)
    return {"impulses": held} if held else None


def posture(n: int, t: float, base_us: int) -> dict:
    """`body/posture` at second t, as pai-posture says it (checked on the box: stand, share, aim, moving, at_us)."""
    stand, share = _until(POSTURE, t)[1:]
    moving = stand in ("rising", "folding")
    return {"stand": stand, "share": share, "aim": {"yaw_rad": 0.0, "pitch_rad": 0.1 if share else 0.0}, "moving": moving,
            "at_us": base_us + int(t * 1_000_000)}


def world(n: int, t: float, base_us: int) -> dict:
    """The brain's part of `world/state` at second t: `here`, `turn` while a line is open, and `self` (doing, last,
    mood, needs, health, posture, waiting); the sim's own fields are kept beside it."""
    stand, share = _until(POSTURE, t)[1:]
    _, awake, energy, warmth = _until(MOOD, t)
    company, rest, curiosity = _until(NEEDS, t)[1:]
    last = []
    for second, topic, message in events(n, base_us):
        if topic == "act/progress" and second <= t:
            last.append({"ask": message["id"], "cause": message.get("cause"), "act": message["what"],
                         "outcome": OUTCOMES[message["status"]], "why": message.get("why")})
    held = impulses(n, t, base_us)
    waiting = [{"kind": f"{each['kind']}:{each['skill']}", "since_us": each["since_us"]} for each in held["impulses"]] if held else []
    since, someone = _until(HERE, t)
    turn_since, state = _until(TURN, t)
    turn = {"turn": {"state": state, "since_us": base_us + int(turn_since * 1_000_000)}} if state else {}
    return {
        "here": {"someone": someone, "since_us": base_us + int(since * 1_000_000)},
        **turn,
        "self": {
            "doing": [{"who": who, "what": what, "since_us": base_us + int(since * 1_000_000)}
                      for who, what, since, until in _doing() if since <= t < until],
            "last": last[-8:],
            "mood": {"awake": awake, "energy": energy, "warmth": warmth},
            "needs": {"company": company, "rest": rest, "curiosity": curiosity},
            "health": "ok",
            "posture": {"stand": stand, "share": share},
            "waiting": waiting,
        },
    }


class Feed:
    """Plays the story on a bridge: each event once, `skills/impulses` renewed each second while any is held, and
    `world/state` each second and when the story changes it (at most 10 a second)."""

    def __init__(self, bridge: Any, player: Any = None, *, clock=time.monotonic) -> None:
        self.bridge, self.player, self.clock = bridge, player, clock
        self.started = clock()
        self.base_us = time.monotonic_ns() // 1000
        self.stop = threading.Event()
        self.sent, self.shown, self.renewed, self.loop = set(), None, -1.0, -1
        for topic, kind in TOPICS.items():
            bridge.add_topic(topic, "json", kind=kind)

    def _loop(self) -> tuple[int, float, int]:
        now = self.clock() - self.started
        n = int(now // LENGTH)
        return n, now - n * LENGTH, self.base_us + int(n * LENGTH * 1_000_000)

    def run(self) -> None:
        while not self.stop.wait(0.1):
            self.step()

    def step(self) -> None:
        """What is due at this moment of the story, once."""
        n, t, base = self._loop()
        if n != self.loop:
            self.sent, self.loop = set(), n
        for index, (second, topic, message) in enumerate(events(n, base)):
            if second <= t and index not in self.sent:
                self.sent.add(index)
                self.bridge.emit(topic, message)
        held = impulses(n, t, base)
        if held and t - self.renewed >= 1.0:
            self.renewed = t
            self.bridge.emit("skills/impulses", held, keep=True)
        elif held is None and self.renewed >= 0:
            self.renewed = -1.0
            self.bridge.emit("skills/impulses", {"impulses": []}, keep=True)
        brain = world(n, t, base)
        if brain != self.shown or int(t) != int(max(t - 0.1, 0)):
            self.shown = brain
            self.publish_world(brain)
            self.bridge.emit("body/posture", posture(n, t, base), keep=True)

    def publish_world(self, brain: dict) -> None:
        """world/state: the sim's own fields (if its room has said any) with the brain's beside them."""
        if self.player is not None:
            self.player.brain_world = brain
        own = dict(self.bridge.kept.get("world/state") or {})
        own.pop("turn", None)  # a line that ended is left out, so the one kept from before must not stay
        self.bridge.emit("world/state", {**own, **brain}, keep=True)

    def start(self) -> "Feed":
        threading.Thread(target=self.run, name="simulated brain feed", daemon=True).start()
        return self

    def close(self) -> None:
        self.stop.set()
