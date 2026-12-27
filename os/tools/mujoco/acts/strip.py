"""An act of the library on the 3D lamp: is it within the body's limits, and what does somebody see?

  python strip.py NAME [NAME ...]        eight pictures of each, in out/NAME.png, and its checks
  python strip.py --check NAME ...       the checks alone (no picture, a second each)
  python strip.py --many NAME            24 pictures in place of eight, to see how it flows
  python strip.py --film NAME            out/NAME.mp4 (needs ffmpeg)
  python strip.py --beside NAME          the 529 above it, twelve pictures each
  --front                                from where the person it talks with sits, for the small moves of a talk
  --no-tilt                              as a lamp shows it whose body leaves the head's roll out (body.rs, `stand_roll`)
  --seed N  --size X  --speed X  --out FILE.png  --acts FOLDER

The act's own file runs through pai_act on a clock of its own, so 8 s of act take no time. The pictures are 1 to 8 in
their order: the moments that differ most in pose, light and time, so that a quick peck isn't missed between two. The arm goes where it is asked: weight, motors and the body's own easing are not in them, and neither is
the ring's real brightness. What it says is printed, never heard."""
import argparse, asyncio, importlib.util, inspect, math, os, pathlib, random, sys

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parents[3]
sys.path[:0] = [str(REPO / "sdk/python/src"), str(HERE.parent / "lamp")]
from pai_act.motion import JOINTS, Library  # noqa: E402
from pai_act.robot import End, Robot  # noqa: E402
from pai_act import flow  # noqa: E402

SLOWED = []
_play = flow.Flow.play
def _noted(self, *a, **k): SLOWED.append(self.slowed); return _play(self, *a, **k)
flow.Flow.play = _noted

TINTS = {"yellow": (1, .80, 0), "red": (1, 0, 0), "green": (0, 1, .12), "blue": (0, .22, 1), "cyan": (0, .90, 1), "purple": (.62, 0, 1),
         "orange": (1, .34, 0), "pink": (1, .22, .42), "white": (1, .88, .72), "warm": (1, .55, 0), "off": (0, 0, 0)}  # pai_msgs Light::TINTS
PATTERN_MS = {"breathe": (4000, 12000, 6000), "candle": (1000, 4000, 1500), "pulse": (3000, 6000, 4000)}
REST = ("warm", {"level": 2}, None)
MOST_FLASHES = 3  # a second
FASTEST = (900, 1300, 1000, 800, 800)  # counts a second: nod, tilt, turn, shoulder, elbow (pai-body's moves.rs)
MOST_OFF_MM = 22  # the body refuses the whole move once its weight goes further off the base's axis (pai-body's cog.rs)
RATED_NM = 0.98  # what a motor may hold for long (cog.rs)
MOST_BEHIND = 120  # counts: the body lets a move go once a joint of the head stays 150 behind


def tips(frames):
    """The furthest the lamp's weight goes off its axis, by the body's own model: from the three ways of standing we know, with the look 10 degrees down and up too."""
    import numpy as np
    global LEAN
    sys.path[:0] = [str(HERE.parents[1] / "reach")] * (LEAN is None)
    from body import Lean
    from lamp_model import STAND
    LEAN = LEAN or Lean()
    f = np.array(frames, float); f = np.concatenate([f, *(f[:-1] + (f[1:] - f[:-1]) * k for k in (.25, .5, .75))])
    return max(LEAN.off_axis_mm(np.array(stand) + f[:, [2, 3, 4, 1, 0]] + [0, 0, 0, 0, look]).max() for look in (-114, 0, 114)
               for stand in (STAND, (2048, 2657, 2602, 2048, 1772), (2023, 2558, 2503, 2053, 1820)))  # rest.rs, lean.md
LEAN = None


def holds(frames):
    """The most that the shoulder's and the elbow's motors hold, in N m, with the look 10 degrees down and up too: the weight they
    carry, on the body study's masses (`lean-cad.json`, from the CAD and not weighed). A jerk works them harder for a moment
    (`cog.rs`, `worst_moving`); what a motor is rated for is what it may hold for long."""
    import numpy as np
    global STUDY
    sys.path[:0] = [str(HERE.parents[1] / "reach")] * (STUDY is None)
    from body import Lean, rot_axis
    from lamp_model import STAND
    STUDY = STUDY or Lean(str(REPO / "os/deploy/robots/lamp/lean-cad.json"))
    f = np.array(frames, float)[:, [2, 3, 4, 1, 0]] + np.array(STAND)
    most = [0.0, 0.0]
    for look in (-114, 0, 114):
        angles, n = STUDY.radians(f + [0, 0, 0, 0, look]), len(f)
        rot, origin, joints, weights = np.broadcast_to(np.eye(3), (n, 3, 3)).copy(), np.zeros((n, 3)), {}, []
        for place, part in enumerate(STUDY.parts):
            origin = origin + rot @ part["origin"]
            joints[part["index"]] = (place, origin, rot @ part["fixed"] @ part["axis"])
            rot = rot @ part["fixed"] @ rot_axis(part["axis"], angles[:, part["index"]] - part["zero"])
            weights.append(part["mass"] * 9.81 * np.array([0, 0, 1.0]) + np.zeros((n, 3)))
            joints[part["index"]] += (origin + rot @ part["com"],)
        centres = [None] * len(STUDY.parts)
        for place, _, _, centre in joints.values(): centres[place] = centre
        for which, index in enumerate((1, 2)):
            place, at, axis, _ = joints[index]
            turning = sum(np.cross(centres[k] - at, weights[k]) for k in range(place, len(centres)))
            most[which] = max(most[which], float(abs((turning * axis).sum(1)).max()))
    return most
STUDY = None


def behind(goals, step_ms, acceleration=5000, speed=1000):
    """As sdk/python/tests/test_acts.py: how far behind its goals a motor falls that speeds up as slowly as some lamps' do."""
    at = velocity = most = 0.0
    for a, b in zip(goals, goals[1:]):
        for ms in range(step_ms):
            gap = a + (b - a) * ms / step_ms - at; most = max(most, abs(gap))
            wanted = math.copysign(min(speed, math.sqrt(2 * acceleration * abs(gap))), gap)
            velocity += max(-acceleration / 1000, min(acceleration / 1000, wanted - velocity))
            at += gap if abs(velocity / 1000) >= abs(gap) and velocity * gap > 0 else velocity / 1000
    return most


class Clock(asyncio.SelectorEventLoop):
    """Time that jumps to whatever is next."""
    def __init__(self):
        super().__init__(); self.at = 0.0; real = self._selector.select
        def select(timeout=None):
            if timeout is None: raise RuntimeError("the act waits for something that never comes")
            self.at += max(0.0, timeout); return real(0)
        self._selector.select = select
    def time(self): return self.at


class Played:
    def __init__(self, folder, name, seed, args):
        self.moves, self.lights, self.says, self.asks, self.faults, self.waiting, begun = [], [], [], 0, [], {}, {}
        random.seed(seed); loop = Clock()
        file = folder / "acts" / f"{name}.py"
        spec = importlib.util.spec_from_file_location(name, file); module = importlib.util.module_from_spec(spec); spec.loader.exec_module(module)
        self.act = getattr(module, name)
        takes = inspect.signature(self.act).parameters
        self.missing = [a for a in ("size", "speed") if a not in takes]
        def send(ask):
            self.asks += 1; now, action = loop.time(), ask["action"]
            if action["kind"] == "body":
                drawn = ask.get("drawn")
                if drawn is None:
                    self.faults.append(f"gesture {action['what']!r} is the body's own: not drawn here"); long = 2.0
                else:
                    self.moves.append((now, drawn["step_ms"] / 1000, drawn["frames"])); long = (len(drawn["frames"]) - 1) * drawn["step_ms"] / 1000
                begun[ask["id"]] = now
                for light in self.waiting.pop(ask["id"], []): self.lights.append((now, *light))
                loop.call_later(long, robot.ended, ask["id"], End("did"))
            else:
                light = (action["what"], action.get("args", {}), ask.get("drawn"))
                if "with" in ask and ask["with"] not in begun: self.waiting.setdefault(ask["with"], []).append(light)
                else: self.lights.append((now, *light))
        robot = Robot(Library(folder), send)
        robot.say = lambda words, **how: self.says.append((loop.time(), words))  # as Stage's will be
        async def whole():
            await self.act(robot, **{k: v for k, v in args.items() if k in takes}); await robot.over()
        asyncio.set_event_loop(loop)
        try: loop.run_until_complete(whole()); self.long = loop.time()
        finally: asyncio.set_event_loop(None); loop.close()

    def counts(self, t):
        for start, step, frames in self.moves:
            if start <= t <= start + step * (len(frames) - 1):
                i = min(int((t - start) / step), len(frames) - 2); k = (t - start) / step - i
                return [a + (b - a) * k for a, b in zip(frames[i], frames[i + 1])]
        return [0.0] * 5

    def ring(self, t):
        """32 colours, each a share of the brightest."""
        now = [(-9.0, *REST)] + [light for light in self.lights if light[0] <= t]
        shown = _light(now[-1], t); fade = max(.15, now[-1][2].get("fade_ms", 0) / 1000)
        if len(now) > 1 and t - now[-1][0] < fade and not now[-1][3]:
            k = (t - now[-1][0]) / fade; before = _light(now[-2], t)
            shown = [tuple(a + (b - a) * k for a, b in zip(x, y)) for x, y in zip(before, shown)]
        return shown

    def check(self):
        out = list(self.faults)
        for a in self.missing: out.append(f"takes no {a}")
        if not self.asks: out.append("asks for nothing")
        for start, step, frames in self.moves:
            if step * (len(frames) - 1) > 20.01: out.append("a move over 20 s")
            if any(frames[0]) or any(frames[-1]): out.append("a move that doesn't begin and end standing")
            counts = [[abs(f[j]) for f in frames] for j in range(5)]
            for j, (joint, most) in enumerate(zip(JOINTS, (200, 470, 250, 360, 360))):
                if max(counts[j]) > most: out.append(f"{joint} goes {max(counts[j]) * 360 / 4096:.0f} degrees; every lamp takes {most * 360 / 4096:.0f}")
                fast = max((abs(b[j] - a[j]) / step for a, b in zip(frames, frames[1:])), default=0)
                if fast > FASTEST[j] + 2 / step: out.append(f"{joint} goes {fast * 360 / 4096:.0f} degrees a second, at most {FASTEST[j] * 360 / 4096:.0f}")
                if j < 3 and (late := behind([f[j] for f in frames], round(step * 1000))) > MOST_BEHIND: out.append(f"{joint}'s motor falls {late:.0f} counts behind, at most {MOST_BEHIND}: slower, or smaller")
            if (hard := max(holds(frames))) > RATED_NM: out.append(f"a motor of the arm holds {hard:.2f} N m, at most {RATED_NM}: less far forward or back")
            if (off := tips(frames)) > MOST_OFF_MM: out.append(f"it would tip: its weight goes {off:.1f} mm off its axis, at most {MOST_OFF_MM}. Shoulder and elbow the same way, or less of both")
            if max(a + b for a, b in zip(counts[1], counts[2])) > 470: out.append("tilt and turn together go over 41 degrees")
        for at, colour, args, drawn in self.lights:
            if colour not in TINTS: out.append(f"no colour {colour!r}: {', '.join(TINTS)}")
            if not 1 <= args.get("level", 3) <= 5: out.append(f"no level {args['level']}")
            if "pixels" in args and len(args["pixels"]) != 32: out.append(f"{len(args['pixels'])} pixels, the ring has 32")
            if "fade_ms" in args and not 1000 <= args["fade_ms"] <= 60000: out.append("fade_ms is from 1000 to 60000")
            if pattern := args.get("pattern"):
                kind, level = pattern.get("kind"), args.get("level", 3)
                if kind not in PATTERN_MS: out.append(f"no pattern {kind!r}: {', '.join(PATTERN_MS)}"); continue
                if not PATTERN_MS[kind][0] <= pattern.get("period_ms", PATTERN_MS[kind][2]) <= PATTERN_MS[kind][1]: out.append(f"a {kind} takes {PATTERN_MS[kind][0]} to {PATTERN_MS[kind][1]} ms")
                if kind == "breathe" and not 1 <= pattern.get("low", 1) < level: out.append("a breath's low is from 1 to under the level")
                if kind == "candle" and level < 3: out.append("a candle flickers at level 3 and up")
                if kind == "pulse" and level < 2: out.append("a pulse is seen at level 2 and up")
            if drawn:
                if not 2 <= len(drawn["frames"]) <= 101: out.append(f"{len(drawn['frames'])} light frames, 2 to 101 are taken")
                if drawn["step_ms"] < 40 or drawn["step_ms"] * (len(drawn["frames"]) - 1) > 30000: out.append("light frames are 40 ms apart or more, 30 s in all")
                if any(len(f) not in (1, 32) for f in drawn["frames"]): out.append("a light frame is one colour or 32")
        if not out and self.flashes() > MOST_FLASHES: out.append(f"the light flashes {self.flashes()} times in one second, at most {MOST_FLASHES}")
        return list(dict.fromkeys(out))

    def flashes(self):
        """The most rises and falls of the whole ring's light by a fifth or more within a second."""
        level = [sum(map(sum, self.ring(i * .02))) / 96 for i in range(int(self.long / .02) + 1)]
        ends, low, high, up = [], level[0], level[0], False
        for i, v in enumerate(level):
            low, high = min(low, v), max(high, v)
            if not up and v - low > .07: up, high = True, v
            elif up and high - v > .07: up, low = False, v; ends.append(i * .02)
        return max((sum(1 for e in ends if t <= e < t + 1) for t in ends), default=0)


def _light(light, t):
    at, colour, args, drawn = light; t -= at
    if drawn:
        step, frames = drawn["step_ms"] / 1000, drawn["frames"]
        i = min(int(t / step), len(frames) - 2); k = min(1.0, t / step - i)
        a, b = ([tuple(p) for p in (f * 32 if len(f) == 1 else f)] for f in (frames[i], frames[i + 1]))
        return [tuple((x + (y - x) * k) / 255 for x, y in zip(p, q)) for p, q in zip(a, b)]
    if "pixels" in args: return [tuple(c / 255 for c in p) for p in args["pixels"]]
    level = args.get("level", 3); each = [level / 5] * 32
    if pattern := args.get("pattern"):
        kind = pattern["kind"]; turn = 2 * math.pi * t / (pattern.get("period_ms", PATTERN_MS[kind][2]) / 1000)
        if kind == "breathe": low = pattern.get("low", 1); each = [(low + (level - low) * (1 + math.cos(turn)) / 2) / 5] * 32
        if kind == "candle": each = [level / 5 * (.9 + .1 * math.sin(turn + i * .4) * math.sin(turn * .37 + i * .2)) for i in range(32)]
        if kind == "pulse" and turn < 2 * math.pi: each = [min(1, level / 5 + .35 * max(0, math.cos(turn - i * math.pi / 16)) ** 6) for i in range(32)]
    return [tuple(c * e for c in TINTS.get(colour, (1, 1, 1))) for e in each]


class Room:
    """A lamp on a table in a dim room, seen from where somebody sits, a little to its side."""
    WIDE, HIGH = 440, 440
    def __init__(self):
        import mujoco, numpy
        self.mj, self.np = mujoco, numpy
        build = HERE.parent / "lamp" / "build"
        if not (build / "lamp.xml").exists(): sys.exit("no lamp yet: run setup.sh beside this file")
        from lamp_model import STAND, LampModel
        scene = build / f"_acts{os.getpid()}.xml"
        scene.write_text('''<mujoco><include file="lamp.xml"/><asset><texture name="sky" type="skybox" builtin="flat" rgb1=".20 .22 .27" rgb2=".20 .22 .27" width="64" height="64"/>
<material name="table" rgba=".50 .40 .31 1" specular="0"/></asset><worldbody><geom type="cylinder" size=".34 .01" pos="0 0 -.011" material="table"/></worldbody></mujoco>''')
        try: self.lamp = LampModel.load(scene)
        finally: scene.unlink()
        self.stand, m = STAND, self.lamp.model
        self.glow = mujoco.mj_name2id(m, mujoco.mjtObj.mjOBJ_LIGHT, "ring_light")
        for i in range(m.nlight):
            if i != self.glow: m.light_diffuse[i] *= .7
        self.renderer = mujoco.Renderer(m, self.HIGH, self.WIDE)
        self.camera = mujoco.MjvCamera(); self.camera.lookat[:] = [.02, 0, .185]; self.camera.distance = .8; self.camera.elevation = -10
        self.camera.azimuth = AZIMUTH

    def picture(self, counts, ring):
        """Counts are the body's order: nod, tilt, turn, shoulder, elbow; the servos' is turn, shoulder, elbow, tilt, nod."""
        nod, tilt, turn, shoulder, elbow = counts
        tilt *= TILTS
        from lamp_model import counts_to_deg
        for i, more in enumerate((turn, shoulder, elbow, tilt, nod)):
            self.lamp.data.qpos[self.lamp.qadr[i]] = math.radians(counts_to_deg(i, self.stand[i] + more))
        ring = [tuple(min(1, max(0, c * 255 / 120)) for c in p) for p in ring] if max(map(max, ring)) <= 120.5 / 255 else ring  # drawn: its brightest is 120
        seen = [ring[(i + 8) % 32] for i in range(32)]  # pixel 0 is the top of the ring, the model's 24
        seen = [tuple(.06 + .94 * min(1, max(0, c)) ** .6 for c in p) for p in seen]
        self.lamp.set_ring(seen)
        self.lamp.model.light_diffuse[self.glow] = [1.3 * sum(min(1, max(0, p[c])) ** .7 for p in ring) / 32 for c in range(3)]
        self.mj.mj_forward(self.lamp.model, self.lamp.data)
        self.renderer.update_scene(self.lamp.data, self.camera)
        return self.renderer.render().copy()


AZIMUTH = 135
TILTS = True


def moments(played, many):
    """The times of the pictures: each new one as unlike those chosen as can be."""
    times = [played.long * (i + .5) / 200 for i in range(200)]
    def seen(t):
        nod, tilt, turn, shoulder, elbow = (c * 360 / 4096 for c in played.counts(t)); ring = played.ring(t)
        light = [3 * sum(p[c] for p in ring[q:q + 8]) / 8 for q in range(0, 32, 8) for c in range(3)]
        return [nod / 8, tilt / 10, turn / 10, shoulder / 14, elbow / 14, 5 * t / played.long, *(l * .4 for l in light)]
    what = [seen(t) for t in times]
    chosen, far = [], [math.dist(w, what[0]) + 9 * (i == 4) for i, w in enumerate(what)]
    while len(chosen) < many:
        best = max(range(200), key=far.__getitem__) if chosen else 4
        chosen.append(best); far = [min(f, math.dist(w, what[best])) if len(chosen) > 1 else math.dist(w, what[best]) for f, w in zip(far, what)]
    return [times[i] for i in sorted(chosen)]


def strip(room, acts, out, many=8, wide=4):
    from PIL import Image, ImageDraw, ImageFont
    w = h = 440 if many == 8 else 290
    high = math.ceil(many / wide)
    sheet = Image.new("RGB", (wide * (w + 5) - 5, len(acts) * high * (h + 5) - 5 + 20 * (len(acts) - 1)), "white"); draw = ImageDraw.Draw(sheet); font = ImageFont.load_default(26 if many == 8 else 18)
    for n, played in enumerate(acts):
        when = moments(played, many) if many < 20 else [played.long * (i + .5) / many for i in range(many)]
        for i, t in enumerate(when):
            x, y = i % wide * (w + 5), (n * high + i // wide) * (h + 5) + 20 * n
            sheet.paste(Image.fromarray(room.picture(played.counts(t), played.ring(t))).resize((w, h)), (x, y))
            draw.text((x + 10, y + 7), f"{i + 1}", fill="white", font=font); draw.text((x + w - (82 if many == 8 else 60), y + 7), f"{t:.1f} s", fill="white", font=font)
    pathlib.Path(out).parent.mkdir(parents=True, exist_ok=True); sheet.save(out)


def film(room, played, out):
    import subprocess
    pathlib.Path(out).parent.mkdir(parents=True, exist_ok=True)
    to = subprocess.Popen(["ffmpeg", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{room.WIDE}x{room.HIGH}", "-r", "25", "-i", "-", "-pix_fmt", "yuv420p", "-crf", "20", str(out)], stdin=subprocess.PIPE)
    for i in range(int((played.long + .8) * 25)): to.stdin.write(room.picture(played.counts(i / 25 - .4), played.ring(max(0, i / 25 - .4))).tobytes())
    to.stdin.close()
    if to.wait(): sys.exit("ffmpeg failed")


def main():
    global AZIMUTH, TILTS
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("names", nargs="+"); ap.add_argument("--check", action="store_true"); ap.add_argument("--many", action="store_true"); ap.add_argument("--film", action="store_true"); ap.add_argument("--beside", action="store_true"); ap.add_argument("--front", action="store_true"); ap.add_argument("--no-tilt", action="store_true"); ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--size", type=float, default=1.0); ap.add_argument("--speed", type=float, default=1.0)
    ap.add_argument("--out"); ap.add_argument("--acts", type=pathlib.Path, default=REPO / "os/acts")
    a = ap.parse_args(); TILTS = not a.no_tilt; AZIMUTH = 180 if a.front else AZIMUTH; room = None if a.check else Room(); bad = 0
    for name in a.names:
        faults, longs = [], []
        for seed, size, speed in [(s, 1, 1) for s in range(6)] + [(6, .5, 1), (7, 1.5, 1), (8, 1, .6), (9, 1, 1.6), (10, 1.5, 1.6)]:
            try: one = Played(a.acts, name, seed, {"size": size, "speed": speed})
            except Exception as error: faults.append(f"{type(error).__name__}: {error} (seed {seed}, size {size}, speed {speed})"); continue
            faults += one.check(); longs += [one.long] if size == speed == 1 else []
        faults = list(dict.fromkeys(faults)); bad += bool(faults)
        SLOWED.clear()
        one = Played(a.acts, name, a.seed, {"size": a.size, "speed": a.speed}) if longs else None
        far = (f", the arm's motors hold {max(max(holds(f)) for _, _, f in one.moves):.2f} of {RATED_NM} N m, its weight {max(tips(f) for _, _, f in one.moves):.0f} of {MOST_OFF_MM} mm off"
               if one and one.moves else "")
        print(f"{name}: {'ok' if not faults else 'NOT YET'}, {min(longs, default=0):.1f} to {max(longs, default=0):.1f} s{far}" + "".join(f"\n  - {f}" for f in faults), flush=True)
        if longs:
            print("".join(f"  {at:.1f} s it says {words!r}\n" for at, words in one.says), end="")
            for joint, beat, times in filter(None, SLOWED):
                if times > 1.1: print(f"  SLOWED: {joint} is too quick near beat {beat}, so all of it takes {times:.1f} times as long. Give that shape more beats, or less way.")
        if room and longs:
            out = pathlib.Path(a.out) if a.out else HERE / "out" / f"{name}.{'mp4' if a.film else 'png'}"
            if a.film: film(room, one, out)
            elif a.beside: strip(room, [Played(REPO / "os/acts", "dance_529", 1, {}), one], out, 12, 6)
            else: strip(room, [one], out, *((24, 6) if a.many else (8, 4)))
            print(f"  {out}", flush=True)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
