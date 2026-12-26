"""small.py DIR...: what a film needs of one play, and what the reply did: joints and ring ten times a second, acts and words. Writes DIR/small.json."""
import base64, bisect, json, sys
NAMES = ["head_pitch", "head_roll", "base_yaw", "shoulder", "elbow"]
for d in sys.argv[1:]:
    times = json.load(open(d + "/times.json")); J, E = [], []
    for line in open(d + "/rec.jsonl"):
        r = json.loads(line)
        if "header" not in r: continue
        h, t = r["header"], r["header"]["at_unix_ms"] / 1e3
        if h["topic"] not in ("body/joint_states", "act/request", "voice/line", "robot/outcome"): continue
        v = json.loads(base64.b64decode(r["payload_b64"]))
        if h["topic"] == "body/joint_states": at = dict(zip(v["name"], v["position"])); J.append((t, [round(at[n], 4) for n in NAMES]))
        elif h["topic"] == "act/request" and v["from"] != "thought" and v["action"]["kind"] in ("act", "feel", "light") and v.get("cause") != "feeling": E.append((t, v["from"], v["action"]["kind"], v["action"]["what"], v.get("id", "")))
        elif h["topic"] == "voice/line" and v.get("by") != "person": E.append((t, "voice", "said", v.get("text", "")))
        elif h["topic"] == "robot/outcome" and v["what"] != "talk": E.append((t, "end", v["what"], v["outcome"] + " " + (v.get("why") or ""), v.get("ask", "")))
    F = [json.loads(l) for l in open(d + "/ring-film.jsonl") if l.endswith("}\n")]; F = [(f["at_unix_ms"] / 1e3, f["pixels"]) for f in F]
    at = lambda rows, t: rows[max(0, bisect.bisect_right([r[0] for r in rows], t) - 1)][1]
    out = []; jt = [r[0] for r in J]; ft = [r[0] for r in F]
    for name, t, _, reply in times:
        if name == "calm": continue
        out.append(dict(id=name, reply=reply, rest=[J[max(0, bisect.bisect_right(jt, t - 3 + k * .1) - 1)][1] for k in range(28)],
                        joints=[J[max(0, bisect.bisect_right(jt, t + k * .1) - 1)][1] for k in range(140)], ring=[F[max(0, bisect.bisect_right(ft, t + k * .1) - 1)][1] for k in range(140)],
                        did=[(round(e[0] - t, 2), *e[1:]) for e in E if -.5 < e[0] - t < 14.5]))
    json.dump(out, open(d + "/small.json", "w")); print("SMALL", d[-3:], len(out))
