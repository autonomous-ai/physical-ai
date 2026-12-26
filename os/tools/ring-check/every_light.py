"""Every light the lamp's ring shows, once, by the real pai-light under its real unit: does a person see it?

    every_light.py SCENE_FILE FILM

FILM is what ring_device wrote: each frame the ring was given. SCENE_FILE is read by the example every_light, which says
what the lamp's other programs say in that scene. Between two scenes this restarts pai-light where the row is about a
restart; each start opens the ring like an eye (pai-waking.service) before pai-light takes it. One line for each row; it fails if one of them isn't seen.
"""
import statistics
import subprocess
import sys
import time

SCENE, FILM = sys.argv[1:]
STARTS = 20


def frames(since, until):
    with open(FILM) as film:
        for line in film:
            at, *lights = line.split()
            if len(lights) == 32 and since <= int(at) / 1e6 <= until:
                yield int(at) / 1e6 - since, [tuple(map(int, light.split(","))) for light in lights]


def play(scene, seconds, restart=False):
    """The frames of `seconds` of the scene."""
    with open(SCENE, "w") as file:
        file.write(scene)
    since = time.monotonic()
    if restart:
        subprocess.run(["systemctl", "restart", "pai-light"], check=True)
    time.sleep(seconds)
    return list(frames(since, time.monotonic()))


def light(frame):
    return sum(sum(one) for one in frame) / 32


def colour(frame):
    return tuple(sum(one[n] for one in frame) / 32 for n in range(3))


def most(frame):
    return max(max(one) for one in frame)


def late(film, after):
    return [frame for at, frame in film if at >= after]


def all_of(film, after, test):
    kept = late(film, after)
    return bool(kept) and all(test(frame) for frame in kept)


def span(film, after):
    lights = [light(frame) for frame in late(film, after)] or [0]
    return min(lights), max(lights)


def blue(frame):
    r, g, b = colour(frame)
    return b > 2 * max(r, g)


def green(frame):
    r, g, b = colour(frame)
    return g > 2 * max(r, b)


def purple(frame):
    r, g, b = colour(frame)
    return b > 2 * g and r > 2 * g


def warm(frame):
    r, g, b = colour(frame)
    return r > g > b


def red(frame):
    r, g, b = colour(frame)
    return r > 4 * max(g, b)


def dark(frame):
    return most(frame) == 0


def faint(frame):
    """The waking face: warm, faint, brightest below. At one step of light only its red, or red and green, are left."""
    r, g, b = colour(frame)
    return most(frame) <= 24 and r >= g >= b and r > b and sum(frame[16]) >= sum(frame[0])


def opening(film, theirs):
    """The frames between the program that ends, which may still show `theirs` as the film begins, and the first of
    `theirs` again, and whether they are the waking face alone."""
    told = [frame for _, frame in film]
    while told and theirs(told[0]):
        told.pop(0)
    before = []
    for frame in told:
        if theirs(frame):
            break
        before.append(frame)
    eye = [frame for frame in before if not dark(frame)]
    return eye, bool(eye) and all(faint(frame) for frame in eye)


rows = []


def row(name, seen, what):
    rows.append(bool(seen))
    print(f"{'seen' if seen else 'NOT SEEN':9}{name:58}{what}", flush=True)


def told(film, after=0.0):
    low, high = span(film, after)
    kept = late(film, after)
    r, g, b = colour(kept[-1]) if kept else (0, 0, 0)
    return f"{len(film)} frames, light {low:.0f} to {high:.0f}, at its end {r:.0f},{g:.0f},{b:.0f}"


film = play("start", 4, restart=True)
row("the person's kept light, as the program starts", all_of(film, 2, blue), told(film, 2))
film = play("green", 3)
row("the light somebody asks for", all_of(film, 1.5, green), told(film, 1.5))
rest = statistics.mean(light(frame) for frame in late(film, 1.5))
green_low, green_high = span(film, 1.5)

film = play("called", 2)
_, high = span(film, 0)
first = next((at for at, frame in film if light(frame) > 1.2 * green_high), None)
row("called: it lifts", high > 1.3 * green_high, f"{told(film)}; brighter after {first} s")
film = play("thinks", 3)
where = sorted({max(range(32), key=lambda n: sum(frame[n])) for frame in late(film, 1)})
# The widest arc it never was brightest in: a point that goes round leaves none that a person would see as one.
gap = max(((after - at - 1) % 32 for at, after in zip(where, where[1:] + where[:1])), default=32) if len(where) > 1 else 31
uneven = [max(map(sum, frame)) / max(1, light(frame)) for frame in late(film, 1)]
row("it thinks: a point goes round", gap < 4 and min(uneven) > 1.5,
    f"brightest at {len(where)} of 32 places, at most {gap} passed over, {min(uneven or [0]):.1f} times the ring's light")
film = play("speaks", 4)
low, high = span(film, 1)
row("it speaks: the ring goes with its voice", high > 1.5 * max(1, low), told(film, 1))
play("green", 2)
film = play("offline", 6)
low, high = span(film, 1.5)
row("somebody speaks and it is offline", high > 1.2 * max(1, low) or not all_of(film, 1.5, green), told(film, 1.5))
film = play("green", 3)
row("  and its own light after", all_of(film, 2, green), told(film, 2))

film = play("press", 1.5)
low, high = span(film, 0)
first = next((at for at, frame in film if light(frame) > 1.1 * green_high), None)
row("a press on the button of 40 ms", high > 1.1 * green_high and first is not None and first < 0.2,
    f"{told(film)}; brighter after {first} s")
film = play("hand", 2.8)
low, high = span(film, 0)
row("a hand on its head: it answers, then dims", high > 1.1 * green_high and light(film[-1][1]) < 0.8 * high, told(film))
play("green", 2)
film = play("button-held", 4)
row("the button held for 2 s: it will sleep", any(b > 1.5 * max(r, g) for r, g, b in map(colour, late(film, 2.2))),
    told(film, 2.2))
play("green", 2)
film = play("button-held", 7)
row("  for 5 s: it will switch off", any(warm(frame) for frame in late(film, 5.3)), told(film, 5.3))
play("green", 2)
film = play("reset-held", 7)
kept = late(film, 2.3)
row("the reset held: red, first blinking", any(map(red, kept)) and any(map(dark, [f for a, f in film if 2.3 < a < 4.8]))
    and all_of(film, 5.5, red), told(film, 5.5))
play("green", 2)

film = play("slide", 6)
row("the slide closed: red", all_of(film, 1.5, red), told(film, 1.5))
film = play("asleep-lit", 3)
row("put to sleep with a light on: that light", all_of(film, 1.5, green), told(film, 1.5))
play("off", 2)
film = play("asleep-dark", 6)
row("put to sleep with their light off: dark", not film or dark(film[-1][1]), told(film))
film = play("night", 25)
low, high = span(film, 20)
row("asleep by itself at night: the same glow", 0 < high < rest and any(map(warm, late(film, 20))), told(film, 20))
play("green", 3)
film = play("muted", 3)
row("muted another way: dark, on a lamp with a slide", all_of(film, 1, dark) or not late(film, 1), told(film, 1))
film = play("green", 3)
row("  and its own light after", all_of(film, 2, green), told(film, 2))

film = play("updates", 14)
low, high = span(film, 3)
row("an update: it breathes deeper", high - low > 1.3 * (green_high - green_low), told(film, 3))
film = play("updated", 5)
_, high = span(film, 0)
row("  and swells once it is done", high > 1.15 * green_high, told(film))
film = play("green", 2)
film = play("capped", 3)
row("a ceiling on its light", all_of(film, 1.5, lambda frame: 0 < most(frame) <= 12), told(film, 1.5))
film = play("green", 2)
film = play("goodbye", 4)
low, high = span(film, 2)
row("ready to be unplugged: the glow", 0 < high < rest, told(film, 2))
play("green", 3)

film = play("purple", 2)
film = play("start", 5, restart=True)
eye, alone = opening(film, purple)
row("started again: the ring opens like an eye", alone, f"{len(eye)} frames of it")
row("  and then the light they had", all_of(film, 3, purple), told(film, 3))
play("slide", 2)
play("slide-blue", 1.5)
film = play("slide", 4, restart=True)
row("started again with the slide closed: red", all_of(film, 3, red), told(film, 3))
film = play("start", 3)
row("  and then the light asked for while it was closed", all_of(film, 2, blue), told(film, 2))

play("purple", 2)
late_or_never = []
for _ in range(STARTS):
    film = play("start", 3.5, restart=True)
    eye, alone = opening(film, purple)
    if not (alone and all_of(film, 3, purple)):
        late_or_never.append(f"{len(eye)} frames of the eye, {told(film, 3)}")
row(f"{STARTS} more starts: the eye, then their light, each time", not late_or_never, "; ".join(late_or_never[:3]) or "all")
subprocess.run(["systemctl", "kill", "-s", "KILL", "pai-light"], check=True)
film = play("start", 5)
eye, alone = opening(film, purple)
row("it died: the eye, and their light is back", eye and all_of(film, 4, purple), f"{len(eye)} frames of it, {told(film, 4)}")

print(f"{sum(rows)} of {len(rows)} seen")
sys.exit(not all(rows))
