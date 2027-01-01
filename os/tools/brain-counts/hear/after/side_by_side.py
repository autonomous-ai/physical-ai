#!/usr/bin/env python3
"""side_by_side.py OUT HH:MM: every 10 s until then, how long opening a connection (and its TLS) takes from this Mac to our relay and to a public server. Nothing is sent, no key; the address is read from RELAY_ENV and never printed."""
import sys,os,time,socket,ssl,threading,datetime as D,re
u=next(re.split('=',l.strip(),maxsplit=1)[1].strip('"\' ') for l in open(os.environ['RELAY_ENV']) if 'LAMP_SENSOR_RELAY_BASE' in l)
host=re.sub(r'^\w+://','',u).split('/')[0].split(':')[0]; T={'relay':host,'public':'1.1.1.1'}
end=D.datetime.combine(D.date.today(),D.time(*map(int,sys.argv[2].split(':')))); ctx=ssl.create_default_context()
def one(n,h,o):
    t=time.time()
    try:
        s=socket.create_connection((h,443),timeout=10); a=time.time()-t; w=ctx.wrap_socket(s,server_hostname=h); o[n]=(a,time.time()-t); w.close()
    except Exception as e: o[n]=(None,time.time()-t,type(e).__name__)
while D.datetime.now()<end:
    b=time.time(); o={}; th=[threading.Thread(target=one,args=(n,h,o)) for n,h in T.items()]; [x.start() for x in th]; [x.join(25) for x in th]
    f=lambda n: '-' if n not in o else (f'{o[n][0]:.3f}\t{o[n][1]:.3f}' if o[n][0] is not None else f'failed\t{o[n][1]:.1f} {o[n][2]}')
    open(sys.argv[1],'a').write(D.datetime.fromtimestamp(b).strftime('%d %H:%M:%S')+f"\t{f('relay')}\t{f('public')}\n"); time.sleep(max(0,10-(time.time()-b)))
