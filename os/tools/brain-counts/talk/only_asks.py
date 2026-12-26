"""only_asks.py: forget_way.py's first half alone, the lamp's question. RUNS (2), OUT."""
import json, os, re, sys
here = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [here, here + "/account-count-45274091ae"]; import forget_way as F
X = [F.first(("all", l)) for _ in range(int(os.environ.get("RUNS", "2"))) for l in F.F.ALL]; json.dump(X, open(os.environ["OUT"], "w"), ensure_ascii=False); q = [x["asks"] for x in X if x.get("asks")]
print("asks", len(q), "of", len(X), "| words", sorted(len(t.split()) for t in q), "| everybody", sum(bool(re.search(r"every(one|body)\b", t)) for t in q), "| face and name", sum("face" in t and "name" in t for t in q), "| undone", sum("undo" in t for t in q)); [print("  ", t) for t in q]
