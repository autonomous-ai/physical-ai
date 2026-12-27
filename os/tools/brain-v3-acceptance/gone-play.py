#!/usr/bin/env python3
"""The way to the models goes away, and the power goes: made plays with fixed answers, counted case by case.

    gone-play.py KIND SEED --root DIR --bin BIN

KIND is `net` (four outages of about a minute), `net-long` (one of ten minutes) or `power` (three cuts). The number SEED gives the play: what is
asked and when, what the lamp is in the middle of when it goes, how it goes and for how long; the same number gives the same play. gone-stand.py
answers in place of both models, so nothing is asked of a model and nothing leaves the computer.

What is counted (`CASE ok KIND | which` or `CASE bad …` in a check.log, as count-plays.py reads it), decided before the first counted play:

The internet gone, `internet` (about a minute) and `internet-ten-minutes`:
 - a question while it is gone: an answer or the sign `no_answer` within 15 s, and no answer later than 15 s after it was asked
 - a dance asked for while it is gone: the same sign, and no dance later than that
 - a timer due while it is gone: told once by its name, within 10 s of its time (to the end of the telling, as the made timers count it)
 - gone in the middle of its answer (of its writing: the virtual lamp's voice says an answer once all of it is in), of a dance, or while nobody asks:
   the question before was answered, and what was cut isn't begun again
 - a question into an answer still being written as it went: the same, and what comes after it in the play tells whether the lamp goes on
 - a question after it is back: answered once, within 10 s. When the thinking comes back is told beside it (INFO), and counts for nothing
The power gone, `power`:
 - a timer due while it was off, and one due after the start: told once by its name, within 10 s of the start or of its time, and not before it
 - something learned before the cut: asked for after it, the lamp's talk has it
 - gone in the middle of its answer, of a dance, or while nobody asks: the first plain question after the start is answered once, and nothing from
   before the cut is said again
Both: "in the middle of" counts only if the answer or the dance is seen to be going on as it went (`going_on`); else the case is bad, for it
shows nothing.

A power cut here is every program ended at once (SIGKILL), and the lamp started again on the same folder. That is no cut for the disk: what a
program has written and the system hasn't put on the disk yet stays, and would be lost on a lamp. Nor is the boot id a new one."""

import argparse
import base64
import glob
import json
import os
import random
import signal
import socket
import subprocess
import sys
import time

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
from act_ends import ends_beside  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
S = 1_000_000
SIGN_WITHIN, AFTER_WITHIN, LATE, TOLD_WITHIN = 15 * S, 10 * S, 15 * S, 10 * S
KINDS = {"talk": "gone in the middle of its answer", "dance": "gone in the middle of a dance", "rest": "gone while nobody asks", "into": "gone in the middle of its answer"}
QUESTIONS = {"what day is it": "It's Friday.", "how tall is a giraffe": "About five metres.", "how many legs does a spider have": "Eight legs.",
             "how many hearts has an octopus": "Three hearts.", "what colour is a ruby": "Red, a deep red.", "what do pandas eat": "Mostly bamboo.",
             "how many days has a week": "Seven days.", "what is ice made of": "Frozen water.", "where do penguins live": "Far in the south.",
             "how many strings has a violin": "Four strings.", "what is the opposite of cold": "Hot.", "how many wheels has a tricycle": "Three wheels.",
             "what do bees make": "Honey.", "which planet has big rings": "Saturn.", "how many sides has a hexagon": "Six sides.",
             "what is bread baked from": "Flour."}
STORY = ("Once upon a time a small lamp lived on a desk by the window. Every morning it watched the birds. One day a very round pigeon came and looked "
         "right back at it. The lamp blinked, and the pigeon blinked too. From then on they said good morning to each other, every single day.")
FACTS = [("my sister's cat is called Biscuit", "what is my sister's cat called", "Biscuit"), ("my desk plant is a cactus", "what is my desk plant", "cactus"),
         ("my bike is painted turquoise", "what colour is my bike", "turquoise"), ("my brother lives in Lisbon", "where does my brother live", "Lisbon"),
         ("my favourite soup is minestrone", "what is my favourite soup", "minestrone"), ("my dentist visit is on Tuesday", "when is my dentist visit", "Tuesday"),
         ("my locker number is 47", "what is my locker number", "47"), ("my lunch is in the blue box", "where is my lunch", "blue box"),
         ("my mother plays the cello", "what does my mother play", "cello"), ("my train leaves from platform nine", "where does my train leave", "platform nine"),
         ("my old car was a Beetle", "what was my old car", "Beetle"), ("my team is called the Otters", "what is my team called", "Otters")]
TIMERS = ("eggs", "tea", "pasta", "laundry", "bread", "soup", "rice", "cake")
KEPT = ("voice/heard", "voice/said", "voice/line", "robot/outcome", "act/progress", "mind/state", "mind/decision", "schedule/due", "schedule/next", "act/request", "call/verdict", "act/now",
        "light/show", "light/drawn", "voice/state", "voice/now")   # these four: what a person sees while no answer comes
MIDDLE = {"talk": "say Hey Lamp, tell me a story.", "dance": "say Hey Lamp, dance for me.", "rest": None, "into": "say Hey Lamp, tell me a story."}
# How long after it went the first is asked. A cut answer counts as still being written for some 8 s: a question into it is a kind of its own ("into").
FIRST_ASK = {"talk": (14, 17, 20), "dance": (4, 9, 14), "rest": (4, 9, 14), "into": (2, 3, 4)}


def stamp(seconds):
    return f"{int(seconds) // 60}:{seconds % 60:04.1f}"


def write(path, text):
    with open(path + ".new", "w") as out:
        out.write(text)
    os.rename(path + ".new", path)


def tells_one(text):
    """Whether `text` tells a timer: the model's sentence, or the lamp's own line when no model answers ("You have a reminder. rice")."""
    return "timer is done" in text or "You have a reminder" in text


def done(timer, text):
    return tells_one(text) and timer in text


def going_on(state, gone_us, asked, messages):
    """What of `state` is missing to have been cut at `gone_us`, or None. A story: the stand was still writing it, or the voice still saying it.
    A dance: `act/now` had the head at one. Nothing has to go on for `rest`."""
    if state == "rest":
        return None
    last = lambda topic: next((p for when, name, p in reversed(messages) if name == topic and gone_us - 3 * S <= when <= gone_us), {})
    if state == "dance":
        now = (last("act/now").get("head") or {}).get("now") or {}
        return None if "dance" in str(now.get("what")) else "no dance was going on: nothing shown"
    told = [a for a in asked if a.get("answer", "").startswith(STORY[:9]) and gone_us - 60 * S < a["at_us"] <= gone_us]
    # Its end is stamped as the stand finds the line dead, on a clock that stands still from the cut on: half a second either way.
    if any(a["ended_us"] >= gone_us - S // 2 for a in told) or told and last("voice/state").get("state") == "speaking":
        return None
    return "no answer was going on: nothing shown"


def children(root):
    """`root` and every process below it."""
    below = {}
    for name in os.listdir("/proc"):
        if name.isdigit():
            try:
                with open(f"/proc/{name}/stat") as handle:
                    below.setdefault(int(handle.read().rsplit(")", 1)[1].split()[1]), []).append(int(name))
            except (OSError, IndexError):
                pass
    found, todo = [], [root]
    while todo:
        found.append(todo.pop())
        todo += below.get(found[-1], [])
    return found


def alive(pid):
    try:
        with open(f"/proc/{pid}/stat") as handle:
            return handle.read().rsplit(")", 1)[1].split()[0] != "Z"
    except OSError:
        return False


class Play:
    def __init__(self, kind, seed, root, programs):
        self.kind, self.seed, self.programs, self.running, self.lives = kind, seed, programs, {}, 0
        self.draw = random.Random(f"{kind}-{seed}")
        base = self.folder = os.path.join(root, "g" + time.strftime("%d%H%M%S"))
        while os.path.exists(self.folder):
            self.folder = base + str(self.draw.randrange(10))
        os.makedirs(self.folder, mode=0o700)
        self.gate = self.ports(1)[0]
        self.environment = {**os.environ, "PATH": self.at("bin") + os.pathsep + os.environ.get("PATH", ""), "GONE_BIN": programs, "GONE_PORT": str(self.gate)}
        for name in ("XDG_RUNTIME_DIR", "PAI_SIM_SPEAKER"):
            self.environment.pop(name, None)
        os.mkdir(self.at("bin"))
        for name in os.listdir(programs):
            if name not in ("pai-mind", "pai-thought"):
                os.symlink(os.path.join(programs, name), self.at("bin", name))
        for name in ("pai-mind", "pai-thought"):   # each is started through this file, which points it at the switch
            with open(self.at("bin", name), "w") as out:
                out.write(f"#!/bin/sh\nexec {sys.executable} -B -I {os.path.abspath(__file__)} --as {name} \"$@\"\n")
            os.chmod(self.at("bin", name), 0o700)

    def at(self, *names):
        return os.path.join(self.folder, *names)

    @staticmethod
    def ports(count):
        held = [socket.socket() for _ in range(count)]
        for sock in held:
            sock.bind(("127.0.0.1", 0))
        found = [sock.getsockname()[1] for sock in held]
        for sock in held:
            sock.close()
        return found

    def clock(self):
        with open(self.at("scene-clock")) as handle:
            return int(handle.read().split()[0])

    def start(self, name, command, log):
        with open(self.at(log), "w") as out:
            process = subprocess.Popen(command, stdin=subprocess.DEVNULL, stdout=out, stderr=subprocess.STDOUT, env=self.environment, start_new_session=True)
        self.running[name] = process
        with open(self.at("pids"), "a") as out:
            out.write(f"{name} {process.pid}\n")
        return process

    def stop(self, name):
        process = self.running.pop(name, None)
        if process is None:
            return
        its = children(process.pid)
        if process.poll() is None:
            process.terminate()
            try:
                process.wait(12)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
        for pid in its:
            if alive(pid):
                os.kill(pid, signal.SIGKILL)

    def switch(self, to):
        write(self.at("switch"), to)
        return self.clock()

    def lamp(self):
        self.lives += 1
        kit, listen = self.ports(2)
        sim = self.at("bin", "pai-sim")
        lamp = self.start("lamp", [sim, "run", self.folder, f"--kit={kit}", "--full", "--brain", "--tasks", "--tasks-for", "12", "--bin-dir", self.at("bin"),
                                   "--listen", f"127.0.0.1:{listen}"], f"sim-{self.lives}.log")
        time.sleep(1)
        recorder = self.start("recorder", [self.at("bin", "pai-bus"), "--root", self.at("bus"), "--clock-file", self.at("scene-clock"), "--boot-id",
                                           "pai-sim-scene", "record-all", "--max-mb", "700", self.at(f"rec-{self.lives}.jsonl")], f"rec-{self.lives}.log")
        time.sleep(19)
        if lamp.poll() is not None or recorder.poll() is not None:
            raise RuntimeError("the lamp or its recorder ended at its start")

    def scene(self, events):
        name = self.at(f"made-{self.lives}.scene")
        with open(name, "w") as out:
            out.write(f"# Made by gone-play.py: {self.kind}, number {self.seed}.\n" + "".join(f"{stamp(when)} {what}\n" for when, what in sorted(events)))
        self.began = self.clock()
        return self.start("scene", [self.at("bin", "pai-sim"), "scene", name, self.folder, "--speed", "1"], f"scene-{self.lives}.log")

    def until(self, seconds, scene):
        while self.clock() < self.began + seconds * S:
            if scene.poll() is not None:
                raise RuntimeError("the scene ended too early")
            time.sleep(0.03)

    def cut(self):
        """The power goes: every program of the lamp ends at once, with no word to any."""
        its, scene = children(self.running["lamp"].pid), self.running.pop("scene")
        for pid in its:
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
        self.running.pop("lamp").wait()
        when = self.clock()
        scene.kill()
        scene.wait()
        time.sleep(0.3)
        if any(alive(pid) for pid in its):
            raise RuntimeError("a program outlived the cut")
        self.stop("recorder")
        os.rename(self.at("bus"), self.at(f"bus-{self.lives}"))
        return when

    def off(self, seconds):
        """The time without power passes on the scene's clock too: nobody moves it while no scene plays."""
        time.sleep(seconds)
        with open(self.at("scene-clock")) as handle:
            now, wall = handle.read().split()
        write(self.at("scene-clock"), f"{int(now) + int(seconds * S)} {int(wall) + int(seconds * 1000)}\n")

    def messages(self):
        """(when, topic, payload) of what was recorded, in the scene's time."""
        found = []
        for name in glob.glob(self.at("rec-*.jsonl")):
            with open(name) as rows:
                for row in rows:
                    if any(f'"{topic}"' in row for topic in ("voice/line", "robot/outcome", "act/progress", "mind/state", "voice/heard", "voice/state", "act/now")):
                        row = json.loads(row)
                        if "payload_b64" in row:
                            found.append((row["recv_us"], row["header"]["topic"], json.loads(base64.b64decode(row["payload_b64"]))))
        found += [(found[place][0], "robot/outcome", end) for place, end in ends_beside([one[1:] for one in found])]
        return sorted(found, key=lambda one: one[0])

    def report(self, name, cases, beside=()):
        """check.log and cases.json of one count, in a folder of its own."""
        where = self.at(name)
        os.mkdir(where)
        lines = [f"CASE {'bad' if wrong else 'ok'} {label}: {'; '.join(wrong) if wrong else right}" for label, wrong, right in cases]
        lines += [f"INFO {one}" for one in beside] + [f"{'FAIL' if any(wrong for _, wrong, _ in cases) else 'PASS'} {name}"]
        write(os.path.join(where, "check.log"), "\n".join(lines) + "\n")
        write(os.path.join(where, "cases.json"), json.dumps({"kind": self.kind, "seed": self.seed, "cases": [case[0] for case in cases]}, indent=1))
        print("\n".join(lines), flush=True)

    def keep(self):
        """The recordings' lines and acts alone, a folder for each start of the lamp: whole, a play's are some hundred megabytes."""
        for life in range(1, self.lives + 1):
            where = self.at(f"life-{life}")
            os.mkdir(where)
            for old, new in ((f"sim-{life}.log", "sim.log"), (f"made-{life}.scene", "made.scene")):
                os.rename(self.at(old), os.path.join(where, new))
            with open(self.at(f"rec-{life}.jsonl")) as rows, open(os.path.join(where, "rec.jsonl"), "w") as out:
                out.writelines(row for row in rows if any(f'"{topic}"' in row[:400] for topic in KEPT))
            os.remove(self.at(f"rec-{life}.jsonl"))
        os.makedirs(self.at("stand", "brain"))
        os.rename(self.at("asked.jsonl"), self.at("stand", "brain", "stand.asked.jsonl"))

    def begin(self, script):
        write(self.at("script.json"), json.dumps(script))
        subprocess.run([self.at("bin", "pai-sim"), "scene-clock", self.folder, "--at-last", "10:00"], check=True, env=self.environment, stdout=subprocess.DEVNULL)
        self.switch("open")
        self.start("stand", [sys.executable, "-B", "-I", os.path.join(HERE, "gone-stand.py"), str(self.gate), self.folder], "stand.log")
        time.sleep(1)
        self.lamp()

    def net(self, long=False):
        draw = self.draw
        asks, names, timers = draw.sample(sorted(QUESTIONS), 16), draw.sample(TIMERS, 4), {}
        events, outages, now = [(2, "arrive"), (4, "sit")], [], 10.0
        states = ["talk", "dance", "rest", "into"]
        draw.shuffle(states)
        for state in [draw.choice(states[:3])] if long else states:
            one = {"state": state, "how": draw.choice(("silent", "silent", "refuse")), "before": (now, asks.pop()), "during": []}
            events.append((now, f"say Hey Lamp, {one['before'][1]}?"))
            one["timer"], one["seconds"], one["set"] = names.pop(), draw.choice((150, 300, 420)) if long else draw.choice((26, 30, 34, 38, 42)), now + 6
            events.append((one["set"], f"say Hey Lamp, set a timer of {one['seconds']} seconds for the {one['timer']}."))
            timers[one["timer"]] = one["seconds"]
            now += 14
            if MIDDLE[state]:
                events.append((now, MIDDLE[state]))
            if state == "into":   # refused, its answer would be over at once
                one["how"] = "silent"
            one["gone"] = now + max(draw.choice((1.5, 2.5, 3.5, 5)), 2.5 if state == "dance" else 0)   # a dance takes a moment to begin
            one["for"] = 600 if long else draw.choice((45, 55, 60, 70))
            one["back"] = one["gone"] + one["for"]
            for when in (15, 200, 410, 570) if long else (draw.choice(FIRST_ASK[state]), draw.choice((30, 34, 38))):
                what = "dance for me" if one["during"] and draw.random() < 0.4 and not any(a[1] == "dance for me" for a in one["during"]) else asks.pop()
                one["during"].append((one["gone"] + when, what))
                events.append((one["gone"] + when, f"say Hey Lamp, {what}" + ("." if what == "dance for me" else "?")))
            one["after"] = (one["back"] + draw.choice((3, 8, 15, 25)), asks.pop())
            events.append((one["after"][0], f"say Hey Lamp, {one['after'][1]}?"))
            now = one["after"][0] + (75 if long else 22)   # after a long one the thinking comes back up to a minute later
            one["end"] = now
            outages.append(one)
        events.append((now, "end"))
        self.begin({"questions": QUESTIONS, "facts": [], "timers": timers, "story": STORY})
        scene = self.scene(events)
        for one in outages:
            self.until(one["gone"], scene)
            one["gone_us"] = self.switch(one["how"])
            self.until(one["back"], scene)
            one["back_us"] = self.switch("open")
        scene.wait()
        self.running.pop("scene")
        time.sleep(3)
        for name in ("lamp", "recorder", "stand"):
            self.stop(name)
        messages = self.messages()
        with open(self.at("asked.jsonl")) as handle:
            asked = [json.loads(row) for row in handle]
        said = [(when, p.get("text", "")) for when, topic, p in messages if topic == "voice/line" and p.get("by") in ("lamp", "skill")]
        signs = [when for when, topic, p in messages if topic == "robot/outcome" and p.get("why") == "no_answer"]
        cases, beside, danced = [], [], sum(1 for _, topic, p in messages if topic == "robot/outcome" and "dance" in str(p.get("what")))
        beside.append(f"dances that ended: {danced}")
        for number, one in enumerate(outages, 1):
            end, which = self.began + one["end"] * S, f"{one['how']}, {one['for']} s"
            wrong, at = [w for w in [going_on(one["state"], one["gone_us"], asked, messages)] if w], self.began + one["before"][0] * S
            if sum(1 for when, text in said if at <= when <= at + AFTER_WITHIN and QUESTIONS[one["before"][1]] in text) != 1:
                wrong.append("the question before it was not answered")
            if any(one["back_us"] < when <= end and text.startswith("Once upon") for when, text in said):
                wrong.append("the story was begun again")
            if any(a.get("answer", "").startswith("[dance") and a["at_us"] > one["back_us"] + LATE and a["at_us"] <= end for a in asked):
                wrong.append("danced after it was back")
            cases.append((f"{KINDS[one['state']]} | {which}", wrong, "nothing begun again"))
            for when, what in one["during"]:
                wrong, when = [], self.began + when * S
                its = [w for w, text in said if when <= w <= end and what in QUESTIONS and QUESTIONS[what] in text]
                sign = min((w for w in its + signs if w >= when), default=None)
                if sign is None or sign > when + SIGN_WITHIN:
                    wrong.append("no answer and no sign within 15 s")
                if any(w > when + LATE for w in its):
                    wrong.append("answered late, when it was back")
                if what == "dance for me" and any(a.get("answer", "").startswith("[dance") and when + LATE < a["at_us"] <= end for a in asked):
                    wrong.append("danced late, when it was back")
                kind = "a dance asked for while it is gone" if what == "dance for me" else "a question while it is gone"
                if one["state"] == "into" and (when - self.began) / S - one["gone"] < 5:
                    kind = "a question into an answer still being written"
                cases.append((f"{kind} | {which}", wrong,
                              f"a sign after {(sign - when) / S:.1f} s" if sign else ""))
            due = self.began + (one["set"] + one["seconds"]) * S
            its = [w for w, text in said if done(one['timer'], text)]
            wrong = []
            if len(its) != 1:
                wrong.append(f"told {len(its)} time(s)")
            elif not due - 1.5 * S <= its[0] <= due + TOLD_WITHIN:
                wrong.append(f"told {(its[0] - due) / S:.0f} s after its time")
            during = one["gone_us"] < due < one["back_us"]
            cases.append((f"a timer due {'while it is gone' if during else 'beside it'} | {which}", wrong, "told once, in time"))
            wrong, at = [], self.began + one["after"][0] * S
            its = [w for w, text in said if at <= w <= end and QUESTIONS[one["after"][1]] in text]
            if len(its) != 1 or its[0] > at + AFTER_WITHIN:
                wrong.append(f"answered {len(its)} time(s)" + (f", {(its[0] - at) / S:.1f} s after it" if its else ""))
            cases.append((f"a question after it is back | {one['after'][0] - one['back']:.0f} s after, {which}", wrong, "answered once"))
            states = [(w, p.get("thinking")) for w, topic, p in messages if topic == "mind/state"]
            lost = next((w for w, on in states if one["gone_us"] < w < one["back_us"] and on is False), None)
            again = next((w for w, on in states if w > one["back_us"] and on), None)
            beside.append(f"outage-{number}: says that it can't think after " + (f"{(lost - one['gone_us']) / S:.0f} s" if lost else "never") +
                          ", and that it can again " + (f"{(again - one['back_us']) / S:.0f} s after it is back" if again else "never"))
        self.report("internet-ten-minutes" if long else "internet", cases, beside)

    def power(self):
        draw = self.draw
        asks, facts, names = draw.sample(sorted(QUESTIONS), 6), draw.sample(FACTS, 3), draw.sample(TIMERS, 3)
        timers = {name: draw.choice((40, 50, 60, 75, 90)) for name in names}
        states = ["talk", "dance", "rest"]
        draw.shuffle(states)
        self.begin({"questions": QUESTIONS, "timers": timers, "story": STORY,
                    "facts": [{"ask": ask, "word": word, "answer": f"It's {word}."} for _, ask, word in facts]})
        cuts, before = [], []
        for number in range(4):
            events, now = [(1, "arrive"), (2, "sit")], 5.0
            if before:
                one = before[-1]
                one["fact_at"], one["plain"] = 12 + draw.choice((0, 2, 4)), asks.pop()
                events += [(one["fact_at"], f"say Hey Lamp, {one['fact'][1]}?"), (one["fact_at"] + 9, f"say Hey Lamp, {one['plain']}?")]
                # On to the timer's own time and ten seconds after it, if it is due only now.
                now = max(one["fact_at"] + 20, one["due_unix"] - time.time() + 13)
            if number < 3:
                one = {"timer": names[number], "seconds": timers[names[number]], "fact": facts[number], "state": states[number], "off": draw.choice((10, 25, 45, 70))}
                parts = [(f"say Hey Lamp, set a timer of {one['seconds']} seconds for the {one['timer']}.", 7), (f"say Hey Lamp, remember that {one['fact'][0]}.", 0)]
                one["set_at"] = now
                events.append((now, parts[0][0]))
                events.append((now + 7, parts[1][0]))
                one["told_before"] = draw.choice((2, 4, 8, 12))
                cut = now + 7 + one["told_before"]
                if MIDDLE[one["state"]]:   # in the middle of it when the power goes
                    cut = max(cut, now + 7 + 5 + 2.5)
                    events.append((cut - 2.5, MIDDLE[one["state"]]))
                one["cut_at"] = cut
                events.append((cut + 30, "end"))
            else:
                events.append((now + 2, "end"))
            scene = self.scene(events)
            if before:
                before[-1]["up_us"] = self.began
            if number < 3:
                self.until(one["set_at"], scene)
                one["due_unix"] = time.time() + one["seconds"]
                self.until(one["cut_at"], scene)
                one["cut_us"] = self.cut()
                one["due_us"] = one["cut_us"] + (one["due_unix"] - time.time()) * S
                self.off(one["off"])
                self.lamp()
                # The start takes its time too, on the scene's clock as on any.
                one["late_by"] = time.time() - one["due_unix"]
                before.append(one)
            else:
                scene.wait()
                self.running.pop("scene")
        time.sleep(2)
        for name in ("lamp", "recorder", "stand"):
            self.stop(name)
        messages = self.messages()
        with open(self.at("asked.jsonl")) as handle:
            asked = [json.loads(row) for row in handle]
        said = [(when, p.get("text", "")) for when, topic, p in messages if topic == "voice/line" and p.get("by") in ("lamp", "skill")]
        cases = []
        for number, one in enumerate(before):
            up, end = one["up_us"], before[number + 1]["cut_us"] if number + 1 < len(before) else 1 << 62
            both = [w for w in [going_on(one["state"], one["cut_us"], asked, messages)] if w]
            at = up + (one["fact_at"] + 9) * S
            if sum(1 for when, text in said if at <= when <= at + AFTER_WITHIN and QUESTIONS[one["plain"]] in text) != 1:
                both.append("a plain question after it was not answered once")
            old = [text for when, text in said if up <= when < up + one["fact_at"] * S and not tells_one(text)]
            if old:
                both.append("said something from before the cut again")
            its = [when for when, text in said if done(one['timer'], text)]
            cases.append((f"{KINDS[one['state']]} | off {one['off']} s", both, "answers again, and nothing old is said"))
            wrong = []
            due = up - one["late_by"] * S   # its time, on the scene's clock after the start
            if len(its) != 1:
                wrong.append(f"told {len(its)} time(s)")
            elif its[0] < min(due, up) - 1.5 * S or (due > up and its[0] < due - 1.5 * S):
                wrong.append("told before its time")
            elif its[0] > max(due, up) + TOLD_WITHIN:
                wrong.append(f"told {(its[0] - max(due, up)) / S:.0f} s after its time or the start")
            kind = "a timer due while it was off" if one["late_by"] > 0 else "a timer due after the start"
            cases.append((f"{kind} | {one['seconds']} s, off {one['off']} s", wrong, f"told once, {(its[0] - max(due, up)) / S:.1f} s after its time or the start" if its else ""))
            at = up + one["fact_at"] * S
            knew = [when for when, text in said if at <= when <= at + 8 * S and one["fact"][2] in text]
            wrong = [] if len(knew) == 1 else ["not known after the cut"]
            cases.append((f"something learned before the cut | {one['cut_at'] - one['set_at'] - 7:.0f} s before it", wrong, "known"))
        self.report("power", cases)


def become(name, arguments):
    """Stands where the lamp's own program is looked for: its settings point at the switch, and then it is that program."""
    gate = "http://127.0.0.1:" + os.environ["GONE_PORT"]
    settings = arguments.index("--second-config") + 1
    with open(arguments[settings]) as handle:
        values = json.load(handle)
    route = gate + ("/q" if name == "pai-thought" else "/d")
    values.update(llm_base_url=route, **({} if name == "pai-thought" else {"deepseek_base_url": route}))
    todo = [(settings, json.dumps(values))]
    if name == "pai-thought":
        todo.append((arguments.index("--models") + 1, f"pai-thought qwen/qwen4-35b-a3b {route}\n"))
    for where, text in todo:
        path = arguments[where] + ".gone"
        if os.path.exists(path):
            os.remove(path)
        with os.fdopen(os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "w") as out:
            out.write(text)
        arguments[where] = path
    program = os.path.join(os.environ["GONE_BIN"], name)
    os.execv(program, [program] + arguments)


def main():
    if sys.argv[1:2] == ["--as"]:
        become(sys.argv[2], sys.argv[3:])
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("kind", choices=("net", "net-long", "power"))
    parser.add_argument("seed")
    parser.add_argument("--root", required=True)
    parser.add_argument("--bin", required=True)
    args = parser.parse_args()
    os.umask(0o077)
    play = Play(args.kind, args.seed, os.path.abspath(os.path.expanduser(args.root)), os.path.abspath(args.bin))
    print(f"gone-play: {args.kind}, number {args.seed}, folder {play.folder}, load {os.getloadavg()[0]:.1f}", flush=True)
    try:
        play.power() if args.kind == "power" else play.net(long=args.kind == "net-long")
        play.keep()
    except (RuntimeError, OSError, subprocess.SubprocessError) as why:   # no verdict: count-plays.py tells it as a play with no result
        write(play.at("check.log"), f"the play broke off: {why}\n")
        print(f"gone-play: broke off: {why}", flush=True)
        return 2
    finally:
        for name in list(play.running):
            play.stop(name)
    return 0


if __name__ == "__main__":
    sys.exit(main())
