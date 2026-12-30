#!/usr/bin/env python3
# Host test for servo-calibrate.py's two decisions, against a stand-in for the servo bus: what a moved arm is stored as (judge), and which lamp is asked for
# a calibration (check). No lamp, no servo. The case that made it: a head turned past half a turn was stored as the whole turn, 0-4095, and every later run
# took its servo for a new one (lamp-8f93, 30 Dec 2026).
#
#   python3 servo-calibrate-test.py
import contextlib, io, os, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__)); T = tempfile.mkdtemp(); ok = True
src = open(os.path.join(HERE, "servo-calibrate.py"), encoding="utf-8").read()
a, b, c = src.index("fd = os.open(PORT"), src.index("def write(i, addr, vals):"), src.index("cmd = sys.argv[1]")
g = {"__name__": "cal", "__file__": os.path.join(HERE, "servo-calibrate.py")}
os.environ.update(ENV_FILE=T + "/lamp.env", STAND_ENV=T + "/stand.env", CAL_BEGUN_FILE=T + "/begun", PINS=T + "/pins.json")
regs = {}


def read(i, addr, n):
    v = regs[i].get(addr)
    return None if v is None else v


g["read"] = read
exec(compile(src[:a] + src[b:c], "servo-calibrate.py", "exec"), g)
put = g["sm_put"]


def check(name, cond, detail=""):
    global ok
    ok &= bool(cond)
    print(f"{'ok  ' if cond else 'BAD '} {name}{': ' + str(detail) if not cond else ''}")


def lamp(offsets, limits, at=(2046, 2048, 2048, 2041, 2010)):
    """Five servos: offset (register 31), limits (9, 11), place (56), and what else check() reads of each."""
    for i in range(1, 6):
        lo, hi = limits.get(i, (0, 4095))
        regs[i] = {31: None if offsets[i - 1] is None else put(offsets[i - 1]), 9: lo, 11: hi, 56: at[i - 1], 85: 50, 0: 3, 1: 10, 3: 9, 4: 3}


def asked():
    out = io.StringIO()
    try:
        with contextlib.redirect_stdout(out):
            rc = g["check"]()
    except SystemExit as e:
        return "stopped", str(e)
    return rc, next((l.split("(", 1)[1].rstrip(")") for l in out.getvalue().splitlines() if l.startswith("RECORD SERVO_CAL_NEEDED")), "")


GOOD = {1: (837, 3288), 4: (704, 3444), 5: (755, 2434)}
lamp((1979, -713, 1825, -1521, 972), GOOD); check("a calibrated lamp is not asked", asked() == (0, ""), asked())
lamp((1979, -713, 1825, -1521, 972), {**GOOD, 4: (0, 4095)}); check("nor one whose head was turned all the way round, as lamp-8f93's was stored", asked() == (0, ""), asked())
lamp((1979, -713, 1825, 0, 972), {**GOOD, 4: (0, 4095)}); check("a new head servo is asked", asked() == (3, "wrist roll at 0-4095"), asked())
lamp((1979, -713, 1825, None, 972), {**GOOD, 4: (0, 4095)}); check("   and one whose offset cannot be read stops it", asked()[0] == "stopped" and "wrist roll's offset not read" in asked()[1], asked())
lamp((1979, -713, 1825, -1521, 972), {**GOOD, 1: (0, 4095)}); check("a base at 0-4095 is asked, whatever its offset: it has stops", asked() == (3, "base yaw at 0-4095"), asked())
lamp((1979, -713, 1825, -1521, 972), {**GOOD, 5: (0, 4095)}); check("a head pitch at 0-4095 too", asked() == (3, "head pitch at 0-4095"), asked())
lamp((0, 0, 0, 0, 0), {}); check("five new servos: every one is named", asked()[0] == 3 and all(n in asked()[1] for n in ("base yaw at", "wrist roll at", "head pitch at", "shoulder offset 0", "elbow offset 0")), asked())


def moved(roll, rest=(1000, 3300, 1500, 700, 2500), yaw=(-1230, 1240), pitch=(-1255, 430)):
    """The rows of a calibration: still at rest for 5 s, then base, wrist roll and head pitch each to both ends and back, in counts from rest."""
    rows = [(k * 0.1, list(rest)) for k in range(50)]; t = 5.0
    for i, (lo, hi) in ((0, yaw), (3, roll), (4, pitch)):
        for a, b in ((0, hi), (hi, lo), (lo, 0)):
            for k in range(41):
                t += 0.05; r = list(rest); r[i] = (rest[i] + round(a + (b - a) * k / 40)) % 4096; rows.append((t, r))
    return g["judge"](rows)


out, problems, short = moved((-1263, 1263))
check("a head turned 111 degrees to each side: its own range, as ever", not problems and not short and out[4][1:] == (2048 - 1263 - 20, 2048 + 1263 + 20), out[4])
out, problems, short = moved((-1914, 1744))
check("as far as lamp-0a1f's, 168 and 153: its own range too", not problems and not short and out[4][1:] == (114, 3812), out[4])
for name, roll in (("to the right", (-1640, 2110)), ("to the left", (-2100, 1700)), ("all the way round", (-2048, 2048))):
    out, problems, short = moved(roll)
    check(f"past half a turn {name}: 132 degrees each way, never the whole turn", not problems and not short and out[4][1:] == (548, 3548) and out[4][0] != 0, out[4])
    lamp([out[i][0] for i in range(1, 6)], {i: out[i][1:] for i in range(1, 6)}); check("   and no later run asks again", asked() == (0, ""), asked())
out, problems, short = moved((-1640, 2110), rest=(1000, 3300, 1500, 2048, 2500))
check("   also when its rest is at the servo's own middle: the offset is not a new servo's 0", out[4] == (1, 548, 3548), out[4])
check("the base, the head pitch and the two arm joints as ever", out[1][1:] == (798, 3308) and out[5][1:] == (735, 2460) and out[2][1:] == out[3][1:] == (0, 4095), out)
out, problems, short = moved((-300, 300)); check("a head that was hardly turned is still asked to move more", short == ["wrist roll moved only 1748-2348"], short)
print("PASS" if ok else "FAIL")
sys.exit(0 if ok else 1)
