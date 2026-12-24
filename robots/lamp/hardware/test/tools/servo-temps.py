#!/usr/bin/env python3
"""servo-temps.py — the hottest of the five servos in C, read with torque off (servo-bench-loop.sh, while the arm cools). Reads only."""
import os, select, termios, time
fd = os.open(os.environ.get("SERVO_PORT", "/dev/ttyACM0"), os.O_RDWR | os.O_NOCTTY)
t = termios.tcgetattr(fd); t[0] = 0; t[1] = 0; t[2] = termios.CS8 | termios.CREAD | termios.CLOCAL; t[3] = 0
t[4] = t[5] = termios.B1000000; termios.tcsetattr(fd, termios.TCSANOW, t)


def temp(i):
    p = [0xFF, 0xFF, i, 4, 2, 63, 1]; p.append((~sum(p[2:])) & 0xFF)
    termios.tcflush(fd, termios.TCIOFLUSH); os.write(fd, bytes(p)); b = b""; end = time.time() + 0.1
    while len(b) < 7 and time.time() < end:
        if select.select([fd], [], [], 0.02)[0]:
            b += os.read(fd, 64)
    k = b.find(b"\xff\xff")
    f = b[k:k + 7] if k >= 0 else b""
    return f[5] if len(f) == 7 and f[2] == i and ((~sum(f[2:-1])) & 0xFF) == f[-1] and f[5] <= 100 else None


reads = [sorted(r for r in (temp(i) for _ in range(5)) if r is not None) for i in range(1, 6)]
print(max(r[len(r) // 2] for r in reads) if all(reads) else "")
