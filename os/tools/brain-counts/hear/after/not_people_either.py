#!/usr/bin/env python3
"""not_people_either.py DAYFOLDER OURS.json OUT.json: lines that played_by_us.py leaves as "nobody" of ours and that are ours all the same: word for word a sentence of any list on this Mac, or said word for word three times or more that day (the checks behind a switch, other teams' lists). OUT is OURS with those as "played". Counts alone."""
import base64
import collections
import glob
import gzip
import json
import os
import re
import sys

D, A, B = sys.argv[1:4]
O = json.load(open(A))


def n(w):
    return " ".join(re.findall(r"[^\W_]+(?:'\w+)?", w.lower()))


def rows(f):
    p = next(x for x in (f"{D}/{f}.jsonl", f"{D}/{f}.jsonl.gz") if os.path.exists(x))
    for l in gzip.open(p, "rt") if p.endswith("gz") else open(p):
        try:
            m = json.loads(l)
        except ValueError:
            continue
        if "payload_b64" in m:
            yield m["header"], json.loads(base64.b64decode(m["payload_b64"]))


W, AN, P = {}, set(), set()
for h, b in rows("hearing_line"):
    if b.get("final"):
        W[b["line"]] = n(b.get("words") or "")
for h, b in rows("voice_line"):
    if b.get("source") == "reply" and b.get("answers") in W:
        AN.add(b["answers"])
for f in glob.glob(os.path.expanduser("~/lamp-camera/*/cases.jsonl*")):
    try:
        for r in gzip.open(f, "rt") if f.endswith("gz") else open(f):
            P |= {n(s["words"]) for s in json.loads(r).get("said") or []}
    except Exception:
        pass
P.discard("")
c = collections.Counter(W.values())
N = {l for l in W if O.get(l, "nobody") == "nobody" and W[l]}
of_a_list = {l for l in N if W[l] in P}
many = {l for l in N if c[W[l]] > 2 and len(W[l].split()) > 3} - of_a_list
json.dump({**O, **{l: "played" for l in of_a_list | many}}, open(B, "w"))
print(
    os.path.basename(D.rstrip("/")),
    "| answers to lines not ours so far", len(AN & N),
    "| of them word for word of a list", len(AN & of_a_list),
    "| said three times and more", len(AN & many),
    "| left", len(AN & N - of_a_list - many),
)
