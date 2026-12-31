"""Every frame of v1's 29 recordings (hal/recordings/*.csv, v1's -100..100 numbers) on the CAD model:
the worst tipping margin and the base pitch's worst holding torque, per recording."""
import csv, json, pathlib, sys
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from units import from_v1
from safety import model, zmp, margin, torque, RATED, state, G, CASE_CAD, CASE_NO_PLATE, CASE_PLATE
J = ['base_yaw', 'base_pitch', 'elbow_pitch', 'wrist_pitch', 'wrist_roll']
src = pathlib.Path(sys.argv[1])
cases = {'the CAD alone': model(*CASE_CAD), 'without the plate': model(*CASE_NO_PLATE), 'with the plate': model(*CASE_PLATE)}
def moving_zmp(frames_deg, dt, M, k=2):
    """The ZMP of each frame from the links' centres of mass, their accelerations by central differences over k frames."""
    m = M[0]; extra = M[3]
    P = [state(d, M)[0] for d in frames_deg]
    worst = 1e9
    for i in range(k, len(P) - k):
        Fz = tx = ty = 0.0
        for name, mass in m.items():
            p = P[i][name]; a = [(P[i+k][name][c] - 2*p[c] + P[i-k][name][c]) / (k*dt)**2 for c in range(3)]
            f = [mass*a[0], mass*a[1], mass*(a[2] + G)]
            tx += p[1]*f[2] - p[2]*f[1]; ty += p[2]*f[0] - p[0]*f[2]; Fz += f[2]
        mass, p = extra; Fz += mass*G; tx += p[1]*mass*G; ty += -p[0]*mass*G
        worst = min(worst, margin((-ty/Fz, tx/Fz)))
    return worst

out = {}
for f in sorted(src.glob('*.csv')):
    rows = list(csv.DictReader(open(f)))
    worst = {c: (1e9, None) for c in cases}; tq = 0.0
    for r in rows:
        deg = from_v1({j: float(r[j + ".pos"]) for j in J})
        for c, M in cases.items():
            mg = margin(zmp(deg, M))
            if mg < worst[c][0]: worst[c] = (mg, {j: round(float(r[j + ".pos"]), 1) for j in J})
        tq = max(tq, abs(torque(deg, cases['without the plate'], 'base_pitch')[0]))
    frames = [from_v1({j: float(r[j + ".pos"]) for j in J}) for r in rows]
    dt = float(rows[1]['timestamp']) - float(rows[0]['timestamp'])
    moving = {c: round(1000 * moving_zmp(frames, dt, M), 1) for c, M in cases.items()}
    out[f.stem] = dict(frames=len(rows), **{f'margin_mm {c}': round(1000 * w[0], 1) for c, w in worst.items()},
                       worst_frame_v1=worst['without the plate'][1], base_pitch_hold_Nm=round(tq, 2),
                       **{f'moving_margin_mm {c}': v for c, v in moving.items()})
json.dump(out, open(HERE / 'results' / 'recordings.json', 'w'), indent=1)
for k, v in sorted(out.items(), key=lambda kv: kv[1]['moving_margin_mm the CAD alone']):
    print(f"{k:16s} {v['frames']:5d}  still {v['margin_mm without the plate']:6.1f} / {v['margin_mm with the plate']:6.1f}  moving cad {v['moving_margin_mm the CAD alone']:6.1f}  no plate {v['moving_margin_mm without the plate']:6.1f}  plate {v['moving_margin_mm with the plate']:6.1f}  hold {v['base_pitch_hold_Nm']:.2f} N m")
