#!/usr/bin/env python3
"""A hand on the virtual lamp, from the pads to what is told, said and done: row.py play FOLDER --bin BIN --part PART [--seed S] | row.py judge FOLDER...

`play` starts `pai-sim run FOLDER --brain --pads` in the computer's own time. The real pai-controls reads the pads and the
button from `FOLDER/pads`; pai-world, pai-gate, pai-expression, pai-act, pai-body and both minds run. The minds' models are
scripted: what is judged is what they were TOLD, never what a real one would answer. `judge` reads the recording."""

import argparse
import base64
import json
import os
import random
import signal
import socket
import subprocess
import sys
import time

HEAD = ["head-1", "head-2", "head-3", "head-4"]
STORY = ("Once there was a small lamp on a wide desk, and every evening it watched the street go blue. " * 8).strip()
MIND = {"model": "lamp-mind", "turns": [
    {"when": "story", "first_ms": 200, "every_ms": 2, "say": STORY, "again": True},
    {"when": "529", "first_ms": 200, "say": "[dance_529] Here I go.", "again": True},
    {"again": True, "first_ms": 200, "say": "Okay."}]}
THOUGHT = {"model": "lamp-stream", "turns": [
    {"again": True, "first_ms": 300, "every_ms": 5, "say": "seeing: a desk\nlistening: nothing\nthe people: nobody\nthe mood: calm\n"
     "awareness: all is quiet\nthought: nothing to do\nhabits: nothing\naction selection: none\nlearning: nothing\nactions: none"}]}


class Lamp:
    def __init__(self, folder, programs, seed):
        self.folder, self.programs, self.draw = folder, programs, random.Random(seed)
        self.running, self.cases, self.hands = [], [], []
        self.env = dict(os.environ, PAI_SIM_SPEAKER="silent", PATH=programs + os.pathsep + os.environ.get("PATH", ""))
        self.env.pop("XDG_RUNTIME_DIR", None)

    def sim(self, *args):
        done = subprocess.run([os.path.join(self.programs, "pai-sim"), *args], env=self.env, capture_output=True, text=True, timeout=20)
        if done.returncode:
            print("pai-sim", *args, done.stderr[-300:], file=sys.stderr)

    def start(self):
        os.makedirs(self.folder, mode=0o700)
        scripts = []
        for flag, name, script in (("--mind-script", "mind.json", MIND), ("--thought-script", "thought.json", THOUGHT)):
            at = self.folder + "." + name
            json.dump(script, open(at, "w"))
            scripts += [flag, at]
        with socket.socket() as found:
            found.bind(("127.0.0.1", 0))
            port = found.getsockname()[1]
        log = open(os.path.join(self.folder, "sim.log"), "w")
        lamp = subprocess.Popen([os.path.join(self.programs, "pai-sim"), "run", self.folder, "--brain", "--pads", "--kit", *scripts,
                                 "--listen", f"127.0.0.1:{port}"], env=self.env, stdout=log, stderr=log)
        self.running.append(lamp)
        until = time.monotonic() + 60
        while not os.path.exists(os.path.join(self.folder, "bus", "controls", "touch_state", "latest")):
            if lamp.poll() is not None or time.monotonic() > until:
                sys.exit(f"the lamp did not start:\n{open(log.name).read()[-3000:]}")
            time.sleep(0.2)
        rec = open(os.path.join(self.folder, "record.log"), "w")
        self.running.append(subprocess.Popen([os.path.join(self.programs, "pai-bus"), "record-all", os.path.join(self.folder, "bus.jsonl"),
                                              "--root", os.path.join(self.folder, "bus")], env=self.env, stdout=rec, stderr=rec))
        time.sleep(8)

    def stop(self):
        for process in reversed(self.running):
            if process.poll() is None:
                process.send_signal(signal.SIGINT)
                try:
                    process.wait(10)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()
        json.dump({"load": os.getloadavg()[0], "cases": self.cases, "hands": self.hands}, open(os.path.join(self.folder, "cases.json"), "w"), indent=1)

    def pads(self, *names):
        new = os.path.join(self.folder, "pads.new")
        with open(new, "w") as out:
            out.write(" ".join(names) or "none")
        at = time.time() * 1000
        os.rename(new, os.path.join(self.folder, "pads"))
        self.hands.append((at, list(names)))
        return at

    def lay(self, seconds, *names):
        at = self.pads(*names)
        time.sleep(seconds)
        return at, self.pads()

    def tap(self):
        return self.lay(self.draw.uniform(0.15, 0.5), self.draw.choice(HEAD))

    def pat(self, seconds=3.0):
        """A finger to and fro over the pads."""
        at, until, n = time.time() * 1000, time.monotonic() + seconds, 0
        order = HEAD + HEAD[2:0:-1]
        while time.monotonic() < until:
            self.pads(order[n % len(order)])
            time.sleep(self.draw.uniform(0.15, 0.25))
            n += 1
        return at, self.pads()

    def ask(self, words):
        at = time.time() * 1000
        self.sim("hear", words, self.folder)
        return at

    def case(self, name, then=6.0, **marks):
        self.cases.append(dict(name=name, end=time.time() * 1000 + then * 1000, **marks))
        time.sleep(then)


def quiet(lamp, c):
    begun = time.time() * 1000
    c("nobody touches it", 25, at=begun)
    at, off = lamp.tap(); c("a tap", at=at, off=off)
    at = time.time() * 1000
    for _ in range(10):
        lamp.lay(0.15, "head-2"); time.sleep(0.35)
    c("ten taps in five seconds", at=at, off=time.time() * 1000)
    at, off = lamp.pat(); c("a pat", at=at, off=off)
    at, off = lamp.lay(1.6, *HEAD[:2]); c("a hand rests", at=at, off=off)
    at = lamp.pads(*HEAD[:2]); time.sleep(0.4); lamp.pads(*HEAD); time.sleep(0.8); lamp.pads(*HEAD[2:]); time.sleep(0.3)
    c("two hands", at=at, off=lamp.pads())
    at, off = lamp.lay(0.2, "primary"); c("the button", at=at, off=off)


def asked(lamp, c):
    lamp.lay(0.2, "primary"); time.sleep(4)
    asked = lamp.ask("Hey Lamp, where did I touch you?"); c("asked where, after the button", 5, at=asked, words="where did i touch")
    lamp.tap(); time.sleep(4)
    asked = lamp.ask("Hey Lamp, where did I touch you now?"); c("asked where, after a tap", 5, at=asked, words="touch you now")
    asked = lamp.ask("Hey Lamp, can you feel my hand?"); c("asked with nobody there", 5, at=asked, words="feel my hand")
    at = lamp.pads(*HEAD[:2]); time.sleep(0.8); asked = lamp.ask("Hey Lamp, is my hand there?"); time.sleep(0.7)
    c("asked with a hand there", 5, at=asked, off=lamp.pads(), words="is my hand there")
    at = time.time() * 1000
    until, n, asked = time.monotonic() + 3.0, 0, None
    while time.monotonic() < until:
        lamp.pads(HEAD[n % 2 + 1]); time.sleep(0.18); n += 1
        if n == 8:
            asked = time.time() * 1000
            subprocess.Popen([os.path.join(lamp.programs, "pai-sim"), "hear", "Hey Lamp, do you like that?", lamp.folder], env=lamp.env)
    c("asked while patted", 5, at=asked, off=lamp.pads(), words="do you like that")


def talking(lamp, c):
    for name, hand in (("a tap over its words", lamp.tap), ("a pat over its words", lambda: lamp.pat(1.5)),
                       ("a hand rests over its words", lambda: lamp.lay(2.0, *HEAD[:2])), ("the button over its words", lambda: lamp.lay(0.2, "primary"))):
        lamp.ask("Hey Lamp, tell me a story.")
        time.sleep(5)
        at, off = hand()
        c(name, 7, at=at, off=off)
    lamp.ask("Hey Lamp, tell me a story.")
    time.sleep(5)
    at, off = lamp.lay(4.5, *HEAD[:2]); c("a hand that stopped it stays on over its words", 7, at=at, off=off)


def sleep(lamp, c):
    """What a hand does to a lamp asleep is `night.py`'s."""
    at, off = lamp.lay(3.6, *HEAD[:2]); c("a hand puts it to sleep", 9, at=at, off=off)
    lamp.lay(0.2, "primary"); time.sleep(9)
    at, off = lamp.lay(2.6, "primary"); c("the button puts it to sleep", 9, at=at, off=off)


def pushed(lamp, c):
    """The pushes last: a hand that pushed leaves the body limp for some seconds."""
    at = lamp.ask("Hey Lamp, do the 529 dance."); c("a dance with nobody in its way", 32, at=at)
    lamp.ask("Hey Lamp, do the 529 dance again."); time.sleep(6)
    at = time.time() * 1000; lamp.sim("push", lamp.folder); c("a hand in a dance's way", 15, at=at)
    at = time.time() * 1000; lamp.sim("push", lamp.folder); c("pushed at rest", 7, at=at)


def amid(lamp, c):
    """A hand in the middle of something: a dance it was told to do and says nothing in, and its words. The pushes last."""
    for name, hand in (("a tap in a dance", lamp.tap), ("a hand rests in a dance", lambda: lamp.lay(2.0, *HEAD[:2])),
                       ("the button in a dance", lambda: lamp.lay(0.2, "primary"))):
        lamp.ask("Hey Lamp, do the 529 dance."); time.sleep(6)
        at, off = hand(); c(name, 6, at=at, off=off)
        time.sleep(5)  # where it danced on, that is over before it's asked again
    # Its own answer to the first is no dance: the second tap finds it in its "hm".
    at, _ = lamp.lay(0.2, "head-2"); time.sleep(0.6); _, off = lamp.lay(0.2, "head-2"); c("two taps at rest", 6, at=at, off=off)
    lamp.ask("Hey Lamp, do the 529 dance."); time.sleep(7)
    at = time.time() * 1000; lamp.sim("push", lamp.folder); c("the arm pushed in a dance", 14, at=at)
    lamp.ask("Hey Lamp, tell me a story."); time.sleep(5)
    at = time.time() * 1000; lamp.sim("push", lamp.folder); c("the arm pushed while it talks", 14, at=at)


def ended(rows, at, end):
    """How long after `at` it had nothing under way any more, each by its own word: the dance, its joints as drawn, its voice. None: it went on."""
    first = lambda yes: next((round(t - at) for t, k, b in rows if at <= t < end and b is not None and yes(k, b)), None)
    return {"stop asked": first(lambda k, b: k == "act/request" and (b.get("action") or {}).get("kind") == "stop"),
            "dance over": first(lambda k, b: k == "act/progress" and "529" in str(b.get("what")) and b.get("status") not in ("started", "waits")),
            "its body still": first(lambda k, b: k == "body/now" and not (b.get("ask") or b.get("reflex") or b.get("other"))),
            "voice quiet": first(lambda k, b: k == "voice/state" and b.get("state") == "resting")}


PARTS = {part.__name__: part for part in (quiet, asked, talking, sleep, pushed, amid)}


def load(folder):
    rows = []
    with open(os.path.join(folder, "bus.jsonl")) as lines:
        for line in lines:
            entry = json.loads(line)
            head = entry.get("header")
            if head and "payload_b64" in entry:
                try:
                    rows.append((head["at_unix_ms"], head["topic"], json.loads(base64.b64decode(entry["payload_b64"]) or b"null")))
                except ValueError:
                    pass
    asked = {}
    for name in ("model", "thought"):
        asked[name] = []
        for at in (os.path.join(folder, "brain", f"{name}.asked.jsonl"),):
            if os.path.exists(at):
                asked[name] = [line for line in open(at)]
    return rows, asked


def felt(folder):
    """Each hand that was laid, by its place: how long after it the lamp was told of it, None if never; and what was told with no hand there.
    Contacts less than the pads' gap apart are one hand (`HEAD_GAP_US`); one in which the computer lost the pads is left out and counted."""
    rows, _ = load(folder)
    hands = json.load(open(os.path.join(folder, "cases.json")))["hands"]
    told, lost = {}, []
    for t, topic, b in rows:
        if topic == "controls/touch" and b:
            told.setdefault((b["session_id"], b["source"], b["contact_id"]), t)
        elif topic == "controls/touch_state" and b and any(s.get("fault") for s in b.get("sources") or []):
            lost.append(t)
    laid = []
    for place in ("primary", "head"):
        on = None
        for at, names in hands + [(float("inf"), [])]:
            here = any((name == "primary") == (place == "primary") for name in names)
            if here and on is None:
                on = [at, at]
                if laid and laid[-1][0] == place and at - laid[-1][2] < 200:
                    on = laid.pop()[1:]
            elif not here and on is not None:
                laid.append([place, on[0], min(at, rows[-1][0])])
                if on[0] > rows[-1][0] - 300:
                    laid.pop()  # the recording was full by then
                on = None
    out, away, left = [], 0, dict(told)
    for place, at, off in laid:
        first = min(((t, key) for key, t in told.items() if key[1] == place and at - 5 <= t < off + 400), default=None)
        for key, t in told.items():
            if key[1] == place and at - 5 <= t < off + 400:
                left.pop(key, None)
        if any(at - 500 <= t < off + 500 for t in lost):
            away += 1
        else:
            out.append((place, None if first is None else first[0] - at))
    return out, away, len(left)


def judge(folder):
    rows, asked = load(folder)
    out = []
    for n, case in enumerate(json.load(open(os.path.join(folder, "cases.json")))["cases"]):
        name, at, end = case["name"], case["at"], case["end"]
        off = case.get("off", at)
        mine = [row for row in rows if at - 50 <= row[0] < end]
        on = lambda topic: [(t, b) for t, k, b in mine if k == topic and b is not None]
        said = [b["gesture"] for _, b in on("controls/touch")]
        acts = [(t, b) for t, b in on("act/request") if (b.get("action") or {}).get("kind") == "act"]
        named = lambda what: [t for t, b in acts if b["action"].get("what") == what]
        did = lambda what: [t for t, b in on("act/progress") if b.get("status") == "done" and str(b.get("what", "")).endswith(what)]
        stops = [(t, b) for t, b in on("act/request") if (b.get("action") or {}).get("kind") == "stop"]
        asleep = [t for t, b in on("gate/muted") if b.get("reason") == "sleep"]
        awake = [t for t, b in on("gate/muted") if not b.get("muted")]
        speaks = [t for t, b in on("voice/state") if b.get("state") == "speaking"]
        world = [b for _, b in on("world/state")]
        # Not the last moment: there the next case's hand is on it already.
        heads = [((b.get("signals") or {}).get("head") or {}).get("hand") for t, b in on("world/state") if t < end - 200]
        touch = [b.get("touch") or {} for b in world]
        stand = [b.get("stand") for _, b in on("body/posture")]
        does = {x for _, b in on("expression/state") for x in b.get("behaviours") or []}
        told = next((line for line in asked["model"] if case.get("words") and case["words"] in line.lower()), "")
        bad, seen_ms = [], {}
        if rows[-1][0] < end - 300:
            out.append((name, None, {"pads": ["the recording was full before it"]}))
            continue

        def want(yes, what):
            if not yes:
                bad.append(what)
        want(world, "the world said nothing")
        quiet = name in ("a tap", "ten taps in five seconds", "a pat", "a hand rests", "two hands", "the button")
        if name == "nobody touches it":
            want(not said, f"told {said}"); want(True not in heads and False in heads, "a hand told")
            want(not stops and not named("hm") and not asleep, "it did something")
        if quiet:
            want(len(stops) == (name == "the button"), f"{len(stops)} stops"); want(not asleep, "it fell asleep")
            want(said if name != "the button" else True, "the pads told nothing")
            want(world and touch[-1].get("source") == ("primary" if name == "the button" else "head"), f"last touch {touch[-1:]}")
        if name == "a tap":
            want("tap" in said, f"told as {said}"); want(len(named("hm")) == 1, f"hm {len(named('hm'))} times"); want(did("hm"), "hm not done")
            want("looking up at a tap" in does, "no look up")
        if name == "ten taps in five seconds":
            want(1 <= len(named("hm")) <= 2, f"hm {len(named('hm'))} times")
        if name in ("a pat", "a hand rests", "two hands", "the button"):
            want(not named("hm"), "hm"); want(not named("falling_asleep"), "a breath")
        if name in ("a pat", "a hand rests", "two hands"):
            want("leaning into a hand" in does, "it didn't lean"); want(True in heads, "no hand told")
            want(heads and heads[-1] is False, "the hand never went")
        if name == "a pat":
            want(touch and touch[-1].get("patted"), "not told as a pat")
        if name.startswith("asked"):
            says = {"asked where, after the button": "a press of the button on your base", "asked where, after a tap": "a tap on your head",
                    "asked with nobody there": "No hand is on your head now", "asked with a hand there": "A hand is on your head now",
                    "asked while patted": "Somebody is patting your head now"}[name]
            want(told, "the talk was never asked"); want(not told or says in told, "told: " + "; ".join(
                part for part in told.replace("\\n", "\n").split("\n") if "your head" in part and len(part) < 200 or "last touched" in part)[:300])
            want(speaks, "it said nothing")
        if name.endswith("over its words"):
            before = [b.get("state") for t, k, b in rows if k == "voice/state" and t < at][-1:]
            want(before == ["speaking"], f"it wasn't speaking ({before})")
            want(len(stops) == 1, f"{len(stops)} stops")
            rest = [t for t, b in on("voice/state") if b.get("state") == "resting"]
            seen_ms = {"stop asked after ms": round(stops[0][0] - at) if stops else None, "voice quiet after ms": round(rest[0] - at) if rest else None}
            want(rest and rest[0] - at < 1500, f"quiet after {rest[0] - at:.0f} ms" if rest else "it talked on")
            want(not named("hm"), "hm into its answer"); want(not asleep, "it fell asleep")
        if name.endswith("puts it to sleep"):
            want(asleep, "it didn't sleep"); want("folding" in stand or "folded" in stand, f"it stands: {set(stand)}")
            if name.startswith("a hand"):
                breath = named("falling_asleep")
                want(breath and asleep and breath[0] < asleep[0], "no breath before the sleep"); want(did("falling_asleep"), "the breath wasn't done")
            else:
                want(not named("falling_asleep"), "a breath for the button")
        if name in ("pushed at rest", "a hand in a dance's way"):
            # Pushed, or turned along with the hand (`yield`), which is over before `body/hand` says it.
            felt = sorted([t for t, b in on("body/hand") if b.get("pushed")]
                          + [t for t, b in on("robot/outcome") + on("act/progress") if b.get("what") == "move.yield" and b.get("why") == "hand"])
            want(felt and felt[0] - at < 1500, f"felt after {felt[0] - at:.0f} ms" if felt else "not felt")
            want(any(((b.get("self") or {}).get("hand") or {}).get("pushed") or "yield" in json.dumps((b.get("self") or {}).get("last") or []) for b in world), "the world wasn't told")
        if name == "a hand in a dance's way":
            ends = [b for _, b in on("act/progress") if b.get("status") not in ("started", "waits") and "529" in str(b.get("what"))]
            # It yields to the hand, and by that the dance is a person's to have ended.
            want([(b.get("status"), b.get("by")) for b in ends][:1] == [("stopped", "person")], f"the dance ended {[(b.get('status'), b.get('why'), b.get('by')) for b in ends]}")
        if name.endswith(("in a dance", "while it talks")):
            seen_ms = ended(rows, at, end)
            now = [b for t, k, b in rows if k == "act/now" and t < at][-1:]
            dances = "529" in json.dumps(now); talks = [b.get("state") for t, k, b in rows if k == "voice/state" and t < at][-1:] == ["speaking"]
            want(dances and not talks if name.endswith("in a dance") else talks, "it wasn't in the middle of it")
            over = seen_ms["dance over" if name.endswith("in a dance") else "voice quiet"]
            want(over is not None and over <= 300, f"over after {over} ms")
            want(not named("hm"), "hm into it"); want(not asleep, "it fell asleep")
        if name == "two taps at rest":
            want(not stops, f"{len(stops)} stops"); want("tap" in said, f"told as {said}"); want(not asleep, "it fell asleep")
        if name == "a dance with nobody in its way":
            ends = [b.get("status") for _, b in on("act/progress") if b.get("status") not in ("started", "waits") and "529" in str(b.get("what"))]
            want(ends == ["done"], f"the dance ended {ends}"); want(not [1 for _, b in on("body/hand") if b.get("pushed")], "a hand nobody laid")
        # The pads of a stalled computer: pai-controls then rightly takes no hand, so the case says nothing.
        lost = sorted({source.get("fault") for t, k, b in rows if k == "controls/touch_state" and (at if case.get("words") is None else at - 6000) - 500 <= t < off + 500
                       for source in b.get("sources") or [] if source.get("fault")})
        if lost and not name.startswith(("a dance", "pushed", "a hand in", "the arm")):
            bad = None
        out.append((name, bad, {"pads": lost, "touch": said, "acts": [b["action"].get("what") for _, b in acts], "stops": len(stops), **seen_ms}))
    return out


def show_felt(folders):
    each, away, none_there = [], 0, 0
    for folder in folders:
        some, lost, extra = felt(folder)
        each, away, none_there = each + some, away + lost, none_there + extra
    for place in ("head", "primary"):
        here = [ms for at, ms in each if at == place]
        ms = sorted(x for x in here if x is not None)
        if here:
            print(f"FELT {place}: {len(ms)} of {len(here)} hands told; the middle {ms[len(ms) // 2]:.0f} ms, nine in ten {ms[len(ms) * 9 // 10]:.0f}, longest {ms[-1]:.0f}; "
                  f"within 200 ms {sum(x <= 200 for x in ms)}" if ms else f"FELT {place}: none of {len(here)} hands told")
    print(f"FELT with no hand there: {none_there}; hands left out as the computer lost the pads: {away}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("do", choices=("play", "judge"))
    parser.add_argument("folder", nargs="+")
    parser.add_argument("--bin")
    parser.add_argument("--seed", default="1")
    parser.add_argument("--part", choices=PARTS, help="of the cases; each about a minute, within what one recording holds")
    args = parser.parse_args()
    if args.do == "play":
        lamp = Lamp(os.path.abspath(args.folder[0]), os.path.abspath(args.bin), args.seed)
        try:
            lamp.start()
            lamp.sim("people", "1", lamp.folder)
            time.sleep(2)
            PARTS[args.part](lamp, lamp.case)
        finally:
            lamp.stop()
    right = {}
    for folder in args.folder:
        for name, bad, seen in judge(folder):
            if bad is None:
                print(f"CASE none {name}: the computer lost the pads or the recording was over, not counted | {json.dumps(seen)}")
                continue
            right.setdefault(name, []).append(not bad)
            print(f"CASE {'bad' if bad else 'ok'} {name}: {'; '.join(bad) or 'right'} | {json.dumps(seen)}")
    for name, each in right.items():
        print(f"| {name} | {sum(each)} of {len(each)} |")
    show_felt(args.folder)


if __name__ == "__main__":
    main()
