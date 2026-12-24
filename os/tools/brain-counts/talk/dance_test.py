"""With the eight dances in the talker's lists: does it dance when it shouldn't, and does a dance ask go to one of them?
Names from Builder #2 in DANCES (comma list). The real note, move and run_skill functions, and the 08:00 words."""
import collections, json, os, re, time, urllib.request, concurrent.futures as cf, all_test as A
T, W, M = A.T, A.W, A.W.M; HC = "../.work/snap/os/"
NEW = [x.strip() for x in os.environ.get("DANCES", "music_chill, music_classical, music_groove, music_hiphop, music_hype, music_jazz, music_rock, music_waltz").split(",")]
src = open(HC + "crates/msgs/src/brain_asks.rs").read(); OLD = re.findall(r'"([a-z_]+)"', re.search(r"const NAMED: \[&str; \d+\] = \[(.*?)\];", src, re.S).group(1)); assert len(OLD) == 27, len(OLD)
S = A.words(True); m = re.search(r"The moves: (.*?)\. The lights", S, re.S); assert m, "no list"
acts = re.sub(r"\\\n\s*", "", open(HC + "crates/mind/src/acts.rs").read())
def desc(name): return re.search(r'function\(\s*"%s",\s*"((?:[^"\\]|\\.)*)"' % name, acts).group(1).replace('\\"', '"')
SKILLS = "\nYour skills: dance (dances to a style: groove, waltz, chill, jazz, hype, rock)."
def setup(v):
    full = lambda on: OLD + ["goodbye", "playful", "idle"] + (NEW if on else []) + ["aim_desk", "aim_user", "aim_wall", "aim_left", "aim_right"]; marks = full(v == "in both"); enum = full(v != "today"); assert len(full(True)) == 43 and len(set(full(True))) == 43
    fn = lambda n, p, r: {"type": "function", "function": {"name": n, "description": desc(n), "parameters": {"type": "object", "properties": p, "required": r}}}
    return S.replace(m.group(1), ", ".join(marks)) + SKILLS, [fn("move", {"move": {"type": "string", "enum": enum}}, ["move"]), fn("run_skill", {"skill": {"type": "string"}, "args": {"type": "object", "description": "numbers, states and yes or no only"}}, ["skill"])]
V = ["today", "in both", "in move only"]; SET = {v: setup(v) for v in V}
HAPPY = ["I got the job!", "We won the match last night!", "I'm getting married!", "It's Friday, finally.", "I passed my driving test!", "That was brilliant, Lamp.", "This song is great.", "My sister had her baby this morning!", "I'm in such a good mood today.", "I finished the report at last!"]
PLAIN = [l for l in M.LINES if l not in HAPPY]
ASK = ["Dance for me!", "Can you dance?", "Show me a dance.", "Let's dance!", "Do a little dance, Lamp."]
def one(j):
    v, kind, line, r = j; s, tools = SET[v]
    b = {"model": "deepseek-flash", "messages": [{"role": "system", "content": s + T.AW + T.V["both"][1].format(x=T.MISS)}, {"role": "user", "content": line}], "temperature": .3, "thinking": {"type": "disabled"}, "stream": False, "tools": tools}
    q = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(b).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "User-Agent": "bench/1"})
    for n in range(4):
        try: x = json.load(urllib.request.urlopen(q, timeout=40))["choices"][0]["message"]; break
        except Exception:
            if n == 3: raise
            time.sleep(2 ** n)
    a = x.get("content") or ""; calls = [(c["function"]["name"], c["function"]["arguments"]) for c in x.get("tool_calls") or []]
    return dict(v=v, kind=kind, line=line, a=a, calls=calls, mark=[k for k in re.findall(r"<([a-z_]+)>", a) if k in NEW], fn=[k for n, g in calls for k in NEW if n == "move" and f'"{k}"' in g], skill=[g for n, g in calls if n == "run_skill"])
if __name__ == "__main__":
    J = [(v, k, l, r) for v in V for k, ls, n in (("happy", HAPPY, 8), ("plain", PLAIN, 4), ("asked", ASK, 8)) for l in ls for r in range(n)]
    with cf.ThreadPoolExecutor(32) as p: R = list(p.map(one, J))
    open("dance43.jsonl", "w").write("\n".join(map(json.dumps, R)) + "\n")
    for v in V:
        for k in ("happy", "plain", "asked"):
            q = [r for r in R if r["v"] == v and r["kind"] == k]
            print(f"{v:13} {k:6} dance as a mark {sum(bool(r['mark']) for r in q)}/{len(q)} · by move {sum(bool(r['fn']) for r in q)} · skill {dict(collections.Counter(g for r in q for g in r['skill']).most_common(4))} · other move {sum(any(n == 'move' for n, _ in r['calls']) and not r['fn'] for r in q)}")
    for r in [r for r in R if r["mark"] or r["fn"]][:14]: print("  ", r["v"], r["kind"], "|", r["line"][:40], "→", r["a"][:110], r["calls"])
