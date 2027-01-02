import math, sys, itertools, json
import pathlib
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from fk import frames, direction, pos
from answers import stands, steps, RANGES, J
RANGES = dict(RANGES)
from cover import V2_TODAY
RANGES['v2 today'] = V2_TODAY
out = {}
for rname, R in RANGES.items():
    grid = [steps(*R[j], 10 if j != 'base_yaw' else 15) for j in J]
    left = right = None; behind = None
    for vals in itertools.product(*grid):
        deg = dict(zip(J, vals)); F = frames(deg); f = direction(F['head'], (1, 0, 0))
        el = math.degrees(math.asin(max(-1, min(1, f[2])))); az = math.degrees(math.atan2(f[1], f[0]))
        if not stands(deg): continue
        if abs(el) <= 20:
            if left is None or az > left[0]: left = (round(az), round(el), {j: round(v, 1) for j, v in deg.items()})
            if right is None or az < right[0]: right = (round(az), round(el), {j: round(v, 1) for j, v in deg.items()})
        if abs(el) <= 30 and abs(az) >= 150 and behind is None:
            behind = (round(az), round(el), {j: round(v, 1) for j, v in deg.items()})
    out[rname] = dict(left_level=left, right_level=right, behind_level=behind)
    print(rname, json.dumps(out[rname]))
json.dump(out, open(HERE / 'results' / 'level.json', 'w'), indent=1)
