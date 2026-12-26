"""pause_floor.py (core-loop-m2, 27 Dec, 01:03, before any run; the PM, 8099635484, 2): "Hey Lamp, what's lying on the floor?" stood open on the lamp, "not finished" nineteen times in 14 s. RUNS (20) times each: the first look by the stream's model as built, then from a "middle", right or wrong, the second look: SIDES, ASKS."""
import collections, concurrent.futures as cf, os, statistics as st
import pause_second as p
L = ["Hey Lamp, what's lying on the floor?"]; N = int(os.environ.get("RUNS", "20")); Q2 = p.Q
with cf.ThreadPoolExecutor(2) as e:
    if os.environ.get("FIRST"):
        p.Q = open("../opening/pause_first.md").read().rstrip(); print("first look", collections.Counter(e.map(lambda _: p.ask("qwen", p.told(L[0], None)), range(N)))); p.Q = Q2
    for s in os.environ["SIDES"].split(","):
        R = list(e.map(p.play, [(s, "whole", L[0], None)] * N)); v = sorted(r["at"] for r in R)
        print("ROW", s, len(R), dict(collections.Counter(r["end"] for r in R)), "least", v[0], "middle", round(st.median(v), 2), "most", v[-1], "s, asks", max(r["asks"] for r in R))
