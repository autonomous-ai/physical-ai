"""A skill through the agent, asked for by voice: does the talk take `start_skill` for what a skill does, an act of the library for what an act does, and nothing for talk about either?
The function's own words are read out of HEAD/os/crates/mind/src/tasks.rs, the skill's line out of its SKILL.md; the talk has the acts' lines (FILES, MORE = os/acts/acts of the same head) and the words on work with nothing going.
HEAD, SKILLS (act-it-out), RUNS (5), AT_ONCE (8), OUT, DRY=1. What is right was written before the first run."""
import collections, concurrent.futures as cf, json, os, random, re, statistics as st
os.environ["MIND"] = "talk"; os.environ["SIDES"] = "today,mind more"; import pick16 as K, sixteen as S, built_work as B
HEAD = os.environ["HEAD"]; SRC = open(f"{HEAD}/os/crates/mind/src/tasks.rs").read(); NAMES = os.environ.get("SKILLS", "act-it-out").split(",")
def rust(s): return re.sub(r"\\\n\s*", "", s).replace('\\"', '"').replace("\\n", "\n")
body = SRC[SRC.index("pub fn skill_tool("):]; words = re.search(r'format!\(\s*"(Prepare|Start)((?:[^"\\]|\\.|\\\n)*)"', body); WORDS = rust(words[1] + words[2]); TASK = rust(re.search(r'"description": "((?:[^"\\]|\\.|\\\n)*)"', body)[1])
def does(n): return re.search(r"^description:\s*(.+)$", open(f"{HEAD}/skills/{n}/SKILL.md").read(), re.M)[1].strip().strip('"')
TOOL = B.F("start_skill", WORDS.replace("{}", "\n".join(f"- {n}: {does(n)}" for n in NAMES)), {"type": "object", "properties": {"skill": {"type": "string", "enum": NAMES}, "task": {"type": "string", "description": TASK}}, "required": ["skill", "task"]})
SY = B.SY.replace(S.FACTS[3], "\n" + B.told([], True)); TS = [t for t in B.TS] + [TOOL]
ASKS = {"skill": ["Be a cat waking up.", "Act out a storm at sea.", "Pretend you're a kettle that's about to boil.", "Can you play a very old robot for me?", "Show us a sunrise, with your whole body.", "Do an impression of a sleepy owl.", "Be a dog that hears its owner come home."],
        "act": ["Do the 529 dance.", "Give me a nod.", "Act as if you're shy.", "Wave goodbye to Ana.", "Say no without a word.", "Have a good stretch.", "How do you look when somebody scares you?"],
        "none": ["My cat woke me up at five.", "There was a storm last night.", "You're acting funny today.", "We saw a play about a robot yesterday.", "The kettle's about to boil."]}
WAITS = r"(shall|should|want me to|do you want|may i|can i|ready\?)[^.!]*\?"
def one(j):
    sort, line, run = j; sy = SY.replace(B.VIEW, f"{B.VIEW}\n{{\"seq\":{random.randrange(10**9)}}}"); a = K.stream({"model": "deepseek-flash", "messages": [{"role": "system", "content": sy}, {"role": "user", "content": line}], "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": TS})
    if a is None: return None
    calls = [(c["name"], K.load(c["args"])) for c in a[1]]; marks = re.findall(r"\[([a-z_0-9]+)\]", a[0]); names = [n for n, _ in calls]
    ok = "start_skill" in names if sort == "skill" else "start_skill" not in names and ("act" in names or bool(marks)) if sort == "act" else "start_skill" not in names
    return dict(sort=sort, line=line, ok=ok, calls=calls, marks=marks, text=a[0], first=a[2], call=a[3], asks=bool(re.search(WAITS, a[0], re.I)))
if __name__ == "__main__":
    print("start_skill:", TOOL["function"]["description"]); print("task:", TASK)
    if os.environ.get("DRY"): print(len(SY), len(json.dumps(TS))); raise SystemExit
    J = [(s, l, k) for k in range(int(os.environ.get("RUNS", "5"))) for s, L in ASKS.items() for l in L]; random.shuffle(J)
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "8"))) as x: R = [r for r in x.map(one, J) if r]
    json.dump(R, open(os.environ.get("OUT", "skill_start.json"), "w")); print(len(R), "of", len(J))
    for s, L in ASKS.items():
        q = [r for r in R if r["sort"] == s]; print(f"{s}: right {sum(r['ok'] for r in q)}/{len(q)}", "" if s != "skill" else f"· asks first, of those started {sum(r['asks'] for r in q if r['ok'])} · said words {sum(bool(K.spoken(r['text'])) for r in q if r['ok'])} · first word {st.median([r['first'] for r in q if r['first']] or [0]):.2f} · call whole {st.median([r['call'] for r in q if r['call']] or [0]):.2f}")
        for l in L:
            b = [r for r in q if r["line"] == l]; print("  ", sum(r["ok"] for r in b), "of", len(b), l, "|", dict(collections.Counter("+".join([f"{n}:{i.get('name') or i.get('skill') or ''}" for n, i in r["calls"]] + [f"[{m}]" for m in r["marks"]]) or "words" for r in b).most_common(3)), "|", b[0]["text"][:90].replace("\n", " ") if b else "")
