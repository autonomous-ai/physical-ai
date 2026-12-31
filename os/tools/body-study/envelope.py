"""Over v1's clamp: where the base pitch holds more than its rated torque, and which poses the
feet check (10 mm inside the square) refuses, on the CAD masses (carriers aluminium)."""
import itertools, json, sys, pathlib
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from safety import model, zmp, margin, torque, RATED, CASE_NO_PLATE, CASE_PLATE
J = ['base_yaw', 'base_pitch', 'elbow_pitch', 'wrist_pitch', 'wrist_roll']
from units import v1_range
R = dict(v1_range(dict(base_pitch=(-2, 67), elbow_pitch=(-11, 77), wrist_pitch=(-89, 57), wrist_roll=(-60, 60))), base_yaw=(0, 0))
def steps(lo, hi, d):
    if lo == hi: return [lo]
    n = max(1, round((hi-lo)/d)); return [lo + (hi-lo)*i/n for i in range(n+1)]
out = {}
for (case, extra, ez), label in ((CASE_NO_PLATE, 'without the plate (4.0 kg)'), (CASE_PLATE, 'with the 3 kg plate (7.0 kg)')):
    M = model(case, extra, ez); total = over = refused = 0; over_poses = []; refused_poses = []
    for vals in itertools.product(*[steps(*R[j], 8 if j != 'wrist_roll' else 34.5) for j in J]):
        deg = dict(zip(J, vals)); total += 1
        tg = abs(torque(deg, M, 'base_pitch')[0])
        if tg > RATED: over += 1; over_poses.append((round(tg, 2), {k: round(v) for k, v in deg.items()}))
        if margin(zmp(deg, M)) < 0.010: refused += 1; refused_poses.append({k: round(v) for k, v in deg.items()})
    # the bounds of each set, joint by joint
    def span(ps, key):
        vs = [p[key] for p in ps]; return (min(vs), max(vs)) if vs else None
    out[label] = dict(poses=total, base_pitch_over_rated=over,
                      over_rated_spans={j: span([p for _, p in over_poses], j) for j in J[1:]},
                      feet_check_refuses=refused, refused_spans={j: span(refused_poses, j) for j in J[1:]},
                      refused_examples=refused_poses[:5])
    print(label, json.dumps(out[label]))
json.dump(out, open(HERE / 'results' / 'envelope.json', 'w'), indent=1)
