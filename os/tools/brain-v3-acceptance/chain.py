"""The chain test: follows one real event through every topic of its flow, from what started it to what the lamp knows of it after.

  chain.py RECORDING.jsonl [--scene FILE.scene] [--flow N] [--each]        a recording of the whole bus (`pai-bus record-all`)
  chain.py RUNDIR … [--each] [--by-topic]                                  a lamp's runs of a list (cases.jsonl and bus.jsonl)
  chain.py RESULTS.json …                                                  what --save kept, summed
  chain.py --table | --topics                                              the steps of each flow; every topic a recording needs

Each step names the topic, the one program that may say it by the design, and what has to be in it. A step is
  right     the message is there, once, complete, from that program;
  old       all of that, but another program said it: the old voice, or the virtual lamp's stand-in for the voice;
  wrong     missing, twice, incomplete, or after its time;
  unnamed   all of that, but this recording doesn't keep which program said it;
  unseen    this recording lacks a topic the step needs, or what was really said isn't known. It is never counted as right.
  nothing   there was nothing to look at: no words were said, so nobody was talked over. It counts for nobody.
What was really said, and when, comes from the scene or from the list that was played, never from what the lamp heard
(Reviewer 5, 8085396792): a call or a "stop" it missed is wrong, and so is one that nobody said.
A chain is right only if no step is wrong or unseen, and one at least is right. One with `old` or `unnamed` steps is told apart: the way is right, and the program
is another, or unknown.
No word anybody said is printed. The numbers in here judge a recording; no program of the lamp reads them.
"""
import argparse
import collections
import difflib
import json
import os
import re
import sys

S = 1_000_000
RIGHT, UNNAMED, OLD, UNSEEN, WRONG = "right", "unnamed", "old", "unseen", "wrong"   # from best to worst
NOTHING = "nothing"

# What somebody really said, from when to when, in the recording's microseconds; no words for a hand, a button or a stop's sound
# alone. `ours`: whether it was meant for the lamp, None when the list doesn't say. `sounded`: a sound was played, not a word alone.
Said = collections.namedtuple("Said", "a e words ours id sounded", defaults=(None, "", True))
STOPS = {"stop", "stop it", "stop please", "please stop", "stop talking", "ok stop", "okay stop", "stop now", "be quiet", "quiet"}
PAUSES = {"wait", "wait a moment", "hold on", "one moment", "pause"}

# Which program says a topic, by the design: the name it signs with. The one mind signs as `mind` and as `call`.
SAYS = {
    "name/heard": {"name"}, "stop/heard": {"stop"}, "hearing/line": {"hear"}, "hearing/turn": {"hear"}, "hearing/heard": {"hear"}, "stop/settled": {"mind", "call"},
    "call/verdict": {"call", "mind"}, "mind/decision": {"mind"}, "thought/step": {"thought"}, "gate/hold": {"gate"}, "gate/muted": {"gate"}, "gate/senses": {"gate"},
    "act/turns": {"act"}, "voice/line": {"speak"}, "voice/state": {"speak"}, "world/state": {"lamp_world"},
    "act/request light": {"expression"}, "act/request look": {"attention"}, "act/request stop": {"gate"}, "act/request thought": {"thought"},
    "mic2/over_voice": {"voice", "sound"}, "mic2/audio": {"voice", "sound"}, "camera/image": {"eyes", "eyes-capture"},
    "search/ask/done": {"search"}, "camera/glimpse/done": {"eyes"}, "tasks/request": {"mind", "thought"},
    "controls/touch": {"controls"}, "body/hand": {"body"}, "schedule/due": {"schedule"}, "schedule/next": {"schedule"}, "tasks/progress": {"tasks"}, "memory": {"memory"},
    "end tool": {"act", "schedule", "setup", "skills", "tasks", "memory", "volume", "light", "body"},
    "end speech": {"speak", "act"}, "end move": {"body", "act"}, "end light": {"light", "act"},
}
ENDS = ("done", "failed", "stopped")

# The steps of each flow, in their order: (what has to be so, every topic that shows it).
FLOWS = {
    1: ("A reflex: \"stop\"", [
        ("it is heard by its sound", "stop/heard"),
        ("the gate asks one stop for it", "act/request"),
        ("the gate holds the lamp still", "gate/hold"),
        ("the voice falls silent", "voice/state"),
        ("the cut words have one end, by a person", "act/turns, act/progress"),
        ("no move goes on or begins", "act/progress"),
        ("nothing is said again until somebody speaks", "voice/state"),
        ("the world knows what was cut", "act/progress, world/state"),
        ("the ears tell that they are past the word", "hearing/heard"),
        ("what the word was is settled, and its hold ends by that alone", "stop/settled, gate/hold"),
    ]),
    22: ("A reflex: a sound that might be a \"stop\", and nobody said it", [
        ("it is settled, as none", "stop/settled"),
        ("no stop is asked for it", "act/request"),
        ("the lamp is let go again", "gate/hold"),
        ("its words go on, to their end", "act/progress"),
    ]),
    23: ("Words it heard, and nobody said", [
        ("they aren't taken as for the lamp", "call/verdict"),
        ("no word is said to them", "mind/decision"),
        ("its light lifts for no more than it can know", "act/request, call/verdict, world/state"),
    ]),
    11: ("A reflex: a hand on its head stops its words", [
        ("the hand is told as it comes", "controls/touch"),
        ("the gate asks one stop for it", "act/request"),
        ("the voice falls silent", "voice/state"),
        ("the cut words have one end, by a person", "act/turns, act/progress"),
        ("no move goes on or begins", "act/progress"),
        ("nothing is said again until somebody speaks", "voice/state"),
        ("the world knows what was cut", "act/progress, world/state"),
    ]),
    12: ("A reflex: a hand in its way stops its move", [
        ("somebody was there", "body/hand"),
        ("the hand is felt once, within half a second", "body/hand"),
        ("the move ends there, once, by a hand", "act/progress"),
        ("it does not push on", "act/progress"),
        ("the world knows of the hand", "world/state"),
        ("the world knows how the move went", "act/progress, world/state"),
    ]),
    2: ("The first second: a hand on it", [
        ("the touch is told", "controls/touch"),
        ("the world tells it", "world/state"),
        ("its mood answers through the shared action, within a second", "act/request"),
        ("the shared action gives it one turn", "act/turns"),
        ("its part does it", "act/progress"),
        ("one end for every ask", "act/turns, act/progress"),
    ]),
    # The front of flow 3 and of every other: what the senses say reaches the one place for what is so now. Judged minute by minute.
    13: ("What it senses, minute by minute", [
        ("the pictures come without a gap", "camera/image"),
        ("the faces in them are in the world, and those gone aren't", "humans/faces/tracked, world/state"),
        ("a laugh is in the world", "ears/classes, world/state"),
        ("the air is in the world", "air/state, world/state"),
        ("all of the air a person could ask for: dust, damp, warmth", "air/state, world/state"),
        ("how it stands is in the world", "body/posture, world/state"),
    ]),
    20: ("Each line, as it is heard", [
        ("it begins once, and nothing comes of it after its end", "hearing/turn"),
        ("it ends", "hearing/turn"),
        ("not in the middle of what somebody says", "hearing/turn"),
        ("not only after somebody has said the next thing", "hearing/turn"),
        ("its words come if it had any, and only then", "hearing/line"),
        ("the lamp's own: told once what became of it, a stop and a \"wait\" too", "mind/decision"),
    ]),
    19: ("Each time it speaks", [
        ("not over anybody's words", "voice/state, hearing/turn"),
        ("not the same words again within a minute", "voice/line"),
    ]),
    15: ("What a line is heard from", [
        ("the sound for the words is whole, from half a second before the line to its last word", "mic2/over_voice, hearing/line"),
        ("the signal used to tell who spoke and when is whole too", "mic2/audio, hearing/line"),
    ]),
    16: ("A tool: a look", [
        ("the talk asks for the picture, for somebody's line", "camera/glimpse/done, mind/decision"),
        ("the picture is younger than a second", "camera/image, camera/glimpse/done"),
        ("what it sees is said, to its end", "mind/decision, act/progress"),
    ]),
    17: ("A skill or other work, asked of the tasks", [
        ("one request for one ask", "tasks/request"),
        ("with who asked and what for", "tasks/request"),
        ("the tasks take it, under that ask", "tasks/request, tasks/progress"),
    ]),
    18: ("Memory's pages, as an answer begins", [
        ("the days before are told", "memory/week"),
        ("each person's page is told, by memory alone", "memory/people"),
        ("nothing asked for stands there twice", "memory/today"),
    ]),
    21: ("A reflex: the privacy slide is closed, and opened", [
        ("closed: it is asleep within a second", "gate/senses, gate/muted"),
        ("closed: nothing new is heard", "gate/senses, hearing/turn"),
        ("closed: no line is answered", "gate/senses, mind/decision"),
        ("opened: awake within a second, but for a person's own mute", "gate/senses, gate/muted"),
        ("asleep and awake once each, not to and fro", "gate/senses, gate/muted"),
    ]),
    14: ("A tool: a look-up", [
        ("the talk asks for it, for somebody's line", "search/ask/done, mind/decision"),
        ("the search answers", "search/ask/done"),
        ("what it found is said, to its end", "mind/decision, act/progress"),
        ("and told once", "mind/decision, act/progress"),
    ]),
    3: ("It thinks by itself", [
        ("it knows the world as it is", "world/state"),
        ("one step chooses it", "thought/step"),
        ("the thinking asks for it", "act/request"),
        ("the shared action gives it one turn", "act/turns"),
        ("the talk words it, or leaves it unsaid", "mind/decision"),
        ("its part does it", "voice/line, act/progress"),
        ("not over anybody's words", "hearing/turn"),
        ("one end for the ask", "act/progress"),
        ("the world knows how it went", "world/state"),
    ]),
    4: ("A call: \"Hey Lamp, …\"", [
        ("its name is heard, by the sound", "name/heard"),
        ("the line is heard once, with the right words", "hearing/line"),
        ("it is judged once: for the lamp", "call/verdict"),
        ("its light lifts", "act/request, act/progress"),
        ("it turns to whoever spoke", "act/request, act/progress"),
        ("the talk takes it, once", "mind/decision"),
        ("the thinking leaves it to the talk", "act/request, act/turns"),
        ("its words go through the shared action", "mind/decision, act/turns, voice/line"),
        ("one voice answers", "voice/line"),
        ("it begins within 4 s", "voice/state"),
        ("it speaks to its end", "mind/decision, act/turns, act/progress"),
        ("nothing is heard that nobody said", "hearing/line"),
        ("one end for every ask", "mind/decision, act/turns, act/progress"),
        ("the world knows how it went", "mind/decision, act/turns, world/state"),
    ]),
    5: ("A line with no name", [
        ("it is heard once", "hearing/line"),
        ("it is judged once", "call/verdict"),
        ("not for the lamp: no word. For the lamp: the talk, once", "mind/decision"),
        ("the thinking leaves it to the talk", "act/request, act/turns"),
        ("not for the lamp: its light lifts for no more than it can know", "act/request, call/verdict, world/state"),
        ("one end for every ask", "mind/decision, act/turns, act/progress"),
        ("not for the lamp: no talk is open that wasn't before it", "world/state"),
    ]),
    6: ("A tool", [
        ("the talk asks for it, for somebody's line", "mind/decision"),
        ("the shared action gives it one turn", "act/turns"),
        ("the program that keeps it does it", "act/progress"),
        ("it ends once", "act/progress"),
        ("\"done\" is said once it is done", "voice/state, act/progress"),
        ("the world knows it", "world/state"),
    ]),
    7: ("A skill, or work for the agent", [
        ("the talk or the thinking asks the tasks for it, once", "tasks/progress"),
        ("the tasks take it, with who asked and what for", "tasks/progress"),
        ("the ask has one end, once the work is over", "act/progress"),
        ("the world tells that it goes on, and that it is over", "tasks/progress, world/state"),
        ("the talk words what came of it, once", "tasks/progress, mind/decision"),
        ("that is said to its end", "mind/decision, act/progress"),
        ("the tasks know it was told", "tasks/progress"),
        ("what came of it is there whole, for whoever tells it", "tasks/progress"),
        ("told by the talk alone, and only once it is there", "mind/decision"),
    ]),
    8: ("Memory: an answered line", [
        ("the talk has memory before it answers", "memory/recall/done, mind/decision"),
        ("what was said is kept, and a forget isn't", "memory/remember/done, mind/decision"),
        ("a wish or a forget: memory tells the talk and the thinking what it holds now", "memory/today"),
    ]),
    9: ("What it owes you: a timer or a reminder is due", [
        ("the schedule tells that it is due, at its time", "schedule/next, schedule/due"),
        ("a turn is asked for and given", "act/turns"),
        ("the talk words it, once", "mind/decision"),
        ("it begins within 10 s of its time, or once nobody speaks", "voice/state"),
        ("it is said to its end", "act/turns, act/progress"),
        ("the schedule knows it was told", "schedule/due"),
        ("the world knows it", "world/state"),
        ("nobody else tells it within the minute after", "voice/line"),
    ]),
}
NEEDS = sorted({topic for _, steps in FLOWS.values() for _, topics in steps for topic in topics.split(", ")})


NUMBERS = {word: str(n) for n, word in enumerate("zero one two three four five six seven eight nine ten eleven twelve thirteen "
                                                 "fourteen fifteen sixteen seventeen eighteen nineteen".split())}
NUMBERS.update({"twenty": "20", "thirty": "30", "forty": "40", "fifty": "50", "sixty": "60", "seventy": "70", "eighty": "80", "ninety": "90"})


def plain(words):
    words = re.sub(r"\[\[.*?\]\]", "", words).lower().replace("\u2019", "").replace("'", "")
    return [NUMBERS.get(word, word) for word in re.sub(r"[^\w ]", " ", words).split() if word != "percent"]


def like(heard, said):
    """How much of what was asked was heard, 0 to 1. The name at the start is left out on both sides: a wrong name is
    `name/heard`'s matter, not the question's."""
    heard, said = plain(heard), plain(said)
    said = said[2:] if said[:2] == ["hey", "lamp"] else said[1:] if said[:1] == ["lamp"] else said
    if not heard or not said:
        return 0.0
    return max(difflib.SequenceMatcher(None, heard[k:], said, autojunk=False).ratio() for k in range(min(len(heard), 6)))


def bare(words):
    """The words without the lamp's name before them."""
    words = plain(words)
    return words[2:] if words[:2] == ["hey", "lamp"] else words[1:] if words[:1] == ["lamp"] else words


def by_name(words):
    return bare(words) != plain(words)


def stop_kind(words):
    words = " ".join(bare(words))
    return "stop" if words in STOPS else "pause" if words in PAUSES else None


class Told:
    """One message: when, on which topic, by whom (None when the recording doesn't say), and what."""
    def __init__(self, at_us, topic, by, body):
        # Each person's page is a topic of its own: here all of them are one.
        self.at_us, self.topic, self.by, self.body = at_us, "memory/people" if topic.startswith("memory/people/") else topic, by, body


class Bus:
    def __init__(self, told, topics=None):
        # Every topic the recording has: a step whose topic nobody says in it can't be seen.
        self.topics = topics or {m.topic for m in told}
        # A scene plays words with no sound; on a lamp a word nobody heard the sound of is a fault.
        self.scene = False
        # What was really said ([`Said`]), None when nobody can tell.
        self.said = None
        self.no_body = False
        self.told, self.of = sorted(told, key=lambda m: m.at_us), collections.defaultdict(list)
        for m in self.told:
            self.of[m.topic].append(m)
        self.end_us = self.told[-1].at_us if self.told else 0
        self.ends, self.starts, self.turns = (collections.defaultdict(list) for _ in range(3))
        for m in self.of["act/progress"]:
            if m.body.get("status") in ENDS:
                self.ends[m.body.get("id")].append(m)
            elif m.body.get("status") == "started":
                self.starts[m.body.get("id")].append(m)
        for m in self.of["act/turns"]:
            self.turns[m.body.get("id")].append(m)
        # When the lamp heard somebody begin, or go on after a pause, in order.
        self.begins = sorted({m.body["since_us"] for m in self.of["hearing/turn"] if m.body.get("state") in ("speaking", "resumed") and m.body.get("since_us")})
        self.sound_of = {}
        # Which asks a decision's words are: its own list, or those the shared action has under its id.
        its = collections.defaultdict(dict)
        for m in self.of["act/turns"]:
            if m.body.get("kind") == "talk" and m.body.get("cause"):
                its[m.body["cause"]][m.body.get("id")] = True
        for m in self.of["mind/decision"]:
            if m.body.get("said") and not m.body.get("says") and m.body.get("id") in its:
                m.body = {**m.body, "says": list(its[m.body["id"]])}
        self.lines = collections.defaultdict(list)
        for m in self.of["hearing/turn"]:
            if m.body.get("line"):
                self.lines[m.body["line"]].append(m)
        # Each line that was heard, once. Its words may be read a second time (contract 0.265) and the line is then said again
        # with how that went, until the mind has it: the last ones count, and one read whole with no words in it was none.
        lines = collections.defaultdict(list)
        for m in self.of["hearing/line"]:
            if m.body.get("final"):
                lines[m.body.get("line")].append(m)
        self.finals = []
        for told in lines.values():
            words = [m for m in told if (m.body.get("words") or "").strip()]
            if words and told[-1].body.get("again") != "none":
                self.finals.append(Told(told[0].at_us, "hearing/line", told[0].by, {**words[-1].body, "said_again": len(told) - 1}))
        self.finals.sort(key=lambda m: m.at_us)

    def muted(self, a, z):
        """Each time between `a` and `z` that it is told to be muted: by the gate, and by the old voice as long as there is one."""
        return sorted((m for topic in ("gate/muted", "voice/mute") for m in self.on(topic, a, z, lambda b: b.get("muted"))), key=lambda m: m.at_us)

    def on(self, topic, since, until, so=lambda body: True):
        return [m for m in self.of[topic] if since <= m.at_us <= until and so(m.body)]


def by_whom(found, says):
    """Right when every one of `found` came from a program the design has there."""
    if any(m.by is None for m in found):
        return UNNAMED, "by a program not told"
    others = sorted({m.by for m in found} - SAYS[says])
    return (OLD, "by " + ", ".join(others)) if others else (RIGHT, "")


def one(found, says, what="there"):
    if not found:
        return WRONG, f"not {what}"
    if len(found) > 1:
        return WRONG, f"{len(found)} times"
    return by_whom(found, says)


def one_end(bus, asks):
    """Each ask that was given its turn ends once."""
    none = [i for i in asks if not bus.ends[i]]
    more = [i for i in asks if len(bus.ends[i]) > 1]
    if none:
        return WRONG, f"{len(none)} of {len(asks)} without an end"
    if more:
        return WRONG, f"{len(more)} of {len(asks)} ended twice"
    return RIGHT, ""


def world_knows(bus, asks, since):
    """`world/state` tells each ask among what the lamp did, or what it let go, within 3 s of its end."""
    missing, seen = set(asks), []
    until = max([m.at_us for i in asks for m in bus.ends[i]] or [since]) + 3 * S
    for m in bus.on("world/state", since, until):
        its = m.body.get("self") or {}
        missing -= {row.get("ask") for row in (its.get("last") or []) + (its.get("passed") or [])}
        seen.append(m)
    if missing:
        return WRONG, f"{len(missing)} of {len(asks)} never told"
    return by_whom(seen[-1:], "world/state") if seen else (WRONG, "not there")


def call(bus, case):
    """Flow 4. `case`: when the words began and ended, the words, and when the next thing begins."""
    a, e, z, words = case["from"], case["to"], case["until"], case["words"]
    # As sure as `pai-mind` takes it for its name (`mind/src/call.rs`, LEAST_SCORE, and NEAR_SCORE with words like it), from the moment it
    # is, though the sound may still grow (`rising`, contract 0.342).
    heard = bus.on("name/heard", a - S // 2, e + 3 * S // 2, lambda b: b.get("score", 1) >= 0.8)
    taken = bus.on("call/verdict", a - S // 2, z, lambda b: (b.get("called") or {}).get("why") == "name")
    # One that says itself whether it is the name (`is_the_name`) is taken at its word.
    sure = [m for m in heard if m.body.get("is_the_name", m.body.get("score", 1) >= 0.9 or bool(taken))]
    weak = bus.on("name/heard", a - S // 2, e + 3 * S // 2)
    steps = [by_whom(sure[:1], "name/heard") if sure else (WRONG, "only a weak sign of it" if weak else "not heard")]
    finals = [m for m in bus.finals if a - S // 2 <= m.at_us <= min(e + 4 * S, max(e + S, z))]
    # Taken from what it heard, its words would be compared with themselves.
    unknown = (UNSEEN, "what was really said isn't known")
    if not finals:
        steps.append((WRONG, "no line"))
    elif case.get("guessed") and len(finals) == 1:
        steps.append(unknown)
    elif len(finals) > 1:
        steps.append((WRONG, "cut in pieces, or more lines"))
    elif like(finals[0].body["words"], words) < 0.8:
        steps.append((WRONG, "other words"))
    else:
        steps.append(by_whom(finals, "hearing/line"))
    lines = {m.body.get("line") for m in finals}

    settled = bus.on("call/verdict", a - S // 2, z, lambda b: b.get("line") in lines and b.get("settled") and not b.get("again"))
    shut = [m for m in settled if not (m.body.get("called") or {}).get("open")]
    steps.append((WRONG, "taken as not for the lamp") if shut else unknown if case.get("guessed") and len(settled) == 1 else one(settled, "call/verdict", "judged"))

    def asked(says, kind, also):
        asks = bus.on("act/request", a - S // 2, e + 5 * S // 2, lambda b: (b.get("action") or {}).get("kind") == kind and also(b))
        its = lambda m: ((m.body.get("action") or {}).get("args") or {}).get("line")
        # An act raised by the sound alone, before there is a line, names none. One that names another line is another's.
        asks = [m for m in asks if its(m) is None or its(m) in lines or not lines]
        if not asks:
            return WRONG, "not asked for"
        did = [m for m in asks if bus.starts[m.body["id"]] or any(end.body.get("status") == "done" for end in bus.ends[m.body["id"]])]
        return by_whom(asks, says) if did else (WRONG, "asked for, not done")
    steps.append(asked("act/request light", "light", lambda b: b.get("cause") == "called"))
    steps.append((NOTHING, "its body is off") if bus.no_body else asked("act/request look", "body", lambda b: b.get("from") == "attention"))

    decided = bus.on("mind/decision", a, z, lambda b: b.get("cause") == "line" and b.get("cause_id") in lines)
    minds = {m.body["id"] for m in decided}
    # One given up with no word heard, as they went on, is no second answer to what they said in the end.
    left = {m.body["id"] for m in {m.body["id"]: m for m in decided}.values() if not m.body.get("said") and m.body.get("quiet") in ("unsaid", "superseded")}
    minds = minds - left or minds
    # As long as it is answered, and a while after: the next morning's hello isn't beside the evening's last answer.
    answered = [m.at_us for d in decided for i in d.body.get("says") or [] for m in bus.ends[i]]
    beside_until = min(z, max([e] + answered) + 15 * S)
    beside = [m for m in bus.on("act/request", a, beside_until, lambda b: b.get("from") == "thought" and (b.get("action") or {}).get("kind") == "talk")
              if any(t.body.get("turn") == "given" for t in bus.turns[m.body["id"]])]
    if not decided:
        steps.append((WRONG, "nobody took it"))
    elif len(minds) > 1:
        steps.append((WRONG, f"answered {len(minds)} times"))
    else:
        steps.append(by_whom(decided[:1], "mind/decision"))
    aloud = [m for m in beside if any(end.body.get("status") == "done" for end in bus.ends[m.body["id"]])]
    steps.append((WRONG, "it speaks too") if aloud else (WRONG, "it asks to speak too, and isn't heard") if beside else (RIGHT, ""))

    talks = [i for i, turns in bus.turns.items() if any(t.body.get("cause") in minds and t.body.get("kind") == "talk"
                                                      and t.body.get("turn") == "given" for t in turns)]
    said = bus.on("voice/line", a, bus.end_us, lambda b: b.get("answers") in lines and b.get("by") != "person")
    past = [m for m in said if m.body.get("ask") not in talks]
    # They went on: this line has its answer with the next one, or none, which flow 20 follows.
    onward = (NOTHING, "they spoke again first") if went_on(bus, lines, e) else None
    if not said:
        steps += [onward or (WRONG, "nothing said")] * 2
    else:
        steps.append((WRONG, "words that were never asked for there") if past else by_whom(said, "voice/line"))
        # A timer that falls due may come between, with a turn of its own. Words with none are a second voice.
        own = {s for m in bus.of["mind/decision"] for s in m.body.get("says") or [] if m.body.get("cause_id") in bus.turns}
        other = [m for m in bus.on("voice/line", e, max(m.at_us for m in said), lambda b: b.get("by") != "person")
                 if m not in said and m.body.get("ask") not in bus.turns and m.body.get("ask") not in own]
        steps.append((WRONG, f"{len(other)} other line(s) between with no turn") if other else by_whom(said, "voice/line"))
    began = bus.on("voice/state", e, z, lambda b: b.get("state") == "speaking")
    # Somebody else speaks: the lamp waits for them, and its time begins as they are done. By how long their voice was heard, never by
    # when their line was closed: one that stays open after its last word is a fault, and no excuse.
    free = e
    for m in sorted((m for m in bus.of["hearing/line"] if m.body.get("final")), key=lambda m: m.body.get("start_us") or 0):   # with words or none
        since, lasts = m.body.get("start_us"), (m.body.get("sound") or {}).get("for_ms")
        if m.body.get("line") not in lines and since and lasts and since <= free + S:
            free = max(free, since + 1000 * lasts)
    if not began:
        # They went on before the 4 s were over: it was theirs to speak, and nothing is shown of how fast it is.
        steps.append(onward or (WRONG, "never"))
    else:
        case["began_ms"] = (began[0].at_us - e) // 1000
        steps.append((WRONG, "later") if began[0].at_us - free > 4 * S else by_whom(began[:1], "voice/state"))
    ends = [end for i in talks for end in bus.ends[i]]
    # An ask that found no gap and never began is asked once more, once they are done: the last one says how it went.
    begun = [m for m in ends if m.body.get("began") is not False]
    ends = begun or ends[-1:]
    # Somebody may cut it: with a "stop", a hand or their next words. Nobody there, and it cut itself.
    came = case["spoken"] + [m.at_us for m in bus.muted(a, z)][:1]
    near = lambda m: any(m.at_us - 3 * S <= at <= m.at_us + 2 * S for at in came if at > e)
    cut = [m for m in ends if m.body.get("status") != "done" and not (near(m) and m.body.get("by") == "person")]
    if not talks or not ends:
        steps.append((WRONG, "no end told"))
    else:
        steps.append((WRONG, "failed" if not any(m.body.get("status") == "stopped" for m in cut) else "a person cut it, and its end names another" if all(near(m) for m in cut) else "cut") if cut else by_whom(ends, "end speech"))
    more = [m for m in bus.finals if e + 4 * S <= m.at_us <= z - S // 2]
    steps.append((WRONG, f"{len(more)} line(s)") if more else unknown if case.get("guessed") else (RIGHT, ""))

    its = [i for i, turns in bus.turns.items() if any(t.body.get("cause") in minds | lines and t.body.get("turn") == "given" for t in turns)]
    doubled = [m for i, found in bus.ends.items() for m in found if m.body.get("cause") in minds and i not in bus.turns]
    ended = one_end(bus, its) if its else (WRONG, "nothing was asked for")
    steps.append((WRONG, "the same words end under two ids") if ended[0] == RIGHT and doubled else ended)
    steps.append(world_knows(bus, talks, e) if talks else (WRONG, "nothing to know"))
    # Muted before its answer was over, the lamp is to be silent: that shows nothing of its words, right or wrong.
    if bus.muted(a, z):
        silent = ("nothing said", "never", "no end told", "nothing was asked for", "nothing to know")
        steps = [(NOTHING, "muted meanwhile") if how == WRONG and why in silent else (how, why) for how, why in steps]
    # It breaks once: what comes after a line that never came, or was judged not to be the lamp's, had nothing to do.
    if not finals:
        steps[2] = (NOTHING, "nothing reached it")
    if not finals or shut or not minds:
        steps[5:] = [(how, why) if n == 11 or n == 5 and finals and not shut else (NOTHING, "nothing reached it") for n, (how, why) in enumerate(steps) if n >= 5]
    return steps


def sounds_from(bus, s):
    """When `s` was first to be heard. A list tells when it had a voice begin, and its sound comes up to 2.5 s later: until then it is
    still quiet. Where the lamp heard nothing begin in it, the list's own time stands."""
    if s.a not in bus.sound_of:
        bus.sound_of[s.a] = next((at for at in bus.begins if s.a <= at < s.e), s.a)
    return bus.sound_of[s.a]


def somebody_speaks(bus, at):
    """Whether somebody is in the middle of their words: by what was said, else by what the lamp hears."""
    if bus.said is not None:
        # The first and the last half second of a sentence are nobody's fault: no ear knows them yet, or any more.
        return any(sounds_from(bus, s) + S // 2 < at < s.e - S // 2 for s in bus.said)
    turns = {}
    for m in bus.on("hearing/turn", at - 60 * S, at):
        turns[m.body.get("line")] = m.body.get("state")
    return "speaking" in turns.values()


def thinks(bus, case):
    """Flow 3. `case`: one ask of the thinking's own, a talk or an act."""
    ask, i = case["ask"], case["ask"].body["id"]
    at, cause = ask.at_us, ask.body.get("cause")
    talk = ask.body["action"]["kind"] == "talk"
    world = bus.on("world/state", at - 5 * S, at)
    steps = [(WRONG, "older than a second") if not world or at - world[-1].at_us > S else by_whom(world[-1:], "world/state")]
    steps.append(one([m for m in bus.of["thought/step"] if m.body.get("id") == cause][:2], "thought/step", "told"))
    steps.append(one([m for m in bus.of["act/request"] if m.body.get("id") == i], "act/request thought", "asked"))
    turns = [m for m in bus.turns[i] if m.body.get("turn") in ("given", "passed", "refused")]
    steps.append(one(turns, "act/turns", "given a turn or passed"))
    given = bool(turns) and turns[0].body.get("turn") == "given"
    decided = [m for m in bus.of["mind/decision"] if m.body.get("cause_id") == i]
    says = {s for m in decided for s in m.body.get("says") or []}
    lines = [m for m in bus.of["voice/line"] if m.body.get("ask") in says]
    said = any(m.body.get("said") for m in decided)
    if not talk or not given:
        steps.append((NOTHING, "nothing to word"))
    elif not decided:
        steps.append((WRONG, "no decision told"))
    else:
        steps.append((WRONG, "decided twice") if len({m.body["id"] for m in decided}) > 1 else by_whom(decided[:1], "mind/decision"))
    if not given or talk and not said:
        steps.append((NOTHING, "nothing to do"))
    elif talk:
        steps.append(one(lines, "voice/line", "said"))
    else:
        shown = bus.starts[i] or [m for m in bus.ends[i] if m.body.get("status") == "done"]
        steps.append(by_whom(shown[:1], "end light" if shown[0].body.get("kind") == "light" else "end move") if shown else (WRONG, "not done"))
    # Its line is told when it is over: what counts is when its sound began.
    began = min([m.at_us for s in says for m in bus.starts[s]] + [m.at_us for m in bus.on("voice/state", at, lines[0].at_us, lambda b: b.get("state") == "speaking")][-1:]
                if talk and lines else [], default=None)
    steps.append((NOTHING, "nothing was said") if began is None else (WRONG, "somebody was speaking") if somebody_speaks(bus, began) else (RIGHT, ""))
    steps.append(one_end(bus, [i]))
    steps.append(world_knows(bus, [i], at))
    return steps


def stops(bus, case):
    """Flow 1. `case`: when a "stop" sounded, and when somebody speaks next."""
    at = case["from"]
    heard = bus.on("stop/heard", at - S // 2, at + S)
    # A scene that plays the word and no sound shows nothing of this step.
    steps = [(UNSEEN, "played as a word, with no sound") if case.get("played") and not heard
             else (WRONG, "only by its words" if case.get("word") else "not heard") if not heard
             else (UNSEEN, "whether anybody said it isn't known") if case.get("guessed") else by_whom(heard[:1], "stop/heard")]
    if not heard and not case.get("word"):
        return steps + [(NOTHING, "nothing to stop for")] * 9
    # A sound that may be one is asked for as soon as it is known to be, by its words at the latest, however long they take.
    asks = bus.on("act/request", at - S // 2, min(case["until"], max(at + 3 * S, case.get("known", 0) + S)), lambda b: (b.get("action") or {}).get("kind") == "stop")
    steps.append(one(asks, "act/request stop", "asked"))
    # Its words end once it is known to be a stop, not by a sound that may be one (contract 0.403).
    ends = asks[0].at_us if asks else at
    if case.get("word") == "pause":
        # From contract 0.346 on nothing is held for a "wait". It is kept, until somebody speaks to the lamp or touches it.
        kept = [m for m in bus.on("gate/hold", at, min(case["until"], at + 30 * S)) if m.body.get("told_to_wait")]
        if kept:
            gone = [m for m in bus.on("gate/hold", kept[0].at_us, min(case["until"], at + 30 * S)) if not m.body.get("told_to_wait")]
            steps.append((WRONG, "told later than a second") if kept[0].at_us > at + S else (WRONG, "forgotten before anybody spoke") if gone else by_whom(kept[:1], "gate/hold"))
            return steps + goes_still(bus, ends, case["until"]) + settles(bus, heard, case["until"])
    hold = bus.on("gate/hold", at, at + S, lambda b: b.get("scopes"))
    whole = [m for m in hold if {"all", "move"} & set(m.body["scopes"])]
    steps.append(by_whom(whole[:1], "gate/hold") if whole else (WRONG, "never within a second"))
    return steps + goes_still(bus, ends, case["until"]) + settles(bus, heard, case["until"])


def no_stop(bus, case):
    """Flow 22. `case`: a `stop/heard` that nobody said. A sign may be wrong, that is what the judging is for: what counts is that nothing
    is left of it."""
    m, at = case["sound"], case["from"]
    word, until = m.body.get("word_us") or at, at + 10 * S
    known = bus.on("stop/settled", at, until, lambda b: (b.get("until_us") or 0) >= word)
    steps = [by_whom(known[:1], "stop/settled") if known else (WRONG, "never settled")]
    asks = bus.on("act/request", at, at + 3 * S, lambda b: (b.get("action") or {}).get("kind") == "stop")
    steps.append((WRONG, "taken for one") if asks else (RIGHT, ""))
    maybe = bus.on("gate/hold", at - S // 10, until, lambda b: b.get("why") == "maybe_stop")
    free = bus.on("gate/hold", maybe[0].at_us, until, lambda b: not b.get("scopes")) if maybe else []
    if maybe:
        case["held_ms"] = (free[0].at_us - maybe[0].at_us) // 1000 if free else None
    steps.append((NOTHING, "nothing was held for it") if not maybe else by_whom(free[:1], "gate/hold") if free else (WRONG, "held on"))
    # What it was saying as the sound came, and how that ended.
    saying = [i for i, found in bus.starts.items() if found[0].body.get("kind") == "speech" and at - 60 * S < found[0].at_us < at
              and not any(end.at_us < at for end in bus.ends[i])]
    ends = [end for i in saying for end in bus.ends[i]]
    somebody = lambda end: any(s.a - S // 2 <= end.at_us <= s.e + 3 * S for s in bus.said or [])
    broken = [end for end in ends if end.body.get("status") != "done" and end.at_us < until and not somebody(end)]
    steps.append((NOTHING, "it wasn't speaking") if not saying else (WRONG, f"its words ended: {broken[0].body.get('why') or broken[0].body.get('status')}") if broken
                 else (WRONG, "no end told") if not ends else (RIGHT, ""))
    return steps


def settles(bus, heard, until):
    """How the hold of a stop word ends (contract 0.338): never by a clock."""
    if not heard:
        return [(NOTHING, "no sound of it to settle")] * 2
    word = heard[-1].body.get("word_us") or heard[-1].at_us
    past = bus.on("hearing/heard", heard[0].at_us, until, lambda b: (b.get("until_us") or 0) >= word)
    known = bus.on("stop/settled", heard[0].at_us, until, lambda b: (b.get("until_us") or 0) >= word)
    maybe = bus.on("gate/hold", heard[0].at_us - S // 10, until, lambda b: b.get("why") == "maybe_stop")
    # By their order: the gate may have told that it holds nothing in the very moment before.
    holds = bus.of["gate/hold"]
    free = [m for m in holds[holds.index(maybe[-1]) + 1:] if m.at_us <= until and m.body.get("why") != "maybe_stop"] if maybe else []
    steps = [by_whom(past[:1], "hearing/heard") if past else (WRONG, "never")]
    if not known:
        steps.append((WRONG, "never settled"))
    elif free and free[0].at_us < known[0].at_us and not free[0].body.get("scopes"):
        steps.append((WRONG, "let go before it was settled"))
    elif maybe and (not free or free[0].at_us > known[0].at_us + S):
        steps.append((WRONG, "held on after it"))
    else:
        steps.append(by_whom(known[:1], "stop/settled"))
    return steps


def on_the_head(body):
    return body.get("source") == "head" and body.get("enabled", True)


def taps(bus, case):
    """Flow 1, by a hand on the head. `case`: when it came while the lamp spoke, and when somebody speaks next."""
    at = case["from"]
    told = bus.on("controls/touch", at, at + S, on_the_head)
    first = [m for m in told if m.body.get("contact_id") == told[0].body.get("contact_id") and m.body.get("gesture") == "touch"]
    if not told:
        steps = [(WRONG, "not told")]
    elif told[0].at_us - at > S // 4:
        steps = [(WRONG, "told late")]
    else:
        steps = [(WRONG, "told twice") if len(first) > 1 else by_whom(told[:1], "controls/touch")]
    asks = bus.on("act/request", at, at + S, lambda b: (b.get("action") or {}).get("kind") == "stop")
    steps.append(one(asks, "act/request stop", "asked"))
    return steps + goes_still(bus, at, case["until"])


def a_move(body):
    """A move that something asked for. The body's own giving way to a hand is none."""
    return body.get("kind") == "move" and body.get("what") != "move.yield"


def in_the_way(bus, case):
    """Flow 1, a hand in a move's way. `case`: when the hand came, or was felt, and whether somebody was there: None is not
    known. A hand that was there and not felt breaks at the second step, one that wasn't there at the first."""
    at = case["from"]
    steps = [{None: (UNSEEN, "whether anybody was there isn't told"), True: (RIGHT, ""), False: (WRONG, "nobody was there")}[case["there"]]]
    rises = [m for before, m in zip([None] + bus.of["body/hand"], bus.of["body/hand"])
             if m.body.get("pushed") and not (before and before.body.get("pushed")) and at - S // 10 <= m.at_us <= at + 2 * S]
    if not rises or rises[0].at_us > at + S // 2:
        steps.append((WRONG, "felt late" if rises else "not felt"))
    else:
        steps.append((WRONG, f"{len(rises)} times") if len(rises) > 1 else by_whom(rises, "body/hand"))
    felt = rises[0].at_us if rises else at
    moving = [i for i, found in bus.starts.items() if a_move(found[0].body) and felt - 60 * S < found[0].at_us < felt
              and not any(end.at_us < felt - S // 10 for end in bus.ends[i])]
    ends = [end for i in moving for end in bus.ends[i]]
    if not moving:
        steps.append((WRONG, "no move was under way"))
    elif any(not bus.ends[i] or bus.ends[i][0].at_us > felt + S // 2 for i in moving):
        steps.append((WRONG, "it went on"))
    elif len(ends) > len(moving):
        steps.append((WRONG, "ended twice"))
    elif any((end.body.get("status"), end.body.get("why"), end.body.get("by")) != ("stopped", "hand", "person") for end in ends):
        steps.append((WRONG, "not told as a hand's"))
    else:
        steps.append(by_whom(ends, "end move"))
    let_go = bus.on("body/hand", felt, bus.end_us, lambda b: not b.get("pushed"))
    under = let_go[0].at_us if let_go else felt + 2 * S
    more = [m for found in bus.starts.values() for m in found if a_move(m.body) and felt + S // 10 < m.at_us < under]
    steps.append((WRONG, "a move began under it") if more else (RIGHT, ""))
    world = bus.on("world/state", felt, felt + S, lambda b: ((b.get("self") or {}).get("hand") or {}).get("pushed"))
    steps.append(by_whom(world[:1], "world/state") if world else (WRONG, "not within a second"))
    steps.append(world_knows(bus, moving, felt) if ends else (WRONG, "nothing to know"))
    return steps


def goes_still(bus, at, until):
    """What a person's stop at `at` does, however it came: the last five steps of a "stop" and of a hand on the head."""
    steps = []
    before = bus.on("voice/state", 0, at)
    speaking = bool(before) and before[-1].body.get("state") == "speaking"
    rests = bus.on("voice/state", at, at + S, lambda b: b.get("state") != "speaking")
    if not speaking:
        steps.append((NOTHING, "it wasn't speaking"))
    else:
        steps.append(by_whom(rests[:1], "voice/state") if rests else (WRONG, "not within a second"))
    cut = [m for i, found in bus.ends.items() for m in found
           if m.body.get("kind") == "speech" and at <= m.at_us <= at + 2 * S and m.body.get("status") == "stopped" and i in bus.turns]
    if not speaking:
        steps.append((NOTHING, "it wasn't speaking"))
    elif not cut:
        steps.append((WRONG, "no end told"))
    elif any(len(bus.ends[m.body["id"]]) > 1 for m in cut):
        steps.append((WRONG, "ended twice"))
    else:
        steps.append((WRONG, "not told who") if any(m.body.get("by") != "person" for m in cut) else by_whom(cut, "end speech"))
    still = min(until, at + 5 * S)
    began = [m for found in bus.starts.values() for m in found
             if m.body.get("kind") == "move" and at + S // 2 < m.at_us < still and m.body.get("cause") != "attention"]
    running = [i for i, found in bus.starts.items() if found[0].body.get("kind") == "move" and found[0].at_us < at
               and not any(end.at_us <= at + S for end in bus.ends[i]) and at - found[0].at_us < 30 * S]
    steps.append((WRONG, "one began") if began else (WRONG, "one went on") if running else (RIGHT, ""))
    # A line is told when it is over: what counts is when its sound began.
    again = bus.on("voice/state", at + S, still, lambda b: b.get("state") == "speaking")
    # What it owes somebody is told all the same: a timer that is due, by a turn given since, from there to the end of its own words.
    for ask, turns in bus.turns.items():
        given = [t.at_us for t in turns if str(ask).startswith("due-") and t.body.get("turn") == "given" and at <= t.at_us <= still]
        if given:
            says = {i for m in bus.of["mind/decision"] if m.body.get("cause_id") == ask for i in m.body.get("says") or []}
            over = max([m.at_us for i in says for m in bus.ends[i]], default=next((m.at_us for m in again if m.at_us >= given[0]), given[0]))
            again = [m for m in again if not given[0] <= m.at_us <= over]
    steps.append((WRONG, "it speaks again") if again and rests else (RIGHT, "") if speaking else (NOTHING, "it wasn't speaking"))
    steps.append(world_knows(bus, sorted({m.body["id"] for m in cut}), at) if cut else (NOTHING, "it wasn't speaking") if not speaking else (WRONG, "nothing to know"))
    return steps


def lifts_for(bus, line, settled):
    """Whether its light keeps to what it can know of a `line` that wasn't for the lamp (Light, 26 Dec). It may lift at the lamp's
    name, and as a line begins in an open talk; the no ends it, within a second. The round of its thinking waits for the verdict."""
    args = lambda m: (m.body.get("action") or {}).get("args") or {}
    lifts = [m for m in bus.of["act/request"] if m.body.get("cause") == "called" and args(m).get("line") == line]
    if not lifts:
        return RIGHT, ""
    began = (bus.lines.get(line) or lifts)[0].at_us
    named = any(args(m).get("named_us") for m in lifts) or bool(bus.on("name/heard", began - S, lifts[-1].at_us))
    worlds = bus.on("world/state", began - 5 * S, began)
    if any(str(m.body.get("id")).startswith("thinks-") for m in lifts):
        return WRONG, "it thinks about it before the verdict" if not settled or min(m.at_us for m in lifts if str(m.body.get("id")).startswith("thinks-")) < settled[0].at_us else "it thinks about it after the no"
    if settled and lifts[-1].at_us > settled[0].at_us + S:
        return WRONG, "it goes on after the no"
    if named or not worlds or "conversation_open" not in worlds[-1].body:
        return (RIGHT, "") if named else (UNSEEN, "whether a talk was open isn't told")
    return (RIGHT, "") if worlds[-1].body["conversation_open"] else (WRONG, "it lifts, with no talk open and no name")


def no_name(bus, case):
    """Flow 5. `case`: a line without the lamp's name, and when somebody speaks next. `words`: what was said, None when that isn't
    known; `ours`: whether it was for the lamp; `nobody`: nobody said it."""
    rest = lambda why: [(NOTHING, why)] * 6
    if case.get("nobody"):
        answered = any(m.body.get("said") for m in bus.of["mind/decision"] if m.body.get("cause_id") == case["line"])
        return [(WRONG, "nobody said it" + (", and it answered" if answered else ""))] + rest("nobody said it")
    if case["line"] is None:
        return [(WRONG, "not heard")] + rest("nothing reached it")
    line, at, until = case["line"], case["from"], case["until"]
    finals = [m for m in bus.finals if m.body.get("line") == line]
    settled = [m for m in bus.of["call/verdict"] if m.body.get("line") == line and m.body.get("settled") and not m.body.get("again")]
    ours = bool(settled) and bool((settled[-1].body.get("called") or {}).get("open"))
    decided = [m for m in bus.of["mind/decision"] if m.body.get("cause") == "line" and m.body.get("cause_id") == line]
    minds, said = {m.body["id"] for m in decided}, [m for m in decided if m.body.get("said")]
    unknown = (UNSEEN, "what was really said isn't known")
    steps = [(WRONG, "cut in pieces, or more lines") if case.get("pieces", 1) > 1 else unknown if case.get("words") is None and len(finals) == 1
             else (WRONG, "with somebody else's words") if case.get("with_others") else (WRONG, "other words") if finals and case.get("words") and like(finals[0].body["words"], case["words"]) < 0.8 else one(finals, "hearing/line", "heard")]
    if settled and case.get("ours") is not None and ours != case["ours"]:
        return steps + [(WRONG, "taken for the lamp" if ours else "taken as not for the lamp")] + rest("went by a wrong verdict")[1:]
    steps.append(unknown if case.get("ours") is None and len(settled) == 1 else one(settled, "call/verdict", "judged"))
    if ours:
        steps.append((WRONG, "for the lamp, and nobody took it") if not minds else (WRONG, f"taken {len(minds)} times") if len(minds) > 1
                     else by_whom(decided[:1], "mind/decision"))
    else:
        steps.append((WRONG, "answered, though it wasn't for the lamp") if said else (RIGHT, ""))
    beside = [m for m in bus.on("act/request", at, min(until, at + 15 * S), lambda b: b.get("from") == "thought" and (b.get("action") or {}).get("kind") == "talk")
              if any(end.body.get("status") == "done" for end in bus.ends[m.body["id"]])]
    steps.append((WRONG, "it speaks too") if beside and ours else (RIGHT, "") if ours else (NOTHING, "not for the lamp"))
    steps.append((NOTHING, "it was for the lamp") if ours else lifts_for(bus, line, settled))
    its = [i for i, turns in bus.turns.items() if any(t.body.get("cause") in minds and t.body.get("turn") == "given" for t in turns)]
    steps.append(one_end(bus, its) if its else (NOTHING, "nothing was asked for"))
    # Two people who talk about the lamp say its name too. The mind's no holds for the world as well.
    is_open = lambda rows: rows[-1].body.get("conversation_open") if rows else None
    if ours or not settled:
        return steps + [(NOTHING, "it was for the lamp" if ours else "not judged")]
    began = (bus.lines.get(line) or [settled[0]])[0].at_us
    named = bus.on("name/heard", began - S, settled[0].at_us)
    earlier = is_open(bus.on("world/state", began - 5 * S, min([began] + [m.at_us for m in named]) - 1))
    then = is_open(bus.on("world/state", settled[0].at_us + S // 2, settled[0].at_us + 2 * S))
    steps.append((UNSEEN, "world/state doesn't tell it") if then is None or earlier is None else (NOTHING, "a talk was open before it") if earlier
                 else (WRONG, "a talk is open after the no") if then else (RIGHT, ""))
    return steps


def nobodys_line(bus, case):
    """Flow 23. `case`: a line that has words, and nobody on the list said any."""
    line = case["line"]
    settled = [m for m in bus.of["call/verdict"] if m.body.get("line") == line and m.body.get("settled")]
    taken = any((m.body.get("called") or {}).get("open") for m in settled)
    return [(WRONG, "taken as for the lamp") if taken else by_whom(settled[:1], "call/verdict") if settled else (WRONG, "not judged"),
            (WRONG, "answered") if any(m.body.get("said") for m in bus.of["mind/decision"] if m.body.get("cause_id") == line) else (RIGHT, ""),
            (NOTHING, "it took them for its own") if taken else lifts_for(bus, line, settled)]


def heard(bus, case):
    """Flow 20. `case`: one line's whole way on `hearing/turn`, by its id."""
    told, line = bus.lines[case["line"]], case["line"]
    ends = [m for m in told if m.body.get("state") == "ended"]
    after = ends and any(m.at_us > ends[0].at_us and m.body.get("state") != "ended" for m in told)
    steps = [(WRONG, "it goes on after its end") if after else by_whom(told[:1], "hearing/turn")]
    if not ends:
        # One still open as the recording stops says nothing.
        open_yet = told[-1].at_us > bus.end_us - S
        return steps + [(NOTHING, "still open at the recording's end") if open_yet else (WRONG, "no end told")] + [(NOTHING, "it has no end")] * 4
    steps.append((RIGHT, ""))
    begins, ended = told[0].at_us, ends[0].body.get("since_us") or ends[0].at_us
    if bus.said is None or bus.scene:
        steps += [(UNSEEN, "what was really said isn't known")] * 2
    else:
        inside = [s for s in bus.said if sounds_from(bus, s) < ended - S // 5 and s.e > begins]
        steps.append((WRONG, "cut in the middle") if any(ended < s.e - S // 2 for s in inside) else (RIGHT, "") if inside else (NOTHING, "nobody said it"))
        steps.append((WRONG, f"{len(inside)} things said in one line") if len(inside) > 1 else (RIGHT, "") if inside else (NOTHING, "nobody said it"))
    words, finals = [m.body["words"] for m in ends if "words" in m.body], [m for m in bus.finals if m.body.get("line") == line]
    steps.append((WRONG, "it had words, and they never came") if words and words[-1] and not finals
                 else (WRONG, "words, of a line that had none") if words and not words[-1] and finals
                 else (WRONG, "no word whether it had any") if not words and not finals else by_whom(finals[:1], "hearing/line") if finals else (RIGHT, ""))
    return steps + [what_became(bus, line)]


def what_became(bus, line):
    """Whether `mind/decision` tells once what became of a line that was the lamp's, a stop and a "wait" too (contract 0.349): by one of
    its own, or by the answer to a later line that takes it along (`also`). One that nobody heard may have both."""
    settled = [m for m in bus.of["call/verdict"] if m.body.get("line") == line and m.body.get("settled")]
    stops = bool(settled) and settled[-1].body.get("kind") in ("stop", "pause")
    if not settled or not (stops or (settled[-1].body.get("called") or {}).get("open")):
        return NOTHING, "it wasn't the lamp's"
    if settled[0].at_us > bus.end_us - 20 * S:
        return NOTHING, "the recording ends"
    of_lines = [m for m in bus.of["mind/decision"] if m.body.get("cause") == "line"]
    own, along = [m for m in of_lines if m.body.get("cause_id") == line], [m for m in of_lines if line in (m.body.get("also") or [])]
    if len({m.body["id"] for m in own}) > 1:
        return WRONG, "decided more than once"
    return by_whom((own or along)[:1], "mind/decision") if own or along else (WRONG, "nobody tells what became of it" + (", a stop" if stops else ""))


def tool(bus, case):
    """Flow 6. `case`: one thing the talk had done, by its id: the decision's, and which of its acts."""
    i, at = case["id_of"], case["from"]
    decided = [m for m in bus.of["mind/decision"] if m.body.get("id") == i.rpartition("-a")[0]]
    turns = [m for m in bus.turns[i] if m.body.get("turn") in ("given", "passed", "refused")]
    lines = {m.body.get("line") for m in bus.of["hearing/line"]}
    steps = [(WRONG, "for no line anybody said") if decided and decided[0].body.get("cause") == "line" and decided[0].body.get("cause_id") not in lines
             else one(decided[:1], "mind/decision", "told")]
    steps.append(one(turns, "act/turns", "given a turn"))
    ends = bus.ends[i]
    done = [m for m in ends if m.body.get("status") == "done"]
    steps.append(by_whom(done, "end tool") if done else (WRONG, ends[0].body.get("status") if ends else "no end told"))
    steps.append(one_end(bus, [i]))
    says = [m for m in bus.of["voice/line"] if m.body.get("ask") in {f"{i.rpartition('-a')[0]}-s{n}" for n in range(1, 20)}]
    turn = min([t.at_us for m in says for t in bus.turns[m.body["ask"]] if t.body.get("turn") == "given"], default=None)
    began = [m for m in bus.on("voice/state", turn, says[0].at_us) if m.body.get("state") == "speaking"] if turn else []
    steps.append((RIGHT, "") if not began or not done or began[0].at_us >= done[0].at_us else (WRONG, "said before"))
    steps.append(world_knows(bus, [i], at))
    return steps


def touched(bus, case):
    """Flow 2. `case`: the first word of a contact."""
    m, at = case["touch"], case["from"]
    tells = [w for w in bus.on("world/state", at, at + S) if (w.body.get("touch") or {}).get("kind")]
    asks = bus.on("act/request", at, at + S, lambda b: b.get("from") == "expression")
    ids = [a.body["id"] for a in asks]
    given = [i for i in ids if any(t.body.get("turn") == "given" for t in bus.turns[i])]
    steps = [by_whom([m], "controls/touch"), by_whom(tells[:1], "world/state") if tells else (WRONG, "not told")]
    hold = bus.on("gate/hold", at - 2 * S, at - 1)[-1:]
    if not asks and hold and hold[0].body.get("why") == "stop" and "all" in (hold[0].body.get("scopes") or []):
        return steps + [(NOTHING, "a stop holds it still")] * 4
    # The look up at a hand is drawn into the head's own small moves, with no ask and no turn: it was answered, past the shared action.
    if not asks and bus.on("expression/state", at, at + S, lambda b: "looking up at a tap" in (b.get("behaviours") or [])):
        return steps + [(OLD, "the head looks up, with no ask")] + [(NOTHING, "no ask")] * 3
    steps.append(by_whom(asks[:1], "act/request light") if asks else (WRONG, "nothing asked for"))
    steps.append(by_whom([t for i in given for t in bus.turns[i]][:1], "act/turns") if given else (WRONG, "none given"))
    does = [m for i in given for m in bus.starts[i] + bus.ends[i] if m.body.get("status") in ("started", "done")]
    kind = "end light" if does and does[0].body.get("kind") == "light" else "end move"
    steps.append(by_whom(does[:1], kind) if does else (WRONG, "nothing done"))
    steps.append(one_end(bus, given) if given else (WRONG, "nothing to end"))
    return steps


def work(bus, case):
    """Flow 7. `case`: one piece of work by its number, and every word of the tasks' on it."""
    told, number = case["told"], case["number"]
    first, last, at = told[0][1], told[-1][1], case["from"]
    ask = first.get("ask")
    given = [t for t in bus.turns[ask] if t.body.get("turn") == "given"]
    # Its start is no act and needs no turn: a mind asks the tasks themselves (`tasks/request`, contract 0.217).
    requests = [m for m in bus.of["tasks/request"] if m.body.get("id") == ask]
    steps = [(WRONG, "the tasks don't name the ask") if not ask else one(requests, "tasks/request", "asked of the tasks") if requests or not given and "tasks/request" in bus.topics
             else one(given, "act/turns", "given a turn") if given else (UNSEEN, "no tasks/request in here")]
    steps.append((WRONG, "no word of what for") if not (first.get("goal") or first.get("skill")) or not first.get("cause") else by_whom([told[0][0]], "tasks/progress"))
    steps.append((WRONG, "no ask") if not ask else (NOTHING, "it isn't over") if last.get("status") == "started" and not bus.ends[ask] else one_end(bus, [ask]))
    over = next((m.at_us for m, row in told if row.get("status") != "started"), None)
    running = [m for m in bus.on("world/state", at, over or bus.end_us) if m.body.get("tasks_running")]
    settled = over and [m for m in bus.on("world/state", over, over + 5 * S) if len([1 for w in case["others"](m.at_us) if w != number]) >= (m.body.get("tasks_running") or 0)]
    # Work that is over within a second may never show as going on.
    steps.append((WRONG, "never as going on") if not running and (over or bus.end_us) - at > S else (WRONG, "still going on") if over and not settled else (RIGHT, ""))
    owed = [(m, row) for m, row in told if row.get("untold")]
    if not owed:
        # Stopped by a person, or nobody asked aloud: there is nothing to come back with.
        return steps + [(RIGHT, "")] * 3 + [(NOTHING, "nothing came back")] + told_by_another(bus, told, at, over, set())
    decided = [m for m in bus.of["mind/decision"] if re.match(rf"work-[^-]+-{number}-", str(m.body.get("cause_id"))) and m.body.get("said")]
    steps.append((WRONG, "never") if not decided else by_whom(decided[:1], "mind/decision"))
    ends = [m for d in decided for i in d.body.get("says") or [] for m in bus.ends[i]]
    whole = [m for m in ends if m.body.get("status") == "done"]
    # A telling that somebody cut goes on where it was: its first pieces were said, and those after are others. Told twice is said to its end twice.
    said = {d.body.get("id"): [m.body.get("status") for i in d.body.get("says") or [] for m in bus.ends[i]] for d in decided}
    if len([1 for statuses in said.values() if statuses and set(statuses) == {"done"}]) > 1:
        steps[-1] = (WRONG, "told twice")
    steps.append(by_whom(whole[:1], "end speech") if whole else (WRONG, "cut" if ends else "no end told"))
    # The mind gives its receipt at the tasks' next word after the speech, and the one after that says that it was told. A recording that
    # ends before them shows neither (`skill-dance`, 27 Dec: the scene was over as the work was).
    since = [m for m in bus.of["tasks/progress"] if whole and m.at_us > whole[0].at_us]
    steps.append((RIGHT, "") if not last.get("untold") else (WRONG, "it stays owed") if len(since) > 1 or not whole else (UNSEEN, "it ends before the tasks speak again"))
    # The contract ends a longer one in `…`.
    notes = [row["note"] for _, row in owed if row.get("note")]
    steps.append((NOTHING, "it came back without a word") if not notes else (WRONG, "cut short") if notes[-1].rstrip().endswith("…") else by_whom([owed[-1][0]], "tasks/progress"))
    return steps + told_by_another(bus, told, at, over, {m.body.get("id") for m in decided})


def told_by_another(bus, told, at, over, minds):
    """Whether something else than the talk's own turn for this work told what came of it: words of the lamp's own accord that share two
    long words with the note, and a third of theirs. Whether it's true what it says while the work goes on, only a person can tell."""
    long = lambda text: {word for word in plain(text or "") if len(word) > 4}
    notes = set().union(*(long(row.get("note")) for _, row in told))
    lines = {m.body.get("ask"): m for m in bus.of["voice/line"]}
    early = False
    for d in bus.of["mind/decision"]:
        if d.body.get("cause") != "moment" or d.body.get("id") in minds or re.match(r"(work|found)-", str(d.body.get("cause_id"))) or d.at_us < at:
            continue
        said = set().union(*(long(lines[i].body.get("text")) for i in d.body.get("says") or [] if i in lines))
        if over and d.at_us >= over and len(said & notes) >= 2 and len(said & notes) * 3 >= len(said):
            return [(WRONG, "the thinking told it too")]
        early = early or bool(said) and (over is None or d.at_us < over)
    return [(UNSEEN, "the thinking spoke while it went on: to be read")] if early else [(NOTHING, "it isn't over")] if over is None else [(RIGHT, "")]


def kept(bus, case):
    """Flow 8. `case`: a decision that answered a line."""
    decided, since, until = case["decided"], case["from"], case["until"]
    asked = lambda topic, a, z, unit="pai-mind.service": bus.on(topic, a, z, lambda b: b.get("unit") in (unit, None))
    good = lambda rows: [m for m in rows if m.body.get("status") == "ok"]
    recalls = asked("memory/recall/done", since - 2 * S, decided.at_us)
    steps = [by_whom(good(recalls)[:1], "memory") if good(recalls) else (WRONG, "memory failed" if recalls else "not asked")]
    # An answer is kept as its last word is out, a long story's after a minute; one cut by the next line a moment after it.
    out = [end.at_us for i in decided.body.get("says") or [] for end in bus.ends[i]]
    keeps = asked("memory/remember/done", decided.at_us, max([until] + out) + 2 * S)
    forgets = good(asked("memory/forget/done", since, decided.at_us))
    if forgets:
        # A wish taken back is a forget to memory too, and that line may stay: only the other is told on `memory/forgot_one`.
        gone = bus.on("memory/forgot_one", since, decided.at_us + S)
        steps.append((WRONG, "the forget is kept") if keeps and gone else (RIGHT, ""))
    else:
        steps.append(by_whom(good(keeps)[:1], "memory") if good(keeps) else (WRONG, "memory failed" if keeps else "not kept"))
    # The answer before this one may be kept only as this line comes: that is no wish of this line's.
    before = [m for m in bus.of["mind/decision"] if m.body.get("said") and m.at_us < since]
    said_out = [end.at_us for i in (before[-1].body.get("says") or [] if before else []) for end in bus.ends[i] if end.at_us < decided.at_us]
    its = good(asked("memory/remember/done", max(said_out + [before[-1].at_us]), decided.at_us))[:1] if before else []
    # A wish is kept before its answer is told; one cut at once is kept in the instant it is told, on a scene's clock.
    changes = sorted([m for m in good(asked("memory/remember/done", since, decided.at_us - 1)) if m not in its] + forgets, key=lambda m: m.at_us)
    news = bus.on("memory/today", changes[0].at_us, changes[-1].at_us + 2 * S) if changes else []
    steps.append((NOTHING, "nothing to keep or forget was asked for") if not changes else by_whom(news[:1], "memory") if news else (WRONG, "nothing new told"))
    return steps


# The longest a stream may be silent and still be whole: sound comes each 20 ms, a picture several times a second.
# Keep the base topic for the timestamps of diagnostic and older recordings. Flow 15 only checks the head.
GAPS = {"mic1/audio": S // 10, "mic2/over_voice": S // 10, "mic2/audio": S // 10, "camera/image": S}


# What `air/state` measures beside the CO2, and what `world/state`'s `air` calls it (contract 0.362).
IN_THE_WORLD = {"pm2_5": "pm2_5_ug_m3", "humidity": "inside_warm_lamp_base_humidity_percent", "temperature": "inside_warm_lamp_base_celsius"}


def senses(bus, case):
    """Flow 13. `case`: a whole minute of the recording."""
    a, z = case["from"], case["until"]
    worlds = bus.on("world/state", a, z + 2 * S)
    shut = any(m.body.get("privacy") == "closed" for m in worlds)

    def flows(topic):
        if shut:
            return UNSEEN, "the slide was shut"
        times = [a] + [m.at_us for m in bus.on(topic, a, z)] + [z]
        longest = max(later - at for at, later in zip(times, times[1:]))
        return (WRONG, "a gap") if longest > GAPS[topic] else by_whom(bus.on(topic, a, z), topic)

    def arrives(topic, says, tells):
        """Each thing `topic` says for a second or more is what `world/state` tells a second after it began. A thing said once holds
        until the next: the air is told every 5 s."""
        told, held = bus.on(topic, a, z), []
        for m in told:
            what = says(m.body)
            if held:
                held[-1][2] = m.at_us
            if not held or held[-1][0] != what:
                held.append([what, m.at_us, m.at_us])
        whole = [(what, since, last) for what, since, last in held if what is not None and last - since >= S]
        if not whole:
            return UNSEEN, "nothing told for a second"
        for what, since, last in whole:
            # What it told last may still be so, until it says something else.
            over = next((m.at_us for m in bus.on(topic, last, z + 2 * S) if says(m.body) != what), z + 3 * S)
            after = next((m for m in worlds if m.at_us >= since + S), None)
            if after and after.at_us >= over:
                # It was over before the world's next word, which may tell what came after: its last word until then counts.
                after = next((m for m in reversed(worlds) if m.at_us < over), after)
            if after and tells(after.body) != what:
                return WRONG, "none of it within a second" if not tells(after.body) else "another one after a second"
        return by_whom(worlds[-1:], "world/state") if worlds else (WRONG, "no world told")

    ids = lambda said: tuple(sorted(str(face.get("id")) for face in (said or {}).get("faces") or []))
    steps = [flows("camera/image")]
    steps.append(arrives("humans/faces/tracked", ids, lambda w: ids((w.get("signals") or {}).get("faces"))))
    laughs = bus.on("ears/classes", a, z, lambda b: ((b.get("scores") or {}).get("laughter") or 0) >= 0.9 and b.get("own_voice") == "clear")
    missed = [m for m in laughs if not any((w.body.get("heard") or {}).get("laughed_ms_ago") is not None for w in worlds if m.at_us < w.at_us <= m.at_us + 2 * S)]
    steps.append((UNSEEN, "nobody laughed") if not laughs else (WRONG, "a laugh isn't told") if missed else by_whom(worlds[-1:], "world/state"))
    steps.append(arrives("air/state", lambda b: b.get("co2_ppm"), lambda w: (w.get("air") or {}).get("co2_ppm")))
    # Each by its own name, and rounded: dust at 28 says nothing of a damp of 28.
    airs = [m for m in bus.on("air/state", a, z) if any(m.at_us + S < w.at_us for w in worlds)]
    has = lambda m, name: any(abs(number - m.body[name]) <= 0.5 for w in worlds if m.at_us <= w.at_us <= m.at_us + 6 * S
                              for number in [(w.body.get("air") or {}).get(IN_THE_WORLD[name])] if isinstance(number, (int, float)))
    lost = [name for name in IN_THE_WORLD if any(m.body.get(name) is not None and not has(m, name) for m in airs)]
    known = any(m.body.get(name) is not None for m in airs for name in IN_THE_WORLD)
    steps.append((UNSEEN, "none of it measured") if not known else (WRONG, "not told: " + ", ".join(lost)) if lost else by_whom(worlds[-1:], "world/state"))
    steps.append(arrives("body/posture", lambda b: b.get("stand"), lambda w: ((w.get("self") or {}).get("posture") or {}).get("stand")))
    return steps


def sounds(bus, case):
    """Flow 15. `case`: one line that was heard, from its first word to its last."""
    steps = []
    for topic in ("mic2/over_voice", "mic2/audio"):
        came = bus.on(topic, case["from"] - S // 2, case["to"])
        times = [case["from"] - S // 2] + [m.at_us for m in came] + [case["to"]]
        steps.append((WRONG, "a piece is missing") if max(b - a for a, b in zip(times, times[1:])) > GAPS[topic] else by_whom(came, topic))
    return steps


def look(bus, case):
    """Flow 16. `case`: one picture the talk asked for, by its receipt."""
    asked, _, said = look_up(bus, case, "camera/glimpse/done")
    pictures = bus.on("camera/image", case["from"] - S, case["from"])
    return [asked, by_whom(pictures[-1:], "camera/image") if pictures else (WRONG, "none for a second"), said]


def request(bus, case):
    """Flow 17. `case`: one skill that either mind asked for, by the ask's id."""
    i = case["id_of"]
    asked = [m for m in bus.of["tasks/request"] if m.body.get("id") == i]
    steps = [one(asked, "tasks/request", "asked of the tasks")]
    # Work with no skill of its own is a person's line's alone, asked for by the talk.
    whole = [m for m in asked if (m.body.get("words") or "").strip() and (m.body.get("cause") or m.body.get("from") == "thought" and m.body.get("skill"))]
    steps.append(by_whom(whole[:1], "tasks/request") if whole else (WRONG, "nothing to read") if not asked else (WRONG, "not told"))
    took = [m for m in bus.of["tasks/progress"] if any(row.get("ask") == i for row in m.body.get("tasks") or [])]
    steps.append(by_whom(took[:1], "tasks/progress") if took else (WRONG, "no work of the tasks names it"))
    return steps


def pages(bus, case):
    """Flow 18. `case`: a decision that answered a line."""
    steps = []
    for topic in ("memory/week", "memory/people"):
        told = bus.on(topic, 0, case["from"])
        steps.append(by_whom(told[-1:], "memory") if told else (WRONG, "not told yet"))
    today = bus.on("memory/today", 0, case["from"])
    wishes = [tuple(plain(wish.get("text") or "")) for wish in today[-1].body.get("asked") or []] if today else []
    steps.append((NOTHING, "nobody asked for anything yet") if not wishes else (WRONG, "the same wish twice") if len(set(wishes)) < len(wishes) else (RIGHT, ""))
    return steps


def slide(bus, case):
    """Flow 21. `case`: one time the slide was closed, and when it was opened, if it was."""
    a, z = case["from"], case["until"]
    asleep = lambda m: m.body.get("reason") == "sleep"
    told = bus.on("gate/muted", a, min(z, a + S))
    before = [m for m in bus.on("gate/muted", a - 5 * S, a - S // 2)]
    # A mute chosen on the button stays one, closed and opened.
    chosen = before and before[-1].body.get("muted") and not asleep(before[-1])
    shut = [m for m in told if asleep(m) or chosen and m.body.get("muted")]
    steps = [by_whom(shut[:1], "gate/muted") if shut else (WRONG, "not asleep")]
    # What was open as it closed is over by then, and its last word comes a moment later.
    new = [line for line, turns in bus.lines.items() if a + S // 2 < turns[0].at_us < z]
    steps.append((WRONG, f"{len(new)} line(s)") if new else (RIGHT, ""))
    # A decision's last word counts: an answer whose first word came behind the closed slide is begun, and taken back in the same instant.
    last = {m.body.get("id"): m for m in bus.of["mind/decision"] if a + S < m.at_us < z and m.body.get("cause") == "line"}
    answers = [m for m in last.values() if m.body.get("said")]
    steps.append((WRONG, f"{len(answers)} answered") if answers else (RIGHT, ""))
    if not case["opened"]:
        return steps + [(NOTHING, "it wasn't opened")] * 2
    # A shaken slide is closed again within the second: it is judged for as long as it was open.
    again = case.get("again") or bus.end_us
    after = bus.on("gate/muted", z, min(z + S, again - 1))
    if again < z + S and not after:
        steps.append((NOTHING, "closed again at once"))
    elif chosen:
        steps.append((RIGHT, "") if after and after[-1].body.get("muted") else (WRONG, "the person's own mute is gone"))
    else:
        steps.append((RIGHT, "") if after and not after[-1].body.get("muted") else (WRONG, "still asleep"))
    states = [asleep(m) for m in bus.on("gate/muted", a, min(z + 2 * S, again - 1))]
    turns = sum(one != other for one, other in zip(states, states[1:]))
    steps.append((WRONG, f"{turns} times to and fro") if turns > 2 else (RIGHT, ""))
    return steps


def look_up(bus, case, topic="search/ask/done"):
    """Flow 14. `case`: one search that is over, by its receipt."""
    m = case["done"]
    lines = {line.body.get("line") for line in bus.of["hearing/line"]}
    before = [d for d in bus.of["mind/decision"] if d.body.get("cause") == "line" and d.body.get("cause_id") in lines and d.at_us <= m.at_us]
    steps = [by_whom(before[-1:], "mind/decision") if before else (UNSEEN, "for no line in here")]
    steps.append(by_whom([m], topic) if m.body.get("status") == "ok" else (WRONG, str(m.body.get("status"))))
    # The answer goes on in the line's own decision, or comes with a turn of its own, `found-…`. Until somebody speaks again.
    spoken = [began(line) for line in bus.finals if began(line) > m.at_us]
    until = min(spoken + [m.at_us + 30 * S])
    of = lambda d: ("talk" if before and d.body.get("id") == before[-1].body.get("id") or str(d.body.get("cause_id")).startswith("found-")
                    else "thinking" if d.body.get("cause") == "moment" else None)
    said = {i: of(d) for d in bus.of["mind/decision"] if of(d) and m.at_us - S <= d.at_us <= until or before and d.body.get("id") == before[-1].body.get("id")
            for i in (d.body.get("says") or [])[-1:]}
    ends = [(end, whose) for i, whose in said.items() for end in bus.ends[i] if end.at_us > m.at_us]
    whole = [end for end, whose in ends if whose == "talk" and (end.body.get("status") == "done" or end.at_us >= until - S and spoken)]
    steps.append(by_whom(whole[:1], "end speech") if whole else (WRONG, "cut, with nobody speaking") if any(whose == "talk" for _, whose in ends)
                 else (WRONG, "the thinking says it, not the talk") if ends else (WRONG, "nothing said after it"))
    if topic == "search/ask/done":
        # A look has a name of its own in the id of each turn that tells it: `found-<start>-<look>-<turn>`.
        looks = collections.defaultdict(set)
        for d in bus.of["mind/decision"]:
            its = str(d.body.get("cause_id"))
            if its.startswith("found-") and any(end.body.get("status") == "done" for i in d.body.get("says") or [] for end in bus.ends[i]):
                looks[its.rpartition("-")[0]].add(d.body.get("id"))
        mine = {str(d.body.get("cause_id")).rpartition("-")[0] for d in bus.of["mind/decision"] for i in d.body.get("says") or []
                if i in said and str(d.body.get("cause_id")).startswith("found-")}
        steps.append((WRONG, "told again") if any(len(looks[look]) > 1 for look in mine) else (RIGHT, "") if whole else (NOTHING, "it wasn't told"))
    return steps


def speaks(bus, case):
    """Flow 19. `case`: one time its voice begins, and the line it says then, if the recording has it."""
    line, steps = case["line"], [(WRONG, "over somebody's words") if somebody_speaks(bus, case["from"]) else (RIGHT, "")]
    words = plain(line.body.get("text") or "") if line else []
    # A short "Yes?" may come as often as it is called.
    if len(words) < 6:
        return steps + [(NOTHING, "a few words" if line else "no line of it")]
    if bus.scene:
        return steps + [(NOTHING, "the scene's model says the same to everything")]
    before = [m for m in bus.on("voice/line", line.at_us - 60 * S, line.at_us, lambda b: b.get("by") != "person") if m is not line]
    return steps + [(WRONG, "the same words again") if any(plain(m.body.get("text") or "") == words for m in before) else by_whom([line], "voice/line")]


def due(bus, case):
    """Flow 9. `case`: one timer or reminder, by its number and which time it goes off, and the moment it was due."""
    name, at = f"-{case['item'][0]}-{case['item'][1]}-", case["from"]
    if not case["told"]:
        return [(WRONG, "it never came")] + [(NOTHING, "it never came")] * 7
    steps = [(WRONG, "later than 2 s") if case["told"][0].at_us - at > 2 * S and not case.get("late") else by_whom(case["told"][:1], "schedule/due")]
    gone = [m for m in bus.on("schedule/due", case["told"][-1].at_us + 1, bus.end_us)]
    asks = {i: turns for i, turns in bus.turns.items() if str(i).startswith("due-")}
    mine = {i for i in asks if name in i}
    # Several that are due together are told in one turn, asked for by the first of them.
    together = {i for i, turns in asks.items() if any(t.body.get("turn") == "given" and at <= t.at_us <= case["told"][-1].at_us + 2 * S for t in turns)}
    given = {i for i in mine if any(t.body.get("turn") == "given" for t in asks[i])} or together
    turns = [t for i in given for t in asks[i] if t.body.get("turn") == "given"]
    steps.append(by_whom(turns[:1], "act/turns") if turns else (WRONG, "asked, never given" if mine else "never asked for"))
    decided = [m for m in bus.of["mind/decision"] if m.body.get("cause_id") in given and m.body.get("said")]
    # Let go by the talk and no longer due: it was told with something else, and no topic says with what.
    elsewhere = not decided and gone and any(m.body.get("cause_id") in given for m in bus.of["mind/decision"])
    if elsewhere:
        steps += [(UNSEEN, "told in other words, and no topic says in which")] * 3
        steps.append((RIGHT, ""))
        steps.append(world_knows(bus, sorted(given & mine or given), at))
        return steps + [(NOTHING, "told in other words")]
    steps.append((WRONG, "never") if not decided else (WRONG, f"{len(decided)} times") if len(decided) > 1 and given & mine else by_whom(decided[:1], "mind/decision"))
    says = {s for m in decided for s in m.body.get("says") or []}
    first = min((t.at_us for t in turns), default=None)
    began = bus.on("voice/state", first, first + 20 * S, lambda b: b.get("state") == "speaking") if first else []
    if began:
        case["began_ms"] = (began[0].at_us - at) // 1000
    # It waits for whoever speaks, a person or its own answer: the 10 s begin once that is over.
    busy = [m.at_us for m in bus.on("hearing/turn", at, began[0].at_us, lambda b: b.get("state") == "ended")] if began else []
    own = [m for m in bus.on("voice/state", at - 2 * S, began[0].at_us)] if began else []
    busy += [m.at_us for before, m in zip(own, own[1:]) if before.body.get("state") == "speaking" != m.body.get("state")]
    since = max([at] + [when for when in busy if when < began[0].at_us]) if began else at
    steps.append((WRONG, "never") if not began else (WRONG, "later") if began[0].at_us - since > 10 * S else by_whom(began[:1], "voice/state"))
    ends = [m for i in says for m in bus.ends[i]]
    steps.append((WRONG, "no end told") if not ends else (WRONG, "cut") if any(m.body.get("status") != "done" for m in ends) else by_whom(ends[:1], "end speech"))
    steps.append((RIGHT, "") if gone else (WRONG, "it stays due"))
    steps.append(world_knows(bus, sorted(given & mine or given), at) if given else (WRONG, "nothing to know"))
    # Somebody else's words for the same thing: of the lamp's own accord, with half of its long words or more; with fewer than two of
    # them, of all but the smallest. What it asks tells nobody that something is due, what it says before it does.
    long = lambda m, most=4: {word for word in plain(m.body.get("text") or "") if len(word) > most}
    tells = lambda m, most: {word for part in re.findall(r"[^.!?,;:]+[.!?,;:]*", m.body.get("text") or "") if "?" not in part for word in plain(part) if len(word) > most}
    told = [m for m in bus.of["voice/line"] if m.body.get("ask") in says]
    # Another item that is due soon after is told on its own.
    others = {s for m in bus.of["mind/decision"] if str(m.body.get("cause_id")).startswith("due-") for s in m.body.get("says") or []}
    lines = {m.body.get("line") for m in bus.of["hearing/line"]}
    until = min([m.at_us for m in bus.of["voice/line"] if told and m.at_us > told[-1].at_us and m.body.get("ask") in others - says] + [told[-1].at_us + 60 * S if told else 0])
    after = bus.on("voice/line", told[-1].at_us + 1, until, lambda b: b.get("by") != "person" and b.get("ask") not in others | says and b.get("answers") not in lines) if told else []
    most = 4 if len(set().union(*(long(m) for m in told))) > 1 else 2
    its = set().union(*(long(m, most) for m in told))
    again = [m for m in after if its and len(tells(m, most) & its) * 2 >= len(its)]
    return steps + [(WRONG, "told again") if again else by_whom(told[:1], "voice/line") if told else (NOTHING, "it wasn't told")]


FOLLOW = {1: stops, 2: touched, 3: thinks, 4: call, 5: no_name, 6: tool, 7: work, 8: kept, 9: due, 11: taps, 12: in_the_way, 13: senses, 14: look_up, 15: sounds, 16: look, 17: request, 18: pages, 19: speaks, 20: heard, 21: slide, 22: no_stop, 23: nobodys_line}


def follow(flow, bus, case):
    """The steps of `case`. One whose topic nobody says in the whole recording is `unseen`, right or wrong."""
    steps = []
    for (_, topics), step in zip(FLOWS[flow][1], FOLLOW[flow](bus, case), strict=True):
        none = [topic for topic in topics.split(", ") if topic not in bus.topics]
        steps.append(step if step[0] == NOTHING else (UNSEEN, f"no {none[0]} in here") if none else step)
    return steps


def recording(path):
    """The messages of a `pai-bus record-all` file; its clock says whether it is the virtual lamp's."""
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    import check
    # A scene has its own clock, and a few programs stamp the computer's. Those stand where the recorder took them: at the
    # newest time of the scene's before them.
    told, rows = [], sorted(check.read(path), key=lambda m: m.n or 0)
    late = sorted(m.recv_us - m.at_us for m in rows if m.clock and m.recv_us and m.at_us)
    late = late[len(late) // 2] if late else 0
    scene = any(m.clock == check.SCENE_CLOCK for m in rows)
    now = min((m.at_us for m in rows if m.clock == check.SCENE_CLOCK), default=0)
    for m in rows:
        now = m.at_us if m.clock == check.SCENE_CLOCK else now
        if isinstance(m.payload, dict):
            topic, body = m.topic, m.payload
            # `check.read` has a person's stop under a name of its own. On the bus it is an ask like any other.
            if topic == check.STOPS:
                topic, body = "act/request", {**body, "from": m.source, "action": {"kind": "stop", "what": body.get("by")}}
            told.append(Told(now if scene else on_the_bus(m.clock, m.at_us, m.recv_us, late), topic, m.source, body))
    # Sound and pictures are never in it: only that each came, and when.
    for line in () if scene else open(path, encoding="utf-8"):
        row = json.loads(line) if '"payload_skipped"' in line else {}
        header = row.get("header") or {}
        if header.get("topic") in GAPS:
            told.append(Told(on_the_bus(header.get("clock"), header.get("at_us"), row.get("recv_us"), late), header["topic"], header.get("source"), {}))
    bus = Bus(told)
    bus.scene = scene
    return bus, [m for m in told if m.topic == "room/presence"][:1]


def on_the_bus(clock, at_us, recv_us, late=0):
    """When a lamp's message was told, on the clock of the times inside them: by its own stamp where the header names the boot whose
    clock it is (`clock`), else by when it was recorded, less what the recorder's clock is ahead of the bus's (`late`, the middle of
    all that name it). A program may stamp a time of its own, as `pai-air` does: since it started."""
    return at_us if at_us and clock else recv_us - late if recv_us else at_us or 0


def scene_pushes(path):
    """When a scene's hands take the base (its `push` lines), in seconds from its start."""
    moment = lambda text: int(text.rpartition(":")[0] or 0) * 60 + float(text.rpartition(":")[2])
    with open(path, encoding="utf-8") as scene:
        rows = [raw.split("#")[0].split() for raw in scene.read().splitlines()]
    return [moment(row[0]) for row in rows if row[1:] == ["push"]]


def scene_said(path, start_us=0):
    """What a scene has people really say, as [`Said`]; with no words, their other acts that cut its own."""
    found, bare_sounds, last = [], [], 0.0
    # Of a line without the lamp's name a scene may say at its end whom it was for.
    said_to = {"for the lamp": True, "not for the lamp": False}
    moment = lambda text: int(text.rpartition(":")[0] or 0) * 60 + float(text.rpartition(":")[2])
    with open(path, encoding="utf-8") as scene:
        rows = scene.read().splitlines()
    for raw in rows:
        parts = raw.split("#")[0].split(None, 2)
        if len(parts) < 2:
            continue
        try:
            last = moment(parts[0])
        except ValueError:
            continue
        a, act, rest = start_us + int(last * S), parts[1], parts[2] if len(parts) > 2 else ""
        if act == "speak":
            until, _, rest = rest.partition(" ")
            found.append(Said(a, start_us + int(moment(until) * S), rest.strip(), id=f"at {last:.0f} s", sounded=False))
        elif act == "say":
            # Its beginning and its words are one moment.
            found.append(Said(a, a, rest.strip(), said_to.get(raw.partition("#")[2].strip()), id=f"at {last:.0f} s", sounded=False))
        elif act == "stop":
            found.append(Said(a, a, {"sound pause": "wait"}.get(rest, "stop"), id=f"at {last:.0f} s"))
        elif act in ("press", "mute", "touch"):
            found.append(Said(a, a, "", id=f"at {last:.0f} s"))
        if act == "stop" and rest == "sound":
            bare_sounds.append(found[-1])
    # A sound that no "stop" and no "wait" goes with is nobody's: its words come within two seconds of it, or it is in the middle of them.
    ends_so = lambda s: not s.sounded and stop_kind(" ".join(bare(s.words)[-1:]))
    return [s for s in found if s not in bare_sounds or any(ends_so(w) and w.a <= s.a + 2 * S and w.e >= s.a for w in found)]


def read_lines(path):
    with open(path, encoding="utf-8") as rows:
        yield from rows


def list_said(folder, apart_us):
    """What the list had a Mac say to a real lamp, on the lamp's clock (`apart_us`: how far the Mac's is ahead)."""
    found = []
    for line in read_lines(os.path.join(folder, "cases.jsonl")):
        try:
            case = json.loads(line)
        except ValueError:
            continue
        hush = "silence" in str(case.get("want")).lower() or "stays out" in str(case.get("row"))
        for one_said in case.get("said") or []:
            words, a, e = one_said.get("words") or "", one_said.get("from"), one_said.get("to")
            if a and e and plain(words):
                # The list tells which lines without a name are the lamp's; what else is said by nobody's name isn't known.
                ours = False if hush else True if by_name(words) or "without its name" in str(case.get("row")) else None
                found.append(Said(a * 1000 - apart_us, e * 1000 - apart_us, words, ours, str(case.get("id"))))
    return sorted(found, key=lambda one_said: one_said.a)


def began(line):
    """When a heard line began. A lamp's recording may stand on another clock than the lamp's own, which `start_us` is on."""
    start, its = line.body.get("start_us"), ((line.body.get("sound") or {}).get("for_ms") or 0) * 1000
    return start if start and 0 <= line.at_us - start < 60 * S else line.at_us - its - (S if its else 0)


def went_on(bus, lines, e):
    """Whether somebody began to speak within the 4 s after `e`: by what was said, else by what it heard beside `lines`."""
    begins = [began(m) for m in bus.finals if m.body.get("line") not in lines] if bus.said is None else [s.a for s in bus.said]
    return any(e < at <= e + 4 * S for at in begins)


def in_line(bus, final, s):
    """Whether the voice of `s` is in the line that `final` gives the words of."""
    told = bus.lines.get(final.body.get("line")) or []
    if not told or told[-1].body.get("state") != "ended":
        return False
    begins, ends = told[0].body.get("since_us") or told[0].at_us, told[-1].body.get("since_us") or told[-1].at_us
    # A scene's `say` has no length: its beginning and its words are one moment, in the line or not.
    if s.a == s.e:
        return begins - S // 5 <= s.a <= ends + S // 5
    return min(ends, s.e) - max(begins, sounds_from(bus, s)) > S // 5


# What a person did that shuts the lamp's ears, as `gate/senses` says why. Shut for any other reason, a call it missed is still a case.
SHUT_BY_A_PERSON = ("slide", "muted", "put_to_sleep")


def shut_all_through(bus, from_us, to_us):
    """Whether a person had shut its ears before `from_us`, and nobody opened them until `to_us`: it mustn't hear what is said then."""
    told = [m for m in bus.of["gate/senses"] if m.body.get("why") != "unknown" and m.at_us <= to_us]
    stood = [m for m in told if m.at_us <= from_us][-1:] + [m for m in told if m.at_us > from_us]
    return bool(stood) and stood[0].at_us <= from_us and all(m.body.get("why") in SHUT_BY_A_PERSON for m in stood)


def talked(bus, said, start_us):
    """The cases of flows 4, 1, 5 and 22, by what was really said. What was said while a person had shut its ears is none: that it
    hears nothing then is flow 21's."""
    calls, stops_said, lines, nobodys = [], [], [], []
    finals = bus.finals
    spans, holds = {line for line, told in bus.lines.items() if told[-1].body.get("state") == "ended"}, collections.Counter()
    sounds, spoken, theirs, used, last = bus.of["stop/heard"], [s.a for s in said], set(), set(), None
    ended = {m.body.get("line"): m.body["ended_us"] for m in bus.of["call/verdict"] if m.body.get("ended_us")}
    kinds = {m.body.get("line"): m.body["kind"] for m in bus.of["call/verdict"] if m.body.get("kind") in ("stop", "pause")}
    for s in (s for s in said if s.words and not shut_all_through(bus, s.a, s.e)):
        kind = stop_kind(s.words)
        # A stop's sound and its words a moment later are one stop, so what comes next is neither.
        its_words = {other.a for other in said if kind and stop_kind(other.words) and s.a <= other.a < s.e + 2 * S}
        until = min([a for a in spoken if a > s.e + S // 10 and a > s.a + S and a not in its_words] or [bus.end_us])
        # A line is whose voice is in it: two people's, when it took in both. One whose way isn't recorded goes by when its words came.
        its = [m for m in finals if in_line(bus, m, s) or m.body.get("line") not in spans and s.a - S // 2 <= m.at_us <= min(s.e + 4 * S, max(s.e + S, until)) and id(m) not in theirs]
        for m in its:
            holds[m.body.get("line")] += 1
        theirs |= {id(m) for m in its}
        if kind:
            hit = [m for m in sounds if s.a - S // 2 <= m.at_us <= s.e + 3 * S // 2]
            used |= {id(m) for m in hit}
            if last is not None and s.a - last < 2 * S:
                continue
            last = s.e
            words = [m for m in its if m.body.get("line") in kinds]
            at = hit[0].at_us if hit else words[0].at_us if words else s.e
            stops_said.append({"from": at, "until": until, "word": kind if words else None, "known": words[0].at_us if words else 0, "played": not s.sounded, "id": f"{kind} {s.id}"})
        elif plain(s.words) in (["hey", "lamp"], ["lamp"]):
            continue
        elif by_name(s.words):
            if s.e > bus.end_us - 3 * S:
                continue
            # The 4 s are counted from the end of the words, as the lamp found it or as it was played, whichever came first.
            e = min([s.e] + [ended[m.body.get("line")] for m in its if s.a < ended.get(m.body.get("line"), 0) < s.e])
            calls.append({"from": s.a, "to": e, "until": until, "words": s.words, "spoken": spoken, "id": f"call {s.id}"})
        elif s.e < bus.end_us - 10 * S:
            lines.append({"line": its[0].body.get("line") if its else None, "from": its[0].at_us if its else s.e, "until": until,
                          "words": s.words, "ours": s.ours, "pieces": len(its), "id": f"line {s.id}"})
    for case in lines:
        case["with_others"] = holds[case["line"]] > 1
    # What it heard and nobody said. Before the first word of the list nobody knows who was there.
    first, at = min(spoken, default=bus.end_us), 0
    for m in finals:
        # A line that took in what somebody said is that person's, however late it ended: flow 20 has it.
        began = min([t.at_us for t in bus.lines.get(m.body.get("line"), [])] + [m.at_us])
        if id(m) not in theirs and m.at_us >= first and not any(began - S // 2 <= s.e and s.a - S // 2 <= m.at_us <= max(s.e + 4 * S, m.at_us if began < s.e else 0) for s in said if s.words):
            lines.append({"line": m.body.get("line"), "from": m.at_us, "until": m.at_us, "nobody": True, "id": f"nobody's line at {(m.at_us - start_us) / S:.0f} s"})
    for m in sounds:
        if id(m) not in used and m.at_us >= first and m.at_us - at > 2 * S:
            nobodys.append({"from": m.at_us, "sound": m, "id": f"nobody's stop at {(m.at_us - start_us) / S:.0f} s"})
        at = m.at_us
    return calls, stops_said, lines, nobodys


def overheard(bus, start_us):
    """The same, when nobody can tell what was said: by what the lamp heard, so what it missed isn't among them."""
    calls, stops_said, lines = [], [], []
    stop_words = {m.body.get("line"): m.body["kind"] for m in bus.of["call/verdict"] if m.body.get("kind") in ("stop", "pause")}
    named = {m.body.get("line") for m in bus.of["call/verdict"] if (m.body.get("called") or {}).get("why") == "name"}
    ended = {m.body.get("line"): m.body["ended_us"] for m in bus.of["call/verdict"] if m.body.get("ended_us")}
    finals = bus.finals
    spoken = [m.at_us for m in finals + bus.of["stop/heard"]]
    begins, seen = sorted({began(m) for m in finals} | {m.at_us for m in finals}), set()
    after = lambda at: min([b for b in begins if b > at + S] or [bus.end_us])
    for m in finals:
        line, a, e = m.body.get("line"), began(m), m.at_us
        # "Hey Lamp, stop." is a stop (flow 1), and no question. Its name alone is one while it speaks, or the start of a call.
        if line in seen or line in stop_words or plain(m.body["words"]) in (["hey", "lamp"], ["lamp"]):
            continue
        seen.add(line)
        if line in named:
            e = ended[line] if a < ended.get(line, 0) < e else e
            if after(m.at_us) - e >= 3 * S or after(m.at_us) != bus.end_us:
                # Up to the next line, which isn't in it.
                calls.append({"from": a, "to": e, "until": after(m.at_us) - 1, "words": m.body["words"], "spoken": spoken, "guessed": True, "id": f"call at {(a - start_us) / S:.0f} s"})
        elif e < bus.end_us - 10 * S:
            lines.append({"line": line, "from": e, "until": after(e), "id": f"line at {(e - start_us) / S:.0f} s"})
    sounds, last = bus.of["stop/heard"], 0
    for m in sounds:
        if m.at_us - last > 2 * S:
            stops_said.append({"from": m.at_us, "until": after(m.at_us), "guessed": True, "id": f"stop at {(m.at_us - start_us) / S:.0f} s"})
        last = m.at_us
    for m in finals:
        if m.body.get("line") in stop_words and not any(abs(s.at_us - m.at_us) < 2 * S for s in sounds) and m.at_us < bus.end_us - 5 * S:
            kind = stop_words[m.body["line"]]
            stops_said.append({"from": m.at_us, "until": after(m.at_us), "word": kind, "played": bus.scene, "guessed": True, "id": f"{kind} in words at {(m.at_us - start_us) / S:.0f} s"})
    return calls, stops_said, lines, []


def cases_of(bus, said, start_us, hands=None):
    """The cases of every flow in a recording. `said`: what was really said, as [`Said`], or None when nobody can tell. `hands`:
    when a hand really came into its way, in seconds from its start; an empty list is a room with nobody in it, and None isn't known."""
    cases = {flow: [] for flow in FLOWS}
    bus.said = said
    cases[4], cases[1], cases[5], cases[22] = overheard(bus, start_us) if said is None else talked(bus, said, start_us)
    finals = bus.finals
    wordy = {m.body.get("line") for m in finals if plain(m.body.get("words") or "")}
    cases[23] = [case for case in cases[5] if case.get("nobody") and case["line"] in wordy]
    closed = None
    for m in bus.of["gate/senses"]:
        # For a moment nobody can tell where it stands: it stands as it did.
        if m.body.get("why") == "unknown":
            continue
        is_shut = m.body.get("why") == "slide"
        if is_shut and closed is None:
            closed = m.at_us
            if cases[21]:
                cases[21][-1]["again"] = closed
        elif not is_shut and closed is not None:
            cases[21].append({"from": closed, "until": m.at_us, "opened": True, "id": f"the slide at {(closed - start_us) / S:.0f} s"})
            closed = None
    if closed is not None:
        cases[21].append({"from": closed, "until": bus.end_us, "opened": False, "id": f"the slide at {(closed - start_us) / S:.0f} s"})
    cases[20] = [{"from": told[0].at_us, "line": line, "id": f"line {line}"} for line, told in bus.lines.items()]
    voice, before = bus.of["voice/state"], None
    for n, m in enumerate(voice):
        if m.body.get("state") == "speaking" and before != "speaking":
            over = next((x.at_us for x in voice[n + 1:] if x.body.get("state") != "speaking"), bus.end_us)
            told = bus.on("voice/line", m.at_us, over + S, lambda b: b.get("by") != "person")
            cases[19].append({"from": m.at_us, "line": told[0] if told else None, "id": f"its voice at {(m.at_us - start_us) / S:.0f} s"})
            # One breath may say several lines: each is one of its own.
            cases[19] += [{"from": m.at_us, "line": line, "id": f"its voice at {(line.at_us - start_us) / S:.0f} s"} for line in told[1:]]
        before = m.body.get("state")
    for i, turns in bus.turns.items():
        if re.fullmatch(r"d-.*-a\d+", str(i)) and turns[0].at_us < bus.end_us - 5 * S:
            cases[6].append({"id_of": i, "from": turns[0].at_us, "id": f"tool at {(turns[0].at_us - start_us) / S:.0f} s"})
    contacts = set()
    for m in bus.of["controls/touch"]:
        contact = (m.body.get("session_id"), m.body.get("contact_id"))
        # One while it speaks is flow 11's. A muted lamp is to do nothing at one.
        speaks = [b.body for b in bus.on("voice/state", 0, m.at_us)][-1:] or [{}]
        free = speaks[0].get("state") != "speaking" and not bus.muted(m.at_us - 3 * S // 2, m.at_us)
        if m.body.get("name") == "head" and m.body.get("enabled") and contact not in contacts and free and m.at_us < bus.end_us - 5 * S:
            cases[2].append({"touch": m, "from": m.at_us, "id": f"touch at {(m.at_us - start_us) / S:.0f} s"})
        contacts.add(contact)
    # Whole minutes only: what began or ended within one isn't judged by a part of it.
    # And only one the world is told through: a scene may let hours pass at once.
    at, minutes = None, []
    for m in bus.of["world/state"]:
        if at is None or m.at_us - last > 5 * S:
            at = m.at_us
        last = m.at_us
        if last - at >= 60 * S:
            minutes.append(at)
            at = last
    cases[13] += [{"from": at, "until": at + 60 * S, "id": f"minute {n}"} for n, at in enumerate(minutes, 1)]
    for flow, topic, what in ((14, "search/ask/done", "look-up"), (16, "camera/glimpse/done", "look")):
        cases[flow] += [{"done": m, "from": m.at_us, "id": f"{what} at {(m.at_us - start_us) / S:.0f} s"}
                        for m in bus.of[topic] if m.body.get("unit") in ("pai-mind.service", None)]
    cases[15] += [{"from": began(m), "to": m.at_us, "id": f"line at {(m.at_us - start_us) / S:.0f} s"} for m in finals]
    asked = {m.body.get("id"): m.at_us for m in bus.of["tasks/request"]}
    for i, turns in bus.turns.items():
        given = [t for t in turns if t.body.get("turn") == "given" and t.body.get("kind") == "skill" and t.body.get("from") in ("talk", "thought")]
        if given:
            asked.setdefault(i, given[0].at_us)
    cases[17] += [{"id_of": i, "from": at, "id": f"skill at {(at - start_us) / S:.0f} s"} for i, at in asked.items() if at < bus.end_us - 5 * S]
    works, going = {}, []
    for m in bus.of["tasks/progress"]:
        rows = m.body.get("tasks") or []
        going.append((m.at_us, [row.get("id") for row in rows if row.get("status") == "started"]))
        for row in rows:
            if row.get("id"):
                works.setdefault((m.body.get("store_id"), row["id"]), []).append((m, row))
    others = lambda at_us: next((ids for at, ids in reversed(going) if at <= at_us), [])
    for (_, number), told in works.items():
        at = told[0][0].at_us
        # Work from before the recording began was asked for before it too.
        if at < bus.end_us - 5 * S and told[0][1].get("status") == "started" and told[0][0] is not bus.of["tasks/progress"][0]:
            cases[7].append({"number": number, "told": told, "others": others, "from": at, "id": f"work at {(at - start_us) / S:.0f} s"})
    heard = {m.body.get("line"): m.at_us for m in finals}
    # A decision is told as it begins to speak, and again once it has: the first word of each.
    answers = {}
    for m in bus.of["mind/decision"]:
        if m.body.get("cause") == "line" and m.body.get("said") and m.body.get("cause_id") in heard:
            answers.setdefault(m.body.get("id"), m)
    answers = list(answers.values())
    for m, after in zip(answers, answers[1:] + [None]):
        until = heard[after.body["cause_id"]] if after else bus.end_us
        if m.at_us < bus.end_us - 10 * S:
            cases[8].append({"decided": m, "from": heard[m.body["cause_id"]], "until": until, "id": f"answer at {(m.at_us - start_us) / S:.0f} s"})
    cases[18] += [{"from": case["from"], "id": case["id"]} for case in cases[8]]
    items = {}
    for m in bus.of["schedule/due"]:
        oldest = m.body.get("oldest")
        if oldest:
            items.setdefault((oldest.get("id"), oldest.get("delivery")), []).append(m)
    for item, told in items.items():
        at = told[0].at_us - (told[0].body["oldest"].get("late_by_ms") or 0) * 1000
        if at < bus.end_us - 15 * S:
            # Late by its own word, it was due while the lamp was off or its clock wasn't set.
            cases[9].append({"item": item, "told": told, "from": at, "late": told[0].body["oldest"].get("late_by_ms", 0) > 2000, "id": f"due at {(at - start_us) / S:.0f} s"})
    # And what the schedule told as next until its time had come, and never as due. It tells them each second; one that was called off
    # leaves the list before its time.
    came = {item[0] for item in items}
    planned = {}
    for m in bus.of["schedule/next"]:
        for row in m.body.get("items") or []:
            planned.setdefault((row.get("id"), row.get("due_unix_ms"), row.get("set_unix_ms")), []).append(m)
    for (number, due_ms, set_ms), told in planned.items():
        # Its times are the wall clock's: it was set within the second before it was first told.
        at = told[0].at_us + ((due_ms or 0) - (set_ms or 0)) * 1000
        if told[0] is not bus.of["schedule/next"][0] and number not in came and told[-1].at_us > at - 2 * S and at < bus.end_us - 15 * S:
            cases[9].append({"item": (number, None), "told": [], "from": at, "id": f"planned for {(at - start_us) / S:.0f} s"})
    speaking, contacts = False, set()
    for m in bus.told:
        if m.topic == "voice/state":
            speaking = m.body.get("state") == "speaking"
        elif m.topic == "controls/touch" and on_the_head(m.body) and m.body.get("contact_id") not in contacts:
            contacts.add(m.body.get("contact_id"))
            came = min(m.body.get("began_us") or m.at_us, m.at_us)
            came = came if m.at_us - came < 5 * S else m.at_us
            spoke = [v for v in bus.of["voice/state"] if v.at_us <= came][-1:]
            over = next((v.at_us for v in bus.of["voice/state"] if v.at_us >= came and v.body.get("state") != "speaking"), bus.end_us)
            stop = bus.on("act/request", came - S // 10, m.at_us + S, lambda b: (b.get("action") or {}).get("kind") == "stop")
            # On its last word: told in time, and its words were over by themselves just then, so the gate asks nothing. It stopped nothing.
            # One told late came while it still spoke, whatever it does by the time it is told.
            at_its_end = m.at_us - came <= S // 4 and over - m.at_us <= S // 10
            if speaking and stop or spoke and spoke[0].body.get("state") == "speaking" and not at_its_end:
                until = min([f.at_us for f in finals if f.at_us > m.at_us + S] or [bus.end_us])
                cases[11].append({"from": came, "until": until,
                                  "id": f"hand on the head at {(m.at_us - start_us) / S:.0f} s"})
    came, pushed = [start_us + int(at * S) for at in hands or []], False
    cases[12] += [{"from": at, "there": True, "id": f"hand in its way at {(at - start_us) / S:.0f} s"} for at in came]
    for m in bus.of["body/hand"]:
        # One felt that belongs to none that came.
        if m.body.get("pushed") and not pushed and not any(at - S // 10 <= m.at_us <= at + 2 * S for at in came):
            cases[12].append({"from": m.at_us, "there": None if hands is None else False, "id": f"hand felt at {(m.at_us - start_us) / S:.0f} s"})
        pushed = m.body.get("pushed")
    for m in bus.of["act/request"]:
        kind = (m.body.get("action") or {}).get("kind")
        if m.body.get("from") == "thought" and kind not in ("feel", "note", "withdraw", None) and m.at_us < bus.end_us - 5 * S:
            cases[3].append({"ask": m, "id": f"{kind} at {(m.at_us - start_us) / S:.0f} s"})
    return cases


def lamp_run(folder):
    """A list played to a real lamp: every message of the run, and what was really said, both on the lamp's own clock."""
    rows = []
    for line in read_lines(os.path.join(folder, "bus.jsonl")):
        try:
            row = json.loads(line)
        except ValueError:
            continue
        # Sound and pictures come as their headers alone.
        if row.get("t") in GAPS and not isinstance(row.get("b"), dict):
            row["b"] = {}
        if isinstance(row.get("b"), dict) and row.get("at"):
            rows.append(row)
    # `at` is when the message reached the Mac that played the list, and the times inside one are the lamp's. The quickest tell how
    # far apart the two clocks are; one in twenty is left out, for a clock that was set meanwhile.
    apart = sorted(row["at"] * 1000 - row["b"]["at_us"] for row in rows
                   if row["t"] in ("act/request", "act/turns", "act/progress", "call/verdict") and row["b"].get("at_us"))
    if not apart:
        sys.exit(f"{folder}: no message in it has the lamp's own time")
    apart = apart[len(apart) // 20]
    bus = Bus([Told(row["at"] * 1000 - apart, row["t"], row.get("by") or row.get("source"), row["b"]) for row in rows])
    # A lamp whose body is off turns to nobody.
    bus.no_body = not any(m.body.get("status") == "done" and m.by == "body" for m in bus.of["act/progress"])
    return bus, list_said(folder, apart)


def tell(flow, results, each):
    name, steps = FLOWS[flow]
    count, why, whole, way = collections.Counter(), collections.Counter(), 0, 0
    for case, got in results:
        for n, (how, reason) in enumerate(got):
            count[n, how] += 1
            if reason:
                why[n, how, reason] += 1
        bad = [n for n, (how, _) in enumerate(got) if how in (WRONG, UNSEEN)]
        shown = {how for how, _ in got} - {NOTHING}
        way += bool(shown) and not bad
        whole += shown == {RIGHT}
        if each:
            told = [f"{steps[n][0]} ({got[n][1]})" for n in bad]
            print(f"  {case['id']}: {'; '.join(told) or 'every step'}")
    total = len(results)
    print(f"flow {flow}, {name}: {total} followed; every step right: {whole}" + (f"; right, but by another program or one not told: {way - whole}" if way > whole else ""))
    for n, (step, topic) in enumerate(steps):
        reasons = [f"{reason} {many}" for (at, _, reason), many in why.most_common() if at == n]
        of = total - count[n, NOTHING]
        print(f"  {of - count[n, WRONG] - count[n, UNSEEN]:4} of {of}  {step} [{topic}]" + (f": {', '.join(reasons)}" if reasons else ""))
    return whole


def by_topic(results):
    """Every topic over all flows: how many of the steps that show it are right."""
    score, where = collections.defaultdict(collections.Counter), collections.defaultdict(set)
    for flow, rows in results.items():
        for _, got in rows:
            for (_, topics), (how, _) in zip(FLOWS[flow][1], got):
                for topic in topics.split(", "):
                    score[topic][how] += 1
                    where[topic].add(flow)
    share = lambda c: 100 * c[RIGHT] / max(1, c[RIGHT] + c[OLD] + c[UNNAMED] + c[WRONG])
    print("\ntopic | right | by another program | not told by whom | wrong | not seen | right in 100 | flows")
    for topic, c in sorted(score.items(), key=lambda row: -share(row[1])):
        judged = c[RIGHT] + c[OLD] + c[UNNAMED] + c[WRONG]
        print(f"{topic} | {c[RIGHT]} | {c[OLD]} | {c[UNNAMED]} | {c[WRONG]} | {c[UNSEEN]} | {f'{share(c):.0f}' if judged else '-'} | {', '.join(map(str, sorted(where[topic])))}")


def main():
    parser = argparse.ArgumentParser(description="Follows real events through the topics, step by step.")
    parser.add_argument("paths", nargs="*")
    parser.add_argument("--scene", help="the scene the recording is of: what was really said")
    parser.add_argument("--hands", metavar="S,S,...", help='when a hand really came into its way, in seconds; "none": nobody was there')
    parser.add_argument("--flow", type=int, choices=sorted(FLOWS))
    parser.add_argument("--each", action="store_true")
    parser.add_argument("--save", metavar="FILE", help="keep each step's result there, to sum many runs")
    parser.add_argument("--by-topic", action="store_true")
    parser.add_argument("--table", action="store_true")
    parser.add_argument("--topics", action="store_true")
    args = parser.parse_args()
    if args.table:
        for flow, (name, steps) in FLOWS.items():
            print(f"**{flow} · {name}**\n\n| | Step | Topic |\n|---|---|---|")
            for n, (step, topic) in enumerate(steps, 1):
                print(f"| {n} | {step} | `{topic}` |")
            print()
        return 0
    if args.topics:
        print(" ".join(NEEDS))
        return 0
    results = {flow: [] for flow in FLOWS}
    guessed = False
    hands = None if args.hands is None else [] if args.hands == "none" else [float(at) for at in args.hands.split(",")]
    for path in args.paths:
        if path.endswith(".json"):
            kept = json.load(open(path, encoding="utf-8"))
            guessed = guessed or kept["guessed"]
            for flow, rows in kept["flows"].items():
                # Kept by an older version with other steps, it would be read under the wrong names.
                if rows and (kept.get("steps") or {}).get(flow) != [step for step, _ in FLOWS[int(flow)][1]]:
                    print(f"{os.path.basename(path)}: flow {flow} was kept with other steps; follow its recording again")
                    continue
                results[int(flow)] += [({"id": name}, [tuple(step) for step in steps]) for name, steps in rows]
            continue
        if os.path.isdir(path) and os.path.exists(os.path.join(path, "cases.jsonl")):
            bus, said = lamp_run(path)
            name = os.path.basename(path.rstrip("/"))
            for flow, cases in cases_of(bus, said, bus.told[0].at_us, hands).items():
                results[flow] += [(dict(case, id=f"{name} {case['id']}"), follow(flow, bus, case)) for case in cases]
            continue
        scene = args.scene
        if os.path.isdir(path):
            made = os.path.join(path, "made.scene")
            scene, path = scene or (made if os.path.exists(made) else None), os.path.join(path, "rec.jsonl")
        bus, first = recording(path)
        start_us = first[0].at_us if first else bus.told[0].at_us
        guessed = guessed or scene is None
        # A scene's `push` lines are its hands; with none, nobody's hand came into its way.
        played_hands = hands if hands is not None or not scene else scene_pushes(scene)
        for flow, cases in cases_of(bus, scene_said(scene, start_us) if scene else None, start_us, played_hands).items():
            results[flow] += [(case, follow(flow, bus, case)) for case in cases]
    if args.save:
        with open(args.save, "w", encoding="utf-8") as out:
            json.dump({"guessed": guessed, "steps": {flow: [step for step, _ in steps] for flow, (_, steps) in FLOWS.items()}, "flows": {flow: [(case["id"], steps) for case, steps in rows] for flow, rows in results.items()}}, out)
    if guessed:
        print("without what was really said: a call that nobody heard isn't among these, and no word of it is judged")
    for flow in ([args.flow] if args.flow else sorted(FLOWS)):
        if results[flow]:
            tell(flow, results[flow], args.each)
        else:
            print(f"flow {flow}, {FLOWS[flow][0]}: none in here")
    if args.by_topic:
        by_topic(results)
    return 0


if __name__ == "__main__":
    sys.exit(main())
