"""Writes told.json: the product's own words, as the two models are told them, from the source at ROOT (a checkout's top folder).

python3.12 told_make.py ROOT > told.json      so the count itself needs no checkout, and says which commit its words are from."""
import glob, json, os, re, subprocess, sys, tomllib

ROOT = sys.argv[1]
OS = ROOT + "/os/"
read = lambda path: open(OS + path).read()
STR = r'"((?:[^"\\]|\\.|\\\n)*)"'


def said(raw):
    """A Rust string's text: a line's end with a backslash joins the lines."""
    raw = re.sub(r"\\\n\s*", "", raw)
    return re.sub(r"\\(.)", lambda m: {"n": "\n", "t": "\t"}.get(m[1], m[1]), raw)


def between(text, start, end):
    at = text.index(start)
    return text[at : text.index(end, at)]


fn = lambda name, about, props=None, need=(): {"type": "function", "function": {"name": name, "description": about,
    "parameters": {"type": "object", "properties": props or {}, **({"required": list(need)} if need else {})}}}

lib, acts, marks = read("crates/mind/src/lib.rs"), read("crates/mind/src/acts.rs"), read("crates/mind/src/marks.rs")
character = read("deploy/robots/lamp/thought/character.md")
persona = between(lib, "pub const PERSONA: &str = concat!(", "\n);")
persona = character + "".join(said(s) for s in re.findall(STR, persona[persona.index("character.md\"),") + len("character.md\"),"):], re.S))

named = between(read("crates/msgs/src/brain_asks.rs"), "pub const NAMED: [&str;", "];").split("= [", 1)[1]
consts = {"STAND": "stand", "FOLD": "fold", "SHIFT": "shift"}
moves = [consts.get(a) or b for a, b in re.findall(r'^\s*(?:Self::(\w+)|"(\w+)"),', named, re.M)]
assert len(moves) == 46, len(moves)
offered = [m for m in moves if m not in ("perk_up", "shift")]

note = said(re.search(r"pub fn note\(\) -> String \{\s*format!\(\s*" + STR, marks, re.S)[1])
moments = said(re.search(r"const MOMENTS: &str = " + STR, marks, re.S)[1])
lights = ["warm", "dim", "lift", "settle"]
note = note.replace("{}", ", ".join(offered), 1).replace("{}", ", ".join(lights), 1).replace("{MOMENTS}", moments)
assert "{" not in note

body = between(acts, "pub fn tools(settings", "fn forget_words")
about = {n.strip('"'): said(d) for n, d in re.findall(r'function\(\s*("?\w+"?),\s*' + STR, body, re.S)}
own = [
    fn("move", about["move"], {"move": {"type": "string", "enum": offered}}, ["move"]),
    fn("set_pose", about["SET_POSE"], {"pose": {"type": "string", "enum": ["normal", "lower", "sit"]}}, ["pose"]),
    fn("stop", about["STOP"]),
    fn("remember", about["remember"], {"text": {"type": "string"}}, ["text"]),
    fn("forget", about["FORGET"], {"words": {"type": "array", "items": {"type": "string"}}}, ["words"]),
]
sets = read("crates/actions/src/lib.rs")
sets = sets[sets.index("pub fn catalog(sound") :]
settings = [fn(n, said(d)) for n, d in re.findall(r"plain\(\s*" + STR.replace("(", "(", 1) + r",\s*" + STR, sets, re.S)]
colour = re.search(r'name: "light_colour",\s*description: ' + STR, sets, re.S)
names = ["white", "warm", "orange", "yellow", "red", "pink", "purple", "blue", "cyan", "green"]
settings.append(fn("light_colour", said(colour[1]), {"colour": {"type": "string", "enum": names}}, ["colour"]))
plan = read("crates/actions/src/schedule.rs")
timer = said(re.search(r"const SET_TIMER_ASKS: &str = " + STR, plan, re.S)[1])
reminder = said(re.search(r"const SET_REMINDER_ASKS: &str = " + STR, plan, re.S)[1])
label = {"type": "string", "description": "A short label."}
settings += [fn("set_timer", timer, {"text": label, "seconds": {"type": "integer"}}, ["text", "seconds"]),
             fn("set_reminder", reminder, {"text": label, "time": {"type": "string"}, "day": {"type": "string"}}, ["text", "time"])]
search = said(re.search(r"pub const DESCRIPTION: &str = " + STR, read("crates/mind/src/search.rs"), re.S)[1])
tasks = said(re.search(r"START_TASK,\s*" + STR, read("crates/mind/src/tasks.rs"), re.S)[1])
others = [fn("web_search", search, {"query": {"type": "string"}}, ["query"]), fn("start_agent_task", tasks, {"task": {"type": "string"}}, ["task"])]

skills = []
for folder in sorted(glob.glob(ROOT + "/skills/*/")):
    name, page = os.path.basename(folder[:-1]), open(folder + "SKILL.md").read()
    head = lambda key: (re.search(rf"^{key}: *(.*)$", page.split("---")[1], re.M) or [0, ""])[1].strip('"')
    made = tomllib.load(open(folder + "skill.toml", "rb")) if os.path.exists(folder + "skill.toml") else {}
    one = {"name": name, "description": head("description"), "page": page.split("---", 2)[2].strip()}
    if isinstance(made.get("tool"), str) and name not in ("move", "pose"):
        props = {}
        if "choice" in made:
            props[made["choice"]["name"]] = {"type": "string", "enum": made["choice"]["one_of"], "description": made["choice"]["about"]}
        if "flag" in made:
            props[made["flag"]["name"]] = {"type": "boolean", "description": made["flag"]["about"]}
        one["tool"] = fn(made["tool"], one["description"], props)
        one["says"] = [s["say"] for s in made.get("do", []) if isinstance(s.get("say"), str)]
        one["looks"] = any(s.get("look") for s in made.get("do", []))
        one["words"] = (made.get("watch") or {}).get("words", {})
    skills.append(one)

told = re.search(r'"(The skills on this lamp\..*?)\\n\{\}"', read("crates/thought/src/main.rs"), re.S)[1]
json.dump({
    "from": subprocess.run(["git", "-C", ROOT, "rev-parse", "HEAD"], capture_output=True, text=True, check=True).stdout.strip(),
    "persona": persona, "note": note, "tools": own + settings + others, "moves": offered, "skills": skills,
    "stream": {k: read(f"deploy/robots/lamp/thought/{k}.md") for k in ("character", "steps", "manners", "record")},
    "stream_skills": said(told),
}, sys.stdout, indent=1, ensure_ascii=False)
