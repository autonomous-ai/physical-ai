import sys,math,numpy as np,mujoco
sys.path.insert(0,'PATH_TO/lampmj')
from scipy.spatial import cKDTree
import lamp_model as L
S='PATH_TO/'
m=mujoco.MjModel.from_xml_path(S+'lampmj/build/lamp.xml');d=mujoco.MjData(m)
q=[m.jnt_qposadr[mujoco.mj_name2id(m,mujoco.mjtObj.mjOBJ_JOINT,n)] for n in L.SERVO_JOINT]
rng=np.random.default_rng(1)
# surface points of each link, in its body's frame
pts={}
for g in range(m.ngeom):
    if m.geom_type[g]!=mujoco.mjtGeom.mjGEOM_MESH: continue
    k=m.geom_dataid[g];v=m.mesh_vert[m.mesh_vertadr[k]:m.mesh_vertadr[k]+m.mesh_vertnum[k]]
    f=m.mesh_face[m.mesh_faceadr[k]:m.mesh_faceadr[k]+m.mesh_facenum[k]]
    a,b,c=v[f[:,0]],v[f[:,1]],v[f[:,2]];ar=np.linalg.norm(np.cross(b-a,c-a),axis=1)/2;n=min(6000,max(60,int(ar.sum()/ (0.0025**2))))
    i=rng.choice(len(f),n,p=ar/ar.sum());u=rng.random((n,2));u[u.sum(1)>1]=1-u[u.sum(1)>1]
    p=np.r_[a[i]+(b-a)[i]*u[:,:1]+(c-a)[i]*u[:,1:],v[::max(1,len(v)//3000)]]
    R=np.zeros(9);mujoco.mju_quat2Mat(R,m.geom_quat[g]);p=p@R.reshape(3,3).T+m.geom_pos[g]
    pts.setdefault(m.geom_bodyid[g],[]).append(p)
pts={b:np.concatenate(p) for b,p in pts.items()}
name=lambda b:mujoco.mj_id2name(m,mujoco.mjtObj.mjOBJ_BODY,b)
order=[b for b in pts]
def world(counts,home):
    for i,a in enumerate(q): d.qpos[a]=math.radians(L.SIGN[i]*(counts[i]-home[i])*360/4096)
    mujoco.mj_kinematics(m,d)
    return {b:p@d.xmat[b].reshape(3,3).T+d.xpos[b] for b,p in pts.items()}
if __name__=='__main__':
    print({name(b):len(p) for b,p in pts.items()})
    F=[1938,2057,3758,2004,1566]
    for lab,home in(('sim home',L.HOME),('dbda fold',[2044,2048,2048,2047,2014]),('elbow+102',[2028,2048,2048,2085,1817]),('2048s',[2048,2048,2048,2048,2048])):
        W=world(F,home);print(lab,'fallen: lowest mm',{name(b):round(p[:,2].min()*1000) for b,p in W.items()},'head behind y',{name(b):[round(x*1000) for x in p.mean(0)] for b,p in W.items()}[name(order[-1])])
