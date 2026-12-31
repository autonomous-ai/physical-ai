"""The same cut on calls with nobody beside them: does the reader write "Lamp" there? 16 of the hundred calls, through the same echo."""
import json,sys,numpy as np,concurrent.futures as cf,os
sys.path.insert(0,os.environ['MIXED']); import calls_mixed as c, read_calls as rc
S=os.environ['MIXED']+'/set/'; P=json.load(open(S+'places.json'))[::6][:16]; h=np.ones(1) if 'dry' in sys.argv else np.load(os.environ['MIXED']+'/room.npy')
def one(p):
    y=np.convolve(c.pcm(f"{S}c{p['n']}.wav"),h); y=np.clip(y*10**((c.LEVEL-c.level(y))/20),-32768,32767); z=np.zeros(int(1.15*c.RATE)); s=np.concatenate([z,y])[:int((1.15+p['ends']+(2. if 'long' in sys.argv else .15))*c.RATE)].astype('<i2').tobytes()
    try: return p['n'],rc.ask(lambda:rc.live(),s,1. if 'pace' in sys.argv else 1e-4)[1],round(len(s)/32000,2)
    except Exception as e: return p['n'],'BAD '+type(e).__name__,0
with cf.ThreadPoolExecutor(2) as e: R=list(e.map(one,P))
print(list(P[0]),sum(rc.name(t) for _,t,_ in R),'of',len(R)); [print(*r) for r in R]
