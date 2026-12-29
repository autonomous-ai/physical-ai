"""pause_len.py FOLDER…: every pause in the lamp's own answers (played level 0 for 60 ms or more, no test voice near), by length; in how many a line of nobody's began in it or up to 200 ms behind it; joints in it. No words."""
import json,gzip,glob,sys,base64,bisect
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from record import op, rd, rows
R=[];tot=0;out=[];voice=0
for d in sys.argv[1:]:
    first={};off=None
    for H,b in rd(d,'hearing_turn'):
        first.setdefault(b['line'],b.get('since_us') or H['at_us']);o=H['at_unix_ms']*1000-H['at_us'];off=o if off is None else min(o,off)
    C=[json.loads(l) for l in op(glob.glob(d+'/cases.jsonl*')[0])];run=json.load(open(d+'/run.json')).get('offset_ms',0)*1000
    play=[(s['from']*1000-off-k-200000,s['to']*1000-off-k+1500000) for c in C for s in c['said'] for k in(0,run)]
    J=sorted((H['at_us'],b['position']) for H,b in rd(d,'body_joint_states') if b.get('position'));JT=[x[0] for x in J]
    A={}
    for H,b in rd(d,'speaker_played'): A.setdefault(b['of'],[]).append((b.get('start_us') or H['at_us'],b['level'],b.get('end_us') or 0))
    st=sorted(first.values())
    near=lambda t:any(a<=t<=z for a,z in play)
    for p in A.values():
        p.sort()
        if max(x[1] for x in p)<=.02: continue
        loud=[i for i,x in enumerate(p) if x[1]>.02]
        p0,p1=p[loud[0]][0],p[loud[-1]][0]
        used=set()
        for i,j in zip(loud,loud[1:]):
            a=p[i][2] or p[i][0]+20000;z=p[j][0]
            if z-a<60000 or near(a) or near(z): continue
            h=[s for s in st if a-20000<=s<=z+200000];used|=set(h)
            q=J[max(0,bisect.bisect_left(JT,a)-1):bisect.bisect_right(JT,z+100000)]
            mv=max((max(x[1][n] for x in q)-min(x[1][n] for x in q) for n in range(5)),default=0) if q else None
            R.append(((z-a)/1000,bool(h),mv,[round((s-a)/1000) for s in h]))
        al=[s for s in st if p0<=s<=p1 and not near(s)];tot+=len(al);out+=[s for s in al if s not in used]
        voice+=(p1-p0)/6e7
print('lines of nobody\'s over its voice',tot,'| in a pause or up to 200 ms behind one',tot-len(out),'| elsewhere',len(out),'| minutes of talk',round(voice,1))
for lo,hi in((60,150),(150,300),(300,500),(500,1000),(1000,9e9)):
    r=[x for x in R if lo<=x[0]<hi];print('pause %d to %s ms: %d pauses, a line in %d'%(lo,hi if hi<9e8 else '…',len(r),sum(x[1] for x in r)),'| begins ms after the pause began',sorted(y for x in r for y in x[3]))
for h in(True,False):
    m=[x[2] for x in R if x[1]==h and x[2] is not None];print('joints moved over 0.03 rad in the pause,','with a line' if h else 'without',sum(v>.03 for v in m),'of',len(m))
