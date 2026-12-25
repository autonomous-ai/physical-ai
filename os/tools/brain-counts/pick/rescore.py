import json, os, sys; import pick16 as K
R = json.load(open(sys.argv[1]))
for r in R:
    if "failed" not in r: r["calls"] = [tuple(c) for c in r["calls"]]; r["later"] = [tuple(c) for c in r["later"]]; r["way"] = K.way(r["s"], r["n"], r)
json.dump(R, open(sys.argv[1], "w")); K.report(R)
