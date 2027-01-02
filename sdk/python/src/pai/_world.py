"""pai.world: what the robot knows of the moment, by parts, with "unknown" where it can't tell.

``now()`` is ``world/state``; the thin parts are read from the topics that tell them. A value nobody can
tell is the word "unknown", as ``privacy`` and ``talking_to`` say it on the robot, never the quiet answer:
0 people means that the robot looked and saw nobody.
"""

from __future__ import annotations

import copy
import threading
import time
from collections.abc import Callable, Iterator
from typing import TYPE_CHECKING, Any

if TYPE_CHECKING:
    from .client import Lamp

UNKNOWN = "unknown"
# world/state is said at least every second and is good for 3 (its declaration on the robot).
GOOD_FOR = 3.0
# The robot says its lists of apps at least every 10 s, each good for 30.
LISTS_GOOD_FOR = 30.0
# An app's line lasts 10 minutes at most (apps/context's for_ms): once listened to for that long, "no line" is true.
LINES_MOST = 600.0
# How often a wait looks whether the connection has ended.
_LOOK = 0.25

STATE = "world/state"
LINES = "apps/context"
# world/state's own fields, and the groups beside them.
FIELDS = (
    "people_in_view", "known_in_view", "facing_lamp", "someone_talking", "talking_to", "voices_recent",
    "lamp_last_spoke_ms_ago", "lamp_last_spoke_kind", "conversation_open", "window_left_ms", "tasks_running",
    "privacy", "muted", "quiet_hours", "room", "at_ms", "seq",
)
GROUPS = ("here", "people", "turn", "touch", "heard", "seen", "air", "hold", "focus", "self")
# Single values beside those. Without ``watching_s`` the eyes aren't looking just now.
BESIDE = ("news", "zone", "air_unavailable", "watching_s")
# Left out by the robot when there is none: it hasn't spoken since it began, nothing changed, no zone was given.
NONE_WHEN_ABSENT = ("lamp_last_spoke_ms_ago", "lamp_last_spoke_kind", "news", "zone", "air_unavailable")
# world/state's list of the names whose value only stands in just now: the robot can't tell them.
CANT_TELL = "unknown"


def told(state: Any) -> dict[str, Any]:
    """``world/state`` as now() gives it; None, or what is no object, as a robot that says nothing."""
    now: dict[str, Any] = dict.fromkeys((*FIELDS, *GROUPS, *BESIDE, CANT_TELL), UNKNOWN)
    if not isinstance(state, dict):
        return now
    now.update(copy.deepcopy(state))  # the program may change its own
    for field in NONE_WHEN_ABSENT:
        if field not in state:
            now[field] = None
    names = state.get(CANT_TELL)
    if isinstance(names, list):
        # This robot says what it can't tell, so a group it leaves out is one with nothing in it.
        for group in GROUPS:
            if group not in state:
                now[group] = [] if group in ("people", "hold") else None
        for name in names:
            if isinstance(name, str) and name != CANT_TELL:
                now[name] = UNKNOWN
    return now


class _Newest:
    """What one topic said last and when, listened to from the first use until the connection ends."""

    def __init__(self, lamp: Lamp, topic: str, each: Callable[[Any], None] | None = None) -> None:
        from .client import Subscription

        self.changed = threading.Condition()
        self.value: Any = None
        self.at: float | None = None
        self.count = 0
        self.since = time.monotonic()
        self._each = each
        self._lamp, self._topic = lamp, topic
        # A robot without the topic is no fault: it is waited for, and nothing is said.
        self._subscription = Subscription(lamp, topic, lamp._attach((topic,), 1 if each is None else 100, must_exist=False), self._take)

    def _take(self, value: Any) -> None:
        # When it came, not when it is taken: the first use can meet one that a listener of the program's got long ago.
        came = self._lamp._last_at(self._topic)
        with self.changed:
            if self._each is not None:
                self._each(value)
            self.value, self.at = value, came
            self.count += 1
            self.changed.notify_all()

    def fresh(self) -> Any:
        """The value while it is good, else None. Holding self.changed."""
        return self.value if self.at is not None and time.monotonic() - self.at < GOOD_FOR else None


class Kept:
    """What a connection keeps for pai.world, made at the first use."""

    def __init__(self) -> None:
        self._lock = threading.Lock()
        self._state: _Newest | None = None
        self._lines: _Newest | None = None
        self.lines: dict[str, tuple[str, str, float]] = {}  # app -> title, line, until (time.monotonic)

    def state(self, lamp: Lamp) -> _Newest:
        with self._lock:
            if self._state is None:
                self._state = _Newest(lamp, STATE)
            return self._state

    def told_lines(self, lamp: Lamp) -> _Newest:
        with self._lock:
            if self._lines is None:
                self._lines = _Newest(lamp, LINES, self._line)
            return self._lines

    def _line(self, said: Any) -> None:
        app = said.get("app") if isinstance(said, dict) else None
        if not isinstance(app, str):
            return
        line, for_ms = said.get("line"), said.get("for_ms")
        if isinstance(line, str) and line and isinstance(for_ms, (int, float)) and for_ms > 0:
            self.lines[app] = (str(said.get("name") or app), line, time.monotonic() + for_ms / 1000)
        else:
            self.lines.pop(app, None)


class World:
    """What the robot knows, by parts. Each call gives a plain dict of its own; nothing here changes the robot."""

    def __init__(self, connection: Callable[[], Lamp]) -> None:
        self._resolve = connection

    def _connection(self) -> Lamp:
        lamp = self._resolve()
        lamp._here()
        return lamp

    def now(self, *, timeout: float = 1.0) -> dict[str, Any]:
        """The moment: ``world/state``, with "unknown" for what the robot can't tell.

        All of it is "unknown" once ``world/state`` has been silent for 3 s, and on a robot without it: the
        fields stay, so ``now()["people_in_view"]`` always answers. None means there is none (the robot
        hasn't spoken yet). The first call waits up to ``timeout`` seconds for the first word of it.
        """
        lamp = self._connection()
        state = lamp._world.state(lamp)
        by = time.monotonic() + timeout
        with state.changed:
            while state.count == 0 and (left := by - time.monotonic()) > 0:
                _still(lamp)
                state.changed.wait(min(left, _LOOK))
            _still(lamp)
            return told(state.fresh())

    def listen(self, *, seconds: float | None = None) -> Iterator[dict[str, Any]]:
        """Each new now(), the newest only, and one that is all "unknown" when ``world/state`` falls silent.

        It ends after ``seconds``, or when the connection is closed here; one that was lost raises NotConnected.
        """
        lamp = self._connection()
        state = lamp._world.state(lamp)
        until = None if seconds is None else time.monotonic() + seconds
        seen, silent, began = -1, False, time.monotonic()
        while True:
            lamp._here()  # a process forked in between
            with state.changed:
                while True:
                    if until is not None and time.monotonic() >= until:
                        return
                    if lamp.closed:
                        if lamp._why is None:
                            return
                        _still(lamp)
                    value = state.fresh()
                    if value is not None and state.count != seen:
                        seen, silent = state.count, False
                        break
                    if value is None and not silent and time.monotonic() - began >= GOOD_FOR:
                        silent = True
                        break
                    state.changed.wait(_LOOK if until is None else max(0.0, min(_LOOK, until - time.monotonic())))
            yield told(value)

    def me(self) -> dict[str, Any]:
        """The robot itself: ``language``, ``zone`` and ``voice``, each None when none was chosen;
        ``name``, ``character`` and ``has`` are "unknown" for now."""
        lamp = self._connection()
        return {
            "name": UNKNOWN,
            "character": UNKNOWN,
            "language": _field(lamp, "setup/language", "language"),
            "zone": _field(lamp, "setup/zone", "zone"),
            "voice": _field(lamp, "setup/voice", "voice"),
            "has": UNKNOWN,
        }

    def can(self) -> dict[str, Any]:
        """What it can do: ``apps``, the installed ones, each with the ``tools`` it offers now; ``skills``
        is "unknown" for now."""
        lamp = self._connection()
        return {"apps": _apps(_listed(lamp, "apps/installed"), _listed(lamp, "apps/tools")), "skills": UNKNOWN}

    def apps(self) -> dict[str, Any] | str:
        """What installed apps tell now, by app: its ``title``, its ``line`` and the ``for_ms`` it still lasts.

        They are the app's words, not the robot's. Only lines that came since the first call are known, so it
        is "unknown" until one has come, or until 10 minutes have shown that there is none. On a robot that
        doesn't tell them it stays "unknown".
        """
        lamp = self._connection()
        newest = lamp._world.told_lines(lamp)
        since = lamp._listened_since(LINES)
        with newest.changed:
            _still(lamp)
            now = time.monotonic()
            lines = lamp._world.lines
            for app in [app for app, (_, _, until) in lines.items() if until <= now]:
                del lines[app]
            if not lines and (since is None or now - max(since, newest.since) < LINES_MOST):
                return UNKNOWN
            return {app: {"title": title, "line": line, "for_ms": int((until - now) * 1000)} for app, (title, line, until) in lines.items()}

    def known(self) -> str:
        """Whom the robot knows: "unknown" for now. Who is in view is now()["people"]."""
        self._connection()
        return UNKNOWN

    def today(self) -> str:
        """The day so far: "unknown" for now."""
        self._connection()
        return UNKNOWN

    def happened(self) -> str:
        """What happened lately: "unknown" for now."""
        self._connection()
        return UNKNOWN

    def get(self) -> dict[str, Any]:
        """All the parts at once, by name."""
        return {
            "me": self.me(), "can": self.can(), "known": self.known(), "today": self.today(),
            "happened": self.happened(), "apps": self.apps(), "now": self.now(),
        }


def _still(lamp: Lamp) -> None:
    with lamp._cond:
        lamp._check_open()


def _field(lamp: Lamp, topic: str, name: str) -> Any:
    """One field of a kept topic: "unknown" when the topic says nothing, None when it says there is none."""
    said = lamp._kept(topic)
    return said.get(name) if isinstance(said, dict) else UNKNOWN


def _listed(lamp: Lamp, topic: str) -> Any:
    """A list the robot repeats; None when it has none, or stopped saying it while the program listened."""
    said, came = lamp._kept(topic), lamp._last_at(topic)
    return None if came is not None and time.monotonic() - came >= LISTS_GOOD_FOR else said


def _apps(installed: Any, running: Any) -> Any:
    listed = installed.get("apps") if isinstance(installed, dict) else None
    if not isinstance(listed, list):
        return UNKNOWN
    offers = running.get("apps") if isinstance(running, dict) else None
    tools = {each.get("app"): each.get("tools", []) for each in offers if isinstance(each, dict)} if isinstance(offers, list) else None
    return [
        {"app": each.get("app"), "title": each.get("title"), "summary": each.get("summary"),
         "tools": UNKNOWN if tools is None else tools.get(each.get("app"), [])}
        for each in listed if isinstance(each, dict)
    ]
