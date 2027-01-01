#!/usr/bin/env python3
"""One clip an hour to the relay's own reader, opening and reading timed apart (ten, 8267558524 on #13392). Ends by itself on 2 January, 6:00.
    RELAY_ENV=FILE TOOLS=FOLDER hourly.py CLIP.wav OUT.tsv [once]      at minute 47; not 1:10 to 5:30, 13:00 to 14:20, 21:10 to 22:25
The clip's first 2.0 s as fast as it goes, as the lamp sends the short piece, then `Finalize`; numbers alone."""
import sys,os,time,json,wave,datetime as D
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))+'/../mixed'); import read_calls as r
END=D.datetime(2027,1,2,6,0); OFF=(('01:10','05:30'),('13:00','14:20'),('21:10','22:25'))
def one(pcm):
    a=time.monotonic(); s=r.live(); b=time.monotonic(); s.send(pcm,2); s.send(b'{"type":"Finalize"}',1)
    while time.monotonic()-b<10:
        m=s.receive()
        if m is None: break
        x=json.loads(m)
        if x.get('type')=='Results' and x.get('from_finalize'): c=time.monotonic(); s.close(); return b-a,c-b
    s.close(); return b-a,None
with wave.open(sys.argv[1]) as w: pcm=w.readframes(32000)
while True:
    n=D.datetime.now(); t=n.replace(minute=47,second=0,microsecond=0); t+=D.timedelta(hours=t<=n)
    if 'once' not in sys.argv:
        if t>=END: break
        time.sleep((t-n).total_seconds())
        if any(a<=t.strftime('%H:%M')<b for a,b in OFF): continue
    try: o,q=one(pcm); row=f"{D.datetime.now():%d %H:%M:%S}\topened {o:.3f}\tread {'none' if q is None else format(q,'.3f')}"
    except Exception as e: row=f"{D.datetime.now():%d %H:%M:%S}\tfailed {type(e).__name__}"
    open(sys.argv[2],'a').write(row+'\n'); print(row,flush=True)
    if 'once' in sys.argv: break
