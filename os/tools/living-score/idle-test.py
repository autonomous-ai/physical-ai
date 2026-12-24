#!/usr/bin/env python3
"""`idle.py` on made-up half hours, played from the lamp's own recorded moves (`crates/body/recordings`).

    python3 idle-test.py            the tests
    python3 idle-test.py --measure  how alike different moves are, and replays: what `idle.SAME` lies between
"""
import base64
import csv
import glob
import importlib.util
import json
import math
import os
import random
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SPEC = importlib.util.spec_from_file_location("idle", os.path.join(HERE, "idle.py"))
idle = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(idle)
MOVES = os.path.join(HERE, "..", "..", "crates", "body", "recordings")
A_DEGREE = 4096 / 360


def recorded():
    """Each recording at `idle.HZ`, in the bus's joint order and in counts from where it begins."""
    out = {}
    for path in sorted(glob.glob(os.path.join(MOVES, "*.csv"))):
        with open(path, encoding="utf-8") as f:
            rows = [[float(x) for x in row] for row in list(csv.reader(f))[1:] if row]
        # base_yaw, base_pitch (the shoulder), elbow_pitch, wrist_pitch, wrist_roll -> pitch, roll, yaw, shoulder, elbow
        rows = [[row[4], row[5], row[1], row[2], row[3]] for row in rows[::2]]
        out[os.path.basename(path)[:-4]] = [[(v - f) * A_DEGREE for v, f in zip(row, rows[0])] for row in rows]
    return out


class Lamp:
    """A lamp that breathes at rest and plays what it is given."""

    def __init__(self, seed=1):
        self.t, self.at, self.rows, self.random = 1000.0, [0.0] * 5, [], random.Random(seed)

    def _row(self, topic, said):
        self.rows.append(json.dumps({"n": len(self.rows), "recv_us": int(self.t * 1e6), "header": {"topic": topic},
                                     "payload_b64": base64.b64encode(json.dumps(said).encode()).decode()}))

    def _say(self, offset):
        breath = 0.5 - 0.5 * math.cos(2 * math.pi * self.t / 5.2)
        where = [a + o for a, o in zip(self.at, offset)]
        where[3] -= 60 * breath
        where[4] -= 40 * breath
        where[0] += 19 * breath
        where = [w + self.random.gauss(0, 1.5) for w in where]
        self._row("body/joint_states", {"name": list(idle.JOINTS), "position": [w / idle.COUNTS_A_RADIAN for w in where]})
        self.t += 1 / idle.HZ

    def rest(self, secs):
        for _ in range(int(secs * idle.HZ)):
            self._say([0.0] * 5)
        return self

    def play(self, move, size=1.0, pace=1.0):
        n = int(len(move) / pace)
        for i in range(n):
            row = move[min(int(i * pace), len(move) - 1)]
            self._say([v * size for v in row])
        return self

    def shift(self, by, secs=2.0):
        start = list(self.at)
        for i in range(int(secs * idle.HZ)):
            f = (i + 1) / (secs * idle.HZ)
            self.at = [a + b * f * f * (3 - 2 * f) for a, b in zip(start, by)]
            self._say([0.0] * 5)
        return self

    def now(self, ask=None, topic="body/now"):
        self._row(topic, {"ask": ask, "reflex": None, "other": False})
        return self

    def counted(self):
        return idle.count(self.rows)


FAILED = []


def expect(name, ok, saw):
    print(("ok   " if ok else "FAIL ") + name + ("" if ok else f": {saw}"))
    if not ok:
        FAILED.append(name)


def tests():
    all_moves = recorded()
    c = Lamp().rest(300).counted()
    expect("only breathing for 5 min is no move, one pose, one long spell",
           c["moves"] == 0 and c["poses"] == 1 and c["longest_breath_only_s"] >= 298 and c["same_again"] == 0, c)

    lamp = Lamp()
    for _ in range(12):
        lamp.play(all_moves["idle"])
    c = lamp.counted()
    expect("the 10 s sway played over and over is one move, repeated",
           c["pieces"] >= 10 and c["same_again"] >= 0.7 * c["pieces"] and c["kinds"] <= 6, c)

    lamp = Lamp().rest(20)
    sizes = random.Random(3)
    for _ in range(8):
        lamp.play(all_moves["curious"], sizes.uniform(0.75, 1.2), sizes.uniform(0.8, 1.2)).rest(sizes.uniform(8, 40))
    c = lamp.counted()
    expect("a move played again at another size and pace is the same move", c["same_again"] >= 0.7 * (c["pieces"] - c["pieces"] / 8), c)

    lamp = Lamp().rest(20)
    for name in ("curious", "shy", "stretching", "scanning", "laugh", "headshake", "sad", "happy_wiggle"):
        lamp.play(all_moves[name]).rest(15)
    c = lamp.counted()
    expect("eight different moves are eight different moves", c["same_again"] <= 1 and c["pieces"] >= 8, c)

    lamp = Lamp().rest(30)
    for _ in range(40):
        lamp.shift([0, 0, 160, 0, 0], 0.8).shift([0, 0, -160, 0, 0], 0.8)
    c = lamp.rest(30).counted()
    expect("a head that swings without a pause is told by how often it turns back", 75 <= c["turns_back_a_minute"] * c["minutes"] <= 83
           and c["turns_back_joint"] == "base_yaw", c)
    expect("a breath never turns back", Lamp().rest(120).counted()["turns_back_a_minute"] == 0, "")

    lamp = Lamp().rest(60)
    for by in ([0, 0, 300, 0, 0], [0, 80, 0, -200, -150], [0, 0, -500, 100, 0], [90, 0, 200, 0, 200]):
        lamp.shift(by).rest(60)
    c = lamp.counted()
    expect("five resting places are five", c["poses"] == 5 and c["back_to_main_pose"] == 0, c)

    lamp = Lamp().rest(60)
    for _ in range(5):
        lamp.shift([0, 0, 300, 0, 0]).rest(10).shift([0, 0, -300, 0, 0]).rest(40)
    c = lamp.counted()
    expect("always back to the one pose is told", c["poses"] == 2 and c["back_to_main_pose"] == 5, c)
    expect("a move each 54 s is evenly spaced or near it, and nothing told why", c["moves"] == 10 and c["no_cause"] is None, c)

    lamp = Lamp().rest(30).now("a1").shift([0, 0, 300, 0, 0]).now().rest(30).shift([0, 0, -300, 0, 0]).rest(30)
    c = lamp.counted()
    expect("a move just after an ask has its cause, the other has none", c["moves"] == 2 and c["no_cause"] == 1, c)

    lamp = Lamp().rest(30)
    lamp.t += 20
    c = lamp.rest(30).counted()
    expect("a hole in the recording is no spell of stillness", c["holes"] == 1 and c["longest_breath_only_s"] < 31, c)
    expect("a recording with no joints counts nothing", Lamp().now(topic="body/hand").counted() is None, "")
    expect("the table says every row", idle.table(c).count("\n") == 10, idle.table(c))


def measure():
    """The likeness of each piece of a move to other moves, and to replays of itself, each placed in a lamp that breathes."""
    all_moves = recorded()
    names = [n for n in all_moves if not n.startswith("music")]

    def first(name, size=1.0, pace=1.0, seed=1):
        path = idle.even(idle.read(Lamp(seed).rest(5).play(all_moves[name], size, pace).rest(5).rows)[0])[0][1]
        found = idle.moves(path)
        return path, (found[0][0] / idle.HZ if found else 5.0)

    def kinds(name):
        path, at = first(name)
        return [s for s in (idle.shape(path, at + idle.CHUNK_STEP_S * n - idle.CHUNK_S / 2, idle.CHUNK_S * p) for n in range(11)
                            for p in idle.PACES) if s]
    book = {n: kinds(n) for n in names}
    other, same = [], []
    for name in names:
        path, at = first(name, seed=2)
        mine = idle.shape(path, at, idle.CHUNK_S)
        if mine:
            other += [(max(math.sumprod(mine, s) for s in book[k]), name, k) for k in names if k != name]
        for size, pace in ((0.75, 0.8), (0.75, 1.2), (1.0, 1.0), (1.2, 0.8), (1.2, 1.2)):
            path, at = first(name, size, pace, seed=3)
            mine = idle.shape(path, at, idle.CHUNK_S)
            if mine:
                same.append((max(math.sumprod(mine, s) for s in book[name]), name, size, pace))
    other.sort(reverse=True)
    same.sort()
    print("different moves, the most alike:", [(round(b, 2), a, c) for b, a, c in other[:5]])
    print(f"over SAME ({idle.SAME}): {sum(b >= idle.SAME for b, *_ in other)} of {len(other)}")
    print("replays, the least alike:", [(round(b, 2), *r) for b, *r in same[:5]])
    print(f"over SAME: {sum(b >= idle.SAME for b, *_ in same)} of {len(same)}, middle {same[len(same) // 2][0]:.2f}")


if __name__ == "__main__":
    if "--measure" in sys.argv:
        measure()
    else:
        tests()
        print(f"{len(FAILED)} failed")
        sys.exit(1 if FAILED else 0)
