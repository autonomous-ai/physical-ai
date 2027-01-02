"""Play pai-body fault exits in MuJoCo from the os directory.

  export PAI_LET_GO="$(mktemp -d)"
  cargo test -p pai-body --lib -- --ignored what_is_written_when_a_quick_move_is_ended
  python tools/body-study/let_go.py "$PAI_LET_GO"

For comparison, supply a second directory and put the baseline first.
To collect the baseline, copy the Rust test files to the parent and disable
the one test calling the new private helper directly by adding #[cfg(any())]
above fn an_arm_goal_refused_folds_the_arm_before_it_is_let_go. Run the
same trace command with a separate output directory.

1. Replay goal and torque writes from fifty moments in five moves for each
   of three faults. The Rust test bus follows commands exactly. In a separate
   pass, model the elbow feedback with the physical position in MuJoCo.
2. Stress the model with the same poses raised by up to 300 elbow counts
   and a reference pose. These are simulated strategies, separate from the traces.

let_go_model.json contains the link and foot data of deploy/robots/lamp/lean-cad.json
and the carriers_al inertia tensors from tools/body-study/lamp_mass_properties.json
at dd545f25e2. The 4 kg estimate is unweighed. Gear friction brackets observations
of a shoulder holding at 0.31 Nm of model torque and an elbow falling at 0.57 Nm.
Gains, stops and contacts are estimates. This compares motion in a model and
cannot establish real impact forces or certify the hardware.
"""
import json, math, multiprocessing, pathlib, sys
import mujoco
LEAN = json.loads(pathlib.Path(__file__).with_name('let_go_model.json').read_text())
NAMES = {'base_yaw': 'swivel', 'shoulder': 'lower_arm', 'elbow': 'upper_arm', 'head_pitch': 'neck', 'head_roll': 'head'}
CHAIN = ['base_yaw', 'shoulder', 'elbow', 'head_pitch', 'head_roll']
SERVO = ['base_yaw', 'shoulder', 'elbow', 'head_roll', 'head_pitch']
ZERO = {l['joint']: l['angle_zero_rad'] for l in LEAN['links']}
FOLDED = (2057, 2048)
def rad(j, c): return (c - 2048) * 2 * math.pi / 4096 - ZERO[j]
def counts(j, q): return (q + ZERO[j]) * 4096 / (2 * math.pi) + 2048
def quat(r, p, y):
    cr, sr, cp, sp, cy, sy = (f(v / 2) for v in (r, p, y) for f in (math.cos, math.sin))
    return (cr*cp*cy + sr*sp*sy, sr*cp*cy - cr*sp*sy, cr*sp*cy + sr*cp*sy, cr*cp*sy - sr*sp*cy)
def nums(v): return ' '.join('%.7g' % x for x in v)
def build(friction=0.08, damping=0.02, stall=2.94, kp=18.0, kv=0.35, base_free=True):
    links = {l['joint']: l for l in LEAN['links']}
    b = LEAN['base']
    x = ['<mujoco><compiler angle="radian"/><option timestep="0.001" gravity="0 0 -9.81" integrator="implicitfast"/>',
         '<default><geom friction="0.9 0.01 0.001" solref="0.01 1"/></default><worldbody>',
         '<geom name="desk" type="plane" size="2 2 0.1" contype="1" conaffinity="1"/>',
         '<body name="base" pos="0 0 0.0">' + ('<freejoint/>' if base_free else ''),
         '<inertial pos="%s" mass="%g" diaginertia="0.006 0.006 0.009"/>' % (nums(b['com_m']), b['mass_kg'])]
    for i, (px, py) in enumerate(LEAN['footprint_m']):
        s = 0.0055; x.append('<geom name="foot%d" type="sphere" size="%g" pos="%g %g %g" contype="1" conaffinity="1"/>' % (i, s, px - math.copysign(s, px), py - math.copysign(s, py), s))
    x.append('<geom name="shell" type="cylinder" size="0.085 0.02" pos="0 0 0.028" contype="2" conaffinity="5"/>')
    end = []
    for j in CHAIN:
        l = links[j]; I = l['inertia_about_com_kg_m2_link_axes']
        x.append('<body name="%s" pos="%s" quat="%s">' % (NAMES[j], nums(l['origin_m']), nums(quat(*l['rpy_rad']))))
        x.append('<inertial pos="%s" mass="%g" fullinertia="%g %g %g %g %g %g"/>' % (nums(l['com_m']), l['mass_kg'], I[0][0], I[1][1], I[2][2], I[0][1], I[0][2], I[1][2]))
        # The arm's stops: as folded, it rests there; the other way as far as the servo turns before the arm meets itself.
        rng = {'shoulder': (rad(j, FOLDED[0]), rad(j, 3400)), 'elbow': (rad(j, FOLDED[1]), rad(j, 3800))}.get(j, (-3.1, 3.1))
        x.append('<joint name="%s" type="hinge" axis="%s" range="%g %g" limited="true" damping="%g" armature="0.012" frictionloss="%g" solreflimit="0.01 1"/>' % (j, nums(l['axis']), *rng, damping, friction))
        if j == 'shoulder': x.append('<geom type="capsule" size="0.018" fromto="0 0 0.02 %s" contype="4" conaffinity="1"/>' % nums([v * .9 for v in links['elbow']['origin_m']]))
        if j == 'elbow': x.append('<geom type="capsule" size="0.018" fromto="0 0 0.02 %s" contype="4" conaffinity="1"/>' % nums([v * .9 for v in links['head_pitch']['origin_m']]))
        if j == 'head_roll': x.append('<geom name="shade" type="sphere" size="0.05" pos="%s" contype="4" conaffinity="3"/>' % nums(l['com_m']))
        end.append('</body>')
    x += end + ['</body></worldbody><actuator>']
    for j in SERVO: x.append('<position name="%s" joint="%s" kp="%g" kv="%g" forcerange="-%g %g"/>' % (j, j, kp, kv, stall, stall))
    x.append('</actuator></mujoco>')
    return mujoco.MjModel.from_xml_string('\n'.join(x))
class Lamp:
    def __init__(s, pose, **kw):
        s.m = build(**kw); s.d = mujoco.MjData(s.m); s.q = [s.m.jnt_qposadr[s.m.joint(j).id] for j in SERVO]; s.v = [s.m.jnt_dofadr[s.m.joint(j).id] for j in SERVO]
        for i, j in enumerate(SERVO): s.d.qpos[s.q[i]] = rad(j, pose[i]); s.d.ctrl[i] = rad(j, pose[i])
        s.on = [True] * 5; s.gain = s.m.actuator_gainprm.copy(), s.m.actuator_biasprm.copy(); mujoco.mj_forward(s.m, s.d)
    def goal(s, pose):
        for i, j in enumerate(SERVO): s.d.ctrl[i] = rad(j, pose[i])
    def torque(s, i, on):
        s.on[i] = on; s.m.actuator_gainprm[i] = s.gain[0][i] if on else 0; s.m.actuator_biasprm[i] = s.gain[1][i] if on else 0
    def at(s): return [counts(j, s.d.qpos[s.q[i]]) for i, j in enumerate(SERVO)]
    def step(s, dt):
        for _ in range(round(dt / s.m.opt.timestep)): mujoco.mj_step(s.m, s.d)
    def tilt(s):
        z = s.d.body('base').xmat[8]; return math.degrees(math.acos(max(-1, min(1, z))))
    def head(s): return s.d.body('head').xpos.copy()
def static_elbow(shoulder, elbow, pitch=1772):
    """Which way gravity turns a limp elbow: the sign of its torque, counts-positive."""
    l = Lamp([2034, shoulder, elbow, 2057, pitch], base_free=False); return -l.d.qfrc_bias[l.v[2]]
BACK = 499        # an elbow this far above its shoulder's count is upright: limp, it falls to the back
NEAR = 150        # pai-body's ARM_LET_GO_NEAR
STEP = 50         # its ARM_GOAL_STEP
FRICTIONS = (0.1, 0.3, 0.45)
FALL = [1938, 2696, 3022, 2004, 1566]        # reference pose
def verdict(lamp, worst, fastest):
    _, shoulder, elbow, *_ = lamp.at()
    way = 'held' if lamp.on[1] else 'BACK' if elbow - shoulder >= BACK or elbow > 2900 else 'folded' if shoulder < FOLDED[0] + NEAR and elbow < FOLDED[1] + NEAR else 'front'
    return dict(way=way, tilt=round(worst, 1), fastest=round(fastest), arm=[round(shoulder), round(elbow)])
class Run:
    """A lamp, and what is kept of it while it goes on."""
    def __init__(s, pose, friction): s.lamp = Lamp(pose, friction=friction); s.worst = s.fastest = 0.0
    def step(s, seen=True):
        s.lamp.step(0.02)
        if seen: s.worst = max(s.worst, s.lamp.tilt()); s.fastest = max(s.fastest, *(abs(math.degrees(s.lamp.d.qvel[s.lamp.v[i]])) for i in (1, 2)))
    def off(s, joints): [s.lamp.torque(i, False) for i in joints]
    def end(s): return verdict(s.lamp, s.worst, s.fastest)
def play(job):
    """Part 1: the body's own writes. Its shoulder goes only once it has read the elbow down: judged here on the physics."""
    row, first, friction = job
    events = sorted([(t, 0, w) for t, w in row['goals']] + [(t, 1, (i, v)) for t, i, v in row['torque']], key=lambda e: e[0])
    begin, gone, goals = row['at'] - 1.0, row['gave_up'], {}
    for t, kind, w in events:
        if t <= begin and kind == 0: goals.update({i: g for i, g in w})
    pose = [goals[i] for i in range(1, 6)]; run = Run(pose, friction); lamp = run.lamp
    for _ in range(25): run.step(False)
    events = [e for e in events if e[0] > begin]; now, end, wait = begin, max(row['at'], events[-1][0]) + 3.0, []
    while now < end:
        if gone is not None and now >= row['at']: lamp.torque(gone, False)
        while events and events[0][0] <= now:
            _, kind, w = events.pop(0)
            if kind == 0:
                for i, g in w: pose[i - 1] = g
                lamp.goal(pose)
            elif w[1] == 0: wait.append(w[0] - 1)
        if not first or 2 in wait and lamp.on[2]: run.off([2] if first and lamp.at()[2] > FOLDED[1] + NEAR else wait)
        if lamp.at()[2] <= FOLDED[1] + NEAR: run.off(wait)
        run.step(now >= row['at']); now += 0.02
    return row['trouble'], run.end()
def let_go(job):
    """Part 2: from a pose, moved to from the one before in 0.2 s."""
    before, pose, gone, way, friction = job
    run = Run(before, friction); lamp = run.lamp
    for _ in range(25): run.step(False)
    for k in range(1, 11): lamp.goal([a + (b - a) * k / 10 for a, b in zip(before, pose)]); run.step(False)
    if gone is not None: lamp.torque(gone, False)
    run.step(); goal, start = list(pose), list(pose); low = lambda i: lamp.at()[i] <= FOLDED[i - 1] + NEAR
    seconds = 1.5 * max(abs(pose[1] - FOLDED[0]), abs(pose[2] - FOLDED[1])) / 150      # fold_joints at 150 counts a second
    for k in range(round((seconds + 3.0) / 0.02)):
        if way == 'all at once': run.off(range(5))
        elif way == 'elbow limp first' or gone == 2:
            run.off([2])
            if low(2) and way == 'elbow limp first': run.off(range(5))
            elif low(2): goal[1] = max(FOLDED[0], goal[1] - 3); lamp.goal(goal)
        elif gone == 1:
            if low(2): run.off(range(5))
            elif lamp.on[2]: goal[2] = max(FOLDED[1], goal[2] - STEP); lamp.goal(goal)
        else:
            u = min(1.0, k * 0.02 / seconds); u = u * u * (3 - 2 * u)
            for i in (1, 2): goal[i] = start[i] + (FOLDED[i - 1] - start[i]) * u
            lamp.goal(goal)
        if way == 'as now' and low(1) and low(2): run.off(range(5))
        run.step()
    return run.end()
def said(out):
    n = lambda w: sum(r['way'] == w for r in out)
    return 'BACK %2d  front, limp %2d  folded %2d  held up %2d | tilt at most %4.1f deg, the arm at most %3d deg/s' % (n('BACK'), n('front'), n('folded'), n('held'), max(r['tilt'] for r in out), max(r['fastest'] for r in out))
if __name__ == '__main__':
    print('the elbow falls to the back from (counts):', end=' ')
    for sh in (2641, 2500, 2350, 2200, 2057):
        lo, hi = 2048, 3600
        while hi - lo > 1:
            mid = (lo + hi) // 2; lo, hi = (mid, hi) if static_elbow(sh, mid) < 0 else (lo, mid)
        print(hi, end=' ')
    if len(sys.argv) not in (2, 3):
        sys.exit('usage: let_go.py [BASELINE_DIR] NEW_DIR')
    runs = [('baseline writes', sys.argv[1])] if len(sys.argv) == 3 else []
    runs += [('new writes', sys.argv[-1]), ('new with simulated feedback', sys.argv[-1])]
    with multiprocessing.Pool(4) as pool:
        for name, folder in runs:
            rows = [json.loads(l) for l in (pathlib.Path(folder) / 'let_go.jsonl').read_text().splitlines()]
            print('\n\n1. The body\'s own writes at fifty moments, %s' % name)
            for friction in FRICTIONS:
                out = pool.map(play, [(r, name == 'new with simulated feedback', friction) for r in rows], chunksize=4)
                for trouble, what in (('head', 'the head flagged'), ('shoulder', 'the shoulder gave up'), ('elbow', 'the elbow gave up')):
                    print('  friction %.2f  %-20s %s' % (friction, what, said([r for t, r in out if t == trouble])))
        poses = []
        for r in rows:
            if r['trouble'] != 'head': continue
            pose, before = {}, {}
            for t, w in r['goals']:
                for i, g in w:
                    if t <= r['at']: pose[i] = g
                    if t <= r['at'] - 0.2: before[i] = g
            up = lambda p: [min(3022, p[i] + 300) if i == 3 else p[i] for i in range(1, 6)]
            poses.append((up(before), up(pose)))
        print('\n2. The same fifty poses with the elbow 300 higher (elbow over shoulder %d to %d), then reference' % (min(p[2] - p[1] for _, p in poses), max(p[2] - p[1] for _, p in poses)))
        for gone, what in ((None, 'nothing gave up'), (1, 'the shoulder gave up'), (2, 'the elbow gave up')):
            for way in ('all at once', 'elbow limp first', 'as now'):
                for friction in FRICTIONS:
                    out = pool.map(let_go, [(b, p, gone, way, friction) for b, p in poses], chunksize=2); fall = let_go((FALL, FALL, gone, way, friction))
                    print('  %-20s %-16s friction %.2f  %s | reference %-6s %s' % (what, way, friction, said(out), fall['way'], fall['arm']))
