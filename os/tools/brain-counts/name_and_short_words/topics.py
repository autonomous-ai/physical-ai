"""topics.py LISTFOLDER OUT : the list folder's own bus record as one file for each topic, the way ears.py, tonight.py and tv_hour.py read a session."""
import base64, gzip, json, os, sys
WANT = {"name/heard", "hearing/named", "gate/senses", "voice/saying", "hearing/line"}; F = {}; n = 0
os.makedirs(sys.argv[2], exist_ok=True)
for l in gzip.open(sys.argv[1] + "/bus.jsonl.gz", "rt"):
    if not any(t in l[:60] for t in WANT): continue
    d = json.loads(l)
    if d.get("t") not in WANT or not d.get("b"): continue
    b = d["b"]; at_us = d.get("at_us") or b.get("at_us") or b.get("told_us") or b.get("hearing") or 0; n += 1
    if d["t"] not in F: F[d["t"]] = open(f"{sys.argv[2]}/{d['t'].replace('/', '_')}.jsonl", "w")
    f = F[d["t"]]
    f.write(json.dumps({"header": {"at_unix_ms": d["at"], "at_us": at_us}, "payload_b64": base64.b64encode(json.dumps(b).encode()).decode()}) + "\n")
print(n, "messages", sorted(F))
