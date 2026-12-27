#!/usr/bin/env python3
"""How hard each act of a folder works the shoulder, and how near it comes to tipping:   acts_load.py [FOLDER ...]
`worst_moving` (`crates/body/src/cog.rs`, `crates/lean/src/moving.rs`) said again in Python, over the body study's masses: worked out, not
weighed. Each move is laid over a stand, as the body plays it. Two known numbers of `cog.rs`' own test are checked first."""
import glob, json, math, os, pathlib, sys

OS = pathlib.Path(__file__).resolve().parents[2]
G = 9.80665
RATED, STAND = 0.98, [1772, 2043, 2015, 2657, 2602]  # N m a servo may hold for long; lamp-4ace's pitch, roll, yaw, shoulder, elbow
def mm(a,b): return [[sum(a[i][k]*b[k][j] for k in range(3)) for j in range(3)] for i in range(3)]
def mv(a,v): return [sum(a[i][k]*v[k] for k in range(3)) for i in range(3)]
def X(a,b): return [a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]
def P(*v): return [sum(c) for c in zip(*v)]
def K(a,s): return [c*s for c in a]
def ax(u,t):
    c,s=math.cos(t),math.sin(t);x,y,z=u;C=1-c
    return [[c+x*x*C,x*y*C-z*s,x*z*C+y*s],[y*x*C+z*s,c+y*y*C,y*z*C-x*s],[z*x*C-y*s,z*y*C+x*s,c+z*z*C]]
IDX=dict(base_yaw=0,shoulder=1,elbow=2,head_roll=3,head_pitch=4)
class M:
    def __init__(s,p):
        g=json.load(open(p)); s.fp=g['footprint_m']; s.bm=g['base']['mass_kg']; s.bc=g['base']['com_m']; s.l=[]
        for l in g['links']:
            r,pi,y=l['rpy_rad']; assert 'inertia_kg_m2' not in l
            n=math.sqrt(sum(c*c for c in l['axis'])); u=[c/n for c in l['axis']]
            s.l.append((IDX[l['joint']],l['origin_m'],mm(mm(ax([0,0,1],y),ax([0,1,0],pi)),ax([1,0,0],r)),u,l['angle_zero_rad'],l['mass_kg'],l['com_m']))
    def check(s,q,v,a):
        R=[[1,0,0],[0,1,0],[0,0,1]]; o=[0]*3; oa=[0]*3; w=[0]*3; wf=[0]*3; mo=[]
        sw=lambda r: P(X(wf,r),X(w,X(w,r)))
        for i,org,fx,u,z,m,c in s.l:
            arm=mv(R,org); o=P(o,arm); oa=P(oa,sw(arm)); fr=mm(R,fx); axis=mv(fr,u); R=mm(fr,ax(u,q[i]-z))
            own=K(axis,v[i]); wf=P(wf,K(axis,a[i]),X(w,own)); w=P(w,own); ce=mv(R,c)
            mo.append((i,o,axis,P(o,ce),K(P(oa,sw(ce),[0,0,G]),m)))
        tq=[0]*5
        for k,(i,j,axis,_,_) in enumerate(mo):
            t=[0]*3
            for _,_,_,c,f in mo[k:]: t=P(t,X(P(c,K(j,-1)),f))
            tq[i]=sum(x*y for x,y in zip(t,axis))
        F=[0,0,G*s.bm]; T=X(K(s.bc,s.bm),[0,0,G])
        for _,_,_,c,f in mo: F=P(F,f); T=P(T,X(c,f))
        x,y=-T[1]/F[2],T[0]/F[2]; h=s.fp[0][0]
        cl=min(h-abs(x),h-abs(y)) if abs(x)<=h and abs(y)<=h else -math.hypot(max(abs(x)-h,0),max(abs(y)-h,0))
        return cl*1000,tq
    def com(s,q):
        R=[[1,0,0],[0,1,0],[0,0,1]]; o=[0]*3; t=K(s.bc,s.bm); tm=s.bm
        for i,org,fx,u,z,m,c in s.l:
            o=P(o,mv(R,org)); R=mm(mm(R,fx),ax(u,q[i]-z)); t=P(t,K(P(o,mv(R,c)),m)); tm+=m
        return math.hypot(t[0]/tm,t[1]/tm)*1000
rad=lambda c:[(x-2048)*2*math.pi/4096 for x in c]
byid=lambda p:[p[2],p[3],p[4],p[1],p[0]]
STUDY, V1 = M(OS / 'deploy/robots/lamp/lean-cad.json'), M(OS / 'deploy/lamp-4ace/lean-first-software.json')
def act(p,stand):
    d=json.load(open(p)); f=d['frames']; q=[rad(byid([a+b for a,b in zip(stand,x)])) for x in f]
    n=len(f)-1; st=[max(d['step_ms']*1000,math.ceil(max(abs(a-b) for a,b in zip(f[i],f[i+1]))/1000*1e6))/1e6 for i in range(n)]
    W=(1e9,0);L=0;H=0;E=0;off=0;ov=0
    for i in range(n+1):
        b=st[i-1] if i else st[0]; a=st[i] if i<n else st[n-1]
        fr,to=q[max(i-1,0)],q[min(i+1,n)]
        co=[(x-y)/b for x,y in zip(q[i],fr)]; go=[(x-y)/a for x,y in zip(to,q[i])]
        sp=[(x*a+y*b)/(a+b) for x,y in zip(co,go)]; ac=[2*(y-x)/(a+b) for x,y in zip(co,go)]
        m,t=STUDY.check(q[i],sp,ac); ms,ts=STUDY.check(q[i],[0]*5,[0]*5)
        W=min(W,(m,i)); L=max(L,abs(t[1])); H=max(H,abs(ts[1])); E=max(E,abs(ts[2])); off=max(off,V1.com(q[i]))
        ov += a if abs(t[1]) > RATED and i < n else 0
    return W[0],L,H,E,off,ov,sum(st)
if __name__ == '__main__':
    for counts, mm_off in (([2023, 2052, 2047, 2053, 1950], 17.851), ([2023, 2558, 2503, 2053, 1820], 1.553)):
        assert abs(V1.com(rad(counts)) - mm_off) < 0.03
    print(f"{'act':16s} inside its feet, mm | shoulder N m: held, moving | s over {RATED} | elbow held | off the axis, mm | s")
    for folder in sys.argv[1:] or [OS / 'acts/recordings']:
        for p in sorted(glob.glob(f'{folder}/*.json')):
            inside, moving, held, elbow, off, over, long = act(p, STAND)
            print(f"{os.path.basename(p)[:-5]:16s} {inside:6.1f} | {held:.2f} {moving:.2f} | {over:4.2f} | {elbow:.2f} | {off:4.1f} | {long:4.1f}")
