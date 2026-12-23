import math, sys, itertools, json
import pathlib
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from fk import frames, direction, pos
HF, VF = 78.0, 62.5   # degrees across and up-down: 78 across, 1280x960 (4:3)
J = ['base_yaw', 'base_pitch', 'elbow_pitch', 'wrist_pitch', 'wrist_roll']
from units import v1_range, V2_STAND, V2_REACH
_V1_CLAMP = dict(base_yaw=(-105, 105), base_pitch=(-2, 67), elbow_pitch=(-11, 77), wrist_pitch=(-89, 57), wrist_roll=(-60, 60))
_V1_USED = dict(base_yaw=(-43, 42), base_pitch=(9, 62), elbow_pitch=(-6, 72), wrist_pitch=(-84, 31), wrist_roll=(-34, 55))
_S = V2_STAND
V2_TODAY = dict(base_yaw=(_S['base_yaw'] - V2_REACH['yaw'], _S['base_yaw'] + V2_REACH['yaw']), base_pitch=(_S['base_pitch'],) * 2,
                elbow_pitch=(_S['elbow_pitch'],) * 2, wrist_pitch=(_S['wrist_pitch'] - V2_REACH['up'], _S['wrist_pitch'] + V2_REACH['down']),
                wrist_roll=(_S['wrist_roll'] - V2_REACH['roll'], _S['wrist_roll'] + V2_REACH['roll']))
V2_GAZE = dict(V2_TODAY, base_yaw=(_S['base_yaw'] - 480 * 360 / 4096, _S['base_yaw'] + 480 * 360 / 4096),
               wrist_pitch=(_S['wrist_pitch'] - 120 * 360 / 4096, _S['wrist_pitch'] + 120 * 360 / 4096), wrist_roll=(_S['wrist_roll'],) * 2)
RANGES = {
  # v1's shipped clamp (SAFETY.md motion.joint_limits), in degrees from each range's middle
  'v1 clamp (SAFETY.md)': v1_range(_V1_CLAMP),
  # what v1's 29 recordings used
  'v1 used (29 recordings)': v1_range(_V1_USED),
  # v2 today: REACH_CAP around lamp-06c1's stand pose, the arm held there
  'v2 today (REACH_CAP)': V2_TODAY,
  # v2's eyes' gaze reach (--gaze-reach 480,120 counts) around the same stand
  'v2 gaze reach': V2_GAZE,
}
def steps(lo, hi, n):
    return [lo] if lo == hi else [lo + (hi-lo)*i/(n-1) for i in range(n)]
def sphere(n):
    g = math.pi*(3-math.sqrt(5))
    for i in range(n):
        z = 1 - 2*(i+0.5)/n; r = math.sqrt(1-z*z); t = g*i
        yield (r*math.cos(t), r*math.sin(t), z)
SP = list(sphere(6000))
def run(name, R, n=7):
    seen = [False]*len(SP); els = []; azs = []; poses = 0; best_down = None
    th, tv = math.tan(math.radians(HF/2)), math.tan(math.radians(VF/2))
    for vals in itertools.product(*[steps(*R[j], n if j in ('base_yaw',) else max(3, n-2)) for j in J]):
        deg = dict(zip(J, vals)); F = frames(deg); T = F['head']
        f = direction(T, (1, 0, 0)); l = direction(T, (0, 1, 0)); u = direction(T, (0, 0, 1))
        el = math.degrees(math.asin(max(-1, min(1, f[2])))); az = math.degrees(math.atan2(f[1], f[0]))
        els.append(el); azs.append(az); poses += 1
        p = pos(T)
        if best_down is None or el < best_down[0]:
            best_down = (el, deg, [round(v*1000) for v in p])
        for i, d in enumerate(SP):
            if seen[i]: continue
            x = sum(a*b for a, b in zip(d, f))
            if x <= 0: continue
            if abs(sum(a*b for a, b in zip(d, l))/x) <= th and abs(sum(a*b for a, b in zip(d, u))/x) <= tv:
                seen[i] = True
    share = sum(seen)/len(seen)
    # what part of the room: azimuth span and elevation span of seen directions
    s_el = [math.degrees(math.asin(d[2])) for d, k in zip(SP, seen) if k]
    s_az = sorted(math.degrees(math.atan2(d[1], d[0])) for d, k in zip(SP, seen) if k)
    behind = any(k and d[0] < -0.7 for d, k in zip(SP, seen))
    straight_down = any(k and d[2] < -0.97 for d, k in zip(SP, seen))
    straight_up = any(k and d[2] > 0.97 for d, k in zip(SP, seen))
    # azimuth coverage: share of 360 degrees in which some elevation is seen
    bins = set(int((a+180)//5) for a in s_az)
    return dict(range=name, poses=poses, axis_el=(round(min(els)), round(max(els))), axis_az=(round(min(azs)), round(max(azs))),
                seen_el=(round(min(s_el)), round(max(s_el))), seen_az_share_deg=len(bins)*5, sphere_share=round(share*100, 1),
                behind=behind, straight_down=straight_down, straight_up=straight_up,
                most_down=dict(el=round(best_down[0]), pose={k: round(v, 1) for k, v in best_down[1].items()}, head_mm=best_down[2]))
if __name__ == '__main__':
    out = [run(k, v) for k, v in RANGES.items()]
    for o in out: print(json.dumps(o))
    json.dump(out, open(HERE / 'results' / 'cover.json', 'w'), indent=1)
