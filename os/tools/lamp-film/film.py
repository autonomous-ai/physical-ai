#!/usr/bin/env python3
"""A film of a scene the virtual lamp played: the arm from `body/joint_states`, the ring from `ring-film.jsonl`.

    run-scene.py SCENE --film ...                        # keeps both in the scene's folder
    film.py FOLDER OUT.mp4 [--start S] [--seconds N]     # seconds from the recording's first joints

It needs the MuJoCo lamp (`os/tools/mujoco`, its README builds it) and ffmpeg. It says how far apart two joint
states came at most, as a move between two is drawn as a straight line. No sound, and no text in the picture.

Not true to a lamp: how bright the ring looks in a room and the light it throws. Here the product's ceiling is the
picture's white, a light's power is turned into the picture's by the usual display curve, and each light is drawn larger.
The shoulder's, elbow's and head roll's signs are the model's, not measured on a lamp.
"""
import argparse
import base64
import bisect
import json
import math
import os
import subprocess
import sys
from pathlib import Path

if sys.platform == "darwin":
    os.environ.setdefault("MUJOCO_GL", "cgl")
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "mujoco" / "lamp"))

JOINTS = ["base_yaw", "shoulder", "elbow", "head_roll", "head_pitch"]
MIDDLE = 2048               # `body/joint_states` counts its radians from a servo's middle
CEILING = 30                # the product's ring ceiling (`ring_film.rs` CEILING)
DISPLAY = 1 / 2.2           # a light's number is its power; a picture's is what the eye makes of it
DOT = .0075                 # metres: each of the 32 lights as drawn, so that they meet as the lamp's do through its ring
WIDTH, HEIGHT = 640, 480
ROOM = """<mujoco><worldbody>
<geom name="desk" type="box" size="1.2 1.2 .01" pos="0 0 -0.012" rgba=".42 .36 .3 1"/>
<geom name="wall" type="box" size=".02 2 1.2" pos="-1 0 1" rgba=".5 .52 .55 1"/>
<geom name="side" type="box" size="2 .02 1.2" pos="0 1 1" rgba=".46 .48 .52 1"/>
</worldbody></mujoco>"""


def joints(recording):
    """[(wall clock s, [counts])] of every joint state recorded, in order."""
    found = []
    with open(recording) as lines:
        for line in lines:
            if '"body/joint_states"' not in line or '"payload_b64"' not in line:
                continue
            message = json.loads(line)
            # A scene passes the joints on as `body` too, stamped with its own clock: only the body's own count.
            if message["header"]["topic"] != "body/joint_states" or "clock" in message["header"]:
                continue
            said = json.loads(base64.b64decode(message["payload_b64"]))
            at = dict(zip(said["name"], said["position"]))
            # The wall clock: the joints' `at_us` is the scene's, the ring's frames know only the computer's.
            found.append((message["header"]["at_unix_ms"] / 1e3, [MIDDLE + at[name] * 4096 / (2 * math.pi) for name in JOINTS]))
    if any(b[0] < a[0] for a, b in zip(found, found[1:])):
        sys.exit("film: the joints' times go back: two programs' clocks are mixed")
    return found


def ring(film):
    """[(wall clock s, 32 (r, g, b), 0 to 1 in the picture)]."""
    frames = []
    with open(film) as lines:
        for line in lines:
            frame = json.loads(line)
            raw = bytes.fromhex(frame["pixels"])
            frames.append((frame["at_unix_ms"] / 1e3, [[min(1.0, c / CEILING) ** DISPLAY for c in raw[i:i + 3]] for i in range(0, 96, 3)]))
    return frames


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("folder")
    parser.add_argument("out")
    parser.add_argument("--start", type=float, default=0.0)
    parser.add_argument("--seconds", type=float)
    parser.add_argument("--fps", type=int, default=25)
    arguments = parser.parse_args()
    arm = joints(os.path.join(arguments.folder, "rec.jsonl"))
    lit = ring(os.path.join(arguments.folder, "ring-film.jsonl"))
    if not arm or not lit:
        sys.exit("film: no joint states or no ring frames in this folder (run the scene with --film)")
    print(f"film: {len(arm)} joint states over {arm[-1][0] - arm[0][0]:.1f} s, "
          f"{len(lit)} ring frames, the first {lit[0][0] - arm[0][0]:+.1f} s from the first joints")
    first = arm[0][0] + arguments.start
    last = min(arm[-1][0], first + arguments.seconds) if arguments.seconds else arm[-1][0]
    if lit[0][0] > last or lit[-1][0] < first - 60:
        sys.exit("film: the ring's frames and the joints are not on one clock")
    near = [t for t, _ in arm if first <= t <= last]
    print(f"film: the longest gap between two joint states is {max(b - a for a, b in zip(near, near[1:])) * 1000:.0f} ms")

    import mujoco
    import lamp_model
    import numpy as np
    spec = mujoco.MjSpec.from_file(str(Path(lamp_model.__file__).parent / "build" / "lamp.xml"))
    for geom in mujoco.MjSpec.from_string(ROOM).geoms:
        spec.worldbody.add_geom(name=geom.name, type=geom.type, size=geom.size, pos=geom.pos, rgba=geom.rgba,
                                contype=0, conaffinity=0)
    for geom in spec.geoms:
        if geom.name.startswith("ring_"):
            geom.size = [DOT, 0, 0]
    model = spec.compile()
    data = mujoco.MjData(model)
    lamp = lamp_model.LampModel(model, data)
    camera = mujoco.MjvCamera()
    camera.lookat[:] = [0, 0, .17]
    camera.distance, camera.azimuth, camera.elevation = .8, 160, -6
    times = [t for t, _ in arm]
    counts = np.array([c for _, c in arm])
    ring_times = [t for t, _ in lit]
    encoder = subprocess.Popen(
        ["ffmpeg", "-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{WIDTH}x{HEIGHT}", "-r",
         str(arguments.fps), "-i", "-", "-pix_fmt", "yuv420p", "-crf", "18", arguments.out], stdin=subprocess.PIPE)
    with mujoco.Renderer(model, HEIGHT, WIDTH) as renderer:
        for frame in range(int((last - first) * arguments.fps)):
            now = first + frame / arguments.fps
            for i, address in enumerate(lamp.qadr):
                data.qpos[address] = math.radians(
                    lamp_model.counts_to_deg(i, float(np.interp(now, times, counts[:, i]))))
            shown = lit[max(0, bisect.bisect(ring_times, now) - 1)][1]
            lamp.set_ring(shown)
            mujoco.mj_forward(model, data)
            renderer.update_scene(data, camera)
            encoder.stdin.write(renderer.render().tobytes())
    encoder.stdin.close()
    if encoder.wait():
        sys.exit("film: ffmpeg failed")
    print(f"film: {arguments.out}, {last - first:.1f} s")


if __name__ == "__main__":
    main()
