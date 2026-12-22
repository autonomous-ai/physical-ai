# torqueoff.py ID — torque off on servos 1-5 and read back (run on lamp-ID as root, lamp-body stopped;
# the arm is folded first, as always). Exit 0 torque off on all five, 1 another lamp, 5 torque not read off.
import os, select, socket, sys, termios, time
ID = sys.argv[1] if len(sys.argv) > 1 else ""
if socket.gethostname() != f"lamp-{ID}":
    sys.exit(f"this is {socket.gethostname()}, not lamp-{ID}")
fd=os.open("/dev/ttyACM0",os.O_RDWR|os.O_NOCTTY); t=termios.tcgetattr(fd); t[0]=0;t[1]=0;t[2]=termios.CS8|termios.CREAD|termios.CLOCAL;t[3]=0;t[4]=t[5]=termios.B1000000; termios.tcsetattr(fd,termios.TCSANOW,t)
def xfer(i, inst, params, n):
    p=[0xFF,0xFF,i,len(params)+2,inst]+params; p.append((~sum(p[2:]))&0xFF)
    termios.tcflush(fd,termios.TCIOFLUSH); os.write(fd,bytes(p)); b=b""; e=time.time()+0.1
    while len(b)<6+n and time.time()<e:
        if select.select([fd],[],[],0.02)[0]: b+=os.read(fd,64)
    k=b.find(b"\xff\xff")
    return None if k<0 or len(b)<k+6+n else b[k+5:k+5+n]
def read(i, a, n):
    d=xfer(i,2,[a,n],n)
    return None if d is None else (d[0]|(d[1]<<8) if n==2 else d[0])
if [read(i,40,1) for i in range(1,6)] == [0]*5:
    print("torqueoff: torque off already on all five"); sys.exit(0)
for _ in range(3):
    for i in range(1,6): xfer(i,3,[40,0],0)
    left=[i for i in range(1,6) if read(i,40,1) != 0]
    if not left:
        print("torqueoff: torque off on all five"); sys.exit(0)
print(f"torqueoff: torque not read off on servos {left}"); sys.exit(5)
