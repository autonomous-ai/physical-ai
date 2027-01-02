"""woke.py PLAYED COMES_S: when the lamp falls asleep and wakes by a play's recording, in seconds from the scene's beginning and from when somebody comes; what it asks for then, and where its head is."""
import base64, json, os, sys
played, comes = sys.argv[1], float(sys.argv[2])
base = None; was = {}; out = []
def say(at, *words): out.append(f"{at:8.1f} {at - comes:+8.1f}  " + " ".join(map(str, words)))
with open(os.path.join(played, "rec.jsonl"), encoding="utf-8") as file:
    for line in file:
        head = line[:400]
        if base is None:
            base = json.loads(line)["recording"]["recv_us"]; continue
        if not any(f'"topic": "{t}"' in head or f'"topic":"{t}"' in head for t in ("mind/state", "body/posture", "act/request", "body/joint_states", "world/state", "act/now", "expression/state")) or '"payload' not in line: continue
        row = json.loads(line); topic = row["header"]["topic"]; at = (row["recv_us"] - base) / 1e6
        its = json.loads(base64.b64decode(row["payload_b64"]))
        if topic == "mind/state": now = (its.get("awake"), its.get("why"))
        elif topic == "body/posture": now = (its.get("stand"), round((its.get("share") or 0) * 10) / 10, its.get("asked"))
        elif topic == "world/state": now = ((its.get("here") or {}).get("someone"), ((its.get("here") or {}).get("near")), (its.get("lamp") or {}).get("asleep"))
        elif topic == "expression/state": now = str({k: v for k, v in its.items() if isinstance(v, (str, bool))})[:120]
        elif topic == "body/joint_states": now = tuple(round(x, 1) for x in its.get("position", []))
        elif topic == "act/now": now = str(its)[:0]
        else: say(at, topic, json.dumps(its)[:170]); continue
        if topic == "body/joint_states":
            if topic not in was or max(abs(a - b) for a, b in zip(now, was[topic])) >= 0.2: was[topic] = now; say(at, "joints", dict(zip(its["name"], now)))
        elif was.get(topic, "") != now: was[topic] = now; say(at, topic, now)
near = [x for x in out if float(x.split()[0]) < 8 or float(x.split()[1]) > -130]
print("\n".join(near[:400]))
with open(os.path.join(played, "sim.log"), encoding="utf-8", errors="replace") as file:
    for line in file:
        if any(w in line for w in ("asleep", "awake again", "hello")): print("LOG", line.strip()[:240])
