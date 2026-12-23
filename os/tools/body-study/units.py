"""One place for the joints' units (v1-verdicts HAL-4.14: convert in one place).

- URDF angle (degrees): what fk.py and the URDF take; zero is the middle of v1's calibrated range,
  as deploy/lamp-4ace/lean-first-software.json's angle_zero_rad encodes.
- v1's numbers (recordings, aim presets, SAFETY.md joint_limits): -100..100 of each joint's
  calibrated range (hal/calibration/robots/hal_follower/hal.json, use_degrees False).
- v2's numbers (pai-body): encoder counts 0..4095; angle = (count - 2048) * 360/4096 - zero.
"""
import json, math, pathlib
HERE = pathlib.Path(__file__).resolve().parent
OS = HERE.parent.parent
COUNT_DEG = 360.0 / 4096
# v1's calibrated ranges (counts), hal.json
V1_RANGE = {'base_yaw': (847, 3275), 'base_pitch': (0, 4095), 'elbow_pitch': (0, 4095),
            'wrist_roll': (621, 3254), 'wrist_pitch': (1464, 3071)}
# degrees per v1 unit: half the range over 100
K = {j: (hi - lo) / 200 * COUNT_DEG for j, (lo, hi) in V1_RANGE.items()}
LEAN = {'base_yaw': 'base_yaw', 'base_pitch': 'shoulder', 'elbow_pitch': 'elbow', 'wrist_pitch': 'head_pitch', 'wrist_roll': 'head_roll'}
_first = {l['joint']: l['angle_zero_rad'] for l in json.loads((OS / 'deploy/lamp-4ace/lean-first-software.json').read_text())['links']}
ZERO_DEG = {j: math.degrees(_first[LEAN[j]]) for j in LEAN}

def from_v1(pose):
    """v1's -100..100 numbers to URDF degrees: from the middle of each range."""
    return {j: v * K[j] for j, v in pose.items()}

def from_counts(pose):
    """v2's encoder counts to URDF degrees."""
    return {j: (c - 2048) * COUNT_DEG - ZERO_DEG[j] for j, c in pose.items()}

def v1_range(r):
    return {j: (lo * K[j], hi * K[j]) for j, (lo, hi) in r.items()}

# lamp-06c1's --stand PITCH,ROLL,YAW,SHOULDER,ELBOW (deploy/lamp-06c1/lamp.env)
V2_STAND = from_counts(dict(wrist_pitch=1772, wrist_roll=2057, base_yaw=2034, base_pitch=2657, elbow_pitch=2602))
# v2's REACH_CAP (counts): pitch up 180, down 25, roll 100, yaw 250, around the stand pose
V2_REACH = dict(up=180 * COUNT_DEG, down=25 * COUNT_DEG, roll=100 * COUNT_DEG, yaw=250 * COUNT_DEG)

if __name__ == '__main__':
    print('K', {j: round(k, 4) for j, k in K.items()}); print('zero', {j: round(z, 2) for j, z in ZERO_DEG.items()})
    print('v2 stand', {j: round(v, 1) for j, v in V2_STAND.items()})
