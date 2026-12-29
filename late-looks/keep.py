"""Of every play under a folder: how each look became an aim. Keeps the rows round a late look, times and numbers only."""
import base64, json, glob, os, sys, shutil
out = open(sys.argv[2], "a")
for d in glob.glob(sys.argv[1] + "/rs-*"):
    rec = d + "/rec.jsonl"
    if not os.path.exists(rec) or not os.path.exists(d + "/check.log"): continue
    log = open(d + "/check.log").read()
    red = [l for l in log.splitlines() if "aim-each-look" in l and not l.startswith("PASS")]
    last = log.strip().splitlines()[-1] if log.strip() else ""
    rows = []
    for l in open(rec):
        if not any(x in l for x in ("humans/faces/tracked", "world/state", "body/gaze_command")): continue
        try: r = json.loads(l)
        except ValueError: continue
        t = r.get("topic") or (r.get("header") or {}).get("topic")
        h = r.get("header") or r
        if t not in ("humans/faces/tracked", "world/state", "body/gaze_command"): continue
        try: p = json.loads(base64.b64decode(r["payload_b64"]))
        except (KeyError, ValueError): continue
        row = {"t": t, "n": r.get("n"), "seq": h.get("seq"), "at": h.get("at_us"), "recv": r.get("recv_us") or h.get("recv_us"), "src": h.get("source")}
        if t == "world/state":
            row["look"] = (((p.get("signals") or {}).get("faces")) or {}).get("at_us")
        rows.append(row)
    keep = rows
    if not red: keep = []
    out.write(json.dumps({"dir": os.path.basename(d), "last": last, "said": red, "looks": sum(r["t"] == "humans/faces/tracked" for r in rows),
                          "sample": rows[200:206] if not red else [], "rows": keep, "keys": None}) + "\n")
    out.flush()
    shutil.rmtree(d)
