"""Body and light on one clock, as the 529 has them: shapes that flow into each other, a sway with the head
thrown against it, a dip on the beat, and the ring drawn beside them.

    cat = Flow(
        body=[(1, {"elbow": -8, "nod": -6}), (3, {"elbow": 24, "nod": 12, "sway": 8}), (6, {})],
        light=[(0, glow("warm", 0.2)), (3, burst("orange")), (4.5, breathe("warm"))],
        beat=0.46 / speed, size=size,
    )
    going = cat.play(robot)
    await cat.at(3)          # the third beat
    await going

Every time is in beats from the start. It begins and ends standing.
"""

from __future__ import annotations

import asyncio
import math
from collections.abc import Callable, Sequence
from typing import Any

from .motion import COUNTS, JOINTS, LONGEST_S, SHORTEST_S, counts

Colour = tuple[float, float, float]
Paint = Callable[[float, int], Colour]  # beats since it began, and the pixel: 0 at the top, clockwise from in front

STEP_S = 0.06
WEAVE_BEATS = 0.125  # between two shapes of a woven body
PIXELS = 32
BRIGHTEST = 120  # the ring's own ceiling
MOST_PICTURES = 101  # of one light
COLOURS: dict[str, Colour] = {  # as pai_msgs' Light::TINTS
    "yellow": (1.0, 0.80, 0.0), "red": (1.0, 0.0, 0.0), "green": (0.0, 1.0, 0.12), "blue": (0.0, 0.22, 1.0),
    "cyan": (0.0, 0.90, 1.0), "purple": (0.62, 0.0, 1.0), "orange": (1.0, 0.34, 0.0), "pink": (1.0, 0.22, 0.42),
    "white": (1.0, 0.88, 0.72), "warm": (1.0, 0.55, 0.0), "off": (0.0, 0.0, 0.0),
}  # fmt: skip
# Counts from standing that each joint alone may go on every lamp, one without a reach map of its own too (pai-body's
# GESTURE_REACH). Together they must also keep the lamp's weight over its foot: BACK_MM and FORWARD_MM.
FARTHEST = {"nod": 198, "turn": 245, "shoulder": 355, "elbow": 355}
FARTHEST_ROLL = 465  # the head's roll and the base's turn together
FASTEST = {"nod": 850, "tilt": 1000, "turn": 900, "shoulder": 740, "elbow": 740}  # counts a second
# The body refuses a whole move ("it would tip") once the lamp's weight is 22 mm off the base's axis. Each lamp stands a
# little its own way, so these leave room for the three standing poses we know.
BACK_MM, FORWARD_MM = 18.5, 20.0
LOOKS = (-10.0, 0.0, 10.0)  # where the head may already look when an act begins
# How many beats after the hips each joint follows: the move runs through the body, and the head comes last.
FOLLOWS = {"turn": 0.0, "shoulder": 0.08, "elbow": 0.16, "nod": 0.26, "tilt": 0.3}
# Where the arm really takes the head, measured on the 3D lamp: bend them as ``LEAN | {"tilt": 10}``.
TALL = {"shoulder": 23, "elbow": 30, "nod": 0}  # at its full height, looking level
CHIN_UP = {"shoulder": 14, "elbow": 30, "nod": 17}  # high, its face to the sky
LEAN = {"shoulder": 21, "elbow": 0, "nod": 17}  # 7 cm toward the person, looking at them
PECK = {"shoulder": 17, "elbow": -30, "nod": -17}  # forward and down, its nose to the table
CURL = {"shoulder": 0, "elbow": -30, "nod": -17}  # its head down over its own foot
COIL = {"shoulder": -28, "elbow": -30, "nod": 0}  # small and low, looking level
REAR = {"shoulder": -24, "elbow": -4, "nod": -17}  # drawn back 7 cm, watching
SWINGS = {"sway": 0.0, "throw": 0.6, "dip": 0.0, "side": 1.0}
"""What a shape may have beside its joints, each going smoothly to its next:

``sway``: degrees the hips swing either way, the head against them; ``throw``: how much further than the hips the
head goes; ``dip``: degrees the whole body dips on each beat; ``side``: beats from one side to the other."""


class Flow:
    """``body``: (beat, shape) in their order, a shape being degrees from standing by joint. A joint not named stays
    as it was; ``{}`` is standing again, with nothing swinging. Two shapes alike are a stillness.

    ``light``: (beat, paint) or (beat, paint, beats it takes to come), a paint being one of those below.

    ``follow``: how far the body trails the hips, 1 as an animal's, 0 all at once. Where ``size`` takes a joint too far
    its whole way is made smaller, and where the lamp would tip, the arm's whole way. A swing too quick for the motors gets smaller and keeps its beat; shapes too far
    apart for their beats make all of it take longer, the light too."""

    def __init__(
        self,
        body: Sequence[tuple[float, dict[str, float]]],
        light: Sequence[tuple] = (),
        *,
        beat: float = 0.46,
        size: float = 1.0,
        follow: float = 1.0,
    ) -> None:
        shapes = [(0.0, {}), *body]
        if shapes[-1][1]:
            shapes.append((shapes[-1][0] + 2, {}))
        keys = [(0.0, dict.fromkeys(JOINTS, 0.0) | SWINGS)]
        for at, shape in shapes[1:]:
            if unknown := set(shape) - set(JOINTS) - set(SWINGS):
                raise ValueError(f"a shape has {', '.join([*JOINTS, *SWINGS])}; not {', '.join(sorted(unknown))}")
            if at <= keys[-1][0]:
                raise ValueError(f"beat {at} comes after beat {keys[-1][0]}")
            before = keys[-1][1]
            still = dict.fromkeys(JOINTS, 0.0) | {"sway": 0.0, "dip": 0.0, "throw": before["throw"], "side": before["side"]}
            keys.append((at, before | shape if shape else still))
        self.light = [(one[0], one[1], one[2] if len(one) > 2 else 1.0) for one in light]
        self.beats = keys[-1][0] + max(FOLLOWS.values()) * follow
        self.beat = max(beat, SHORTEST_S / self.beats)
        way = {name: _smooth([(at, shape[name]) for at, shape in keys]) for name in keys[0][1]}
        steps = max(math.ceil(self.beats * self.beat / STEP_S), 2)
        poses, phase, each = [], 0.0, self.beats / steps
        for i in range(steps + 1):
            t = i * each
            pose = {joint: way[joint](t - FOLLOWS[joint] * follow) for joint in JOINTS}
            side, throw = max(0.25, way["side"](t)), way["throw"](t)
            phase += math.pi * each / side if i else 0.0
            left = min(1.0, (steps - i) / 6)
            most = _swing(2 * side * self.beat) / size / (1 + max(0.0, throw))
            sway, dip = max(-most, min(most, way["sway"](t))) * left, way["dip"](t) * left
            swing = math.sin(phase) * sway
            pose["turn"] += swing
            pose["tilt"] -= math.sin(phase - 0.5 * FOLLOWS["tilt"] * follow) * sway * (1 + throw)
            down = (1 - math.cos(2 * math.pi * t)) / 2 * dip
            pose["shoulder"] -= down * 0.3
            pose["elbow"] -= down
            pose["nod"] += down * 0.5
            poses.append({joint: degrees * size for joint, degrees in pose.items()})
        poses[0] = poses[-1] = dict.fromkeys(JOINTS, 0.0)
        self.poses = _within_reach(poses)
        step = asked = self.beats * self.beat / steps
        self.slowed = None  # the joint and the beat that made all of it take longer, and how many times as long
        for joint in JOINTS:
            for i, (a, b) in enumerate(zip(self.poses, self.poses[1:])):
                if (needs := abs(b[joint] - a[joint]) * COUNTS / FASTEST[joint]) > step:
                    step, self.slowed = needs, (joint, round(i * each, 1), needs / asked)
        self.step_ms = math.ceil(step * 1000)
        self.seconds = self.step_ms * steps / 1000
        self.beat = self.seconds / self.beats
        if self.seconds > LONGEST_S:
            raise ValueError(f"that takes {self.seconds:.1f} s, and one move is at most {LONGEST_S:.0f} s")

    def play(self, robot: Any, colour: str = "warm", face: str | None = None) -> asyncio.Task[None]:
        """The move, and its light beside it. ``colour`` is the light's name for whoever asks what it shows. With a
        ``face``, one of FACES, the ring is an eye too: it looks where the head is about to go, blinks as the head
        turns quickly, and its lids go down and up with the head."""
        self._robot, self._going = robot, robot.draw(self.poses, self.step_ms)
        if self.light:
            pictures = min(MOST_PICTURES - 1, math.floor(self.seconds / 0.04))
            step_ms = math.ceil(self.seconds * 1000 / pictures)
            frames = [self.ring(min(self.beats, i * step_ms / 1000 / self.beat)) for i in range(pictures + 1)]
            if face is not None:
                eye = _Face(self.poses, self.step_ms / 1000, step_ms / 1000, *FACES[face])
                frames = [eye.over(shown, i * step_ms / 1000) for i, shown in enumerate(frames)]
            robot.light(colour, frames=frames, step_ms=step_ms, beside=self._going)
        return self._going

    async def at(self, beat: float) -> None:
        """Until that beat of the move, from when the body began it. A move cut, dropped or failed before it ends
        the act here."""
        began = await self._robot.begins(self._going)
        left = 0.0 if began is None else began + beat * self.beat - asyncio.get_running_loop().time()
        if left > 0:
            await asyncio.wait({self._going}, timeout=left)
        if self._going.done():
            self._going.result()
            missed = getattr(self._robot, "_missed", None)
            if missed is not None and missed.ident == self._going.get_name():
                raise missed  # no move to go beside: nothing more is said or shown

    def ring(self, beat: float) -> list[tuple[int, int, int]]:
        """The 32 pixels at a beat: each paint comes over the one before it."""
        shown = [(0.0, 0.0, 0.0)] * PIXELS
        for at, paint, comes in self.light:
            if beat < at:
                break
            k = 1.0 if comes <= 0 or at <= 0 else _ease((beat - at) / comes)
            shown = [
                tuple(a + (b - a) * k for a, b in zip(before, paint(beat - at, i))) if k < 1 else paint(beat - at, i)
                for i, before in enumerate(shown)
            ]
        return [tuple(round(BRIGHTEST * min(1.0, max(0.0, share))) for share in pixel) for pixel in shown]


# How far the upper lid hangs and the lower one is pushed up, as shares of the ring's half, and how much one side hangs more.
FACES = {
    "open": (0.0, 0.0, 0.0), "smile": (0.0, 0.7, 0.0), "tease": (0.1, 0.5, 0.35), "puzzled": (0.35, 0.1, 0.75),
    "shy": (0.55, 0.1, 0.2), "heavy": (0.7, 0.0, 0.4),
}  # fmt: skip
LEAD_S, SHUT_S, APART_S = 0.3, 0.26, 1.9  # the eyes ahead of the head; a blink; between two blinks


class _Face:
    def __init__(self, poses: list[dict[str, float]], step_s: float, picture_s: float, upper: float, lower: float, slant: float):
        self.poses, self.step_s, self.lids = poses, step_s, (upper, lower, slant)
        self.shut_s = max(SHUT_S, 3 * picture_s)  # so that no blink falls between two pictures
        self.blinks, quick, over = [], 0.0, (len(poses) - 1) * step_s
        for n in range(int(over / 0.02)):
            at = n * 0.02
            before, quick = quick, math.dist(self._looks(at - 0.05), self._looks(at + 0.05)) / 0.1
            if before < 25 <= quick and at - (self.blinks[-1] if self.blinks else -APART_S) >= APART_S:
                self.blinks.append(at)

    def _looks(self, at: float) -> tuple[float, float]:
        """Degrees to its right, and up: the arm carries the head."""
        place = min(max(at / self.step_s, 0.0), len(self.poses) - 1)
        i = min(int(place), len(self.poses) - 2)
        a, b, k = self.poses[i], self.poses[i + 1], place - i
        now = {joint: a[joint] + (b[joint] - a[joint]) * k for joint in a}
        return now["turn"], now["nod"] + now["elbow"] / 2 - now["shoulder"] / 2

    def over(self, shown: list[tuple[int, int, int]], at: float) -> list[tuple[int, int, int]]:
        (right, up), (soon_right, soon_up) = self._looks(at), self._looks(at + LEAD_S)
        # Its right is the left of whoever sits in front, and the pixels are counted from there.
        across = max(-1.0, min(1.0, -((soon_right - right) / 7 + right / 45)))
        rise = max(-1.0, min(1.0, (soon_up - up) / 9 + up / 50))
        shut = max((max(0.0, 1 - abs((at - one) / self.shut_s - 0.5) * 2) ** 0.6 for one in self.blinks if 0 < at - one < self.shut_s), default=0.0)
        hang, push, slant = self.lids
        k = _ease(min(1.0, at / 0.4, max(0.0, ((len(self.poses) - 1) * self.step_s - at) / 0.4)))  # from the plain ring and back to it
        droop, out = max(-0.4, min(0.7, -up / 25)), []
        for i, pixel in enumerate(shown):
            x, y = math.sin(2 * math.pi * i / PIXELS), math.cos(2 * math.pi * i / PIXELS)
            top, bottom = min(1.0, 1 - hang - 0.6 * slant * x - 0.6 * droop), -1 + push
            top, bottom = top + (-0.1 - top) * shut, bottom + (-0.1 - bottom) * shut
            open_ = min(1.0, max(0.0, (top - y) * 4 + 0.75)) * min(1.0, max(0.0, (y - bottom) * 4 + 0.75))
            share = (0.05 + 0.95 * open_) * min(1.25, max(0.3, 0.9 + 0.5 * (across * x + rise * y)))
            out.append(tuple(min(BRIGHTEST, round(c * (1 - k + k * share))) for c in pixel))
        return out


def weave(
    end: float, *, ramps: dict[str, float] | None = None, **ways: Sequence[tuple[float, float, float]]
) -> list[tuple[float, dict[str, float]]]:
    """A ``body`` for a slow move, to play with ``follow=0``: each joint's own long curves, (from, until, degrees), laid
    over one another, so that one is on its way while another turns. It stands again at beat ``end``.

    A joint eases all its way. One in ``ramps`` goes at one even pace between a start and an end that each take that
    share of its way, up to 0.5: short ones for a motor that sticks when it starts slowly."""
    ramps = ramps or {}

    def eased(k: float, ramp: float | None) -> float:
        if ramp is None:
            return _ease(k)
        if k > 0.5:
            return 1 - eased(1 - k, ramp)
        return (k * k / (2 * ramp) if k < ramp else k - ramp / 2) / (1 - ramp)

    def at(joint: str, beat: float) -> float:
        now = 0.0
        for start, until, to in ways[joint]:
            if beat < until:
                return now + (to - now) * eased(max(0.0, (beat - start) / (until - start)), ramps.get(joint))
            now = to
        return now

    steps = round(end / WEAVE_BEATS)
    beats = [end * i / steps for i in range(1, steps)]
    return [(beat, {joint: at(joint, beat) for joint in ways}) for beat in beats] + [(end, {})]


# ---- paints: what the ring shows, by beats since it began and pixel
def glow(colour: str | Colour, level: float = 1.0) -> Paint:
    """One colour, still."""
    shown = _lit(colour, level)
    return lambda beat, i: shown


def breathe(colour: str | Colour, low: float = 0.15, high: float = 0.6, beats: float = 4.0) -> Paint:
    """Swells and sinks, once in so many beats."""
    return lambda beat, i: _lit(colour, low + (high - low) * (1 - math.cos(2 * math.pi * beat / beats)) / 2)


def run(colour: str | Colour, beats: float = 2.0, width: float = 8.0, back: float = 0.06, way: int = 1) -> Paint:
    """A soft light that goes round the ring once in so many beats, its tail so many pixels long; ``way`` -1 goes
    the other way, and ``back`` is how much of the colour the rest keeps."""

    def paint(beat: float, i: int) -> Colour:
        behind = way * (way * beat / beats * PIXELS - i) % PIXELS
        ahead = PIXELS - behind
        return _lit(colour, back + (1 - back) * max(0.0, 1 - behind / width, 1 - ahead / 1.5))

    return paint


def burst(colour: str | Colour, beats: float = 1.5, low: float = 0.15, start: int = 0) -> Paint:
    """Opens from one pixel (0 is the top) round to the other side at once, and dies down over so many beats. Give it a
    short coming: ``(4, burst("white"), 0.15)``."""

    def paint(beat: float, i: int) -> Colour:
        far = abs((i - start + PIXELS // 2) % PIXELS - PIXELS // 2) / (PIXELS / 2)
        opened = _ease((beat * 4 - far) * 2 + 0.6)
        return _lit(colour, low + (1 - low) * opened * math.exp(-2.2 * max(0.0, beat - 0.3) / beats))

    return paint


def fill(colour: str | Colour, beats: float = 3.0, level: float = 0.9, back: float = 0.05, down: bool = False) -> Paint:
    """Rises from the bottom of the ring to the top over so many beats and stays; ``down``: sinks from full."""

    def paint(beat: float, i: int) -> Colour:
        height = (1 + math.cos(2 * math.pi * i / PIXELS)) / 2
        full = min(1.0, beat / beats)
        full = 1 - full if down else full
        return _lit(colour, back + (level - back) * _ease((full * 1.3 - height) / 0.3))

    return paint


def twinkle(colour: str | Colour, low: float = 0.08, high: float = 0.9, beats: float = 3.0, share: float = 0.4) -> Paint:
    """Pixels that come and go softly, each in its own time; about ``share`` of them at once."""

    def paint(beat: float, i: int) -> Colour:
        own = (i * 0.618034) % 1
        wave = math.sin(2 * math.pi * (beat / (beats * (0.8 + 0.5 * own)) + own * 7))
        return _lit(colour, low + (high - low) * _ease((wave - 1 + 2 * share) / (2 * share)))

    return paint


def halves(left: Paint, right: Paint) -> Paint:
    """One paint on the ring's left and another on its right, seen from in front."""

    def paint(beat: float, i: int) -> Colour:
        k = (1 + max(-1.0, min(1.0, 4 * math.sin(2 * math.pi * i / PIXELS)))) / 2
        return tuple(a + (b - a) * k for a, b in zip(left(beat, i), right(beat, i)))

    return paint


def over(*paints: Paint) -> Paint:
    """Several at once: of each channel the brightest."""
    return lambda beat, i: tuple(map(max, *(paint(beat, i) for paint in paints)))


def _swing(seconds: float) -> float:
    """How many degrees either way the head can swing in so many seconds there and back, on a motor that speeds up slowly."""
    quick = 2 * math.pi / seconds
    return min(FASTEST["tilt"] / quick, max(50.0, 6000 / quick**2)) / COUNTS


def _lit(colour: str | Colour, level: float) -> Colour:
    return tuple(share * level for share in (COLOURS[colour] if isinstance(colour, str) else colour))


def _ease(k: float) -> float:
    k = min(1.0, max(0.0, k))
    return k * k * (3 - 2 * k)


def _smooth(keys: list[tuple[float, float]]) -> Callable[[float], float]:
    """One line through (beat, value) with no corner in it and no way past a key: it rests at each turning point
    and between two values alike, and goes on through every other."""
    gaps = [b[0] - a[0] for a, b in zip(keys, keys[1:])]
    slopes = [(b[1] - a[1]) / gap for a, b, gap in zip(keys, keys[1:], gaps)]
    lean = [0.0]
    for (s, t), (g, h) in zip(zip(slopes, slopes[1:]), zip(gaps, gaps[1:])):
        lean.append(0.0 if s * t <= 0 else 3 * (g + h) / ((2 * h + g) / s + (h + 2 * g) / t))
    lean.append(0.0)

    def at(beat: float) -> float:
        if beat <= keys[0][0]:
            return keys[0][1]
        for n, gap in enumerate(gaps):
            if beat < keys[n + 1][0]:
                k = (beat - keys[n][0]) / gap
                a, b = keys[n][1], keys[n + 1][1]
                rest = 3 * k * k - 2 * k**3
                return a + (b - a) * rest + gap * (lean[n] * (k - 2 * k * k + k**3) + lean[n + 1] * (k**3 - k * k))
        return keys[-1][1]

    return at


def _within_reach(poses: list[dict[str, float]]) -> list[dict[str, float]]:
    """A joint that would go too far goes all its way smaller, so that nothing stops at an edge."""
    share = dict.fromkeys(JOINTS, 1.0)
    for joint, most in FARTHEST.items():
        low, high = JOINTS[joint][2:4]
        for pose in poses:
            room = min(most / COUNTS, high if pose[joint] > 0 else -low)
            if abs(pose[joint]) > room:
                share[joint] = min(share[joint], room / abs(pose[joint]))
    for pose in poses:
        room = FARTHEST_ROLL / COUNTS - abs(pose["turn"]) * share["turn"]
        if abs(pose["tilt"]) > room:
            share["tilt"] = min(share["tilt"], room / abs(pose["tilt"]))
    poses = [{joint: degrees * share[joint] for joint, degrees in pose.items()} for pose in poses]

    def with_arm(kept: float) -> list[dict[str, float]]:
        return [pose | {"shoulder": pose["shoulder"] * kept, "elbow": pose["elbow"] * kept} for pose in poses]

    def stands(kept: float) -> bool:
        ways = [weight_mm(pose) for pose in with_arm(kept)]
        return min(way[0] for way in ways) >= -BACK_MM and max(way[1] for way in ways) <= FORWARD_MM

    return with_arm(next((n / 64 for n in range(64, 0, -1) if stands(n / 64)), 0.0))


def weight_mm(pose: dict[str, float]) -> tuple[float, float]:
    """How far forward of its base's axis a shape takes the lamp's weight (behind it is under 0), the least and the most
    over LOOKS: pai-body's own sum (``cog.rs``) as the three links it comes to, the same to 0.1 mm."""
    lower = math.radians(pose.get("shoulder", 0.0))
    upper = lower - math.radians(pose.get("elbow", 0.0))
    arm = 31.20 * math.sin(lower) - 13.42 * math.cos(lower) + 10.01 * math.sin(upper) + 11.41 * math.cos(upper)
    heads = [upper - math.radians(pose.get("nod", 0.0) + look) for look in LOOKS]
    ways = [arm + 5.76 * math.sin(head) + 3.57 * math.cos(head) for head in heads]
    return min(ways), max(ways)
