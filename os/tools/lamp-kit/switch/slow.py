# slow.py BYTES_A_SECOND : passes stdin on no faster than that
import sys,time
r=int(sys.argv[1]); t=time.time(); n=0
while True:
    b=sys.stdin.buffer.read(65536)
    if not b: break
    sys.stdout.buffer.write(b); n+=len(b); w=n/r-(time.time()-t)
    if w>0: sys.stdout.buffer.flush(); time.sleep(w)
