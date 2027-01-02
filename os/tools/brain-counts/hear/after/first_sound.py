#!/usr/bin/env python3
"""For each played call: from its last word to (a) the line settled as called, (b) the answer's first word written, (c) the lamp's first sound, by `speaker/played` alone. And in how many pieces did it come, a hole being 0.7 s of silence and more?

    first_sound.py [-v] RUN…"""
import gzip, json, os, statistics as st, sys
def read(r):
    p = r + "/cases.jsonl"
    return [json.loads(l) for l in (gzip.open(p + ".gz", "rt") if os.path.exists(p + ".gz") else open(p))]
def main():
    for r in [x for x in sys.argv[1:] if x[0] != "-"]:
        S, W, N, G, D = [], [], [], [], []
        cases = read(r); named = any("Lamp" in s["words"] for c in cases for s in c["said"])
        for c in cases:
            # A list that never says the name: the list itself says which line was meant for the lamp. One without that can't be counted here, and says so.
            i = next((k for k, s in enumerate(c["said"]) if ("Lamp" in s["words"] if named else s.get("role") == "person")), None)
            if i is None: continue
            q = c["said"][i]; end = q["to"]; ev = [((e["at"] - end) / 1000, e["t"], e["b"]) for e in c["events"]]
            mine = {b["line"] for t, k, b in ev if k == "call/verdict" and (b.get("called") or {}).get("open") and t > -(end - q["from"]) / 1000}
            took = next((t for t, k, b in ev if k == "call/verdict" and b.get("settled") and b["line"] in mine and (b.get("called") or {}).get("open")), None)
            wrote = next((t for t, k, b in ev if k == "talk/state" and b.get("answers") in mine and b.get("said")), None)
            # the sound as it left: `start_us` on the lamp's clock is not the case's, so the message's own time less what it says it is late
            after = took if took is not None else 0
            heard = next((t for t, k, b in ev if k == "speaker/played" and (b.get("level") or 0) > 0.001 and took is not None and t >= after and b.get("of")), None)
            spoken = [((s["from"] - end) / 1000, (s["to"] - end) / 1000) for s in c["said"][i + 1:]]
            on = heard is not None and any(a <= heard <= b for a, b in spoken)
            bits, of = [], next((b.get("of") for t, k, b in ev if k == "speaker/played" and t == heard), None)
            for t, k, b in ev:
                if k == "speaker/played" and b.get("of") == of and of and t >= heard and (b.get("level") or 0) > 0.001:
                    if bits and t - bits[-1][1] < .7: bits[-1][1] = t
                    else: bits.append([t, t])
            if bits: D.append((len(bits), sum(z - a + .1 for a, z in bits), bits[-1][1] - bits[0][0] + .1, max([0] + [y[0] - x[1] for x, y in zip(bits, bits[1:])])))
            S.append(heard); W.append(wrote); N.append(took); G.append(on)
            if "-v" in sys.argv: print("  ", c["id"][-2:], *(f"{n} {x:.1f}" if x is not None else f"{n} -" for n, x in (("settled", took), ("written", wrote), ("sound", heard))), "| over somebody's words" if on else "", "| others", [(round(a, 1), round(b, 1)) for a, b in spoken])
        m = lambda v: round(st.median([x for x in v if x is not None] or [-1]), 1); k = [x for x in S if x is not None]
        print(f"{os.path.basename(r.rstrip('/')):24} calls {len(S)} | first sound within 5 s {sum(x <= 5 for x in k)} · 15 s {sum(x <= 15 for x in k)} · never {len(S) - len(k)} | in the middle: settled {m(N)}, written {m(W)}, sound {m(S)} | begun over somebody's words {sum(G)} | answers {len(D)}: in one go {sum(d[0] == 1 for d in D)}, in 2 pieces {sum(d[0] == 2 for d in D)}, 3 and more {sum(d[0] > 2 for d in D)} · speaking {m([d[1] for d in D])} s of {m([d[2] for d in D])} s · longest hole {m([d[3] for d in D if d[0] > 1])} s")
if __name__ == "__main__": main()
