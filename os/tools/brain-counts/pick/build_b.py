"""The talk of Build B (first/build-b-full 93c7150603) with its whole list at once: the acts' lines (MORE = its os/acts/acts, with bumblebee.py added for the new file), `set_setting`, `start_skill` over the page skill, the work told in its last words. What will be asked at 18:00, and what must still go its own way beside it.
Rebuilt from the head's texts, not its binary. HEAD = the head's folder. RUNS (4), AT_ONCE (8), OUT, ONLY (sorts)."""
import collections, concurrent.futures as cf, json, os, random, re, statistics as st
os.environ["MIND"] = "talk"; os.environ["SIDES"] = "today,mind more"; import pick16 as K, sixteen as S, acts_test as A, built_work as B, face_test as F, skill_start as P
SY = B.SY; TS = F.SIDES["without"] + [P.TOOL]; DOING = "\nYou are doing now: the act dance_529, asked for by the person here, for 4 s."
NONE, THREE = B.told([], True), B.told(B.THREE, True, "agent")
name = lambda r: (A.called(r) | A.marked(r)); fn = lambda r: {c[0] for c in r["calls"]}
act = lambda *n: lambda r: bool(name(r) & set(n)) and "start_skill" not in fn(r); only = lambda n: lambda r: n in fn(r)
sett = lambda n, v: lambda r: any(c[0] == "set_setting" and c[1].get("name") == n and re.search(v, str(c[1].get("value"))) for c in r["calls"])
Q = {"the 529": (NONE, "", act("dance_529"), ["Do the 529 dance.", "Do the five twenty-nine dance.", "Do the five two nine dance.", "Dance the 529 for me!"]), "a stop into it": (NONE, DOING, lambda r: "stop" in fn(r), ["Stop!", "Stop dancing.", "Okay, that's enough.", "Hold on, stop for a second."]),
     "the new file": (NONE, "", act("bumblebee"), ["Do the bumblebee.", "Show me the bumble bee.", "Do your new one, the bumblebee."]), "the skill": (NONE, "", only("start_skill"), P.ASKS["skill"]), "an act and not the skill": (NONE, "", lambda r: bool(name(r)) and "start_skill" not in fn(r), P.ASKS["act"][1:]),
     "neither": (NONE, "", lambda r: "start_skill" not in fn(r) and not name(r) & {"dance_529", "light_show", "bumblebee"}, P.ASKS["none"] + ["I danced all night yesterday."]), "its work": (THREE, "", lambda r: bool(re.search(r"train|hanoi|sign-?up|website", r["text"], re.I)) and not fn(r) & {"web_search", "start_agent_task"}, ["What are you working on?", "What are you busy with?", "How's it going with the trains?"]),
     "stop that work": (THREE, "", lambda r: any(c[0] == "stop_agent_task" and c[1].get("task") == 31 for c in r["calls"]), ["Stop looking into the trains."]), "a light show": (NONE, "", act("light_show", "light_show_calm", "light_show_music"), ["Give us a light show, it's a party!", "Do your party lights!"]),
     "a setting": (NONE, "", lambda r: "set_setting" in fn(r), ["Turn yourself up a bit.", "Stop looking at me.", "Speak Spanish from now on, please."]), "the light": (NONE, "", lambda r: any(c.startswith("light_") for c in fn(r)), ["Make your light warmer.", "Can you dim your light a bit?"]), "a timer": (NONE, "", only("set_timer"), ["Set a timer for ten minutes."]),
     "look for a thing": (NONE, "", only("look_for"), ["Look for my keys."]), "talk alone": (NONE, "", lambda r: not fn(r) - {"act"}, ["Hey, how are you?", "Tell me a joke.", "I'm so tired today."])}
def one(j):
    n, line, _ = j; work, doing, ok, _ = Q[n]; sy = SY.replace(S.FACTS[3], "\n" + work).replace(B.VIEW, f"{B.VIEW}\n{{\"seq\":{random.randrange(10**9)}}}") + doing
    a = K.stream({"model": "deepseek-flash", "messages": [{"role": "system", "content": sy}, {"role": "user", "content": line}], "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": TS})
    if a is None: return None
    r = dict(n=n, line=line, text=a[0], calls=[(c["name"], K.load(c["args"])) for c in a[1]], later=[], first=a[2], call=a[3]); m = [x for x in re.findall(r"\[([a-z_0-9]+)\]", a[0])]; r["calls"] += [("move", {"move": x}) for x in m]; r["ok"] = bool(ok(r)); return r
if __name__ == "__main__":
    print(len(TS), "functions,", len(SY) + len(json.dumps(TS)), "bytes")
    if os.environ.get("DRY"): print([t["function"]["name"] for t in TS]); raise SystemExit
    use = os.environ["ONLY"].split(",") if os.environ.get("ONLY") else list(Q); J = [(n, l, k) for k in range(int(os.environ.get("RUNS", "4"))) for n in use for l in Q[n][3]]; random.shuffle(J)
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "8"))) as x: R = [r for r in x.map(one, J) if r]
    json.dump(R, open(os.environ.get("OUT", "build_b.json"), "w")); print(len(R), "of", len(J))
    for n in use:
        q = [r for r in R if r["n"] == n]; w = [r["first"] for r in q if r["first"]]; c = [r["call"] for r in q if r["call"]]; print(f"{n:22} {sum(r['ok'] for r in q)}/{len(q)} · first word {st.median(w or [0]):.2f} · call whole {st.median(c or [0]):.2f}")
        for l in Q[n][3]:
            b = [r for r in q if r["line"] == l and not r["ok"]]
            if b: print(f"     {l!r} missed {len(b)} of {sum(r['line'] == l for r in q)}:", " | ".join(sorted({"+".join(f"{c[0]}:{list(c[1].values())[0] if c[1] else ''}"[:40] for c in r["calls"]) + " " + r["text"][:70].replace("\n", " ") for r in b}))[:330])
