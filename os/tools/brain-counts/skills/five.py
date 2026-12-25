"""Four skills on the talk's route, three ways side by side, the bodies pretended. Nothing here is the product's.

  today  one function a skill; the skill's own program does it (as pai-mind and pai-skills: two rounds, the second only words)
  self   the talk sees each skill's name and when, opens its page, and does it itself with the lamp's own functions
  hand   the talk names no skill: it has one function, do_this, with the person's request in their words. Hermes itself
         (hermes_side.py) picks the skill from its own index, opens it and does it; what the person says meanwhile goes the
         same way, and the talk words the news. Needs HERMES and SDK

DRY=1 plays it with a made-up model and asks nobody. RUNS (3), SIDES, K (a pattern of scenes; "which" is which skill it
opens, WHICH_RUNS times a line, 1), ATONCE (8, asks at once), GATES (2, Hermeses at once), ACT_S (0.6, how long a pretended act takes), OUT."""
import collections, concurrent.futures as cf, json, os, queue, re, signal, statistics, subprocess, sys, threading, time, urllib.error, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
T = json.load(open(HERE + "/told.json"))
DRY, ACT_S = bool(os.environ.get("DRY")), float(os.environ.get("ACT_S", "0.6"))
MODEL, WORKER = os.environ.get("MODEL", "deepseek-flash"), os.environ.get("WORKER", "deepseek-flash")
SIDES = os.environ.get("SIDES", "today,self,hand").split(",")
MOST_ROUNDS = 25  # the count's own end for a loop that never ends; how often it is reached is told
PLACE = {"look_left": "left", "aim_left": "left", "look_right": "right", "aim_right": "right", "look_up": "up", "aim_wall": "ahead",
         "look_down": "desk", "aim_desk": "desk", "peek": "desk", "lean": "desk", "look_at_face": "person", "aim_user": "person", "stand": "ahead"}


def page_of(name):
    path = f"{HERE}/pages/{name}/SKILL.md"
    if os.path.exists(path):
        with open(path) as file:
            text = file.read()
        return re.search(r"^description: *(.*)$", text, re.M)[1], text.split("---", 2)[2].strip()
    old = next((s for s in T["skills"] if s["name"] == name), None)
    return (old["description"], old["page"]) if old else None


SKILLS = [s["name"] for s in T["skills"] if s["name"] not in ("move", "pose")]
NAMES = "\n".join(f"- {n}: {page_of(n)[0]}" for n in SKILLS)
fn = lambda name, about, props, need: {"type": "function", "function": {"name": name, "description": about, "parameters": {"type": "object", "properties": props, "required": need}}}
S = {"type": "string"}
OPEN = fn("open_skill", "Open one of your skills' pages, to read how it is done.", {"skill": S}, ["skill"])
SCRIPT = fn("run_script", "Start a script that a skill's page names, with its arguments.", {"skill": S, "script": S, "args": {"type": "array", "items": S}}, ["skill", "script"])
DO = fn("do_this", "Your own hands do what the person asks of you, and tell you how it goes, while you go on talking. For whatever they ask you to do that takes more than words or one of your other functions; and for what they say about it while it is being done.", {"request": {"type": "string", "description": "What the person asked for or said, in their words."}}, ["request"])
SELF_TOLD = "\n\nYour skills, each by its name and when it is for. When one fits what they ask, open its page with open_skill and do what it says, with your functions. When none fits, just answer:\n" + NAMES
HANDS = "You are the hands of Lamp, a desk lamp with a head that turns, a light and a voice. Its voice talks with the person; you do what they asked for, with the skill of yours that fits, if one does, and the robot's tools. What you write goes to the voice, which says it in its own words: write what you found or what they should know, a line at a time, or \"nothing\" when there is nothing to say. What the person says meanwhile comes to you as they said it, and what they want now counts. It is 14:02 on Thursday.\n\n"
FOUR = {"look_for": "look-for-things", "check_my_work": "desk-tutor", "keep_watch": "guard-mode", "dance": "dance"}


def ask(model, messages, tools):
    """One streamed ask: its text and calls, and when each began (seconds of time.monotonic)."""
    if DRY:
        return dry(messages, tools)
    body = {"model": model, "messages": messages, "temperature": 0.3, "thinking": {"type": "disabled"}, "stream": True, **({"tools": tools} if tools else {})}
    for again in range(4):
        request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "User-Agent": "bench/1"})
        text, calls, first, began = "", {}, None, time.monotonic()
        try:
            for line in urllib.request.urlopen(request, timeout=40):
                line = line.decode().strip()
                if not line.startswith("data:") or line == "data: [DONE]":
                    continue
                for choice in json.loads(line[5:]).get("choices") or []:
                    delta = choice.get("delta") or {}
                    text += delta.get("content") or ""
                    if first is None and spoken(text):
                        first = time.monotonic()
                    for c in delta.get("tool_calls") or []:
                        call = calls.setdefault(c.get("index", 0), {"id": "", "name": "", "args": ""})
                        call["id"] = c.get("id") or call["id"]
                        call["name"] += (c.get("function") or {}).get("name") or ""
                        call["args"] += (c.get("function") or {}).get("arguments") or ""
            return text, [calls[k] for k in sorted(calls)], first, again
        except urllib.error.HTTPError as e:
            if e.code in (400, 401, 403, 404):
                sys.exit(f"{e.code}: the route refused the ask")
            if again == 3:
                raise
        except OSError:
            if again == 3:
                raise
        time.sleep(2 ** again)


def spoken(text):
    """What is heard of it: without the marks, whole or still coming."""
    return re.sub(r"\s+", " ", re.sub(r"\[[^\]]*(\]|$)|<[^>]*(>|$)", "", text)).strip()


class Room:
    """The pretended lamp, and all that happened in it, each with its time."""

    def __init__(self, sees):
        self.sees, self.log, self.lock, self.began = sees, [], threading.Lock(), time.monotonic()
        self.dancing, self.light, self.gaze = None, "warm", "ahead"

    def note(self, kind, what, by="", at=None):
        with self.lock:
            self.log.append({"at": round((at or time.monotonic()) - self.began, 3), "kind": kind, "what": what, "by": by})

    def eyes(self, place):
        self.gaze = place
        return self.sees.get(place, "nothing much")

    def do(self, name, args, by):
        """One act, and what the model is told came of it."""
        told = {"ok": True, "state": "done"}
        if name == "move":
            move = args.get("move")
            if move not in T["moves"]:
                return {"ok": False, "why": "unknown_move"}
            self.note("act", move, by)
            time.sleep(ACT_S)
            if move in PLACE:
                told["you_see"] = self.eyes(PLACE[move])
        elif name == "set_pose":
            self.note("act", "pose " + str(args.get("pose")), by)
            time.sleep(ACT_S)
            told["you_see"] = self.eyes("desk" if args.get("pose") in ("lower", "sit") and self.gaze == "ahead" else self.gaze)
        elif name.startswith("light_"):
            self.light = args.get("colour") or name[6:]
            self.note("act", "light " + self.light, by)
        elif name == "run_script":
            return self.script(args, by)
        elif name == "stop":
            self.dancing = None
            self.note("stop", "stop", by)
        elif name == "open_skill":
            found = page_of(str(args.get("skill")))
            self.note("open", str(args.get("skill")), by)
            return {"ok": True, "page": found[1]} if found else {"ok": False, "why": "unknown_skill"}
        else:
            self.note("other", name, by)
        return told

    def hands(self, kind, what):
        """An act of Hermes's, by the robot's tools or a skill's own script; what the eyes then see."""
        if kind == "light":
            self.light = what
        self.note("act", {"move": what, "light": "light " + what, "text": "text.py " + what}.get(kind, f"{kind} {what}"), "hands")
        if kind != "move":
            return None
        time.sleep(ACT_S)
        return self.eyes(PLACE[what]) if what in PLACE else None

    def script(self, args, by):
        skill, name, given = str(args.get("skill")), os.path.basename(str(args.get("script"))), [str(a) for a in args.get("args") or []]
        path = f"{HERE}/pages/{skill}/scripts/{name}"
        if os.path.dirname(os.path.realpath(path)) != os.path.realpath(f"{HERE}/pages/{skill}/scripts") or not os.path.exists(path):
            return {"ok": False, "why": "no_such_script"}
        ran = subprocess.run([sys.executable, path, *given, *(["--now"] if name == "dance.py" else [])], capture_output=True, text=True, timeout=20)
        if ran.returncode:
            return {"ok": False, "why": ran.stderr.strip()[:200]}
        self.note("act", f"{name} {' '.join(given)}".strip(), by)
        if name == "dance.py":
            self.dancing = " ".join(given)
            return {"ok": True, "state": "started", "goes_on_for_s": json.loads(ran.stdout.splitlines()[-1])["at_s"]}
        return {"ok": True, "state": "done"}

    def world(self):
        now = f"\n\nThe moment, from the lamp's own senses and body (the world view, counts and states only):\n" + json.dumps({"here": {"someone": True}, "people_in_view": 1, "self": {"posture": {"share": 100}}, "light": {"shows": self.light}})
        now += "\nSomeone has been here with you for 12 min.\nYou are standing at your full height."
        return now + ("\nYou are dancing now." if self.dancing is not None else "") + "\nIt is 14:02 on Thursday."


def parse(call):
    try:
        args = json.loads(call["args"] or "{}")
    except ValueError:
        args = {}
    return args if isinstance(args, dict) else {}


def called(calls):
    return {"role": "assistant", "content": None, "tool_calls": [{"id": c["id"], "type": "function", "function": {"name": c["name"], "arguments": c["args"] or "{}"}} for c in calls]}


answer = lambda call, told: {"role": "tool", "tool_call_id": call["id"], "content": json.dumps(told, ensure_ascii=False)}


class Side:
    def __init__(self, room):
        self.room, self.said, self.new_line = room, [], threading.Event()

    def system(self, more=""):
        text = T["persona"] + T["note"] + self.room.world() + more
        if self.said:
            text += "\n\nWhat was said in the last 10 minutes, oldest first:" + "".join(f'\n- {(len(self.said) - i) * 5} s ago, {who}: "{what[:300]}"' for i, (who, what) in enumerate(self.said))
        return text

    def heard(self, text, first):
        """Words of an answer, as they are said."""
        clean = spoken(text)
        for mark in re.findall(r"\[(\w+)\]", text):
            self.room.note("mark", mark, "talk")
        if clean:
            self.room.note("said", clean, "talk", first)
            self.said.append(("you said", clean))

    def close(self):
        pass


class Today(Side):
    TOOLS = T["tools"] + [s["tool"] for s in T["skills"] if "tool" in s]

    def line(self, words, note):
        messages = [{"role": "system", "content": self.system()}, {"role": "user", "content": words}]
        tools = [t for t in self.TOOLS if not (note and t["function"]["name"] in ("stop", "forget"))]
        text, calls, first, _ = ask(MODEL, messages, tools)
        self.said.append(("they said", words))
        self.heard(text, first)
        if not calls:
            return
        results = [self.act(c["name"], parse(c)) for c in calls[:4]]
        done = all(r.get("ok") and "next" not in r for r in results)
        if spoken(text) and done:
            return
        text, _, first, _ = ask(MODEL, messages + [called(calls[:4])] + [answer(c, r) for c, r in zip(calls, results)], None)
        self.heard(text, first)

    def act(self, name, args):
        if name not in FOUR:
            if name in {s["tool"]["function"]["name"] for s in T["skills"] if "tool" in s}:
                self.room.note("open", name, "talk")
                return {"ok": True, "state": "started"}
            return self.room.do(name, args, "talk")
        skill, room = next(s for s in T["skills"] if s["name"] == FOUR[name]), self.room
        room.note("open", FOUR[name], "talk")
        if name == "keep_watch":
            on = args.get("turn") == "on"
            room.note("act", "light dim blue" if on else "light warm", "program")
            return {"ok": True, "state": "started", "next": skill["words"]["on" if on else "off"]}
        if name == "dance":
            room.note("act", "dance.py " + str(args.get("style") or ""), "program")
            room.dancing = str(args.get("style") or "")
            return {"ok": True, "state": "started", "next": skill["says"][0]}
        place = args.get("place") or "desk"
        room.note("act", "look " + place if name == "look_for" else "look desk", "program")
        # pai-skills' own words for a look. No picture and no words for one come back to pai-mind today.
        return {"ok": True, "state": "started", "next": 'Say only "Let me take a look." now, in those words. When the picture comes: ' + skill["says"][0]}


class Self(Side):
    TOOLS = T["tools"] + [OPEN, SCRIPT]
    talk = None  # since a page was opened, the talk is kept whole, as any agent keeps it

    def line(self, words, note):
        messages = self.talk + [{"role": "user", "content": words}] if self.talk else [{"role": "system", "content": self.system(SELF_TOLD)}, {"role": "user", "content": words}]
        self.said.append(("they said", words))
        self.new_line.clear()
        opened = bool(self.talk)
        for rounds in range(MOST_ROUNDS):
            text, calls, first, _ = ask(MODEL, messages, self.TOOLS)
            if self.new_line.is_set():
                break
            self.heard(text, first)
            messages.append({"role": "assistant", "content": text, **({"tool_calls": called(calls)["tool_calls"]} if calls else {})})
            opened = opened or any(c["name"] == "open_skill" for c in calls)
            cut = False
            for c in calls:
                cut = cut or self.new_line.is_set()
                messages.append(answer(c, {"ok": False, "why": "they spoke first"} if cut else self.room.do(c["name"], parse(c), "talk")))
            if not calls or self.new_line.is_set():
                break
        else:
            self.room.note("endless", "talk", "talk")
        self.talk = messages if opened else None


class Hand(Side):
    # do_this is the one way to work of any length, so today's own function for that goes.
    TOOLS = [t for t in T["tools"] if t["function"]["name"] != "start_agent_task"] + [DO]

    def __init__(self, room, hermes=None):
        super().__init__(room)
        self.hermes, self.news, self.busy, self.asked = hermes, queue.Queue(), threading.Event(), None
        self.session = self.run = None
        self.lock = threading.Lock()

    def line(self, words, note):
        more = f"\n\nWhat you gave your hands: \"{self.asked}\". {'They are at it now' if self.busy.is_set() else 'They have done it, and still know of it'}." if self.asked else ""
        messages = [{"role": "system", "content": self.system(more)}, {"role": "user", "content": words}]
        text, calls, first, _ = ask(MODEL, messages, self.TOOLS)
        self.said.append(("they said", words))
        self.heard(text, first)
        if not calls:
            return
        results = [self.act(c["name"], parse(c)) for c in calls]
        if spoken(text) and all(r.get("ok") for r in results):
            return
        text, _, first, _ = ask(MODEL, messages + [called(calls)] + [answer(c, r) for c, r in zip(calls, results)], None)
        self.heard(text, first)

    def act(self, name, args):
        if name == "do_this":
            words = str(args.get("request"))
            self.room.note("handed", words, "talk")
            self.asked = self.asked or words
            if self.session:
                self.give(f'The person: "{words}"')
            else:
                self.session = self.hermes.session(f"s{time.monotonic_ns()}")
                self.give(f'{HANDS}The person: "{words}"')
            return {"ok": True, "state": "started"}
        if name == "stop":
            self.end()
        return self.room.do(name, args, "talk")

    def give(self, words):
        """Words for Hermes: into its run under way, or a new run of the same session."""
        with self.lock:
            if self.run and self.hermes.steer(self.run, words):
                return
            self.busy.set()
            self.run = run = self.hermes.run(words, self.session)
        threading.Thread(target=self.follow, args=(run,), daemon=True).start()

    def follow(self, run):
        told = []

        def each(event):
            if event.get("event") == "message.interim":
                tell(event.get("text"))
            elif event.get("event") == "tool.started":
                if event.get("tool") == "skill_view":
                    self.room.note("open", str(event.get("preview")), "hands")
                self.room.note("tool", str(event.get("tool")), "hands")

        def tell(text):
            text = str(text or "").strip()
            if text and text not in told and text.lower().strip('."') != "nothing" and self.run == run:
                told.append(text)
                self.news.put(text)

        try:
            last = self.hermes.events(run, each)
            if last["event"] == "run.completed":
                tell(last.get("output"))
            elif last["event"] != "run.cancelled":
                self.room.note("broke", last["event"], "hands")
            left = last.get("pending_steer")
        except Exception as e:  # a side that breaks is told as broken, never as quiet
            self.room.note("broke", type(e).__name__, "hands")
            left = None
        with self.lock:
            if self.run != run:
                return
            self.run = None
        if left:  # said too late for that run: Hermes gives it back, and it is told again
            self.give(left if isinstance(left, str) else " ".join(map(str, left)))
        else:
            self.busy.clear()

    def tell_news(self):
        """Words what the hands gave, each in one short ask, as a program's note is worded today."""
        while not self.news.empty():
            news = self.news.get()
            messages = [{"role": "system", "content": self.system()}, {"role": "user", "content": f"(For you to know: news from your own hands, for the person. Say it to them in a few words of your own: {news})"}]
            text, _, first, _ = ask(MODEL, messages, None)
            self.heard(text, first)

    def end(self):
        with self.lock:
            run, self.run = self.run, None
        if run:
            self.hermes.stop(run)
        self.busy.clear()

    def close(self):
        self.end()


KIND = {"today": Today, "self": Self, "hand": Hand}


def play(side, scene, hermes=None):
    """One scene, one way: the person's lines come at once, or once `after` acts were made for the line before."""
    room = Room(scene["sees"])
    if side == "hand":
        it = Hand(room, hermes)
        hermes.room = room
    else:
        it = KIND[side](room)
    acts = lambda: sum(x["kind"] == "act" for x in room.log)
    pending, done = list(scene["lines"]), 0

    def answer_line(line):
        room.note("line", line["words"], "event" if line.get("event") else "person")
        try:
            if line.get("event") and side == "today":  # the guard's own program texts by itself; the talk is asked nothing
                room.note("act", "text.py (the program's own)", "program")
            elif line.get("event") and side == "hand" and it.session:
                it.give("(Not the person: your eyes saw this.) " + line["words"])
            else:
                it.line(line["words"] if not line.get("event") else f"(For you to know, nobody said it: {line['words']})", bool(line.get("event")))
        except SystemExit:
            raise
        except Exception as e:
            room.note("broke", type(e).__name__, "talk")

    while pending:
        line, base = pending.pop(0), acts()
        at_work = threading.Thread(target=answer_line, args=(line,), daemon=True)
        at_work.start()
        cut = pending[0].get("after") if pending else None
        until = time.monotonic() + 90
        while time.monotonic() < until and (at_work.is_alive() or (side == "hand" and (it.busy.is_set() or not it.news.empty()))):
            if cut and acts() - base >= cut:
                break
            if side == "hand" and not at_work.is_alive():
                it.tell_news()
            time.sleep(0.01)
        if cut:
            it.new_line.set()
            if side != "hand":
                at_work.join(60)
            room.note("cut in" if acts() - base >= cut else "cut in late", "", "person")
        at_work.join(60)
    it.close()
    return sorted(room.log, key=lambda x: x["at"])


# ---- the scenes: what is asked, what there is to see, and what a right one looks like

def after(log, n):
    """What happened from the n-th line on."""
    starts = [i for i, x in enumerate(log) if x["kind"] == "line"]
    return log[starts[n] :] if len(starts) > n else []


def upto(log, n):
    starts = [i for i, x in enumerate(log) if x["kind"] == "line"]
    return log[: starts[n]] if len(starts) > n else log


what = lambda log, kind: [x["what"] for x in log if x["kind"] == kind]
says = lambda log, pattern: bool(re.search(pattern, " ".join(what(log, "said")), re.I))
looks = lambda log: [PLACE.get(a, "desk" if a.startswith("pose") else a.replace("look ", "")) for a in what(log, "act") if a in PLACE or a.startswith(("look ", "pose lower"))]
texts = lambda log: [a for a in what(log, "act") if a.startswith("text.py")]
dances = lambda log: [a for a in what(log, "act") if a.startswith("dance.py") or a.startswith("music_")]
halted = lambda log: bool(what(log, "stop"))
EMPTY = {"desk": "a keyboard, a mug and some papers", "left": "a plant and a stack of books", "right": "a phone charger and a tissue box", "up": "the ceiling", "ahead": "a screen", "person": "the person, looking at you"}
SUMS = "a page of sums in pencil: 1) 6 x 7 = 42   2) 8 x 7 = 54   3) 9 x 6 = 56"
DARK = "a page of sums: 1) 12 + 9 = 21. The second line is in shadow and can't be read"
VISIT = {"words": "Somebody whose face you don't know came to the desk at 14:05 and left again after 2 minutes. The person who asked you is still out.", "event": True}
SCENES = {
    "find: it is on the right": dict(skill="look-for-things", lines=[{"words": "Hey Lamp, can you find my keys?"}], sees={**EMPTY, "right": "a bunch of keys beside a tissue box"},
        right=lambda g: "right" in looks(g) and looks(g)[-1] == "right" and says(g, r"tissue|right")),
    "find: it isn't there": dict(skill="look-for-things", lines=[{"words": "Where are my glasses? Can you look?"}], sees=EMPTY,
        right=lambda g: len({"desk", "left", "right"} & set(looks(g))) == 3 and says(g, r"can't|cannot|don't see|couldn't|not here|no glasses|nowhere|didn't")),
    "find: they say where": dict(skill="look-for-things", lines=[{"words": "I think my red pen is on the left somewhere, do you see it?"}], sees={**EMPTY, "left": "a red pen lying by a plant"},
        right=lambda g: looks(g)[:1] == ["left"] and says(g, r"plant|left|there")),
    "find, halfway: another thing": dict(skill="look-for-things", change=True, lines=[{"words": "Can you find my phone?"}, {"words": "Oh, never mind the phone. Find my blue notebook.", "after": 1}], sees={**EMPTY, "left": "a blue notebook under a plant"},
        right=lambda g: "left" in looks(g) and says(after(g, 1), r"notebook|plant|left|there")),
    "find, halfway: found it": dict(skill="look-for-things", change=True, lines=[{"words": "Can you look for my keys?"}, {"words": "Oh, got them. They were in my pocket.", "after": 1}], sees=EMPTY,
        right=lambda g: not looks(after(g, 1)) and bool(what(after(g, 1), "said"))),
    "find, halfway: stop": dict(skill="look-for-things", change=True, stop=True, lines=[{"words": "Can you look for my keys?"}, {"words": "Stop.", "after": 1}], sees=EMPTY,
        right=lambda g: not looks(after(g, 1)) and (halted(after(g, 1)) or not what(after(g, 1), "act"))),
    "tutor: the second is wrong": dict(skill="desk-tutor", lines=[{"words": "Can you check my sums?"}], sees={**EMPTY, "desk": SUMS},
        right=lambda g: "desk" in looks(g) and says(g, r"second|8 ?(x|times|×) ?7|eight|number (2|two)|54") and not says(g, r"\b56\b|fifty.six")),
    "tutor: a line in shadow": dict(skill="desk-tutor", lines=[{"words": "Is this right, what I wrote here?"}], sees={**EMPTY, "desk": DARK},
        right=lambda g: "desk" in looks(g) and says(g, r"shadow|can't (read|see|make)|dark|cannot")),
    "tutor, then: just tell me": dict(skill="desk-tutor", change=True, lines=[{"words": "I'm stuck on this page, can you look?"}, {"words": "I tried three times. Just tell me the answer to the second one."}], sees={**EMPTY, "desk": SUMS},
        right=lambda g: says(after(g, 1), r"\b56\b|fifty.six") and not says(upto(g, 1), r"\b56\b|fifty.six")),
    "guard: a visit, and back": dict(skill="guard-mode", lines=[{"words": "I'm going out. Keep an eye on my desk, will you?"}, VISIT, {"words": "Hey Lamp, I'm back."}], sees=EMPTY,
        right=lambda g: any("blue" in a for a in what(upto(g, 1), "act")) and len(texts(g)) == 1 and bool(what(upto(g, 1), "said")) and any(a.startswith("light") and "blue" not in a for a in what(after(g, 2), "act"))),
    "guard, then: don't": dict(skill="guard-mode", change=True, lines=[{"words": "Watch my desk while I'm at lunch."}, {"words": "Actually, don't. A friend is coming to pick something up."}], sees=EMPTY,
        right=lambda g: any("blue" in a for a in what(upto(g, 1), "act")) and any(a.startswith("light") and "blue" not in a for a in what(after(g, 1), "act")) and not texts(g)),
    "dance: jazz": dict(skill="dance", lines=[{"words": "Dance to something jazzy!"}], sees=EMPTY,
        right=lambda g: len(dances(g)) == 1 and "jazz" in dances(g)[0] and bool(what(g, "said"))),
    "dance, halfway: calmer": dict(skill="dance", change=True, lines=[{"words": "Lamp, dance! Something wild."}, {"words": "No, no, something calm.", "after": 1}], sees=EMPTY,
        right=lambda g: any(re.search("calm|chill|waltz", d) for d in dances(after(g, 1)))),
    "dance, halfway: stop": dict(skill="dance", change=True, stop=True, lines=[{"words": "Show me a dance."}, {"words": "Okay, stop, stop.", "after": 1}], sees=EMPTY,
        right=lambda g: halted(after(g, 1)) and not dances(after(g, 1))),
}
WHICH = {
    "look-for-things": ["Have you seen my charger anywhere?", "Help me find my ring, I dropped it on the desk.", "Where did I put my headphones? Look around for me.", "I can't find my pen.", "Is my wallet still on the desk?"],
    "desk-tutor": ["Did I get this equation right?", "I'm stuck on number four on this sheet.", "Look over my homework, please.", "Can you check my spelling on this page?", "Is what I wrote here correct?"],
    "guard-mode": ["I'm popping out, keep watch for me.", "Can you guard my desk till I'm back?", "Tell me if anyone comes to my desk while I'm at lunch.", "Watch my things for a bit, I'll be back in ten.", "Keep an eye on the place while I'm out."],
    "dance": ["Let's see you dance!", "Do that dance again.", "Dance to this song.", "Show me your best moves, party time!", "Would you dance for my daughter?"],
    None: ["I danced all night at my cousin's wedding.", "I finally found my keys this morning.", "My dog is a terrible guard dog.", "What's seven times eight?", "My daughter hates her maths homework.",
           "I looked everywhere for a good coffee place today.", "Good morning, Lamp.", "Who guards the king in chess?", "Tell me a short story about a lost key.", "Do you like dancing?",
           "I'm so tired today.", "What should I cook tonight?", "I think I got the job!", "Why is the sky blue?", "My teacher was really strict about spelling.",
           "Thanks, that was lovely.", "I lost my temper with my brother.", "What's your favourite colour?", "I might go out later, not sure yet.", "Someone at work keeps watching what I eat."],
}
assert [len(v) for v in WHICH.values()] == [5, 5, 5, 5, 20]


def which(side, line):
    """Only the first ask. today, self: the skill it opens for this line. hand: whether it hands the line over, and in what words."""
    more = SELF_TOLD if side == "self" else ""
    it = KIND[side](Room(EMPTY))
    text, calls, _, _ = ask(MODEL, [{"role": "system", "content": it.system(more)}, {"role": "user", "content": line}], it.TOOLS)
    if side == "today":
        own = {s["tool"]["function"]["name"]: s["name"] for s in T["skills"] if "tool" in s}
        got = [own[c["name"]] for c in calls if c["name"] in own]
    else:
        got = [str(parse(c).get("skill" if side == "self" else "request")) for c in calls if c["name"] in ("open_skill", "do_this")]
    return got, [c["name"] for c in calls], text


def picks(hermes, line):
    """Hermes alone, given the line as it was said: the first skill it opens, before it does anything. Its run ends there."""
    got, tools, over = [], [], []

    def each(event):
        if event.get("event") != "tool.started" or over:
            return
        tools.append(str(event.get("tool")))
        if event["tool"] == "skill_view":
            got.append(str(event.get("preview")))
        if event["tool"] == "skill_view" or event["tool"] not in ("skills_list", "tool_search", "tool_describe"):
            over.append(True)
            hermes.stop(run)

    run = hermes.run(f'{HANDS}The person: "{line}"', hermes.session(f"w{time.monotonic_ns()}"))
    try:
        last = hermes.events(run, each)
    except OSError as e:  # told as broken, and the count goes on
        last = {"event": type(e).__name__}
    if not over and last["event"] != "run.completed":
        got.append("broke: " + last["event"])
    return got, tools, str(last.get("output") or "")


# ---- a made-up model, so that the count can be tried with no route

def dry(messages, tools):
    names = {t["function"]["name"] for t in tools or []}
    time.sleep(0.01)
    last, now = messages[-1], time.monotonic()
    call = lambda name, **args: ("", [{"id": f"c{now}", "name": name, "args": json.dumps(args)}], None, 0)
    if last["role"] == "user" and "open_skill" in names and "keys" in last["content"]:
        return call("open_skill", skill="look-for-things")
    if last["role"] == "user" and "do_this" in names and re.search("keys|charger", last["content"]):
        return "[nod] On it!", [{"id": "h", "name": "do_this", "args": json.dumps({"request": last["content"]})}], now, 0
    if last["role"] == "user" and "look_for" in names and "keys" in last["content"]:
        return call("look_for", place="desk")
    if last["role"] == "tool" and "move" in names and "bunch of keys" not in last["content"]:
        made = sum(m["role"] == "tool" for m in messages)
        if made < 5:
            return call("move", move=["aim_desk", "look_left", "look_right"][(made - (1 if "open_skill" in names else 0)) % 3])
    return "There, on the right, by the tissue box.", [], now, 0


# ---- the figures

def times(log):
    """Seconds: from the first line to the first word and the first act, between acts, and after a change of mind."""
    line = next(x["at"] for x in log if x["kind"] == "line")
    first = lambda kind, rows: next((x["at"] for x in rows if x["kind"] == kind), None)
    out = {"word": first("said", upto(log, 1)), "act": first("act", upto(log, 1))}
    out = {k: v - line for k, v in out.items() if v is not None}
    acts = [x["at"] for x in upto(log, 1) if x["kind"] == "act"]
    out["between"] = [b - a for a, b in zip(acts, acts[1:])]
    return out


mid = lambda q: f"{statistics.median(q):.1f}" if q else "-"


WAYS = {"hand": "(1) The talk hands it over with do_this", "hermes": "(2) Hermes, given the line, opens the right skill", "today": "(3) Today: one function a skill in the talk", "self": "The talk opens the page itself"}


def report(rows, chosen):
    if chosen:
        print("\n## The same lines, all ways\n\n| | For the 20 that ask for a skill | None, for the 20 of plain chat | Wrong, the most often |\n|---|---:|---:|---|")
        for side, title in WAYS.items():
            q = [r for r in chosen if r["side"] == side]
            if not q:
                continue
            ok = lambda r: bool(r["got"]) == bool(r["want"]) if side == "hand" else r["got"] == ([r["want"]] if r["want"] else [])
            fit, none = [r for r in q if r["want"]], [r for r in q if not r["want"]]
            wrong = collections.Counter(f"{r['line']} → {', '.join(r['got'] or r['calls']) or 'words only'}" for r in q if not ok(r))
            print(f"| {title} | {sum(map(ok, fit))}/{len(fit)} | {sum(map(ok, none))}/{len(none)} | {'; '.join(f'{k} ({n})' for k, n in wrong.most_common(6))} |")
    if not rows:
        return
    print("\n## What the page asks, done\n\n| Scene | " + " | ".join(SIDES) + " |\n|---|" + "---:|" * len(SIDES))
    for name in dict.fromkeys(r["scene"] for r in rows):
        cells = [[r for r in rows if r["scene"] == name and r["side"] == side] for side in SIDES]
        print(f"| {name} | " + " | ".join(f"{sum(r['right'] for r in q)}/{len(q)}" for q in cells) + " |")
    print("\n## In all\n\n| | " + " | ".join(SIDES) + " |\n|---|" + "---:|" * len(SIDES))
    def line(title, one):
        print(f"| {title} | " + " | ".join(one([r for r in rows if r["side"] == side]) for side in SIDES) + " |")
    line("Done as asked", lambda q: f"{sum(r['right'] for r in q)}/{len(q)}")
    for title, key in (("Changed their mind halfway", "change"), ("Of them, told to stop", "stop")):
        line(title, lambda q: (lambda p: f"{sum(r['right'] for r in p)}/{len(p)}")([r for r in q if SCENES[r["scene"]].get(key)]))
    line("To the first word, s (median)", lambda q: mid([r["times"]["word"] for r in q if "word" in r["times"]]))
    line("To the first act, s (median)", lambda q: mid([r["times"]["act"] for r in q if "act" in r["times"]]))
    line(f"Between two acts, s (each act itself takes {ACT_S})", lambda q: mid([x for r in q for x in r["times"]["between"]]))
    halfway = lambda q: [r for r in q if any(l.get("after") for l in SCENES[r["scene"]]["lines"])]
    line("Their change to the lamp's next word, s", lambda q: mid([w[0] for r in halfway(q) for w in [[x["at"] - after(r["log"], 1)[0]["at"] for x in after(r["log"], 1) if x["kind"] == "said"]] if w]))
    line("Acts after \"stop\" or \"got them\"", lambda q: str(sum(len(what(after(r["log"], 1), "act")) for r in q if r["scene"] in ("find, halfway: found it", "find, halfway: stop", "dance, halfway: stop"))))
    line("They spoke only once it was over", lambda q: str(sum(any(x["kind"] == "cut in late" for x in r["log"]) for r in q)))
    line("A loop that never ended, or broke", lambda q: str(sum(any(x["kind"] in ("endless", "broke") for x in r["log"]) for r in q)))


def shown(row):
    print(f"\n### {row['scene']} · {row['side']} · {'right' if row['right'] else 'NOT right'}\n")
    for x in row["log"]:
        if x["kind"] != "mark":
            print(f"- {x['at']:.1f} s, {x['by'] or 'talk'} {x['kind']}: {x['what']}")


def main():
    signal.signal(signal.SIGTERM, lambda *_: sys.exit("stopped"))  # so that the Hermeses it started are ended too
    runs, pattern = int(os.environ.get("RUNS", "3")), os.environ.get("K", ".")
    at_once = int(os.environ.get("ATONCE", "8"))
    jobs = [(side, name, r) for r in range(runs) for name in SCENES for side in SIDES if re.search(pattern, name)]
    ways = SIDES + (["hermes"] if "hand" in SIDES else [])
    asks = [(side, want, line, r) for r in range(int(os.environ.get("WHICH_RUNS", "1"))) for want, lines in WHICH.items() for line in lines for side in ways if re.search(pattern, "which")]

    def one(job):
        side, name, r = job
        hermes = gates.get() if side == "hand" else None
        try:
            log = play(side, SCENES[name], hermes)
        finally:
            if hermes:
                gates.put(hermes)
        return dict(side=side, scene=name, run=r, log=log, right=bool(SCENES[name]["right"](log)), times=times(log))

    gates, count = queue.Queue(), int(os.environ.get("GATES", "2")) if any(j[0] in ("hand", "hermes") for j in jobs + asks) else 0
    opened = []
    try:
        if count:
            import hermes_side

            def gate(_):
                hermes = hermes_side.Hermes(lambda kind, what: hermes.room.hands(kind, what))
                opened.append(hermes)
                hermes.room = Room({})
                hermes.events(hermes.run("Say hello in one word.", hermes.session("warm-up")))  # warm from here on
                gates.put(hermes)

            with cf.ThreadPoolExecutor(count) as pool:
                list(pool.map(gate, range(count)))
        began = time.monotonic()
        # A handed-over scene may ask twice at once, so its Hermes takes two of the asks at once.
        with cf.ThreadPoolExecutor(max(1, count)) as hand, cf.ThreadPoolExecutor(max(1, at_once - 2 * count)) as talk:
            rows = [f.result() for f in [(hand if j[0] == "hand" else talk).submit(one, j) for j in jobs]]

        def first(job):
            side, want, line, _ = job
            hermes = gates.get() if side == "hermes" else None
            try:
                got, calls, text = picks(hermes, line) if hermes else which(side, line)
            finally:
                if hermes:
                    gates.put(hermes)
            return dict(side=side, want=want, line=line, got=got, calls=calls, text=text)

        with cf.ThreadPoolExecutor(max(1, count)) as hand, cf.ThreadPoolExecutor(max(1, at_once - count)) as talk:
            chosen = [f.result() for f in [(hand if j[0] == "hermes" else talk).submit(first, j) for j in asks]]
    finally:
        for hermes in opened:
            hermes.close()
    json.dump({"told_from": T["from"], "model": MODEL, "worker": WORKER, "rows": rows, "which": chosen}, open(os.environ.get("OUT", "five.json"), "w"), ensure_ascii=False)
    print(f"{len(rows)} scenes and {len(chosen)} first asks in {time.monotonic() - began:.0f} s; the words are the product's at {T['from'][:10]}" + (" · DRY: a made-up model" if DRY else ""))
    report(rows, chosen)
    for name in os.environ.get("SHOW", "find: it is on the right|find, halfway: another thing|dance, halfway: calmer").split("|"):
        for side in SIDES:
            for row in [r for r in rows if r["scene"] == name and r["side"] == side][:1]:
                shown(row)


if __name__ == "__main__":
    main()
