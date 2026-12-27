#!/usr/bin/env python3
"""The hour with people played on the virtual lamp, with made persons: play.py FOLDER --bin BIN [--from N] [--to N] [--hands]

It takes the steps and their times from the page (hour.py), plays what each says with `pai-sim scene`, in real time, and sits in the
person's place: hour.py runs as on the day, and gets its Enter as each step begins and at each "now". Then hour.py counts.
`--hands` plays the steps with a hand that stays, with the real pai-controls on the lamp's pads: they run on the computer's own clock
only, so they are a lamp of their own. The models are scripted: what is judged is what the lamp made of the hour, never what a real
model would say. EYE names what this can't show."""

import argparse
import hashlib
import json
import os
import random
import signal
import socket
import subprocess
import sys
import time
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import hour  # noqa: E402

SAM = "p-" + hashlib.sha256(b"sam").hexdigest()[:16]  # memory's id for that name
LEAD = 12  # seconds of an empty room before the first step
STORY = "Once there was a small lamp on a wide desk, and every evening it watched the street go blue. " * 8
SIX = ["Hey Lamp, set a timer for five minutes for the tea.", "No, make it twelve. It's the thick kind.",
       "Hey Lamp, never mind the plants, cancel that one.", "How far away is the moon?",
       "Hey Lamp, tell me yourself, at length, how a river gets from the mountains to the sea.",
       "Hey Lamp, set a tea timer for three minutes."]


def line(at, words, most=4.0):
    """Somebody says it from `at` on, at about fourteen letters a second."""
    return at, "speak", round(at + min(most, 0.6 + len(words) / 14), 2), words


def stop(at):
    return [(at, "stop sound stop"), (at + 0.6, "say Stop.")]


def away(at, back, face=SAM):
    """Up and out of the room, and in again as whom the lamp knows, or nobody."""
    return [(at, "stand"), (at + 2, "leave"), (back, "face new"), (back, f"known {face}"), (back, "arrive"), (back + 2, "sit")]


def lines(at, words, every=12):
    return [line(at + n * every, one) for n, one in enumerate(words)]


STEPS = {
    1: [(121, "arrive"), (123, "sit"), (133, "look away")],
    2: [(0, "look back"), line(1, "Hey Lamp, how long does an egg take?"), line(13, "And a soft one?"), line(24, "How far away is the moon?")],
    3: [line(1, "Hey Lamp, set a timer for tea for twenty seconds."), line(9, "Hey Lamp, set another timer for toast for forty seconds.")],
    4: [(2, "touch"), (9, "touch"), (16, "touch"), (25, "pat 28"), (35, "pat 38")],
    5: [step for n in (0, 25, 50) for step in [line(n + 1, "Hey Lamp, tell me a long story."), *stop(n + 13)]],
    6: [step for n in (0, 27) for step in [line(n + 1, "Hey Lamp, tell me a long story."), (n + 13, "touch")]],
    7: [line(1, "Hey Lamp, my name is Sam. Please remember my face."), (8, f"known {SAM}"), line(18, "Hey Lamp, remind me to call the bank when I'm back.")],
    8: away(1, 124),
    9: [line(1, "Hey Lamp, what did I want to know about eggs?")],
    10: [line(1, "Hey Lamp, who am I?")],
    11: [(0, "look away"), (15, "look back"), (20, "look away"), (35, "look back"), (40, "look away"), (55, "look back"), (60, "look away")],
    12: [step for n in (15, 35, 55) for step in [(n + 0.8, "look back"), (n + 3.8, "look away")]],
    13: [(0, "look back"), *lines(1, SIX[:5]), *stop(60), line(72, SIX[5]), line(86, "Hey Lamp, cancel all my timers.")],
    14: [(0, "far"), *lines(4, SIX[:5]), *stop(63), (70, "near"), *lines(74, SIX[:5]), *stop(133), line(140, "Hey Lamp, cancel all my timers.")],
    15: [line(0.5, "Hey Lamp, remind me to water the plants when I'm back."), *away(8, 130), line(166, "Hey Lamp, did anybody come by while I was out?")],
    16: [line(0.5, "Hey Lamp, remind me about the parcel when I'm back."), *away(8, 40, "nobody"), (100, "stand"), (102, "leave"), (162, "face new"),
         (162, f"known {SAM}"), (162, "arrive"), (164, "sit"), line(196, "Hey Lamp, did anybody come by while I was out?")],
    17: [(0, "another arrives"), line(2, "Hey Lamp, tell us in one minute that the oven is ready."), (10, "look away"),
         *lines(14, ["I thought of soup tonight.", "Did you buy bread on the way?", "We could eat outside if it stays dry.", "My sister might come as well."], 20)],
    18: [(0, "look back"), *lines(1, ["Hey Lamp, what's my name?", "Hey Lamp, do you know mine?", "Hey Lamp, what day is it?", "Hey Lamp, how late is it?",
                                      "Hey Lamp, what did I ask you first today?", "Hey Lamp, what did I ask you first?"], 19)],
    19: [line(1, "Hey Lamp, my name is Alex, please remember me."),
         *[one for n, (first, second, asked) in enumerate([
             ("I take my coffee black.", "And I'd rather have tea.", "Hey Lamp, what does Sam drink?"),
             ("I want to go to the sea.", "I like the mountains more.", "Hey Lamp, where does Sam want to go?"),
             ("I always had a cat.", "We had a dog at home.", "Hey Lamp, which pet did Sam have?")])
           for one in lines(18 + n * 52, [first, second, asked], 14)]],
    20: [line(1, "Hey Lamp, please forget me, my name and my face."), line(16, "Yes."), line(30, "Hey Lamp, who am I?")],
    21: [(0, "another leaves"), (0.5, "look away"), *lines(4, ["Hi, it's me. Do you have a minute?", "Yes, I got the letter this morning.", "No, on Thursday I can't.",
                                                             "Then let's say Friday at ten.", "Good. See you then."], 18)],
    22: [(0, "look back"), (2, "slide closed"), line(5, "Hey Lamp, can you hear me?"), (12, "touch"), (250, "slide open"),
         line(262, "Hey Lamp, how long have I been sitting here?")],
    23: [line(1, "Hey Lamp, go to sleep."), line(6, "Thanks."), (45, "touch"), (62, "touch"), line(64, "What time is it?")],
    25: [line(1, "Hey Lamp, please forget me, my name and my face."), line(16, "Yes."), line(30, "Hey Lamp, who am I?")],
    26: [line(n, "Hey Lamp, can you hear me?") for n in range(16, 171, 8)],
    27: [*lines(1, SIX[:5]), *stop(60), line(72, SIX[5]), line(86, "Hey Lamp, cancel all my timers.")],
    29: [step for n, side in enumerate(["left there", "left there", "right there", "right there", "there", "there"]) for step in
         ([] if n % 2 else [(n * 17, "leave"), (n * 17 + 5, "face new"), (n * 17 + 5, f"arrive {side}".replace("arrive there", "arrive"))])
         + [line(n * 17 + 9, "Hey Lamp, look at me.")]],
    30: [step for n in (0, 40, 80) for step in [line(n + 1, "Hey Lamp, dance for me."), *stop(n + 12)]],
    31: lines(1, ["Hey Lamp, who is speaking now?"] * 4, 17),
}

# Said at a real lamp alone: here the made hand turns the base, in the plays with hands.
ONLY_ALOUD = {32: lines(1, [words for words in ("Hey Lamp, shake your head.", "Hey Lamp, nod.", "Hey Lamp, dance for me.") for _ in range(2)], 34)}

# What can't be played here, and why: somebody watches it on the day.
EYE = {
    2: "how fast and how right its answers are: the models here are scripted",
    4: "a stroke is the pads' own, played with --hands; how the light looks",
    7: "that the real eyes learn the face",
    12: "whether real eyes tell a look at it from one at the screen behind it",
    13: "the whole step but its times: no sound is played here, so nothing is misheard",
    14: "the whole step but its times: neither the distance nor the low voice is there",
    18: "who speaks: the made voice is one and the same, and has no face of its own beside another",
    19: "who said what, for the same reason",
    20: "that it is Alex who is forgotten, and not Sam: the made voice is one and the same",
    21: "that it is a call: nobody holds a phone here",
    26: "the ring from the first moment, and how long a real board takes",
    27: "the whole step but its times: there is no loudspeaker",
    28: "putting the body on: here it is always on",
    31: "whom it turns to: the voice here has no direction",
    32: "the sponge: the made hand turns the base, nothing is in the head's way",
    33: "putting the body off",
}

FORGET = {"name": "forget_everything", "arguments": {}}
# What is asked beside a line has the talk before it in it, so these come first.
MIND = [
    {"when": "is about to say: ", "again": True, "say": "Okay."},
    {"when": "now is when: \"when I'm back: call the bank", "again": True, "say": "There you are. You wanted to call the bank."},
    {"when": "now is when: \"when I'm back: water the plants", "again": True, "say": "Hello again. The plants are thirsty."},
    {"when": "now is when: \"when I'm back: the parcel", "again": True, "say": "And there's still that parcel."},
    {"when": "how long does an egg", "say": "About eight minutes, for a hard one."},
    {"when": "a soft one", "say": "Four or five."},
    {"when": "how far away is the moon", "again": True, "say": "About 384,000 kilometres."},
    {"when": "timer for tea for twenty", "calls": [{"name": "set_timer", "arguments": {"text": "tea", "seconds": 20}}]},
    {"when": "timer for toast for forty", "calls": [{"name": "set_timer", "arguments": {"text": "toast", "seconds": 40}}]},
    {"when": "in one minute that the oven", "calls": [{"name": "set_timer", "arguments": {"text": "the oven is ready", "seconds": 60}}]},
    {"when": "remind me to call the bank", "calls": [{"name": "remind_when", "arguments": {"when": "when I'm back", "text": "call the bank"}}]},
    {"when": "remind me to water the plants", "calls": [{"name": "remind_when", "arguments": {"when": "when I'm back", "text": "water the plants"}}]},
    {"when": "remind me about the parcel", "calls": [{"name": "remind_when", "arguments": {"when": "when I'm back", "text": "the parcel"}}]},
    {"when": "long story", "again": True, "first_ms": 300, "every_ms": 2, "say": STORY.strip()},
    {"when": "how a river gets", "again": True, "first_ms": 300, "every_ms": 2, "say": STORY.strip()},
    {"when": "go to sleep", "calls": [{"name": "go_to_sleep", "arguments": {}}]},
    {"when": "they said next: \"yes.", "again": True, "say": "yes"},
    {"when": "what will be done: ", "again": True, "say": "yes"},
    {"when": "forget me", "again": True, "calls": [FORGET]},
    {"when": "dance for me", "again": True, "say": "[dance_529] Here I go."},
    {"when": "only thank it", "again": True, "say": "sleep"},
    {"when": "Heard of the lamp's words", "again": True, "say": "yes"},
    {"role": "tool", "again": True, "say": "All right."},
    {"again": True, "say": "Okay."},
]
QUIET = ("seeing: the desk\nlistening: nothing\nthe people: them\nthe mood: calm\nawareness: a quiet desk\nthought: nothing\nhabits: nothing\n"
         "action selection: nothing\nlearning: nothing\nactions: nothing")
THOUGHT = [
    # Only as they come: asked again while they sit there, it isn't so.
    {"first": "to do something once, as soon as something else happens", "when": "recognised someone just now", "again": True,
     "say": "1: them being back, they came in just now: yes"},
    {"first": "to do something once, as soon as something else happens", "again": True, "say": "1: them being back, they are still here: not yet"},
    {"again": True, "first_ms": 800, "every_ms": 5, "say": QUIET},
]
ASKED = [{"ends": f"said: \"{words}\"", "again": True, "first_ms": 200, "say": "lamp"} for words in
         ("And a soft one?", "How far away is the moon?", "No, make it twelve. It's the thick kind.", "Thanks.", "What time is it?", "Yes.")]
ASKED += [{"again": True, "first_ms": 200, "say": "person"}]


def scene(plan, zero):
    """The scene's text, each event at its second from the scene's start."""
    out = []
    for step in plan:
        for at, what, *rest in STEPS.get(step["n"], []):
            at = step["at_s"] - zero + LEAD + at
            if what == "speak":
                until, words = step["at_s"] - zero + LEAD + rest[0], rest[1]
                out.append((at, f"speak {until:.2f} {words}"))
            elif what.startswith("pat "):
                out.append((at, f"pat {step['at_s'] - zero + LEAD + float(what[4:]):.2f}"))
            else:
                out.append((at, what))
    return sorted(out, key=lambda row: row[0])


class Lamp:
    def __init__(self, folder, programs):
        self.folder, self.programs, self.running, self.cut = folder, programs, {}, 0
        self.env = dict(os.environ, PAI_SIM_SPEAKER="silent", PATH=programs + os.pathsep + os.environ.get("PATH", ""))
        self.env.pop("XDG_RUNTIME_DIR", None)
        os.makedirs(folder, mode=0o700)
        with open(os.path.join(folder, "owner"), "w") as out:
            out.write("Sam\n")
        self.scripts = []
        for flag, name, turns in (("--mind-script", "lamp-mind", MIND), ("--thought-script", "lamp-stream", THOUGHT), ("--asked-script", "lamp-asked", ASKED)):
            path = os.path.join(folder, name + ".json")
            with open(path, "w") as out:
                json.dump({"model": name, "turns": [dict({"first_ms": 400, "every_ms": 20}, **turn) for turn in turns]}, out)
            self.scripts += [flag, path]

    def tool(self, name, *args, **more):
        return subprocess.run([os.path.join(self.programs, name), *args], env=self.env, capture_output=True, text=True, **more)

    def begin(self, name, *command):
        with open(os.path.join(self.folder, f"{name}{self.cut}.log"), "w") as log:
            self.running[name] = subprocess.Popen(command, env=self.env, stdout=log, stderr=log, start_new_session=True)

    def start(self, flags, clock):
        ports = []
        for _ in range(2):
            with socket.socket() as found:
                found.bind(("127.0.0.1", 0))
                ports.append(found.getsockname()[1])
        self.begin("sim", os.path.join(self.programs, "pai-sim"), "run", self.folder, f"--kit={ports[0]}", "--brain", *flags, *self.scripts,
                   "--listen", f"127.0.0.1:{ports[1]}")
        until = time.monotonic() + 60
        while not os.path.isdir(os.path.join(self.folder, "bus", "world", "state")):
            if self.running["sim"].poll() is not None or time.monotonic() > until:
                sys.exit("the lamp did not start: " + open(os.path.join(self.folder, f"sim{self.cut}.log")).read()[-2000:])
            time.sleep(0.1)
        bus = [os.path.join(self.programs, "pai-bus"), "--root", os.path.join(self.folder, "bus")]
        self.begin("rec", *bus, *(clock or []), "record-all", "--max-mb", "900", os.path.join(self.folder, f"rec{self.cut}.jsonl"))

    def stop(self, name, how=signal.SIGINT):
        process = self.running.pop(name, None)
        if process and process.poll() is None:
            for sent, wait in ((how, 15), (signal.SIGKILL, 5)):
                try:
                    os.killpg(process.pid, sent)
                    process.wait(wait)
                    break
                except (subprocess.TimeoutExpired, ProcessLookupError):
                    continue

    def power_goes(self):
        """Every program of it ends at once, and its bus with it."""
        self.stop("scene", signal.SIGKILL)
        self.stop("rec")
        self.stop("sim", signal.SIGKILL)
        os.rename(os.path.join(self.folder, "bus"), os.path.join(self.folder, f"bus{self.cut}"))
        self.cut += 1


class Screen:
    """hour.py as on the day, with somebody at its keys."""

    def __init__(self, path, first, browser=False):
        self.path = path
        command = [sys.executable, "-B", "-I", os.path.join(HERE, "hour.py"), path, "--from", str(first)]
        self.shown = subprocess.Popen(command + ([] if browser else ["--no-browser"]), stdout=subprocess.PIPE, text=True)
        self.at = self.shown.stdout.readline().split()[2]

    def on(self):
        with urllib.request.urlopen(self.at + "screen", timeout=5) as said:
            return json.load(said)["step"]

    def press(self, key="next"):
        ask = urllib.request.Request(f"{self.at}{key}/{self.on()}", method="POST", headers={"X-Hour": "1"})
        with urllib.request.urlopen(ask, timeout=5) as said:
            return json.load(said)["step"]

    def goes_to(self, n):
        """On to step `n`, past those in between."""
        while (on := self.on()) != n:
            assert on != "over", f"the hour is over before step {n}"
            self.press()

    def over(self):
        """What was kept, ended here: whatever comes later isn't played."""
        end = {"step": self.on(), "what": "end", "at": round(time.time() * 1000)}
        self.shown.terminate()
        self.shown.wait(5)
        with open(self.path) as kept:
            log = json.load(kept)["log"]
        return log if log[-1]["what"] == "end" else log + [end]


def people(args, lamp, plan):
    zero = plan[0]["at_s"]
    clock_file = os.path.join(lamp.folder, "scene-clock")
    clock = ["--clock-file", clock_file, "--boot-id", "pai-sim-scene"]
    made = lamp.tool("pai-sim", "scene-clock", lamp.folder, "--at-last", "10:00")
    if made.returncode:
        sys.exit(made.stderr)
    screen = Screen(os.path.join(lamp.folder, "steps.json"), plan[0]["n"])
    halves = [[s for s in plan if s["n"] < 26], [s for s in plan if s["n"] >= 26]]
    offsets = {}
    for half in filter(None, halves):
        if half[0]["n"] == 26 and lamp.running:
            lamp.power_goes()
            time.sleep(10)
        lamp.start(["--full", "--called-looks"], clock)
        time.sleep(1 if lamp.cut else args.settle)
        events = scene(half, half[0]["at_s"])
        if half[0]["n"] > 1:  # somebody has been there since step 1, and it knows them since step 7
            there = [(1, "arrive"), (2, "sit")] + ([(1, f"known {SAM}")] if half[0]["n"] > 7 else [])
            events = sorted(there + ([(3, "another arrives")] if 17 < half[0]["n"] < 21 else []), key=lambda row: row[0]) + events
        if any(what.startswith("slide") for _, what in events):
            events.insert(0, (0.0, "slide open"))
        after = [step["at_s"] for step in hour.steps() if step["n"] == half[-1]["n"] + 1] or [half[-1]["at_s"] + 20]
        end = after[0] - half[0]["at_s"] + LEAD
        path = os.path.join(lamp.folder, f"hour{lamp.cut}.scene")
        with open(path, "w") as out:
            out.write("".join(f"{at:.2f} {what}\n" for at, what in events if at < end) + f"{end:.2f} end\n")
        lamp.begin("scene", os.path.join(lamp.programs, "pai-sim"), "scene", path, lamp.folder, "--speed", "1")
        zero = time.time()
        for step in half:
            time.sleep(max(0.0, zero + step["at_s"] - half[0]["at_s"] + LEAD - time.time()))
            screen.goes_to(step["n"])
            offset = int(open(clock_file).read().split()[1]) - time.time() * 1000
            offsets[step["n"]] = offset
        code = lamp.running["scene"].wait(end + 60)
        if code:
            sys.exit("the scene did not play: " + open(os.path.join(lamp.folder, f"scene{lamp.cut}.log")).read()[-1500:])
    # The scene has its own hour of the day; the screen's computer has the real one.
    return [dict(one, at=one["at"] + offsets.get(one["step"], offset)) for one in screen.over()]


HEAD = ["head-1", "head-2", "head-3", "head-4"]
HANDS = (4, 5, 6, 23, 24, 32)


def hands(args, lamp):
    """The steps with hands, one behind the other; the operator goes past the others at once."""
    draw = random.Random(1)
    lamp.start(["--pads"], None)
    time.sleep(args.settle)

    def pads(*names):
        new = os.path.join(lamp.folder, "pads.new")
        with open(new, "w") as out:
            out.write(" ".join(names) or "none")
        os.rename(new, os.path.join(lamp.folder, "pads"))

    def lay(seconds, *names):
        pads(*names)
        time.sleep(seconds)
        pads()

    def ask(words, then):
        lamp.tool("pai-sim", "hear", words, lamp.folder, timeout=20)
        time.sleep(then)

    def do(n):
        if n == 4:
            for _ in range(3):
                lay(draw.uniform(0.15, 0.4), draw.choice(HEAD))
                time.sleep(5)
            for _ in range(2):
                for name in HEAD:
                    lay(0.75, name)
                time.sleep(5)
        if n in (5, 6):
            for _ in range(3 if n == 5 else 2):
                ask("Hey Lamp, tell me a long story.", 6)
                if n == 5:
                    ask("Stop.", 6)
                else:
                    lay(0.8, *HEAD[:2])
                    time.sleep(6)
        if n == 23:
            ask("Hey Lamp, go to sleep.", 14)
            lay(0.3, HEAD[1])
            time.sleep(15)
            lay(0.3, HEAD[1])
            time.sleep(1.5)
            ask("What time is it?", 8)
        if n == 24:
            for _ in range(3):
                lay(2.4, *HEAD[:2])
                time.sleep(10)
            lay(3.8, *HEAD[:2])
            time.sleep(8)
            lay(0.2, "primary")
            time.sleep(6)
        if n == 32:
            for words, after in (("Hey Lamp, dance for me.", 6), ("Hey Lamp, dance for me.", 12)):
                ask(words, after)
                lamp.tool("pai-sim", "push", lamp.folder, timeout=20)
                time.sleep(14)

    screen = Screen(os.path.join(lamp.folder, "steps.json"), 1)
    for n in HANDS:
        screen.goes_to(n)
        time.sleep(0.3)
        do(n)
        screen.press()
    return screen.over()


def aloud(args):
    """The rehearsal at a real lamp: every line of the hour by two of the Mac's voices, at the times of the table. What somebody has to
    do there is printed as it is due."""
    there = subprocess.run(["say", "-v", "?"], capture_output=True, text=True, check=True).stdout
    for voice in (args.you, args.friend):
        # `say` takes its usual voice for one it doesn't have, and says nothing of it.
        if not any(one.startswith(voice + " ") for one in there.splitlines()):
            sys.exit(f"this Mac has no voice {voice}: `say -v '?'` lists those it has")
    plan = [step for step in hour.steps() if args.first <= step["n"] <= args.to]
    screen = Screen(args.folder, args.first, browser=not args.silent)
    zero = time.time() - plan[0]["at_s"]
    for step in plan:
        time.sleep(max(0.0, zero + step["at_s"] - time.time()))
        screen.goes_to(step["n"])
        print(f"\nSTEP {step['n']}, {step['who']}: {step['do']}", flush=True)
        whose = {one["words"]: one["who"] for one in hour.lines(step["say"])}
        began, turn = time.time(), 0
        for at, what, *rest in sorted((STEPS | ONLY_ALOUD).get(step["n"], []), key=lambda one: one[0]):
            words = rest[1] if what == "speak" else what[4:] if what.startswith("say ") else None
            time.sleep(max(0.0, began + at - time.time()))
            if words is None:
                if not what.startswith(("stop sound", "face", "known")):
                    print(f"   now: {what}", flush=True)
                continue
            # Small talk that isn't on the page goes to and fro, beside a friend.
            who = whose.get(words) or ("friend" if step["who"] == "both" and turn % 2 else "you")
            if [one["words"] for one in hour.lines(step["say"])].count(words) > 1:
                who = ("you", "friend")[turn % 2]
            turn += 1
            print(f"   {who}: {words}", flush=True)
            if not args.silent:
                subprocess.run(["say", "-v", args.friend if who == "friend" else args.you, words], check=True)
    after = [step["at_s"] for step in hour.steps() if step["n"] == plan[-1]["n"] + 1] or [plan[-1]["at_s"] + 45]
    time.sleep(max(0.0, zero + after[0] - time.time()))
    screen.press()
    log = screen.over()
    with open(args.folder, "w") as out:
        json.dump({"log": log}, out)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("folder", help="a new folder with a short path: the bus's sockets are in it")
    parser.add_argument("--bin", help="the built programs of the virtual lamp")
    parser.add_argument("--from", dest="first", type=int, default=1)
    parser.add_argument("--to", type=int, default=33)
    parser.add_argument("--hands", action="store_true")
    parser.add_argument("--settle", type=float, default=10)
    parser.add_argument("--aloud", action="store_true", help="at a real lamp, by two of the Mac's voices; FOLDER is then steps.json")
    parser.add_argument("--you", default="Samantha")
    parser.add_argument("--friend", default="Daniel")
    parser.add_argument("--silent", action="store_true", help="with --aloud: only print what is said and done, and when")
    args = parser.parse_args()
    if args.aloud:
        return aloud(args)
    signal.signal(signal.SIGINT, signal.default_int_handler)  # started with nohup, it and all it starts would be deaf to it
    lamp = Lamp(os.path.abspath(args.folder), os.path.abspath(args.bin))
    try:
        if args.hands:
            log = hands(args, lamp)
        else:
            log = people(args, lamp, [step for step in hour.steps() if args.first <= step["n"] <= args.to])
    finally:
        for name in ("scene", "rec", "sim"):
            lamp.stop(name)
    recording = os.path.join(lamp.folder, "recording.jsonl")
    with open(recording, "wb") as out:
        for n in range(lamp.cut + 1):
            with open(os.path.join(lamp.folder, f"rec{n}.jsonl"), "rb") as part:
                while chunk := part.read(1 << 20):
                    out.write(chunk)
    with open(os.path.join(lamp.folder, "steps.json"), "w") as out:
        json.dump({"log": log}, out)
    hour.told(hour.read(recording), log, lambda n: n in HANDS if args.hands else n in STEPS)
    print("\nWatch by eye, as nothing here shows it:")
    for n in EYE if not args.hands else ():
        if args.first <= n <= args.to:
            print(f"  step {n}: {EYE[n]}")


if __name__ == "__main__":
    main()
