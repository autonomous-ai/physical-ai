"""Summarise grid_urdf.json: counts per gap level and per link pair, worst poses. Usage: gridsum.py grid.json"""
import json, sys
from collections import Counter
g = json.load(open(sys.argv[1]))
hits = g["with_any_gap_below_2mm"]
print("configs", g["n"], "axes", g["axes_deg"])
for lv in (2.0, 1.0, 0.3):
    sel = [h for h in hits if any(c["min_mm"] < lv for c in h["contacts"])]
    pairs = Counter()
    for h in sel:
        for c in h["contacts"]:
            if c["min_mm"] < lv:
                pairs[f"{c['a']}[{','.join(c['parts_a'])}] x {c['b']}[{','.join(c['parts_b'])}]"] += 1
    print(f"\ngap<{lv} mm: {len(sel)} / {g['n']} poses")
    for k, v in pairs.most_common(8):
        print(f"   {v:6d}  {k}")
def sev(h):
    return sum(c["n"] for c in h["contacts"] if c["min_mm"] < 0.3)
worst = sorted([h for h in hits if sev(h)], key=sev, reverse=True)[:6]
print("\nworst overlaps (by sample points inside 2 mm on overlapping pairs):")
for h in worst:
    print("  q=", h["q_deg"], "; ".join(f"{c['a']}[{','.join(c['parts_a'])}]x{c['b']}[{','.join(c['parts_b'])}] n={c['n']} d={c['min_mm']:.2f}" for c in h["contacts"] if c["min_mm"] < 0.3))
