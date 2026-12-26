import sys,json,math,numpy as np,mujoco
sys.path.insert(0,'PATH_TO')
import shape as SH, lamp_model as L
from scipy.spatial.transform import Rotation as Ro
from scipy.spatial import ConvexHull
J=json.load(open('REPO/os/deploy/robots/lamp/lean-cad.json'))
NM=['base_yaw','shoulder','elbow','head_pitch','head_roll'];ID=[0,1,2,4,3]  # servo index of each link
rad=lambda c:(c-2048)*2*math.pi/4096
def fk(counts):
    R=np.eye(3);p=np.zeros(3);out={}
    for l,i in zip(J['links'],ID):
        p=p+R@np.array(l['origin_m']);R=R@Ro.from_euler('xyz',l['rpy_rad']).as_matrix()@Ro.from_rotvec(np.array(l['axis'])*(rad(counts[i])-l['angle_zero_rad'])).as_matrix()
        out[l['joint']]=(p.copy(),R.copy())
    return out
# the head's real shape, carried into the study's head frame: both models at the same pose, turned about z to fit
P0=[2044,2048,2579,2047,2014]
def hull(home):
    W=SH.world(P0,home);b={SH.name(k):v for k,v in W.items()};F=fk(P0);hp,hR=F['head_roll']
    c=hp+hR@np.array(J['links'][4]['com_m']);m=b['head'].mean(0);a=math.atan2(c[1],c[0])-math.atan2(m[1],m[0]);Rz=Ro.from_euler('z',a).as_matrix()
    q=b['head']@Rz.T;err=np.linalg.norm(q.mean(0)-c);v=(q-hp)@hR
    return v[ConvexHull(v).vertices],err
def model(less=0.,arm=1.,drop=.06,home=None):
    v,err=hull(home or SH.L.HOME if home is None else home);X=[f'<mujoco><option timestep="0.002" integrator="implicitfast"/><asset><mesh name="h" vertex="{" ".join("%.5f"%x for x in v[::max(1,len(v)//300)].ravel())}"/></asset><worldbody>',
     '<geom name="table" type="plane" size="2 2 .1" contype="1" conaffinity="1" friction="0.6"/>',
     f'<geom name="low" type="plane" size="2 2 .1" pos="0 0 {-drop}" contype="2" conaffinity="2" friction="0.5"/>',
     '<body name="base"><freejoint/>',f'<inertial pos="{J["base"]["com_m"][0]} {J["base"]["com_m"][1]} {J["base"]["com_m"][2]}" mass="{J["base"]["mass_kg"]-less}" diaginertia="0.008 0.008 0.012"/>']
    for x,y in J['footprint_m']: X.append(f'<geom type="sphere" size="0.004" pos="{x} {y} 0.004" contype="1" conaffinity="1"/>')
    for l,i in zip(J['links'],ID):
        q=Ro.from_euler('xyz',l['rpy_rad']).as_quat();ms=l['mass_kg']*(arm if l['joint']!='base_yaw' else 1)
        rng='range="%.5f 6" limited="true"'%(rad(2057)-l['angle_zero_rad']) if l['joint']=='shoulder' else ''
        X.append(f'<body name="{l["joint"]}" pos="{" ".join(map(str,l["origin_m"]))}" quat="{q[3]} {q[0]} {q[1]} {q[2]}"><inertial pos="{" ".join(map(str,l["com_m"]))}" mass="{ms}" diaginertia="{ms*1e-3} {ms*1e-3} {ms*1e-3}"/><joint name="{l["joint"]}" axis="{" ".join(map(str,l["axis"]))}" {rng} damping="0.1" armature="0.01" frictionloss="0.2"/>')
    X.append('<geom name="head" type="mesh" mesh="h" contype="2" conaffinity="2" mass="0"/>'+'</body>'*6+'</worldbody><actuator>')
    for l in J['links']: X.append(f'<position joint="{l["joint"]}" kp="60" kv="3" forcerange="-1.16 1.16"/>')
    X.append('</actuator></mujoco>');return mujoco.MjModel.from_xml_string(''.join(X)),err
sm=lambda s:s*s*(3-2*s) if s<1 else 1.
def run(less=0.,arm=1.,F=(1938,2057,3758,2004,1566),drop=.06,frames=None,halt=None):
    m,err=model(less,arm,drop);d=mujoco.MjData(m);z=[l['angle_zero_rad'] for l in J['links']]
    qa=[m.jnt_qposadr[mujoco.mj_name2id(m,1*mujoco.mjtObj.mjOBJ_JOINT,n)] for n in NM]
    def goals(c): return [rad(c[i])-zz for i,zz in zip(ID,z)]
    F=list(F);A=F[:];A[2]=2579;B=A[:];B[3]=2047;B[4]=2014;C=B[:];C[0]=2044;D=C[:];D[1]=2057;D[2]=2048
    legs=[(F,F,2)]+[(a,b,max(.5,1.5*max(abs(x-y) for x,y in zip(a,b))/100)) for a,b in((F,A),(A,B),(B,C),(C,D))]+[(D,D,1)]
    if halt:
        H=F[:];H[2]=halt;w=1.5*(F[2]-2579)/100;sh=(F[2]-halt)/(F[2]-2579);lo,hi=0.,1.
        for _ in range(30):
            mi=(lo+hi)/2
            if sm(mi)<sh: lo=mi
            else: hi=mi
        legs=[(F,F,2),('cut',(F,A,w),lo*w),(H,F,1.5*(F[2]-halt)/100),(F,F,1)]
    for a,g in zip(qa,goals(F)): d.qpos[a]=g
    mujoco.mj_forward(m,d);tilt=0;when=None;press=1e9;elb=0;el=mujoco.mj_name2id(m,mujoco.mjtObj.mjOBJ_ACTUATOR,'') ;t0=0;low=mujoco.mj_name2id(m,mujoco.mjtObj.mjOBJ_GEOM,'head')
    base=mujoco.mj_name2id(m,mujoco.mjtObj.mjOBJ_BODY,'base');off=None
    for n,(a,b,sec) in enumerate(legs):
        for k in range(int(sec/.002)):
            c=[x+(y-x)*sm(k*.002/sec) for x,y in zip(a,b)] if a!='cut' else [x+(y-x)*sm(k*.002/b[2]) for x,y in zip(b[0],b[1])];d.ctrl[:]=goals(c);mujoco.mj_step(m,d)
            if n>=1:
                up=d.xmat[base].reshape(3,3)[2,2];an=math.degrees(math.acos(min(1,up)))
                if an>tilt: tilt=an;when=(n,round(c[2]))
                elb=max(elb,abs(d.actuator_force[2]))
                if off is None and not any(low in(d.contact[i].geom1,d.contact[i].geom2) for i in range(d.ncon)): off=round(c[2])
            if frames is not None and len(frames[0])*(1/15)<=d.time: frames[1](d,m);frames[0].append(1)
    end=[round((d.qpos[a]+zz)*4096/2/math.pi+2048) for a,zz in zip(qa,z)]
    return dict(base_less=less,arm=arm,head_fit_mm=round(err*1000),tilt=round(tilt,1),at=when,head_off_at=off,elbow_nm=round(elb,2),elbow_end=end[2],base_moved_mm=round(1000*np.linalg.norm(d.qpos[:2])))
if __name__=='__main__':
    for less,arm in((0,1),(0,1.2),(.5,1),(1,1),(1.24,1),(1.4,1),(1.74,1)): print(run(less,arm),flush=True)
