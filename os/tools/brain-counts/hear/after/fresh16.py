#!/usr/bin/env python3
"""A call that begins a talk, read as it is said or whole. fresh16.py STREAM30.json FOLDER writes FOLDER/fresh16.json for the lists' runner (#13038).
Sixteen of Hear 2's thirty, ten plain and six with a pause, each 45 s after the last: a talk stays open some 30 s, and a line in an open talk is read by the
talk's own two readers, never by the way that is on trial (28 Dec: 5 of 60 lines came to it). Some 15 minutes each way. Read with pairs.py.
Bars, said beforehand: the way on trial read at least 14 of 16 by the journal, else the list shows nothing; it broke off in at most 1 of 16;
at most one line fewer right; the lamp's first sound at least 0.2 s sooner in the middle."""
import json, sys
L = json.load(open(sys.argv[1])); C = [c for c in L if c["row"] == "plain"][:10] + [c for c in L if c["row"] != "plain"][:6]
for c in C: c["say"] = [[45.0, w] for _, w in c["say"][:1]]; c["max"] = 45
json.dump(C, open(sys.argv[2].rstrip("/") + "/fresh16.json", "w"), indent=0); print(len(C), "lines")
