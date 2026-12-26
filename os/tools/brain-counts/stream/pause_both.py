"""pause_both.py (core-loop-m2, 27 Dec, 01:33, before any run). The first look with a room before the line (pause_before.py's list): 40 whole lines (its ten, and the thirty of pause_fresh.py) and 58 that aren't. SIDE:question pairs in ARMS. The lines that go on from the lamp's last words have those last."""
import collections, concurrent.futures as cf, json, os, time
import pause_second as p, pause_before as b
src = open("pause_fresh.py").read(); ns = {}; exec("L = " + src.split("p.LINES = ", 1)[1].split("\nimport concurrent", 1)[0], ns)
WHOLE = [(l, None) for l in b.W] + ns["L"]["whole"]; OPEN = ns["L"]["open"] + [x for k in ("lost", "think", "long") for x in p.LINES[k]]
def told(line, own):
    text = b.told(line, os.environ.get("ROOM", "list"))
    return text if not own else text.replace("\nJust now,", f'\n- 9 s ago, voice A said: "Hey Lamp. Tell me."\n- 4 s ago, you said: "{own}"\nJust now,')
ARMS = [a.split(":") for a in os.environ["ARMS"].split()]
Q = {f: open("../opening/" + f + ".md").read().rstrip() for _, f in ARMS}
def one(j):
    side, f, kind, (line, own) = j; url, model, more = p.WAY[side]; t0 = time.monotonic(); w = p.ask(side, told(line, own), Q[f]) ; return side, f, kind, line, w, time.monotonic() - t0
if __name__ == "__main__":
    J = [(s, f, k, x) for _ in range(int(os.environ.get("RUNS", "1"))) for k, xs in (("whole", WHOLE), ("open", OPEN)) for x in xs for s, f in ARMS]
    with cf.ThreadPoolExecutor(2) as e: R = list(e.map(one, J))
    json.dump(R, open(os.environ["OUT"], "w"))
    for s, f in ARMS:
        for k in ("whole", "open"):
            x = [r for r in R if r[:3] == (s, f, k)]; t = sorted(r[5] for r in x); bad = [r[3] for r in x if (r[4] == "done") != (k == "whole")]
            print("ROW", s, f, k, len(x), "wrong", len(bad), "| took middle %.2f, nine in ten %.2f |" % (t[len(t) // 2], t[len(t) * 9 // 10]), bad)
