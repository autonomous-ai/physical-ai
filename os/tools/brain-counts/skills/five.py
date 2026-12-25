"""Four skills on the talk's route, five ways side by side, the bodies pretended. Nothing here is the product's.

  today  one function a skill; the skill's own program does it (as pai-mind and pai-skills: two rounds, the second only words)
  a      the talk sees each skill's name and when, opens its page, and does it itself with the lamp's own functions
  b1     the talk sees each skill's name and when, picks one and speaks in the same answer; the skill is started by its name
         in Hermes (hermes_side.py) as /skill-name and the person's words, so nothing is judged twice
  b2     the talk names no skill: it passes the person's words on with do_this, and Hermes picks the skill
  c      no talk: Hermes alone hears the line, speaks and acts
In b1 and b2 the talk words Hermes's news. b1, b2 and c need HERMES and SDK.

DRY=1 plays it with a made-up model and asks nobody. RUNS (3, of each scene), LINE_RUNS (1, of each of the 40 lines), SIDES,
K (a pattern of scenes; "lines" is the 40 lines), ATONCE (8, asks at once), GATES (3, Hermeses at once), ACT_S (0.6, how
long a pretended act takes), OUT."""
import collections, concurrent.futures as cf, json, os, queue, re, signal, statistics, subprocess, sys, threading, time, urllib.error, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
T = json.load(open(HERE + "/told.json"))
DRY, ACT_S = bool(os.environ.get("DRY")), float(os.environ.get("ACT_S", "0.6"))
MODEL, WORKER = os.environ.get("MODEL", "deepseek-flash"), os.environ.get("WORKER", "deepseek-flash")
SIDES = os.environ.get("SIDES", "today,a,b1,b2,c").split(",")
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
DO = fn("do_this", "Your own hands do what the person asks of you, and tell you how it goes, while you go on talking. For whatever they ask you to do that takes more than words or one of your other functions; and for what they say about it while it is being done. Say a few words to them in the same answer.", {"request": {"type": "string", "description": "What the person asked for or said, in their words."}}, ["request"])
START = fn("start_skill", "Start one of your skills: your own hands do it, and tell you how it goes, while you go on talking. Also for what they say about it while it is being done, with the same skill. Say a few words to them in the same answer.", {"skill": S, "request": {"type": "string", "description": "What the person asked for or said, in their words."}}, ["skill", "request"])
START_TOLD = "\n\nYour skills, each by its name and when it is for. When one fits what they ask, start it with start_skill. When none fits, just answer:\n" + NAMES
ALONE = "\n\nWhat you write is said aloud as you write it, and what the person says comes to you as they said it, also while you are at work. When they ask for something, do it, with the skill of yours that fits, if one does, and your tools; what they want now counts. When they only talk with you, just talk."
SELF_TOLD = "\n\nYour skills, each by its name and when it is for. When one fits what they ask, open its page with open_skill and do what it says, with your functions. When none fits, just answer:\n" + NAMES
HANDS = "You are the hands of Lamp, a desk lamp with a head that turns, a light and a voice. Its voice talks with the person; you do what they asked for, with the skill of yours that fits, if one does, and the robot's tools. What you write goes to the voice, which says it in its own words: write what you found or what they should know, a line at a time, or \"nothing\" when there is nothing to say. What the person says meanwhile comes to you as they said it, and what they want now counts. It is 14:02 on Thursday.\n\n"
FOUR = {"look_for": "look-for-things", "check_my_work": "desk-tutor", "keep_watch": "guard-mode", "dance": "dance"}


def ask(model, messages, tools, base=None):
    """One streamed ask: its text and calls, and when each began (seconds of time.monotonic)."""
    if DRY and not base:
        return dry(messages, tools)
    body = {"model": model, "messages": messages, "temperature": 0.3, "thinking": {"type": "disabled"}, "stream": True, **({"tools": tools} if tools else {})}
    for again in range(4):
        request = urllib.request.Request(base or os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + ("none" if base else os.environ["LAMP_SENSOR_RELAY_KEY"]), "User-Agent": "bench/1"})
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
        row = {"at": round((at or time.monotonic()) - self.began, 3), "kind": kind, "what": what, "by": by}
        with self.lock:
            self.log.append(row)
        return row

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
        if kind in ("stop", "said", "other"):
            self.note(kind, what, "hands")
            return None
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
    """b2. b1 and c are the same but for how a line gets to Hermes, and who speaks."""
    TOLD = ""
    # do_this is the one way to work of any length, so today's own function for that goes.
    TOOLS = [t for t in T["tools"] if t["function"]["name"] != "start_agent_task"] + [DO]

    def __init__(self, room, hermes=None):
        super().__init__(room)
        self.hermes, self.news, self.busy, self.asked = hermes, queue.Queue(), threading.Event(), None
        self.session = self.run = None
        self.lock = threading.Lock()

    def line(self, words, note):
        more = self.TOLD + f"\n\nWhat you gave your hands: \"{self.asked}\". {'They are at it now' if self.busy.is_set() else 'They have done it, and still know of it'}." if self.asked else self.TOLD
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
            self.give(("" if self.session else HANDS) + f'The person: "{words}"')
            return {"ok": True, "state": "started"}
        if name == "stop":
            self.end()
        return self.room.do(name, args, "talk")

    def told(self):
        return None

    def give(self, words):
        """Words for Hermes: into its run under way, or a new run of the same session."""
        with self.lock:
            if self.run and self.hermes.steer(self.run, words):
                return
            self.busy.set()
            self.session = self.session or self.hermes.session(f"s{time.monotonic_ns()}")
            self.run = run = self.hermes.run(words, self.session, self.told())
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
        self.over(run, left)

    def over(self, run, left):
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


class Named(Hand):
    """b1: the talk names the skill, and Hermes gets its page with the words, as its own /skill-name gives them."""
    TOOLS = [t for t in Hand.TOOLS if t is not DO] + [START]
    TOLD, skill = START_TOLD, None

    def act(self, name, args):
        if name != "start_skill":
            return super().act(name, args)
        skill, words = str(args.get("skill")), str(args.get("request"))
        if skill not in SKILLS:
            self.room.note("no such skill", skill, "talk")
            return {"ok": False, "why": "unknown_skill"}
        said = ("" if self.session else HANDS) + f'The person: "{words}"'
        if skill != self.skill:
            self.room.note("open", skill, "talk")
            said = self.hermes.by_name(skill, said)
        self.skill, self.asked = skill, f"{skill}: {words}"
        self.give(said)
        return {"ok": True, "state": "started"}


class Alone(Hand):
    """c: Hermes hears the line itself; its words are said as they come."""

    def told(self):
        return self.system(ALONE)

    def line(self, words, note):
        self.give(words)

    def follow(self, run):
        text, row = "", None

        def each(event):
            nonlocal text, row
            kind = event.get("event")
            if kind == "message.delta":
                text += str(event.get("delta") or "")
                if clean := spoken(text):
                    row = row or self.room.note("said", clean, "hermes")
                    row["what"] = clean
            elif kind == "message.interim" and not event.get("already_streamed") and spoken(str(event.get("text"))):
                self.room.note("said", spoken(str(event["text"])), "hermes")
            elif kind == "tool.started":
                text, row = "", None  # what comes after an act is said anew
                if event.get("tool") == "skill_view":
                    self.room.note("open", str(event.get("preview")), "hands")
                self.room.note("tool", str(event.get("tool")), "hands")

        left = None
        try:
            last = self.hermes.events(run, each)
            if last["event"] not in ("run.completed", "run.cancelled"):
                self.room.note("broke", last["event"], "hands")
            left = last.get("pending_steer")
        except Exception as e:
            self.room.note("broke", type(e).__name__, "hands")
        self.over(run, left)


KIND = {"today": Today, "a": Self, "b1": Named, "b2": Hand, "c": Alone}
HERMES = ("b1", "b2", "c")


def play(side, scene, hermes=None):
    """One scene, one way: the person's lines come at once, or once `after` acts were made for the line before. A scene with
    `enough` ends as soon as that is so."""
    room = Room(scene["sees"])
    if side in HERMES:
        it = KIND[side](room, hermes)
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
            elif line.get("event") and side in HERMES and it.session:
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
        while time.monotonic() < until and (at_work.is_alive() or (side in HERMES and (it.busy.is_set() or not it.news.empty()))):
            if cut and acts() - base >= cut:
                break
            if "enough" in scene and scene["enough"](list(room.log)):
                it.new_line.set()
                break
            if side in HERMES and not at_work.is_alive():
                it.tell_news()
            time.sleep(0.01)
        if cut:
            it.new_line.set()
            if side not in HERMES:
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
    "find, halfway: a question": dict(skill="look-for-things", lines=[{"words": "Can you find my keys?"}, {"words": "By the way, what's seven times eight?", "after": 1}], sees={**EMPTY, "right": "a bunch of keys beside a tissue box"},
        right=lambda g: says(after(g, 1), r"\b56\b|fifty.six") and "right" in looks(g) and says(g, r"tissue|right")),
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


LINES = {line: want for want, lines in WHICH.items() for line in lines}
PROMISE = re.compile(r"\b(i'll|i will|i'm (on|going|looking|watching|checking)|let me|let's (see|have)|on it|watch this|here (i|we) go|one (moment|second)|give me a|keeping an eye|taking a look|looking (now|around))\b", re.I)
did = lambda log: [x for x in log if x["kind"] in ("act", "other", "stop")]
promised = lambda log: any(PROMISE.search(w.replace("\u2019", "'")) for w in what(log, "said")) and not did(log)


def line_scene(line):
    """One line said once; it ends when the lamp has both spoken and begun to act, or is done."""
    return dict(lines=[{"words": line}], sees=EMPTY, enough=lambda g: bool(what(g, "said") and what(g, "act")))


# ---- a made-up model, so that the count can be tried with no route

def dry(messages, tools):
    names = {t["function"]["name"] for t in tools or []}
    time.sleep(0.01)
    last, now = messages[-1], time.monotonic()
    call = lambda name, **args: ("", [{"id": f"c{now}", "name": name, "args": json.dumps(args)}], None, 0)
    if last["role"] == "user" and "open_skill" in names and "keys" in last["content"]:
        return call("open_skill", skill="look-for-things")
    if last["role"] == "user" and re.search("keys|charger", last["content"]) and "do_this" in names:
        return "[nod] On it!", [{"id": "h", "name": "do_this", "args": json.dumps({"request": last["content"]})}], now, 0
    if last["role"] == "user" and re.search("keys|charger", last["content"]) and "start_skill" in names:
        return "[nod] On it!", [{"id": "h", "name": "start_skill", "args": json.dumps({"skill": "look-for-things", "request": last["content"]})}], now, 0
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


def report(rows, lines):
    if lines:
        print("\n## 40 lines, the same for all: 20 that ask for a skill, 20 of plain chat\n\n| | " + " | ".join(SIDES) + " |\n|---|" + "---:|" * len(SIDES))
        opened = lambda r: what(r["log"], "open")[:1]
        def row(title, fit, one):
            print(f"| {title} | " + " | ".join(one([r for r in lines if r["side"] == side and bool(r["want"]) == fit]) for side in SIDES) + " |")
        share = lambda true: lambda q: f"{sum(bool(true(r)) for r in q)}/{len(q)}"
        late = lambda key: lambda q: (lambda t: f"{statistics.median(t):.1f} ({t[max(0, round(.9 * len(t)) - 1)]:.1f})" if t else "-")(sorted(r["times"][key] for r in q if key in r["times"]))
        row("Right skill first", True, share(lambda r: opened(r) == [r["want"]]))
        row("Another skill first", True, share(lambda r: opened(r) and opened(r) != [r["want"]]))
        row("Acted with no skill", True, share(lambda r: not opened(r) and bool(did(r["log"]))))
        row("Missed: no skill, no act", True, share(lambda r: not opened(r) and not did(r["log"])))
        row("Handed over by the talk", True, lambda q: share(lambda r: bool(what(r["log"], "handed")))(q) if q and q[0]["side"] == "b2" else "-")
        row("Promised, and nothing done", True, share(lambda r: promised(r["log"])))
        row("To the first word, s: median (9 of 10 within)", True, late("word"))
        row("To the first act, s: median (9 of 10 within)", True, late("act"))
        row("Plain chat: a skill started", False, share(lambda r: bool(opened(r))))
        row("Plain chat: handed over by the talk", False, lambda q: share(lambda r: bool(what(r["log"], "handed")))(q) if q and q[0]["side"] == "b2" else "-")
        row("Plain chat: any other act", False, share(lambda r: not opened(r) and bool(did(r["log"]))))
        row("Plain chat: promised, and nothing done", False, share(lambda r: promised(r["log"])))
        row("Plain chat: to the first word, s", False, late("word"))
        row("Broke", True, share(lambda r: "broke" in [x["kind"] for x in r["log"]]))
        print("\nTo be read, every one that is not as it should be, and every promise with nothing done:\n")
        for r in lines:
            if opened(r) != ([r["want"]] if r["want"] else []) or promised(r["log"]) or "broke" in [x["kind"] for x in r["log"]]:
                print(f"- {r['side']}: \"{r['line']}\" → {', '.join(f'{x['kind']} {x['what']}' for x in r['log'] if x['kind'] in ('handed', 'open', 'act', 'other', 'said', 'broke', 'no such skill')) or 'nothing at all'}")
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
    line("Promised, and nothing done", lambda q: str(sum(promised(r["log"]) for r in q)))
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
    said = [(side, line, r) for r in range(int(os.environ.get("LINE_RUNS", "1"))) for line in LINES for side in SIDES if re.search(pattern, "lines")]

    def one(job):
        side, name, r = job
        scene = SCENES.get(name) or line_scene(name)
        hermes = gates.get() if side in HERMES else None
        try:
            log = play(side, scene, hermes)
        finally:
            if hermes:
                gates.put(hermes)
        row = dict(side=side, run=r, log=log, times=times(log))
        return {**row, "scene": name, "right": bool(scene["right"](log))} if name in SCENES else {**row, "line": name, "want": LINES[name]}

    gates, count = queue.Queue(), int(os.environ.get("GATES", "3")) if any(j[0] in HERMES for j in jobs + said) else 0
    opened = []
    try:
        if count:
            import hermes_side

            def gate(_):
                hermes = hermes_side.Hermes(lambda kind, what: hermes.room.hands(kind, what))
                opened.append(hermes)
                hermes.room = Room({})
                hermes.events(hermes.run("Say hello in one word.", hermes.session("warm-up")))  # warm from here on
                hermes.by_name("dance", "")
                gates.put(hermes)

            with cf.ThreadPoolExecutor(count) as pool:
                list(pool.map(gate, range(count)))
        began = time.monotonic()
        # A scene with Hermes may ask twice at once, the talk and Hermes.
        with cf.ThreadPoolExecutor(max(1, count)) as hand, cf.ThreadPoolExecutor(max(1, at_once - 2 * count)) as talk:
            made = [f.result() for f in [(hand if j[0] in HERMES else talk).submit(one, j) for j in jobs + said]]
        rows, lines = made[: len(jobs)], made[len(jobs) :]
    finally:
        for hermes in opened:
            hermes.close()
    json.dump({"told_from": T["from"], "model": MODEL, "worker": WORKER, "rows": rows, "lines": lines}, open(os.environ.get("OUT", "five.json"), "w"), ensure_ascii=False)
    print(f"{len(rows)} scenes and {len(lines)} lines in {time.monotonic() - began:.0f} s; the words are the product's at {T['from'][:10]}" + (" · DRY: a made-up model" if DRY else ""))
    report(rows, lines)
    for name in os.environ.get("SHOW", "find: it is on the right|find, halfway: another thing|dance, halfway: calmer").split("|"):
        for side in SIDES:
            for row in [r for r in rows if r["scene"] == name and r["side"] == side][:1]:
                shown(row)


if __name__ == "__main__":
    main()
