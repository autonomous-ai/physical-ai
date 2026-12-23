"""Forward kinematics of the lamp from robots/lamp/urdf/lamp.urdf (joint frames only)."""
import math, xml.etree.ElementTree as ET, sys

def mat_mul(a, b):
    return [[sum(a[i][k]*b[k][j] for k in range(4)) for j in range(4)] for i in range(4)]

def rpy(r, p, y):
    cr, sr, cp, sp, cy, sy = math.cos(r), math.sin(r), math.cos(p), math.sin(p), math.cos(y), math.sin(y)
    return [[cy*cp, cy*sp*sr - sy*cr, cy*sp*cr + sy*sr],
            [sy*cp, sy*sp*sr + cy*cr, sy*sp*cr - cy*sr],
            [-sp, cp*sr, cp*cr]]

def axis_angle(ax, t):
    x, y, z = ax; n = math.sqrt(x*x+y*y+z*z); x, y, z = x/n, y/n, z/n
    c, s, C = math.cos(t), math.sin(t), 1-math.cos(t)
    return [[c+x*x*C, x*y*C-z*s, x*z*C+y*s], [y*x*C+z*s, c+y*y*C, y*z*C-x*s], [z*x*C-y*s, z*y*C+x*s, c+z*z*C]]

def h(R, t=(0, 0, 0)):
    return [R[0]+[t[0]], R[1]+[t[1]], R[2]+[t[2]], [0, 0, 0, 1]]

def load(path):
    root = ET.parse(path).getroot()
    joints = []
    for j in root.findall('joint'):
        o = j.find('origin'); a = j.find('axis'); lim = j.find('limit')
        joints.append(dict(name=j.get('name'),
                           xyz=[float(v) for v in o.get('xyz').split()],
                           rpy=[float(v) for v in o.get('rpy').split()],
                           axis=[float(v) for v in a.get('xyz').split()],
                           child=j.find('child').get('link')))
    return joints

import pathlib
JOINTS = load(pathlib.Path(__file__).resolve().parents[3] / 'robots/lamp/urdf/lamp.urdf')
ORDER = ['base_yaw', 'base_pitch', 'elbow_pitch', 'wrist_pitch', 'wrist_roll']

def frames(deg):
    """deg: dict joint -> degrees. Returns {link: 4x4} in the base frame."""
    T = h([[1, 0, 0], [0, 1, 0], [0, 0, 1]])
    out = {'base': T}
    for j in JOINTS:
        T = mat_mul(T, h(rpy(*j['rpy']), j['xyz']))
        T = mat_mul(T, h(axis_angle(j['axis'], math.radians(deg.get(j['name'], 0.0)))))
        out[j['child']] = T
    return out

def direction(T, local):
    return [sum(T[i][k]*local[k] for k in range(3)) for i in range(3)]

def pos(T):
    return [T[0][3], T[1][3], T[2][3]]
