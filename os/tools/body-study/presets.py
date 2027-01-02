import math, sys
import pathlib
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from fk import frames, direction, pos
from units import from_v1, V2_STAND
P = {
 'center': dict(base_yaw=0.0, base_pitch=25.0, elbow_pitch=43.0, wrist_roll=10.0, wrist_pitch=30.0),
 'desk': dict(base_yaw=0.6, base_pitch=41.0, elbow_pitch=42.9, wrist_roll=9.2, wrist_pitch=29.8),
 'wall': dict(base_yaw=0.6, base_pitch=19.0, elbow_pitch=42.9, wrist_roll=0.0, wrist_pitch=-6.0),
 'left': dict(base_yaw=-91.57, base_pitch=2.62, elbow_pitch=35.5, wrist_roll=10.06, wrist_pitch=52.07),
 'right': dict(base_yaw=88.36, base_pitch=2.62, elbow_pitch=35.5, wrist_roll=10.06, wrist_pitch=52.07),
 'up': dict(base_yaw=-0.4, base_pitch=39.0, elbow_pitch=65.0, wrist_roll=8.9, wrist_pitch=27.9),
 'down': dict(base_yaw=0.0, base_pitch=8.0, elbow_pitch=15.0, wrist_roll=5.0, wrist_pitch=-8.0),
 'user': dict(base_yaw=0.0, base_pitch=26.0, elbow_pitch=33.0, wrist_roll=10.0, wrist_pitch=-38.0),
 'zero': {},
}
def azel(d):
    x, y, z = d
    return math.degrees(math.atan2(y, x)), math.degrees(math.atan2(z, math.hypot(x, y)))
axes = {'+x': (1, 0, 0), '-x': (-1, 0, 0), '+y': (0, 1, 0), '-y': (0, -1, 0), '+z': (0, 0, 1), '-z': (0, 0, -1)}
P = {k: from_v1(v) for k, v in P.items()}
P['v2 stand'] = V2_STAND
for name, deg in P.items():
    F = frames(deg)
    p = [round(v*1000) for v in pos(F['head'])]
    row = ' '.join(f"{a}:{azel(direction(F['head'], v))[0]:6.0f}/{azel(direction(F['head'], v))[1]:4.0f}" for a, v in axes.items())
    print(f"{name:7s} head@{p} {row}")
