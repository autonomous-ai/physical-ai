import math, sys, itertools, json
import pathlib
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from fk import frames, direction, pos
J = ['base_yaw', 'base_pitch', 'elbow_pitch', 'wrist_pitch', 'wrist_roll']
# The tipping gate: the CAD model (safety.py), the centre of mass 10 mm inside the feet's square
from safety import model as _model, zmp as _zmp, margin as _margin, CASE_NO_PLATE
_M = _model(*CASE_NO_PLATE)   # the stricter of the two: without the plate
def cog_off_mm(F_or_deg):
    raise RuntimeError('use stands()')
def stands(deg):
    return 1000 * _margin(_zmp(deg, _M)) >= 10.0
def steps(lo, hi, d):
    n = max(1, int(round((hi-lo)/d)))
    return [lo + (hi-lo)*i/n for i in range(n+1)]
from units import v1_range
RANGES = {
 'v1 used': v1_range(dict(base_yaw=(-43, 42), base_pitch=(9, 62), elbow_pitch=(-6, 72), wrist_pitch=(-84, 31), wrist_roll=(-34, 55))),
 'v1 clamp': v1_range(dict(base_yaw=(-105, 105), base_pitch=(-2, 67), elbow_pitch=(-11, 77), wrist_pitch=(-89, 57), wrist_roll=(-60, 60))),
}
def pose_view(deg):
    F = frames(deg); T = F['head']; f = direction(T, (1, 0, 0)); p = pos(T)
    el = math.degrees(math.asin(max(-1, min(1, f[2])))); az = math.degrees(math.atan2(f[1], f[0]))
    # where the axis meets the desk (z=0), if it points down
    hit = None
    if f[2] < -1e-6:
        t = -p[2]/f[2]; hit = round(1000*t)
    return el, az, [round(1000*v) for v in p], hit, round(1000*_margin(_zmp(deg, _M)), 1)
if __name__ == "__main__":
    res = {}
    for rname, R in RANGES.items():
        grid = [steps(*R[j], 10 if j != 'base_yaw' else 15) for j in J]
        best = {}
        for vals in itertools.product(*grid):
            deg = dict(zip(J, vals)); el, az, p, hit, cog = pose_view(deg)
            gate = cog >= 10.0   # feet margin, mm
            for key, score in (('down', -el), ('up', el), ('left', az if abs(el) < 60 else -999), ('right', -az if abs(el) < 60 else -999),
                               ('behind', abs(az) if abs(el) < 60 else -999)):
                for g in (True, False):
                    if g and not gate: continue
                    k = (key, g)
                    if k not in best or score > best[k][0]:
                        best[k] = (score, dict(el=round(el), az=round(az), head_mm=p, axis_to_desk_mm=hit, feet_margin_mm=cog,
                                               pose={j: round(v, 1) for j, v in deg.items()}))
        res[rname] = {f"{k}{'' if g else ' (no gate)'}": v[1] for (k, g), v in sorted(best.items())}
    print(json.dumps(res, indent=1))
    json.dump(res, open(HERE / 'results' / 'answers.json', 'w'), indent=1)
