#!/usr/bin/env python3
"""How long one request takes over a kept connection after it stood idle (#12964, 26 Dec), with this computer's own
kernel, a made-up body and an answer of one byte. No model, no key, nothing leaves this computer.

    sudo tc qdisc add dev lo root netem delay 50ms ; sudo ip link set lo mtu 1500
    python3 idle.py --port 9123 [--plays 5]

Prints, for each size and idle time, the middle time from the ask to the answer in ms."""
import argparse, socket, statistics, threading, time

def serve(port, ready):
    s = socket.create_server(("127.0.0.1", port)); ready.set()
    while True:
        c, _ = s.accept(); threading.Thread(target=answer, args=(c,), daemon=True).start()

def answer(c):
    c.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1); f = c.makefile("rb")
    while head := f.readline():
        f.read(int(head)); c.sendall(b"x")

def ask(c, size):
    t = time.monotonic(); c.sendall(b"%d\n" % size + b"a" * size)
    if c.recv(1) != b"x": raise SystemExit("no answer")
    return (time.monotonic() - t) * 1000

if __name__ == "__main__":
    a = argparse.ArgumentParser(); a.add_argument("--port", type=int, default=9123); a.add_argument("--plays", type=int, default=5); a = a.parse_args()
    ready = threading.Event(); threading.Thread(target=serve, args=(a.port, ready), daemon=True).start(); ready.wait()
    print("body KB\tidle s\tmiddle ms\tall")
    for size in (2_000, 41_550, 80_000):
        for idle in (0, 5):
            c = socket.create_connection(("127.0.0.1", a.port)); c.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
            for _ in range(4): ask(c, 80_000)  # a connection that has been used
            took = []
            for _ in range(a.plays): time.sleep(idle); took.append(ask(c, size))
            print(size // 1000, idle, round(statistics.median(took)), [round(t) for t in took], sep="\t", flush=True); c.close()
