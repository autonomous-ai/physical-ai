"""The sixteen tools of contract 0.188 as settled (#12831, 8053091208); each line for the model from first-hey's paper before it (8052371124), as the settled text has none, and a skill list of one line each.
The one-line skill words and the light's names are this test's own: the paper has none yet. Both minds read this one list."""
import json
T = json.load(open("base.json")); MOVES = T["moves"] + ["lower", "sit"]
S = lambda d="", **k: {"type": "string", **({"description": d} if d else {}), **k}
LIGHTS = ["on", "off", "brighter", "dimmer", "warmer", "cooler", "white", "warm", "orange", "yellow", "red", "pink", "purple", "blue", "cyan", "green", "1", "2", "3", "4", "5"]
LIST = [  # name, line, inputs, needed, only for a person's own line
 ("move", "Make one or more of your own moves, in order. `stand`, `lower` and `sit` set your height.", {"moves": {"type": "array", "items": S(enum=MOVES)}}, ["moves"], 0),
 ("look", "Turn your head there and see.", {"at": S(enum=["left", "right", "desk", "person", "wall"])}, ["at"], 0),
 ("light", "Your own light. Without seconds it stays: for when somebody asks for it.", {"to": S(enum=LIGHTS), "seconds": {"type": "integer"}}, ["to"], 0),
 ("stop", "End what you say and do, or a piece of work.", {"task": S("one piece of work, if only that should end")}, [], 0),
 ("see", "What is in front of you now, with no move.", {}, [], 0),
 ("remember_face", "Know this person again. Only when they ask.", {}, [], 1),
 ("forget_face", "Forget this person's face. Only when they ask.", {}, [], 1),
 ("recall", "Look up what you remember, by subject or day.", {"about": S(), "day": S()}, [], 0),
 ("remember", "Keep what a person asks you to keep.", {"text": S()}, ["text"], 1),
 ("correct", "Put right something you remember.", {"text": S(), "instead": S()}, ["text", "instead"], 1),
 ("forget", "Forget something for good. Only when clearly asked.", {"words": {"type": "array", "items": S()}}, ["words"], 1),
 ("web_search", "What you can't know yourself: weather, news, a price.", {"query": S()}, ["query"], 0),
 ("timer", "Timers and reminders.", {"op": S(enum=["set", "change", "cancel", "snooze", "list"]), "id": S(), "text": S(), "seconds": {"type": "integer"}, "time": S(), "day": S(), "every": S(), "weekday": S(), "hours": {"type": "integer"}, "minutes": {"type": "integer"}, "from": S(), "to": S(), "zone": S()}, ["op"], 0),
 ("start_task", "Hand over a skill, or longer work.", {"skill": S("one of your skills, by its name"), "task": S("longer work, when no skill is meant for it"), "words": S("what the person said"), "offer": S("an offer they said yes to")}, [], 0),
 ("status", "Read what is set up.", {"of": S(enum=["accounts", "computer", "reports", "settings"])}, ["of"], 0),
 ("set_setting", "Voice, language, volume, reports, watching the desk. Only when asked.", {"name": S(enum=["volume", "language", "voice", "reports", "watching_desk", "work_goes_to", "tell_others_i_was_here", "ask_my_name"]), "value": S("volume: 0 to 100, louder, quieter, mute or unmute; reports: off; watching_desk: on or off")}, ["name", "value"], 1)]
SKILLS = [("ask-grok", "What people on X are saying, and what is happening right now."), ("calendar", "Read their calendar: what is on today, tomorrow or another day."), ("dance", "Dance: calm, upbeat or jazzy."),
 ("desk-tutor", "Look at the paper they are working on and help them check it."), ("guard-mode", "Keep an eye on the desk while they are out, and text them if somebody comes."), ("light-show", "A show of colours: party, music or calm."),
 ("look-for-things", "Find something on or near the desk: keys, glasses, a phone."), ("mail", "Read who has written to them."), ("point-light", "Put your light on one thing on the desk."),
 ("prepare-unplug", "Fold up safely before they unplug you."), ("use-the-lamp", "How you work: what you can do, how to link an account, what a button does."), ("who-was-here", "Whether anybody was at the lamp while they were away.")]
TOOLS = [{"type": "function", "function": {"name": n, "description": d, "parameters": {"type": "object", "properties": p, "required": r}}} for n, d, p, r, _ in LIST]
TOLD = "Your skills. Each is started with start_task, by its name:\n" + "\n".join(f"- {n}: {d}" for n, d in SKILLS)
FACTS = ("It is 10:42 on Thursday morning.", "Your light is on: warm white, at half.", "A timer is running: tea, 4 min left.", "Work you handed over 12 min ago is still going: the research on trains to Hanoi.")

# The same sixteen and the same inputs, some lines said more fully: what each miss of the first run asked for. No rule in it, only what the tool holds.
WORDS = {"status": "Look up what is set up and allowed on you: whether your camera is on and whose face you may read, your volume, voice and language, whether reports go out about you and who turned them off, their linked accounts, and which computers are on, signed in, and have agents that can work.",
 "timer": "Timers and reminders. `seconds` is how long from now, ten minutes is 600; `time` is a time of day; `every`, `every_hours` and `every_minutes` are for one that comes again and again.",
 "forget": "Forget something for good, by the one to three words that name it. Only when clearly asked.",
 "start_task": "Hand over a skill from your list, or longer work: research, writing, code. How it goes is told in the moment. `about` is the number of work under way, to add something to it."}
OFWORDS = {"accounts": "their linked accounts", "computer": "their computers and the agents on them", "usage_reports": "the reports about how you run, that go to your makers", "settings": "camera, faces, volume, voice, language"}
import copy
WORDED = copy.deepcopy(TOOLS)
for t in WORDED:
    f = t["function"]; f["description"] = WORDS.get(f["name"], f["description"])
    if f["name"] == "status": f["parameters"]["properties"]["of"]["description"] = "; ".join(f"{k}: {v}" for k, v in OFWORDS.items())
# The names as first-hey settled them after the first round (8053873758): a time that comes back says "every", and the reports that go to the makers are "usage reports".
by = {t["function"]["name"]: t["function"]["parameters"]["properties"] for t in WORDED}
by["timer"]["every_hours"], by["timer"]["every_minutes"] = by["timer"].pop("hours"), by["timer"].pop("minutes"); by["start_task"]["about"] = S()
for p in (by["status"]["of"], by["set_setting"]["name"]): p["enum"] = ["usage_reports" if x == "reports" else x for x in p["enum"]]
by["set_setting"]["value"]["description"] = by["set_setting"]["value"]["description"].replace("reports: off", "usage_reports: off")
SETTLED = [(n, next(t["function"]["description"] for t in WORDED if t["function"]["name"] == n), by[n], r, own) for n, _, _, r, own in LIST]
SKILLWORDS = {"ask-grok": "What people on X say about something, with their own linked account. Anything else to look up is web_search.", "point-light": "Find a thing on the desk and put your light right on it.", "who-was-here": "Read your record of who was at the lamp while they were away: when, and for how long.", "desk-tutor": "Look at the paper they are working on, a page, sums, an exercise, and help them check it."}
TOLD_WORDED = "Your skills. Each is started with start_task, by its name:\n" + "\n".join(f"- {n}: {SKILLWORDS.get(n, d)}" for n, d in SKILLS)

# For the thinking: what section 4 lets it do, and that a tool goes by its own name.
THINKWORDS = {**WORDS, "light": "Your own light, for so many seconds; then it is as it was.", "look": "Turn your head there; the next moment shows what is there.", "web_search": "Look up what you can't know yourself: why something is so, the weather, news, a price.",
 "start_task": "Start a skill from the list above, by its name there. The tools here go by their own names. Longer work is offered to them first."}

# What the second round left of the fuller lines (25 Dec, 10:00): only `status` and `timer` keep their gain on lines nobody tuned on. NARROW: the contract's lines, those two, and the settled names.
NARROW = copy.deepcopy(WORDED)
for t in NARROW:
    f = t["function"]
    if f["name"] not in ("status", "timer"): f["description"] = next(d for n, d, *_ in LIST if n == f["name"])
# KEPT: NARROW, and `remember` says the one fact it left out: that saying so keeps nothing.
KEPT = copy.deepcopy(NARROW); next(t for t in KEPT if t["function"]["name"] == "remember")["function"]["description"] = "Keep a fact a person gives you to keep, in whatever words they say it. Only this keeps it: to say that you will keep it keeps nothing."
def of_catalog(path):
    """Builder #2's one list, `sdk/python/src/pai/catalog.json`: `tools`, each with `lines.talk` (before 64c7880325 one `line`) and `inputs.talk`."""
    C = json.load(open(path))["tools"]; C = list(C.values()) if isinstance(C, dict) else C
    return [{"type": "function", "function": {"name": t["name"], "description": (t.get("lines") or {}).get("talk") or t.get("line"), "parameters": t["inputs"]["talk"]}} for t in C if (t.get("inputs") or {}).get("talk")]
def more_told(now):
    """Two true facts more, in the moment: a timer's id, and that work under way tells its own end."""
    for a, b in ((FACTS[2], "A timer is running: tea, 4 min left (id t-1)."), (FACTS[3], FACTS[3] + " You are told by yourself the moment it ends or asks something; until then there is no more to know of it.")):
        assert now.count(a) == 1, a; now = now.replace(a, b)
    return now
def next_told(now):
    """The facts in the next build's words: Brain Loop's one function for both minds (mind/src/now.rs, c432cd42ce) and World's timers ahead (14c1f75b0b). The JSON loses what the words tell."""
    for a, b in (('"here":{"since_us":1000000000,"someone":true}', '"here":{"someone":true}'), (',"self":{"posture":{"share":100,"stand":"standing"}}', ""), ("You are standing at your full height.", "Your body: standing, 100% up, for 2 h 30 min."),
                 (FACTS[2], 'Timers and reminders that are set:\n- "tea": a timer, 4 min 10 s left, at 10:46 on 2026-12-24 (id 12)')):
        assert now.count(a) == 1, (now.count(a), a); now = now.replace(a, b)
    return now
def only_the_call(now):
    """One true fact more, where the talk is told to call: that words alone change nothing."""
    a = "one of your functions does, you call it, and a few words go with it."; assert now.count(a) == 1
    return now.replace(a, a + " Only the call does it: when you just say it, nothing has changed.")
