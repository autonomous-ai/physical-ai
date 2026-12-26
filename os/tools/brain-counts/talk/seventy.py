"""seventy.py (core-loop-m2, 26 Dec, 20:13, before any run). Brain Loop's 14 moments (relabel.py), told what the talk waits for, in turn: so = "so far they know …" by hand; on = the plain words with ", and it isn't over yet" by the program. RUNS, OUT. A wish to speak = a line `talk:` in its actions."""
import copy, json, os, re, sys; sys.path.insert(0, os.environ["PYTHONPATH"].split(":")[0]); import count, relabel as r
rows = [x for x in map(json.loads, open("moments.jsonl")) if x["kind"] == "waits"]; R = []
AT = {"animal: guess": "their first guess at the animal", "animal": "their next guess at the animal", "number": "whether seven is right", "riddle": "their answer to the riddle"}
def form(f, x):
    if f == "so": return r.told_what_it_waits_for(x["case"], x["body"], r.SO_FAR)
    m = r.told_what_it_waits_for(x["case"], x["body"], AT); p, k = r.newest(m); p[k], n = re.subn(r"(You are waiting for .*? now)\.\n", r"\1, and that isn't over yet.\n", p[k]); assert n == 1; return m
for n in range(int(os.environ.get("RUNS", "5"))):
    for x in rows:
        for f in os.environ.get("FORMS", "so,on").split(","):
            for _ in range(2):
                z, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**form(f, x), "model": "qwen/qwen4-35b-a3b"})
                if z: break
            t = z[0] if z else ""; said = re.findall(r"^\s*-?\s*talk\s*:\s*(.+)$", t.split("actions")[-1], re.M)
            R.append(dict(case=x["case"], form=f, text=t, why=why, said=said)); json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1)
for f in dict.fromkeys(q["form"] for q in R):
    X = [q for q in R if q["form"] == f]; print("==", f, "speaks", sum(bool(q["said"]) for q in X), "of", len(X), "failed", sum(not q["text"] for q in X))
    for c in dict.fromkeys(q["case"] for q in X):
        Y = [q for q in X if q["case"] == c]; print("  ", c, sum(bool(q["said"]) for q in Y), "of", len(Y), "|", " | ".join(q["said"][0][:70] for q in Y if q["said"]))
