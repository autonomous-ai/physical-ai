"""Every move against every limit (`src/body/tests/limits_check.rs`): the moves in, and the table out.

    limits.py moves ACTS_FOLDER OUT.json NAME...   each act run by its own code, at 1.0, 0.6 and 1.4: what it asks of the body
    limits.py table LINES...                       of the lines the test wrote, the worst of every play of a move

The test, from `os/crates/body`:

    LIMITS_IN=OUT.json LIMITS_OUT=LINES cargo test --release -p pai-body --lib limits_check

LIMITS_ENERGY (a lamp ships at 3), LIMITS_EVERY=n (a stop at every n-th step of 20 ms), LIMITS_FACES=6 (straight ahead, a face
on each side, and from folded), LIMITS_STOPS=0 (none), LIMITS_THREADS.
"""

import asyncio
import collections
import importlib.util
import inspect
import json
import pathlib
import random
import sys

HEAD = {"pitch": (1457, 3029), "roll": (897, 3153), "yaw": (820, 3268)}  # what the servos store, as the test gives them


class Clock(asyncio.SelectorEventLoop):
    """Time that jumps to whatever is next."""

    def __init__(self):
        super().__init__()
        self.at, real = 0.0, self._selector.select

        def select(timeout=None):
            assert timeout is not None, "the act waits for something that never comes"
            self.at += max(0.0, timeout)
            return real(0)

        self._selector.select = select

    def time(self):
        return self.at


def asked(folder, name, seed, size):
    """What the act asks of the body, and whether it takes a size."""
    from pai_act.motion import Library
    from pai_act.robot import End, Robot

    random.seed(seed)
    loop, got = Clock(), []
    spec = importlib.util.spec_from_file_location(name, folder / "acts" / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    act = getattr(module, name)
    sized = "size" in inspect.signature(act).parameters

    def send(ask):
        if ask["action"]["kind"] == "body":
            drawn = ask["drawn"]
            got.append(drawn)
            loop.call_soon(robot.began, ask["id"])
            loop.call_later((len(drawn["frames"]) - 1) * drawn["step_ms"] / 1000, robot.ended, ask["id"], End("did"))
        elif ask["id"] != "light":
            loop.call_later(1.0, robot.ended, ask["id"], End("did"))

    robot = Robot(Library(folder), send)

    async def whole():
        await act(robot, **({"size": size} if sized else {}))
        await robot.over()

    asyncio.set_event_loop(loop)
    try:
        loop.run_until_complete(whole())
    finally:
        asyncio.set_event_loop(None)
        loop.close()
    return got, sized


def moves(folder, out, names):
    folder, found = pathlib.Path(folder).resolve(), []
    sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[4] / "sdk/python/src"))
    for name in names:
        seen = set()
        for size in (1.0, 0.6, 1.4):
            for seed in range(1, 4):
                got, sized = asked(folder, name, seed, size)
                for drawn in got:
                    key = json.dumps([size if sized else 0, drawn["frames"]])
                    if key not in seen:
                        seen.add(key)
                        move = {"name": name, "size": size, "path": drawn.get("path", "smooth")}
                        found.append(move | {"step_ms": drawn["step_ms"], "frames": drawn["frames"]})
    pathlib.Path(out).write_text(json.dumps(found))
    print(len(found), "moves")


def table(files):
    plays = collections.defaultdict(list)
    for line in (line for file in files for line in open(file)):
        play = json.loads(line)
        if "door" in play:
            print("not taken:", play["name"], play["door"])
        else:
            plays[play["name"], round(play["size"], 2)].append(play)
    print("| Move | Size | Plays | " + " | ".join(HEAD) + " | shoulder | elbow | Back, mm | Off the middle, mm | To the fall-back line | Inside the feet, mm | Ended the run |")
    print("|---" * 13 + "|")
    for (name, size), of in sorted(plays.items(), key=lambda item: -max(play["off_mm"] for play in item[1])):
        limits = [*HEAD.values(), *of[0]["arm_windows"]]
        room = [min(min(p["low"][j] - low, high - p["high"][j]) for p in of) for j, (low, high) in enumerate(limits)]
        ended = sum(play["ended"] != "Cancelled" for play in of)
        worst = [max(p["back_mm"] for p in of), max(p["off_mm"] for p in of), min(p["falls_back_room"] for p in of), min(p["feet_mm"] for p in of)]
        print(f"| `{name}` | {size} | {len(of)} | " + " | ".join(map(str, room)) + " | " + " | ".join(f"{one:.1f}" for one in worst) + f" | {ended} |")


if __name__ == "__main__":
    if sys.argv[1] == "moves":
        moves(sys.argv[2], sys.argv[3], sys.argv[4:])
    else:
        table(sys.argv[2:])
