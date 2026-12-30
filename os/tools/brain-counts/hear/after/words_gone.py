#!/usr/bin/env python3
"""Lines that had words in their pieces and none at their last: which of their finished messages lost them? Numbers alone.

    words_gone.py OURS.json LINE VERDICT"""
import collections, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from who_was_it_for import rows
OURS = json.load(open(sys.argv[1])); F, V = collections.defaultdict(list), collections.defaultdict(list)
for h, b in rows(sys.argv[2]): F[b["line"]].append((h["at_us"] / 1e6, b))
for h, b in rows(sys.argv[3]):
    if b.get("line"): V[b["line"]].append((h["at_us"] / 1e6, bool((b.get("called") or {}).get("open")), b.get("settled"), b.get("said_to")))
w = lambda b: len((b.get("words") or "").split())
P, G, T, E, n = (collections.Counter() for _ in range(5)); early = []
for l, m in F.items():
    f = [x for x in m if x[1].get("final")]
    if not f: continue
    if any(x[1].get("again") for x in f): T["read again"] += 1; T["words before it, none after" if w(f[0][1]) and not w(f[-1][1]) else "none before, words after" if not w(f[0][1]) and w(f[-1][1]) else "words both times" if w(f[0][1]) else "none both times"] += 1
    if w(f[-1][1]) or not any(w(x[1]) for x in m if not x[1].get("final")): continue
    n[OURS.get(l, "nobody")] += 1
    P[" → ".join(("words" if w(x[1]) else "none") + (f" ({x[1]['again']})" if x[1].get("again") else "") + (" unknown" if x[1].get("words_unknown") else "") for x in f)] += 1
    s = [x for x in V[l] if x[2]]; E[("was called open" if any(x[1] for x in V[l]) else "never open", "last: open" if s and s[-1][1] else f"last: {s[-1][3]}" if s else "never settled")] += 1
print("words in the pieces, none at last:", sum(n.values()), "· whose:", dict(n)); print("all lines read again:", dict(T))
for k, c in P.most_common(9): print(f"  {c:3}  {k}")
for k, c in E.most_common(9): print(f"  {c:3}  verdict {k}")
O = collections.Counter(); long_ = collections.Counter()
for l, m in F.items():
    f = [b for _, b in m if b.get("final")]
    if not any(b.get("again") for b in f) or not w(f[0]): continue
    k = "erased" if not w(f[-1]) else "kept"; O[("ours" if OURS.get(l, "nobody") not in ("nobody", "beside") else "not ours", k)] += 1
    if w(f[0]) >= 5: long_[("ours" if OURS.get(l, "nobody") not in ("nobody", "beside") else "not ours", k)] += 1
print("read again, had words before:", dict(O)); print("  of five words and more:", dict(long_))
# Since 0.577 a line that its second reading emptied keeps the first reader's words in `first_words`. The other door, words in the better reader's own pieces alone, isn't mended by it: apart.
M = collections.Counter()
for l, m in F.items():
    f = [b for _, b in m if b.get("final")]
    if not f or w(f[-1]) or OURS.get(l, "nobody") not in ("nobody", "beside"): continue
    if any(b.get("again") == "none" for b in f) and w(f[0]): M["emptied by the second reading, " + ("first_words kept" if any((b.get("first_words") or "").strip() for b in f) else "**nothing kept**")] += 1
    elif any(w(b) for _, b in m if not b.get("final")): M["words in its pieces alone, told without a word as before"] += 1
print("0.577:", dict(M))
