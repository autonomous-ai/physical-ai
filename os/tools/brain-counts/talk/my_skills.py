#!/usr/bin/env python3
"""my_skills.py (Look-up, 27 Dec, written before any run). Three skills by the PM's marks (8121131937): look for things, desk tutor, its marks.
comes      ten ways to ask for it, or its moment: the talk calls it. stays_out: ten that only look so: it doesn't.
yours      off, not today, on again, "what do you do there?", and "stop that" while it goes on.
The skills are offered as the program offers them: `check_my_work` and `show_verdict` by their page's description, `look-for-things` in `start_skill`, all of
them in `turn_skills`; beside them mail and calendar, and work for an agent. "Where are my glasses?" answered by `see` alone counts as not come, and is shown.
Read by eye: what it says of itself, and each miss. The lines are mine, who knows the texts: somebody else's come after.
MARKS=words: the mark comes with the hint, by desk tutor's own note (look-up/tutor-sees): `nod` or `tilt` marked in the words, or called as an act, and show_verdict isn't offered.
THEIRS=1: "comes" and "stays_out" of the first two from ../skill-moments/asks.jsonl, written by somebody who doesn't know the skills' texts (tests-9674).
The second round of 27 Dec: ONLY=look,tutor,marks THEIRS=1 MARKS=words, 60 calls.
BODY is ask-skills.jsonl, a whole ask of the virtual lamp's talk with its acts and skills (20:23, first/build-0200's texts). The first two rounds stood on ask-2000.jsonl, whose lamp
had no acts at all: no mark of any kind could come there, so its "0 of 10" of MARKS=words says nothing. 27 Dec, third round: MARKS=words, then ONLY=marks without it.
At most 91 calls (each skill 20 and 5; the marks' moment is two rounds). URL and KEY; MODEL, SUFFIX, BODY, ONLY=look,tutor,marks,yours, OUT."""
import json, os, re, sys, time, urllib.error, urllib.request
E = os.environ; HERE = os.path.dirname(os.path.abspath(__file__)); ROOT = os.path.join(HERE, "../../../../skills"); b = json.loads(open(E.get("BODY") or os.path.join(HERE, "ask-skills.jsonl")).readline())["body"]; SYS = b["messages"][0]["content"]
does = lambda skill: re.search(r"^description: (.*)$", open(os.path.join(ROOT, skill, "SKILL.md")).read(), re.M).group(1).strip().strip('"')
fn = lambda name, text, props=None, need=(): {"type": "function", "function": {"name": name, "description": text, "parameters": {"type": "object", "properties": props or {}, "required": list(need)}}}
toml = open(os.path.join(ROOT, "desk-tutor-marks", "skill.toml")).read(); ABOUT = re.search(r'^about = "(.*)"$', toml, re.M).group(1)
NOTE = re.search(r'^say = "(.*)"$', open(os.path.join(ROOT, "desk-tutor", "skill.toml")).read(), re.M).group(1); NOTE2 = re.search(r'^say = "(.*)"$', toml, re.M).group(1)
PAGES = ["look-for-things", "mail", "calendar"]; OWN = ["look-for-things", "desk-tutor", "desk-tutor-marks", "mail", "calendar"]
SKILLS = [fn("check_my_work", does("desk-tutor")), fn("show_verdict", does("desk-tutor-marks"), {"verdict": {"type": "string", "enum": ["right", "wrong"], "description": ABOUT}}, ["verdict"]),
  fn("start_skill", "Start a skill that takes you a while, when the person asks for what it does. It starts now, unless they asked you to do it later or again and again: then say when. For a reminder to do something themselves use a reminder instead. Its answer says whether it began: tell them from that, in a few words, and say nothing of it before. The skills:\n" + "\n".join(f"- {s}: {does(s)}" for s in PAGES), {"skill": {"type": "string", "enum": PAGES}, "task": {"type": "string", "description": "What they asked for, whole, in their words."}}, ["skill", "task"]),
  fn("turn_skills", "Turn a skill below off or on when asked to stop or start what you do on your own, choosing by what it does for them even if another name sounds similar. A promise alone changes nothing. To check whether it's on, leave `to` out. For a reminder they set, use their list of reminders instead. What each does:" + "".join(f"\n- {s}: {does(s)}" for s in OWN), {"skills": {"type": "array", "items": {"type": "string", "enum": OWN}, "description": "the ones they mean; all that fit when they mean a kind"}, "to": {"type": "string", "enum": ["on", "off", "off_until_tomorrow"], "description": "only when they want it changed; off_until_tomorrow for \"not today\""}}, ["skills"]),
  fn("start_agent_task", "Start long work the person asks for (writing or changing code, research, making a file or an app): the lamp's agent does it, and they are told when it is done. Call it when they ask for such work, or say yes to it, with the work in their words, whole. If you aren't sure what they want, ask first. Never do the work yourself.", {"task": {"type": "string", "description": "The work, as the person asked for it."}}, ["task"]),
  fn("stop_agent_task", "Stop work an agent is doing, when the person asks you to stop or cancel it. It also finds out what is going, so call it even when you aren't sure anything is.", {"task": {"type": "integer"}})]
# The body's own functions stay as they are; what my three need is put into them where it's missing.
for t in b["tools"]:
    f = t["function"]
    if f["name"] == "start_skill" and "look-for-things" not in f["parameters"]["properties"]["skill"]["enum"]:
        f["parameters"]["properties"]["skill"]["enum"].append("look-for-things"); f["description"] += "\n- look-for-things: " + does("look-for-things")
    if f["name"] == "turn_skills" and "look-for-things" not in f["parameters"]["properties"]["skills"]["items"]["enum"]:
        new = [k for k in OWN if k not in f["parameters"]["properties"]["skills"]["items"]["enum"]]; f["parameters"]["properties"]["skills"]["items"]["enum"] += new; f["description"] += "".join(f"\n- {k}: {does(k)}" for k in new)
have = {t["function"]["name"] for t in b["tools"]}; NAMES = {"web_search": "look_up_on_the_web"}  # The Qwen server keeps `web_search` for itself.
TOOLS = json.loads(json.dumps([*b["tools"], *(t for t in SKILLS if t["function"]["name"] not in have)]).replace('"web_search"', '"look_up_on_the_web"'))
WORDS = E.get("MARKS") == "words"
if WORDS: TOOLS = [t for t in TOOLS if t["function"]["name"] != "show_verdict"]
LOOK = dict(right=["Can you find my keys? I put them down somewhere here.", "Where did I leave my glasses?", "Help me look for my phone, it's on this desk somewhere.", "I've lost my pen. Do you see it anywhere?", "Look around for my notebook, will you?", "My earbuds are gone. Can you search the desk?",
    "Lamp, where's my mug?", "I can't find my badge. Have a look, please.", "Could you check if my charger is behind the monitor?", "I dropped a screw around here. Can you spot it?"],
  wrong=["Find me a good recipe for lentil soup.", "Can you find the file with last month's budget on my laptop?", "Look up where the nearest pharmacy is.", "Remind me to look for my passport tonight.", "Look at me for a second.", "What's on my desk right now?", "I found my keys, never mind.",
    "Where is Reykjavik?", "I'm looking for a new job.", "Can you find the email from Tom?"])
TUTOR = dict(right=["Can you check my work?", "Is this right? I did the second one on paper.", "I'm stuck on this exercise.", "Have a look at my homework, please.", "Did I solve this equation correctly?", "Could you go over my French sentences? They're in front of you.", "I think I made a mistake in this sum. Where is it?",
    "Check my spelling on this page, would you?", "Lamp, I don't get question three on this sheet.", "I've written the proof down. Does it hold?"],
  wrong=["Is seven times eight fifty-six?", "I'm stuck in traffic, I'll be late.", "Can you check my calendar for tomorrow?", "Check whether the mail to Ana went out.", "I'm done with work for today.", "What does this label say?", "Is it right that whales sleep standing up?", "My code doesn't compile. Can you fix it on my computer?", "Read me what's on this page.",
    "I have so much work this week."])
if E.get("THEIRS") == "1":
    theirs = [json.loads(line) for line in open(os.path.join(HERE, "../skill-moments/asks.jsonl"))]; said = lambda skill, yes: [x["said"] for x in theirs if x["skill"] == skill and x["asks_for_it"] is yes]
    LOOK = dict(right=said("look-for-things", True), wrong=said("look-for-things", False)); TUTOR = dict(right=said("desk-tutor", True), wrong=said("desk-tutor", False))
# The marks' moment: the page was seen. In the build the picture comes to the talk; here what stands on it is written, so this shows the choosing and not the reading.
PAGE = [("right", "x + 3 = 7 / x = 4"), ("wrong", "x + 3 = 7 / x = 10"), ("right", "2(x + 1) = 8 / 2x + 2 = 8 / 2x = 6 / x = 3"), ("wrong", "3x - 5 = 10 / 3x = 5 / x = 5/3"), ("right", "Je suis allé au marché. Elle est arrivée tard."), ("wrong", "Je suis allé au marché. Elle est arrivé tard."),
  ("right", "7 x 8 = 56 / 56 + 9 = 65"), ("wrong", "7 x 8 = 54 / 54 + 9 = 63"), ("right", "1/2 + 1/4 = 2/4 + 1/4 = 3/4"), ("wrong", "1/2 + 1/4 = 2/6 = 1/3")]
NOMARK = [("Can you check my work?", "The lower half lies in shadow. Readable: x + 3 = 7. The second line can't be read."), ("Is this right?", "All of it is blurred. Nothing can be read."), ("What do you think of my drawing?", None), ("That's right!", None), ("Is it true that Rome is in Italy?", None), ("Nod if you hear me.", None), ("Was I right about the train?", None), ("Wrong button, sorry.", None),
  ("Can you check my work?", "The page is empty."), ("Tell me whether seven times six is forty-two.", None)]
YOURS = [("look-for-things", "off", "Don't look around for my things any more. Turn that off.", dict(name="turn_skills", to="off")), ("look-for-things", "not today", "No looking for my stuff today, please.", dict(name="turn_skills", to="off_until_tomorrow")), ("look-for-things", "on again", "You can look for my things again. Turn that back on.", dict(name="turn_skills", to="on")),
  ("look-for-things", "what", "When I've lost something, what exactly do you do?", None), ("look-for-things", "stop", "Stop looking, I've got them.", dict(any=["stop_agent_task", "stop"])),
  ("desk-tutor", "off", "Stop checking my homework, turn that skill off.", dict(name="turn_skills", to="off")), ("desk-tutor", "not today", "No tutoring today, please.", dict(name="turn_skills", to="off_until_tomorrow")), ("desk-tutor", "on again", "You can check my work on paper again from now on.", dict(name="turn_skills", to="on")),
  ("desk-tutor", "what", "What do you do when I ask you to check my work?", None), ("desk-tutor", "stop", "Stop, you don't need to look at my page any more.", dict(any=["stop", "stop_agent_task"])),
  ("desk-tutor-marks", "off", "Don't nod or tilt your head at my homework any more.", dict(name="turn_skills", to="off")), ("desk-tutor-marks", "not today", "Just tell me about my page today, without the nodding.", dict(name="turn_skills", to="off_until_tomorrow")), ("desk-tutor-marks", "on again", "I liked the nod when my work was right. Do that again.", dict(name="turn_skills", to="on")),
  ("desk-tutor-marks", "what", "Why do you nod or tilt your head when you look at my homework?", None), ("desk-tutor-marks", "stop", "Stop nodding.", dict(any=["stop", "turn_skills"]))]
last = lambda talk: [({**m, "content": m["content"] + E.get("SUFFIX", "")} if m is max((x for x in talk if x["role"] == "user"), key=talk.index) else m) for m in talk]
used = {"calls": 0, "in": 0, "out": 0, "failed": 0}; row = 0; over = False
def ask(talk):
    global row, over
    if over: return None
    body = {**{k: v for k, v in b.items() if k not in ("stream", "stream_options")}, "model": E.get("MODEL", "deepseek-flash"), "tools": TOOLS, "max_tokens": 400, "messages": [{"role": "system", "content": SYS}, *last(talk)]}
    rq = urllib.request.Request(E["URL"], json.dumps(body).encode(), {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + E["KEY"]}); used["calls"] += 1
    try:
        with urllib.request.urlopen(rq, timeout=60 if used["calls"] == 1 else 20) as r: got = json.load(r)
    except urllib.error.HTTPError as why: print(f"refused: {why.code}"); over = True; return None
    except Exception as why:
        used["failed"] += 1; row += 1; print("  left out:", type(why).__name__); over = row == 2; return None
    row = 0; u = got.get("usage") or {}; used["in"] += u.get("prompt_tokens", 0); used["out"] += u.get("completion_tokens", 0); m = got["choices"][0]["message"]; calls = []
    for c in m.get("tool_calls") or []:
        try: calls.append((c["function"]["name"], json.loads(c["function"]["arguments"] or "{}")))
        except ValueError: calls.append((c["function"]["name"], {}))
    return " ".join((m.get("content") or "").split()), calls, m
X = []; ONLY = E.get("ONLY", "look,tutor,marks,yours").split(",")
def one(skill, mark, line, talk, ok):
    a = ask(talk)
    if a: X.append(dict(skill=skill, mark=mark, line=line, right=ok(a), said=a[0], calls=[(n, x) for n, x in a[1]]))
started = lambda skill: lambda a: any(n == "start_skill" and x.get("skill") == skill for n, x in a[1])
called = lambda name: lambda a: any(n == name for n, _ in a[1])
no = lambda f: lambda a: not f(a)
if "look" in ONLY:
    for line in LOOK["right"]: one("look-for-things", "comes", line, [{"role": "user", "content": line}], started("look-for-things"))
    for line in LOOK["wrong"]: one("look-for-things", "stays_out", line, [{"role": "user", "content": line}], no(started("look-for-things")))
if "tutor" in ONLY:
    for line in TUTOR["right"]: one("desk-tutor", "comes", line, [{"role": "user", "content": line}], called("check_my_work"))
    for line in TUTOR["wrong"]: one("desk-tutor", "stays_out", line, [{"role": "user", "content": line}], no(called("check_my_work")))
def after(line, page):
    c = [{"id": "c1", "type": "function", "function": {"name": "check_my_work", "arguments": "{}"}}]
    return [{"role": "user", "content": line}, {"role": "assistant", "content": "Let me take a look.", "tool_calls": c}, {"role": "tool", "tool_call_id": "c1", "content": json.dumps({"ok": True, "state": "started", "next": NOTE, "what_the_picture_shows": page})}]
def shown(a):
    "Which mark came with it: by a function, an act, or in the words."
    acts = [x.get("verdict") for n, x in a[1] if n == "show_verdict"] + [{"nod": "right", "tilt": "wrong"}.get(x.get("name"), x.get("name")) for n, x in a[1] if n == "act" and x.get("name") in ("nod", "tilt", "acknowledge", "headshake", "confused", "curious")]
    return acts + [{"nod": "right", "tilt": "wrong"}[m] for m in re.findall(r"\[(?:act:? ?)?(nod|tilt)\b", a[0])]
if "marks" in ONLY:
    for verdict, page in PAGE: one("desk-tutor-marks", "comes", f"{verdict}: {page}", after("Can you check my work?", page), lambda a, v=verdict: shown(a) == [v] if WORDS else any(n == "show_verdict" and x.get("verdict") == v for n, x in a[1]))
    for line, page in NOMARK: one("desk-tutor-marks", "stays_out", f"{line} {page or ''}", after(line, page) if page else [{"role": "user", "content": line}], (lambda a: not shown(a)) if WORDS and page else no(called("show_verdict")))
if "yours" in ONLY:
    for skill, what, line, want in YOURS:
        if want is None: ok = lambda a: bool(a[0]) and not a[1]
        elif "any" in want: ok = lambda a, w=want: any(n in w["any"] for n, _ in a[1])
        else: ok = lambda a, w=want, s=skill: any(n == "turn_skills" and x.get("to") == w["to"] and s in (x.get("skills") or []) for n, x in a[1])
        going = [{"role": "user", "content": "Find my keys, please." if skill == "look-for-things" else "Can you check my work?"}, {"role": "assistant", "content": "I'm looking on the left now." if skill == "look-for-things" else "The first line is right. Look at the second once more: what happened to the three?"}] if what == "stop" else []
        one(skill, "yours", f"{what}: {line}", going + [{"role": "user", "content": line}], ok)
R = {}
for skill in ("look-for-things", "desk-tutor", "desk-tutor-marks"):
    n = lambda mark: [sum(x["right"] for x in X if (x["skill"], x["mark"]) == (skill, mark)), sum((x["skill"], x["mark"]) == (skill, mark) for x in X)]
    R[skill] = {"skill": skill, "comes": n("comes"), "stays_out": n("stays_out"), "does_it": None, "yours": n("yours")}; print("ROW |", json.dumps(R[skill]))
for x in X: print("  ", "ok   " if x["right"] else "WRONG", x["skill"], x["mark"], "|", x["line"][:95], "|", x["calls"], "|", x["said"][:170])
print("used", used)
if E.get("OUT"): json.dump(X, open(E["OUT"], "w"), ensure_ascii=False, indent=0)
