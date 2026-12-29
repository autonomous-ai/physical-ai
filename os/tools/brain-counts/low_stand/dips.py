"""How far each act of os/acts takes the arm below where the lamp stands, at size 1. Run in the repo's root, Python 3.12.

Written 29 Dec: from a stand of 30 % (shoulder 11, elbow 9 degrees) nod and confused pushed into the folded stop."""
import sys,json,glob,os,re,asyncio,importlib.util,pathlib
sys.path.insert(0,'sdk/python/src')
import pai_act.flow as F
D=360/4096; out={}
for f in glob.glob('os/acts/recordings/*.json'):
    o=json.load(open(f)); n=os.path.basename(f)[:-5]; fr=o['frames']
    out[n]=(min(q[3] for q in fr)*D,min(q[4] for q in fr)*D,'recorded')
got={}; O=F.Flow.__init__
def init(self,*a,**k): O(self,*a,**k); got.setdefault('f',[]).append(self)
F.Flow.__init__=init
class S(Exception): pass
def play(self,*a,**k): raise S
F.Flow.play=play
for p in sorted(pathlib.Path('os/acts/acts').glob('*.py')):
    t=p.read_text()
    m=re.search(r'robot\.play\("(\w+)"',t)
    if 'Flow' not in t: continue
    sp=importlib.util.spec_from_file_location(p.stem,p); mo=importlib.util.module_from_spec(sp); sp.loader.exec_module(mo); got.clear()
    try: asyncio.run(getattr(mo,p.stem)(None))
    except S: pass
    except Exception as e: print(p.stem,type(e).__name__,e)
    if got.get('f'):
        P=[q for x in got['f'] for q in x.poses]; out[p.stem]=(min(q['shoulder'] for q in P),min(q['elbow'] for q in P),'drawn')
json.dump(out,open('dips.json','w'))
for n,(s,e,h) in sorted(out.items(),key=lambda x:min(x[1][0]+11,x[1][1]+9)): print(f"{n:22}{h:9} shoulder {s:6.1f} elbow {e:6.1f} | from 11/9: {s+11:6.1f} {e+9:6.1f} {'BELOW' if min(s+11,e+9)<-3 else ''}")
