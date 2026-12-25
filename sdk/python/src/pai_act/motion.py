"""From poses to the motion between them.

A pose is a shape of the whole body in degrees from standing, a rhythm a small swing that repeats.
Both are files of the robot's library. What comes out are the keyframes the body plays: how far each
joint is from standing at each step, in servo counts, beginning and ending at nothing. The body keeps
every move safe itself; nothing here is a lock.

The method, the poses and the rhythms are the lite brain's (lamp-brain-lite, brain/motion.py).
"""

from __future__ import annotations

import json
import math
import sys
from pathlib import Path
from typing import Any

COUNTS = 4096 / 360  # a degree in servo counts
STEP_MS = 100
LONGEST_S = 20.0  # the most the body takes in one move, and the least
SHORTEST_S = 1.5
JOINTS = {  # name: (place in a frame, sign, lowest and highest degrees, degrees a second)
    "nod": (0, -1, -110, 28, 60),  # + up
    "tilt": (1, 1, -110, 98, 60),  # the head on its neck, + to the right of its picture
    "turn": (2, 1, -105, 105, 70),  # + to the right of its picture
    "shoulder": (3, 1, -30, 24, 45),  # + up
    "elbow": (4, 1, -45, 70, 45),
}
SWIFTEST = {"nod": 62, "tilt": 80, "turn": 74, "shoulder": 50, "elbow": 56}  # with a rhythm on top
SHORT_TILT = (60, 80)  # up to so many degrees the head turns on its neck so fast
SIDES = {"left": ("turn", -1), "right": ("turn", 1), "up": ("nod", 1), "down": ("nod", -1)}
SETTINGS = {"hold", "seconds", "with", "beat"}
BEAT_S = 1.6
STILL = dict.fromkeys(JOINTS, 0.0)


class TooLong(ValueError):
    """More than the body takes in one move."""


class Library:
    """What a robot can do, each a file: ``acts/NAME.py``, and ``NAME.json`` in ``poses/``, ``rhythms/`` and
    ``recordings/``. One in a later folder counts before one of the same name in an earlier folder."""

    def __init__(self, *folders: str | Path) -> None:
        self.folders = [Path(folder) for folder in folders]
        self._read: dict[tuple[str, str], dict[str, Any]] = {}

    def files(self, kind: str, suffix: str = ".json") -> dict[str, Path]:
        found = {file.stem: file for folder in self.folders for file in (folder / kind).glob(f"*{suffix}")}
        return dict(sorted(found.items()))

    def _file(self, kind: str, name: str) -> dict[str, Any]:
        if (kind, name) not in self._read:
            files = self.files(kind)
            if name not in files:
                raise ValueError(f"no {name!r} in {kind}; there are: {', '.join(files)}")
            self._read[kind, name] = json.loads(files[name].read_text())
        return self._read[kind, name]

    def rhythm(self, name: str) -> list[tuple[str, float, float]]:
        """Its swings: joint, degrees, swings a beat."""
        return [(one["joint"], one["degrees"], one["a_beat"]) for one in self._file("rhythms", name)["swings"]]

    def pose(self, asked: str | dict[str, Any]) -> dict[str, Any]:
        """``"tall"``, or ``{"pose": "tall", "left": 30, "down": 10, "hold": 1, "with": "hips"}``: what is
        added to a pose bends it. ``left``, ``right``, ``up`` and ``down`` go with the joints' own names."""
        if isinstance(asked, str):
            asked = {"pose": asked}
        if not isinstance(asked, dict) or set(asked) - set(JOINTS) - set(SIDES) - SETTINGS - {"pose"}:
            raise ValueError(
                f"a pose is a name, or a dict of {', '.join([*SIDES, *JOINTS])} in degrees with pose, "
                f"{', '.join(sorted(SETTINGS))}; not {asked!r}"
            )
        out: dict[str, Any] = {}
        if "pose" in asked:  # the whole outline: it faces ahead unless told
            file = self._file("poses", asked["pose"])
            out = STILL | file["joints"] | {key: file[key] for key in SETTINGS & set(file)}
        whole = bool(out)
        for key, value in asked.items():
            if key in SETTINGS:
                out[key] = value
            elif key != "pose":
                joint, sign = SIDES.get(key, (key, 1))
                out[joint] = (out.get(joint, 0.0) if whole else 0.0) + sign * float(value)
        return out

    def recording(self, name: str, *, size: float = 1.0, speed: float = 1.0) -> tuple[list[list[int]], int]:
        """A recorded move's keyframes and the time between two, in ms: ``size`` 0.5 goes half as far,
        ``speed`` 2 takes half as long."""
        file = self._file("recordings", name)
        frames = [[round(count * size) for count in frame] for frame in file["frames"]]
        return frames, round(file["step_ms"] / speed)

    def moves(self, poses: list[Any], *, hold: float = 0.3, pace: float = 1.0) -> list[list[list[int]]]:
        """The keyframes through ``poses`` and back to standing, in as few moves as the body takes."""
        rest, out = [self.pose(pose) for pose in poses], []
        if not rest:
            raise ValueError('a move needs a pose, as in move("tall") or move({"left": 40})')
        while rest:
            for n in range(len(rest), 0, -1):
                try:
                    out.append(self._fitted(rest[:n], hold, pace))
                    break
                except TooLong:
                    if n == 1:
                        raise
            rest = rest[n:]
        return out

    def _fitted(self, poses: list[dict[str, Any]], hold: float, pace: float) -> list[list[int]]:
        """Where they take too long as asked, the holds and what should go slowly get shorter."""
        for tenths in range(10, -1, -1):
            out = self._frames(poses, hold, tenths / 10, pace)
            seconds = (len(out) - 1) * STEP_MS / 1000
            if seconds <= LONGEST_S:
                if tenths < 10:
                    print(f"one move is {LONGEST_S:.0f} s at most: its holds go at {tenths} tenths", file=sys.stderr)
                return out
        if pace < 1 and len(poses) == 1:  # one pose can't be split
            return self._fitted(poses, hold, min(1.0, pace + 0.1))
        raise TooLong(f"that takes {seconds:.1f} s at its fastest, and one move is at most {LONGEST_S:.0f} s")

    def _frames(self, poses: list[dict[str, Any]], hold: float, short: float, pace: float) -> list[list[int]]:
        at = STILL
        way, doing, beats = [at], [{}], [BEAT_S]  # at each step: the pose, its rhythms, their beat
        for pose in [*poses, STILL]:
            to = at | {j: _within(j, float(v)) for j, v in pose.items() if j in JOINTS}
            does = self._with(pose.get("with"))
            beat = float(pose.get("beat", BEAT_S)) / pace
            if beat <= 0:
                raise ValueError("a beat takes more than 0 seconds")
            need = max(0.3, float(pose.get("seconds", 0)) * short / pace)
            # Eased in and out: the middle of a smooth step is 1.5 times its average speed.
            need = max(need, *(1.5 * abs(to[j] - at[j]) / _speed(j, abs(to[j] - at[j])) / min(1.0, pace) for j in JOINTS))
            steps = math.ceil(need * (1.5 if does else 1) * 1000 / STEP_MS)  # a rhythm on top needs room
            for i in range(1, steps + 1):
                k = (i / steps) ** 2 * (3 - 2 * i / steps)
                way.append({j: at[j] + (to[j] - at[j]) * k for j in JOINTS})
            still = max(0.0, float(pose.get("hold", 3 if does else hold))) * short / pace
            way += [to] * round(still * 1000 / STEP_MS)
            doing += [does] * (len(way) - len(doing))
            beats += [beat] * (len(way) - len(beats))
            at = to
        out = [counts(pose) for pose in self._swung(way, doing, beats)]
        least = round(SHORTEST_S * 1000 / STEP_MS) + 1
        while out[-1] == out[-2] and len(out) > least:  # no waiting at the end
            out.pop()
        return out + [[0] * 5] * (least - len(out))

    @staticmethod
    def _with(asked: Any) -> dict[str, float]:
        """``"hips"``, ``["hips", "head"]`` or ``{"hips": 0.5}``: how strongly each."""
        if not isinstance(asked, dict):
            asked = dict.fromkeys([asked] if isinstance(asked, str) else asked or [], 1)
        return {name: float(much) for name, much in asked.items()}

    def _swung(self, way: list[dict], doing: list[dict], beats: list[float]) -> list[dict]:
        """The rhythms over the way from pose to pose: each swells and fades within half a second and
        keeps its beat into the next pose. Where both are too fast for a joint, the swings get smaller."""
        swings = {name: self.rhythm(name) for does in doing for name in does}
        if not swings:
            return way
        over, much, phase = [], dict.fromkeys(swings, 0.0), 0.0
        for i, (does, beat) in enumerate(zip(doing, beats)):
            left = (len(way) - 1 - i) * 0.2  # all is quiet at the end
            phase += 2 * math.pi * STEP_MS / 1000 / beat
            add = dict(STILL)
            for name, parts in swings.items():
                step = max(-0.2, min(0.2, does.get(name, 0.0) - much[name]))
                much[name] = min(left, much[name] + step) if i else 0.0
                for joint, degrees, a_beat in parts:
                    add[joint] += much[name] * degrees * math.sin(phase * a_beat)
            over.append(add)
        for twentieths in range(20, -1, -1):
            size = twentieths / 20
            out = [{j: _within(j, pose[j] + size * add[j]) for j in JOINTS} for pose, add in zip(way, over)]
            if all(abs(b[j] - a[j]) * 1000 / STEP_MS <= SWIFTEST[j] for a, b in zip(out, out[1:]) for j in JOINTS):
                break
        return out


def counts(pose: dict[str, float]) -> list[int]:
    """One keyframe: the degrees of each joint named, in the body's order, signs and counts."""
    out = [0] * 5
    for joint, degrees in pose.items():
        place, sign = JOINTS[joint][:2]
        out[place] = round(sign * degrees * COUNTS)
    return out


def _within(joint: str, degrees: float) -> float:
    return max(JOINTS[joint][2], min(JOINTS[joint][3], degrees))


def _speed(joint: str, degrees: float) -> float:
    return SHORT_TILT[1] if joint == "tilt" and degrees <= SHORT_TILT[0] else JOINTS[joint][4]
