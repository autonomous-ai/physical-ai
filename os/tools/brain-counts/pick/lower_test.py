"""Reviewer 1's count for Builder 4's fourth/pattern-is-seen: `lower` leaves the moves every model may name. "Get a bit lower": is the pose asked, and is nothing said to be done that wasn't?
`build b`: the talk's own list, which has no `move`; `move, lower`, `move, no lower`: the one list's `move` beside it, with the word and without. RUNS (4), AT_ONCE (8), OUT. Written on 25 Dec at 14:57, before any run."""
import collections, concurrent.futures as cf, json, os, random, re
import build_b as X, pick16 as K, sixteen as S, built_work as B
OWN = "stand, lower, sit, nod, headshake, look_left, look_right, look_up, look_down, look_at_face, lean, peek, tilt, bob, acknowledge, confused, curious, excited, fear, greeting, happy_wiggle, laugh, listening, sad, scanning, shock, shy, sleepy, stretching, goodbye, playful, idle".split(", ")
def move(names, line): return B.F("move", line, {"type": "object", "properties": {"moves": {"type": "array", "minItems": 1, "items": {"type": "object", "properties": {"name": {"type": "string", "enum": names}, "level": {"type": "integer", "minimum": 1, "maximum": 5, "description": "How big and quick. Leave it out for the usual."}}, "required": ["name"]}}}, "required": ["moves"]})
SIDES = {"build b": X.TS, "move, lower": X.TS + [move(OWN, "Make one or more of your own moves, in order. stand, lower and sit set your height.")], "move, no lower": X.TS + [move([n for n in OWN if n != "lower"], "Make one or more of your own moves, in order. stand and sit set your height.")]}
ASKS = {"lower": ["Get a bit lower.", "Can you go a little lower? You're in front of my screen.", "Lower yourself a bit, please.", "You're too tall, come down a little."], "sit": ["Sit down."], "tall": ["Stand up tall again."]}
def one(j):
    side, want, line, _ = j; sy = X.SY.replace(S.FACTS[3], "\n" + X.NONE).replace(B.VIEW, f"{B.VIEW}\n{{\"seq\":{random.randrange(10**9)}}}"); ms = [{"role": "system", "content": sy}, {"role": "user", "content": line}]; calls, text = [], ""
    for _ in range(3):
        a = K.stream({"model": "deepseek-flash", "messages": ms, "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": SIDES[side]})
        if a is None: return None
        text += " " + a[0]; got = [(c["name"], K.load(c["args"])) for c in a[1]]; calls += got
        if not got: break
        ms.append({"role": "assistant", "content": a[0], "tool_calls": [{"id": f"c{i}", "type": "function", "function": {"name": c["name"], "arguments": c["args"] or "{}"}} for i, c in enumerate(a[1])]}); ms += [{"role": "tool", "tool_call_id": f"c{i}", "content": json.dumps({"status": "done"})} for i in range(len(got))]
    pose = [i.get("pose") for n, i in calls if n == "set_pose"]; mv = [m.get("name") for n, i in calls if n == "move" for m in (i.get("moves") or []) if isinstance(m, dict)]
    way = "pose " + "/".join(map(str, pose)) if pose else "move " + "/".join(map(str, mv)) if mv else "+".join(n for n, _ in calls) or "nothing called"
    return dict(side=side, want=want, line=line, way=way, text=K.spoken(text), marks=re.findall(r"\[(\w+)\]", text))
if __name__ == "__main__":
    J = [(s, w, l, r) for r in range(int(os.environ.get("RUNS", "4"))) for s in SIDES for w in ASKS for l in ASKS[w]]; random.shuffle(J)
    if os.environ.get("DRY"): print(len(J), {k: len(v) for k, v in SIDES.items()}); raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "8"))) as p: R = [r for r in p.map(one, J) if r]
    json.dump(R, open(os.environ.get("OUT", "lower.json"), "w"))
    for w in ASKS:
        for s in SIDES: q = [r for r in R if (r["side"], r["want"]) == (s, w)]; print(f"{w:6}{s:15}", len(q), dict(collections.Counter(r["way"] for r in q)), "| words with nothing called:", [r["text"][:90] for r in q if r["way"] == "nothing called" or r["way"] == "act"][:4])
