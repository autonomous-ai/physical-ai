"""Real pai-memory with the invented store. mem.py BINARY queries.json out.json: queries is [{id,query,mode}], mode today|recall."""
import json,socket,subprocess,sys,time,os,shutil
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from cases import KEPT,NOISE
B,qf,of=sys.argv[1:4]; d='/tmp/rcm%d'%os.getpid(); os.makedirs(d+'/m',mode=0o700)
p=subprocess.Popen([B,'--dir',d+'/m','--socket',d+'/s','--utc-offset-minutes','420','--memory-days'],stderr=open(d+'/err','w'))
for _ in range(200):
    if os.path.exists(d+'/s'): break
    time.sleep(.05)
c=socket.socket(socket.AF_UNIX); c.connect(d+'/s'); f=c.makefile('rwb')
def ask(o):
    f.write(json.dumps(o).encode()+b'\n'); f.flush(); return json.loads(f.readline())
now=int(time.time()*1000); day=86400000
rows=[(now-k*day,h,s) for k,h,s in KEPT]+[(now-(1+i%19)*day-3600000*(1+i%5),h,s) for i,(h,s) in enumerate(NOISE*2)]
for t,h,s in sorted(rows): assert ask({'op':'append','at_unix_ms':t,'heard':h,'said':s}).get('ok')
out=[];ms=[]
for q in json.load(open(qf)):
    t=time.time(); r=ask({'op':'recall','query':q['query'],'limit':6,'max_bytes':1500,'recall_v2':True,'stem':True,'told_first':q['mode']=='today'}); ms.append((time.time()-t)*1000)
    assert r.get('ok',True) and 'entries' in r,(q,r); out.append({**q,'reply':r})
json.dump(out,open(of,'w')); print(len(out),'asks, slowest',round(max(ms),1),'ms')
p.terminate(); p.wait(); shutil.rmtree(d)
