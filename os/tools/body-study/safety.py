"""Tipping (static and under acceleration) and servo torque, on the CAD's link masses."""
import json, math, sys, itertools
import pathlib
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from fk import frames, JOINTS
G = 9.81
D = json.load(open(HERE / 'lamp_mass_properties.json'))
HALF = 76.2e-3                 # the feet: a 152.4 mm square on the yaw axis
STALL, RATED, CAP = 2.94, 0.98, 0.60   # N m at 12 V (30 / 10 kg cm); v1's 60% torque cap on yaw, base pitch, elbow
CAPPED = {'base_yaw', 'base_pitch', 'elbow_pitch'}
LINKS = ['base', 'swivel', 'lower_arm', 'upper_arm', 'neck', 'head']
CHILD = {j['name']: j['child'] for j in JOINTS}
DOWN = {'base_yaw': LINKS[1:], 'base_pitch': LINKS[2:], 'elbow_pitch': LINKS[3:], 'wrist_pitch': LINKS[4:], 'wrist_roll': LINKS[5:]}

# The spec's 7 kg (the PM's 14:0x): the CAD's links, the 3 kg plate on the base floor (5 mm thick, so
# its centre 2.5 mm up), and what the CAD lacks (speaker, fan, camera, mics, HAT, wiring, screws),
# 7 - 3 - 2.26 = 1.74 kg, low in the base (25 mm up, inside its 52 mm shell). Without the plate: 4.0 kg.
OTHER_KG, OTHER_Z = 7.0 - 3.0 - 2.256, 0.025
PLATE_KG, PLATE_Z = 3.0, 0.0025
CASE_NO_PLATE = ('carriers_al', OTHER_KG, OTHER_Z)
CASE_PLATE = ('carriers_al', OTHER_KG + PLATE_KG, (OTHER_KG*OTHER_Z + PLATE_KG*PLATE_Z) / (OTHER_KG + PLATE_KG))
CASE_CAD = ('carriers_al', 0.0, 0.0)

def model(case, extra_base_kg=0.0, extra_z=0.010):
    L = {k: dict(v) for k, v in D['assembly_links'][case].items() if k in LINKS}
    m = {k: L[k]['mass_g']/1000 for k in L}; c = {k: L[k]['com_m_link_frame_at_fitted_q'] for k in L}
    I = {k: L[k]['inertia_about_com_kg_m2_link_axes'] for k in L}
    extra = (extra_base_kg, [0.0, 0.0, extra_z])   # fixed in the base: one point mass is exact for the CoM and the ZMP
    return m, c, I, extra

def mv(R, v): return [sum(R[i][k]*v[k] for k in range(3)) for i in range(3)]
def cross(a, b): return [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]]
def sub(a, b): return [x-y for x, y in zip(a, b)]
def dot(a, b): return sum(x*y for x, y in zip(a, b))

def state(deg, M):
    m, c, I, extra = M; F = frames(deg)
    P = {k: [p+t for p, t in zip(mv([r[:3] for r in F[k][:3]], c[k]), [F[k][i][3] for i in range(3)])] for k in m}
    Iw = {}
    for k in m:
        R = [r[:3] for r in F[k][:3]]
        Iw[k] = [[sum(R[i][a]*I[k][a][b]*R[j][b] for a in range(3) for b in range(3)) for j in range(3)] for i in range(3)]
    # each joint's point and axis in the base frame
    J = {}
    for j in JOINTS:
        T = F[j['child']]; J[j['name']] = ([T[i][3] for i in range(3)], mv([r[:3] for r in T[:3]], j['axis']))
    return P, Iw, J

def zmp(deg, M, joint=None, alpha=0.0, omega=0.0):
    """ZMP on the desk when `joint` accelerates at alpha (rad/s2) turning at omega (rad/s), all else still."""
    m, c, I, extra = M; P, Iw, J = state(deg, M)
    Fz = 0.0; tx = ty = 0.0
    items = [(k, m[k], P[k]) for k in m] + [('extra', extra[0], extra[1])]
    for k, mass, p in items:
        a = [0.0, 0.0, 0.0]
        if joint and k in DOWN[joint]:
            o, u = J[joint]; r = sub(p, o)
            at = [alpha*x for x in cross(u, r)]                  # tangential
            ac = [omega*omega*x for x in cross(u, cross(u, r))]  # centripetal (points to the axis)
            a = [x+y for x, y in zip(at, ac)]
        f = [mass*a[0], mass*a[1], mass*(a[2]+G)]
        t = cross(p, f); tx += t[0]; ty += t[1]; Fz += f[2]
        if joint and k in DOWN[joint] and k != 'extra':
            ta = mv(Iw[k], [alpha*x for x in J[joint][1]]); tx += ta[0]; ty += ta[1]
    return (-ty/Fz, tx/Fz)

def margin(xy): return HALF - max(abs(xy[0]), abs(xy[1]))

def torque(deg, M, joint, alpha=0.0):
    """Gravity + inertia torque on `joint` about its axis (N m), at rest, accelerating at alpha."""
    m, c, I, extra = M; P, Iw, J = state(deg, M); o, u = J[joint]
    tg = ti = 0.0
    for k in DOWN[joint]:
        r = sub(P[k], o)
        tg += dot(u, cross(r, [0, 0, -m[k]*G]))
        rp = sub(r, [dot(r, u)*x for x in u])
        ti += alpha*(m[k]*dot(rp, rp) + dot(u, mv(Iw[k], u)))
    return tg, ti

from units import from_v1, v1_range, V2_STAND
POSES = {
 'v1 centre (upright)': from_v1(dict(base_yaw=0, base_pitch=25, elbow_pitch=43, wrist_pitch=30, wrist_roll=10)),
 'v2 stand (lamp-06c1)': dict(V2_STAND),
 'desk look (v1 desk)': from_v1(dict(base_yaw=0, base_pitch=41, elbow_pitch=42.9, wrist_pitch=29.8, wrist_roll=9.2)),
 'stretched forward': from_v1(dict(base_yaw=0, base_pitch=67, elbow_pitch=-11, wrist_pitch=0, wrist_roll=0)),
 'stretched back': from_v1(dict(base_yaw=0, base_pitch=-2, elbow_pitch=77, wrist_pitch=-89, wrist_roll=0)),
 'stretched to a corner': from_v1(dict(base_yaw=45, base_pitch=67, elbow_pitch=-11, wrist_pitch=0, wrist_roll=0)),
}
CASES = {'without the plate (4.0 kg)': CASE_NO_PLATE, 'with the 3 kg plate (7.0 kg)': CASE_PLATE,
         'the CAD alone (2.26 kg)': CASE_CAD}

def alpha_tip(deg, M, joint, keep=0.010):
    """Largest |alpha| (either sign) keeping the ZMP `keep` inside the feet, at rest."""
    best = None
    for sgn in (1, -1):
        lo, hi = 0.0, 2000.0
        if margin(zmp(deg, M)) < keep: return 0.0
        for _ in range(40):
            mid = (lo+hi)/2
            if margin(zmp(deg, M, joint, sgn*mid)) >= keep: lo = mid
            else: hi = mid
        best = lo if best is None else min(best, lo)
    return best

def main():
    out = {"static": {}, "tip_alpha": {}, "torque": {}, "grid": {}}
    for cname, (case, extra, ez) in CASES.items():
        M = model(case, extra, ez)
        for pname, deg in POSES.items():
            z = zmp(deg, M); out['static'][f'{cname} | {pname}'] = dict(cog_mm=[round(1000*z[0], 1), round(1000*z[1], 1)], margin_mm=round(1000*margin(z), 1))
            out['tip_alpha'][f'{cname} | {pname}'] = {j: round(alpha_tip(deg, M, j), 1) for j in DOWN}
            # yaw spinning at the servo's no-load 270 deg/s: centripetal alone
            zy = zmp(deg, M, 'base_yaw', 0.0, math.radians(270))
            out['tip_alpha'][f'{cname} | {pname}']['yaw_at_270dps_margin_mm'] = round(1000*margin(zy), 1)
            if cname.startswith('without the plate'):
                tq = {}
                for j in DOWN:
                    tg, ti1 = torque(deg, M, j, 1.0)
                    budget = STALL*(CAP if j in CAPPED else 1.0)
                    a_max = (budget-abs(tg))/ti1 if ti1 > 1e-9 else float('inf')
                    tq[j] = dict(gravity_Nm=round(tg, 3), gravity_share_of_rated=round(abs(tg)/RATED, 2), inertia_Nm_per_rad_s2=round(ti1, 5),
                                 alpha_max_by_torque=round(a_max, 1))
                out['torque'][pname] = tq
    # worst static margin over v1's clamp and v1's used range, both mass cases
    RANGES = {'v1 clamp': v1_range(dict(base_yaw=(-105, 105), base_pitch=(-2, 67), elbow_pitch=(-11, 77), wrist_pitch=(-89, 57), wrist_roll=(-60, 60))),
              'v1 used': v1_range(dict(base_yaw=(-43, 42), base_pitch=(9, 62), elbow_pitch=(-6, 72), wrist_pitch=(-84, 31), wrist_roll=(-34, 55)))}
    def steps(lo, hi, n): return [lo + (hi-lo)*i/(n-1) for i in range(n)]
    for rname, R in RANGES.items():
        for cname, (case, extra, ez) in CASES.items():
            M = model(case, extra, ez); worst = None; worst_tq = {j: 0.0 for j in DOWN}
            for vals in itertools.product(*[steps(*R[j], 7) for j in ['base_yaw', 'base_pitch', 'elbow_pitch', 'wrist_pitch', 'wrist_roll']]):
                deg = dict(zip(['base_yaw', 'base_pitch', 'elbow_pitch', 'wrist_pitch', 'wrist_roll'], vals))
                mg = margin(zmp(deg, M))
                if worst is None or mg < worst[0]: worst = (mg, deg)
                if cname.startswith('without the plate'):
                    for j in DOWN: worst_tq[j] = max(worst_tq[j], abs(torque(deg, M, j)[0]))
            out['grid'][f'{rname} | {cname}'] = dict(worst_static_margin_mm=round(1000*worst[0], 1), at={k: round(v) for k, v in worst[1].items()},
                                                    **({'worst_gravity_Nm': {j: round(v, 3) for j, v in worst_tq.items()}} if cname.startswith('carriers aluminium (2.26') else {}))
    json.dump(out, open(HERE / 'results' / 'safety.json', 'w'), indent=1)
    print(json.dumps(out, indent=1))


if __name__ == "__main__":
    main()
