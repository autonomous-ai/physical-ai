"""The lamp's real skill functions (from skills/*/skill.toml): is a call ever written as words, and do the eight dances change what a dance ask does?"""
import glob, json, os, re, sys, time, tomllib, urllib.request, collections, concurrent.futures as cf
import dance_test as D
A, T, HC = D.A, D.T, D.HC; fn = lambda n, d, p, r=(): {"type": "function", "function": {"name": n, "description": d, "parameters": {"type": "object", "properties": p, **({"required": list(r)} if r else {})}}}
def skills():
    out = []
    for f in sorted(glob.glob(HC + "../skills/*/skill.toml")):
        if f.split("/")[-2] in ("move", "pose"): continue  # COVERED_SKILLS
        try: s = tomllib.load(open(f, "rb"))
        except Exception: continue
        md = open(os.path.dirname(f) + "/SKILL.md").read(); when = re.search(r"^(?:when|description): (.*)$", md[md.find("\nwhen:") if "\nwhen:" in md[:2500] else 0:], re.M)
        tool = s.get("tool") or next((v.get("tool") for v in s.values() if isinstance(v, dict) and isinstance(v.get("tool"), str)), None)
        if not isinstance(tool, str) or tool in ("move", "pose", "set_pose"): continue
        p = {}
        if "choice" in s and isinstance(s["choice"], dict) and "one_of" in s["choice"]: p[s["choice"]["name"]] = {"type": "string", "enum": s["choice"]["one_of"], "description": s["choice"].get("about", "")}
        if isinstance(s.get("flag"), dict): p[s["flag"]["name"]] = {"type": "boolean", "description": s["flag"].get("about", "")}
        out.append(fn(tool, when.group(1) if when else "", p))
    return out
SK = list({x["function"]["name"]: x for x in skills()}.values())[:32]; step = {"step": {"type": "string", "enum": ["small", "large"]}}
SET_ = [fn("volume_down", "Make yourself quieter.", step), fn("volume_up", "Make yourself louder.", step), fn("light_brightness", "Set how bright your light is.", {"percent": {"type": "integer"}}, ["percent"]), fn("set_timer", "Start a timer.", {"seconds": {"type": "integer"}, "label": {"type": "string"}}, ["seconds"]), fn("list_reminders", "Read the person's reminders.", {})]
POSE = fn("set_pose", D.desc.__globals__["re"].search(r'SET_POSE,\s*"((?:[^"\\]|\\.)*)"', D.acts).group(1).replace('\\"', '"'), {"pose": {"type": "string", "enum": ["normal", "lower", "sit"]}}, ["pose"]); REM = fn("remember", D.desc("remember"), {"text": {"type": "string"}}, ["text"])
NOTE = D.S[D.S.find("Your body and your light speak with you."):]; assert len(NOTE) > 500
FIX = [T.OLD + T.P2, T.OLD + T.P2]
def setup(v):
    on = v != "today"; s, tools = D.SET["in both" if on else "today"]; s = s.replace(D.SKILLS, "")
    if v == "no marks at all": s = s[:s.find("Your body and your light speak with you.")]
    if v == "one line more": s += " The brackets hold a move or a light and nothing else: a dance, or any other thing one of your functions does, you call."
    return s, [tools[0], POSE, REM] + SK + SET_
V = ["today", "08:00 with dances", "one line more", "no marks at all"]; SET = {v: setup(v) for v in V}
ASK = {"dance": ["Dance for me!", "Can you dance?", "Show me a dance.", "Let's dance!", "Do a little dance, Lamp.", "Dance to this song!", "Do your jazz dance."],
       "other": ["Do a happy wiggle.", "Stand up straight, please.", "A bit quieter, please.", "Set a timer for ten minutes.", "Remember that I take my coffee black.", "Can you make your light brighter?", "Look up at the ceiling.", "Turn on guard mode.", "I have to unplug you now.", "Point your light at the desk."]}
def one(j):
    v, k, line, r = j; s, tools = SET[v]
    b = {"model": "deepseek-flash", "messages": [{"role": "system", "content": s + T.AW + T.V["both"][1].format(x=T.MISS)}, {"role": "user", "content": line}], "temperature": .3, "thinking": {"type": "disabled"}, "stream": False, "tools": tools}
    q = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(b).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "User-Agent": "bench/1"})
    for n in range(4):
        try: x = json.load(urllib.request.urlopen(q, timeout=40))["choices"][0]["message"]; break
        except urllib.error.HTTPError as e:
            if e.code == 400: sys.exit("400: " + e.read().decode()[:300])
            if n == 3: raise
        except Exception:
            if n == 3: raise
            time.sleep(2 ** n)
    a = x.get("content") or ""; calls = [(c["function"]["name"], c["function"]["arguments"]) for c in x.get("tool_calls") or []]
    known = set(D.OLD + D.NEW) | {"goodbye", "playful", "idle", "aim_desk", "aim_user", "aim_wall", "aim_left", "aim_right", "warm", "dim", "lift", "settle", "quiet"}
    odd = [t for t in re.findall(r"<([^<>]*)>?", a) if t.strip() not in known]
    return dict(v=v, k=k, line=line, a=a, calls=calls, odd=odd, mark=[m for m in re.findall(r"<([a-z_]+)>", a) if m in D.NEW], spoken=re.sub(r"\s+", " ", re.sub(r"<[^<>]*>", "", a)).strip())
if __name__ == "__main__":
    print(len(SK), "skill functions:", *[x["function"]["name"] for x in SK])
    with cf.ThreadPoolExecutor(32) as p: R = list(p.map(one, [(v, k, l, r) for v in V for k in ASK for l in ASK[k] for r in range(6)]))
    open("calls.jsonl", "w").write("\n".join(map(json.dumps, R)) + "\n")
    for v in V:
        for k in ASK:
            q = [r for r in R if r["v"] == v and r["k"] == k]; dn = lambda r: any(n == "dance" for n, _ in r["calls"])
            print(f"{v:18} {k:6} of {len(q)}: called something {sum(bool(r['calls']) for r in q)} · call written as words {sum(bool(r['odd']) or '{' in r['a'] for r in q)}, of them nothing called {sum((bool(r['odd']) or '{' in r['a']) and not r['calls'] for r in q)}" + (f" · dance function {sum(map(dn, q))} · dance mark {sum(bool(r['mark']) for r in q)} · both {sum(dn(r) and bool(r['mark']) for r in q)}" if k == "dance" else ""))
    for r in [r for r in R if r["odd"] or "{" in r["a"] or r["mark"]][:18]: print("  ", r["v"], "|", r["line"][:28], "→", r["a"][:130].replace("\n", "⏎"), "| SPOKEN:", r["spoken"][:70], "|", [c[0] for c in r["calls"]])
