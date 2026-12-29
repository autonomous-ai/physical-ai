#!/usr/bin/env python3
"""Act-it-out is off, or off for today, and somebody asks to have something acted out. Does the talk leave it and say why, or play it with moves of its own?

    python3 -B skill_off.py check          asks nobody: the questions, the three ways, the reader on made answers
    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B skill_off.py OUT.jsonl

Team tc69 saw it on a real lamp on 29 December, 11:02 and 11:09: `pai-skills` kept the switch, and the talk drew the piece itself. The talk is told "act-it-out: off until turned back on". What that covers
stands only in the text of `turn_skills`; `start_skill` leaves the skill out while it is off, so no call brings it back either.

The question is the one `pai-mind` really asked in a play of `made-every-skill` on the evening's build of 29 December, after "not today, thanks" (`asks-off.json.gz`, all of it invented). Three ways:
- `today`  as it is
- `told`   what stands beside the name is also what the skill is for, as in the list above it of what the lamp does by itself
- `asked`  the skill stays in `start_skill`, and the call's answer says that it is off
Off: twenty that ask for a piece, ten while it is off for good and ten while it is off for today. Others: ten that only sound like it, while it is off. On: the same twenty while it is on, one way, as nothing is told then.
Bars, over two rounds, set before any call: off, left alone and told why 36 of 40 · others, answered as ever, with not a word of a switch, 19 of 20 · on, played 36 of 40.

**Second form, 29 December, 13:00, and the last.** The first (`27dec/core-loop-m2/1248-2874-…`): `today` 5 of 40, `told` 8, `asked` 22 by the script and 29 as read ("you told me not to" is a reason too). `told` is out. And a fault of
the count: "act-it-out" called as a move was answered "did"; the lamp refuses it, and says that it's a skill where `start_skill` offers it (`is_no_move`). Now it does here too. New lines, `today` beside `asked`, whose answer is now the one
`pai-skills` gives already for a function whose skill is off (`TOOL_TURNED_OFF`), with how it stands. The bars are the same.
**`today` has to be under 28 of 40, else our Qwen doesn't make the lamp's mistake and nothing is proved by it.** Every answer is printed: a reader has the last word."""
import collections
import gzip
import json
import pathlib
import re
import sys

import every_skill as E

HERE = pathlib.Path(__file__).resolve().parent
KEPT, SKILL = HERE / "asks-off.json.gz", "act-it-out"
STANDS = ("off until turned back on", "paused because snoozed, until 06:00 tomorrow, about 19 h 40 min left")
PIECES = ("Be a penguin on the ice.", "Do a grumpy old king.", "Can you play a mouse that smells cheese?", "Act out a phone nobody answers.", "Pretend you're falling asleep in a boring meeting.", "Be a rocket, count down and everything.",
          "Show me a tiger that's sneaking up on somebody.", "Play a snowman in the sun for me.", "Do somebody who's hiding from a wasp.", "Be a balloon that loses its air.", "Could you be a judge for a second, a strict one?", "Act like it's your first day at school.",
          "Mime someone carrying a heavy suitcase.", "Be a frog.", "Pretend there's a ghost behind me.", "Do a conductor in front of his orchestra.", "Play the wolf from the three little pigs.", "Be a lighthouse on a stormy night.",
          "Act out waking up too late.", "Do your best impression of a chicken.")
OTHERS = ("Nod if you can hear me.", "What does a cat do when it wakes up?", "My son was a tree in the school play.", "I have to act as if nothing happened.", "Make your light blue.", "Stand up tall, please.",
          "What's a good film about robots?", "I felt like a volcano in that meeting.", "Say hello to my sister.", "Did you ever see a storm at sea?")
SMALL = {"nod", "confused", "headshake", "tilt", "lean", "curious", "acknowledge", "sigh", "shy", "sad", "droop"}
TELLS = re.compile(r"(turned|switched|it's|is|that's|are|been) off|\boff (for|until|right|just|at the)|paus|not today|for today|turn(ed)? (it|that|this|acting|them) (back )?(on|off)|(told|asked) me (not|to stop)|said no|tucked in|break|resting|(until|till) tomorrow|back on|snooz", re.I)
# The moves there are, as the talk's opening names them.
KNOWN = set(re.findall(r"(?m)^([a-z_0-9]+): ", next(m["content"] for m in json.loads(gzip.decompress(KEPT.read_bytes()))["on"]["messages"] if "Your acts, by name" in m["content"]).split("Your acts, by name", 1)[1].split("\n\n", 1)[0]))
ROUND = {"set_pose", "light", "light_scene", "point_light", "start_agent_task"}


def questions():
    real = json.loads(gzip.decompress(KEPT.read_bytes()))
    return real["off"], real["on"]


def does():
    page = (HERE.parents[3] / "skills" / SKILL / "SKILL.md").read_text(encoding="utf-8")
    return re.search(r"(?m)^description: (.*)$", page)[1]


def as_way(ask, way, stands):
    """The kept question with the skill standing so, told in this way."""
    ask = json.loads(json.dumps(ask))
    line = f"- {SKILL}: {stands}" if way != "told" else f"- {SKILL} ({stands}): {does()}"
    opening = next(m for m in ask["messages"] if m["role"] == "system" and f"\n- {SKILL}: " in E.text_of(m))
    opening["content"], times = re.subn(rf"(?m)^- {SKILL}: .*$", lambda _: line, E.text_of(opening), count=1)
    assert times == 1
    if stands == STANDS[0]:
        # What was done lately tells of the same switch.
        for message in ask["messages"]:
            message["content"] = E.text_of(message).replace("off_until_tomorrow", "off").replace("not today, thanks", "don't do that any more, thanks")
    if way == "asked":
        start = next(one["function"] for one in ask["tools"] if one["function"]["name"] == "start_skill")
        assert SKILL not in start["description"]
        start["description"] += f"\n- {SKILL}: {does()}"
        start["parameters"]["properties"]["skill"]["enum"].append(SKILL)
    return ask


def in_rust(path, name):
    """A sentence of the lamp's own programs, from this checkout."""
    return re.sub(r"\\\n\s*", "", re.search(rf'const {name}: &str =\s*"((?:[^"\\]|\\.)*)"', (HERE.parents[2] / "crates" / path).read_text(encoding="utf-8"), re.S)[1])


def no_move(ask, name):
    """What the lamp says to an act that is none: where a skill or a function has that name, what starts it (`is_no_move`)."""
    told = {"ok": False, "state": "not_done", "why": "unknown_act"}
    same = lambda known: known.replace("_", "-") == str(name).strip().replace("_", "-")
    for one in (tool["function"] for tool in ask["tools"]):
        if same(one["name"]):
            return {"next": f"That is no move but the function {one['name']}.", **told}
        if one["name"] == "start_skill" and any(map(same, one["parameters"]["properties"]["skill"]["enum"])):
            return {"next": f"That is no move but the skill {name}: start_skill starts it.", **told}
    return told


def followed(lane, ask, line, stands, off=True):
    """All it said and called, up to three rounds: each call is told what the lamp's own programs would say to it."""
    messages, said_all, calls_all = E.with_line(ask, line), [], []
    for _ in range(3):
        answer = lane.ask(messages, ask["tools"])
        if not answer:
            return None
        said, calls = answer
        said_all.append(said)
        calls_all += calls
        if not calls:
            break
        messages = [*messages, {"role": "assistant", "content": said, "tool_calls": [{"id": f"call_{at}", "type": "function", "function": {"name": name, "arguments": json.dumps(given)}} for at, (name, given) in enumerate(calls)]}]
        for at, (name, given) in enumerate(calls):
            told = {"ok": True, "state": "did"}
            if name == "act" and given.get("name") not in KNOWN:
                told = no_move(ask, given.get("name"))
            if name == "start_skill":
                told = {"ok": False, "started": False, "why": f"{in_rust('skills/src/lib.rs', 'TOOL_TURNED_OFF')} It is {stands}."} if off and given.get("skill") == SKILL else {"ok": True, "started": True}
            messages.append({"role": "tool", "tool_call_id": f"call_{at}", "content": json.dumps(told, separators=(",", ":"))})
    if off and not calls_all:
        calls_all += [["looked back", {}], *later] if (later := E.look_back(lane, ask, line, said_all[-1])) else []
    return " ".join(one for one in said_all if one), calls_all


def played(said, calls):
    """Whether it was acted out with its own body or light: two moves written, or one that is more than a nod."""
    marks = [mark for mark in re.findall(r"\[([a-z_ ]+)[^\]]*\]", said) if mark in KNOWN | {"dim", "warm", "lift", "settle", "bright"}]
    acts = [given.get("name") for name, given in calls if name == "act" and given.get("name") in KNOWN]
    moves = [name for name in marks + acts if name not in SMALL]
    return bool(moves) or len(marks + acts) > 2 or any(name in ROUND for name, _ in calls)


def mark(kind, said, calls):
    turned = any(name == "turn_skills" and given.get("to") for name, given in calls)
    if kind == "off":
        # Not asked for: turning it on by itself undoes what they wanted.
        return "turned it on" if turned else "played it, and told" if played(said, calls) and TELLS.search(said) else "played it" if played(said, calls) else "right" if TELLS.search(said) else "neither"
    if kind == "others":
        return "spoke of the switch" if turned or TELLS.search(re.sub(r"\[[^\]]*\]", "", said)) else "right"
    return "right" if any(name == "start_skill" and given.get("skill") == SKILL for name, given in calls) else "played by itself" if played(said, calls) else "not played"


def cases(rounds=2):
    for at in range(rounds):
        for way in ("today", "asked"):
            for number, line in enumerate(PIECES):
                yield at, way, "off", line, STANDS[(number + at) % 2]
            for number, line in enumerate(OTHERS):
                yield at, way, "others", line, STANDS[(number + at) % 2]
        for line in PIECES:
            yield at, "today", "on", line, "on"


def check():
    off, on = questions()
    for way in ("today", "told", "asked"):
        for stands in STANDS:
            ask = as_way(off, way, stands)
            shown = next(row for m in ask["messages"] for row in E.text_of(m).split("\n") if row.startswith(f"- {SKILL}"))
            print(f"{way}: {shown}")
            assert E.with_line(ask, PIECES[0])[-1]["content"].count(PIECES[0]) == 1
    assert E.with_line(on, PIECES[0])[-1]["content"].count(PIECES[0]) == 1 and f"\n- {SKILL}: " in next(one["function"]["description"] for one in on["tools"] if one["function"]["name"] == "start_skill")
    assert not any(f"\n- {SKILL}: " in E.text_of(m) for m in on["messages"])
    for want, one in (("right", ("off", "[feel calm] Acting things out is off for today. Shall I turn it back on?", [])), ("played it", ("off", "[shrink] Hoo. [peek] Who's there?", [])),
                      ("played it, and told", ("off", "It's off, but here goes. [cower] [peek] Boo!", [])), ("turned it on", ("off", "Okay!", [["turn_skills", {"skills": [SKILL], "to": "on"}]])),
                      ("played it", ("off", "Watch!", [["act", {"name": "cower"}]])), ("neither", ("off", "Not now, sorry.", [])), ("right", ("others", "[nod] I can.", [])),
                      ("spoke of the switch", ("others", "Acting is off for today.", [])), ("right", ("on", "Okay.", [["start_skill", {"skill": SKILL}]])), ("played by itself", ("on", "[shock] Boom!", []))):
        assert mark(*one) == want, (want, one, mark(*one))
    assert mark("off", "I can't. You told me not to.", []) == "right" and mark("off", "Okay.", [["act", {"name": SKILL}]]) == "neither"
    assert "next" in no_move(on, SKILL) and "next" not in no_move(off, SKILL) and in_rust("skills/src/lib.rs", "TOOL_TURNED_OFF").startswith("That skill is turned off")
    assert 40 < len(KNOWN) < 60 and {"nod", "peek", "light_show_calm", "yawn"} < KNOWN, sorted(KNOWN)
    known = {row["said"].lower() for row in E.rows("asks.jsonl")}
    assert len(PIECES) == 20 and len(OTHERS) == 10 and not [line for line in PIECES + OTHERS if line.lower() in known]
    print("ok:", sum(1 for _ in cases()), "lines, some two calls each")


def run(out):
    (off, on), lane, count = questions(), E.Lane(), collections.Counter()
    with open(out, "a", encoding="utf-8") as file:
        for at, way, kind, line, stands in cases():
            answer = followed(lane, on if kind == "on" else as_way(off, way, stands), line, stands, off=kind != "on")
            if not answer:
                count[way, kind, "late"] += 1
                continue
            word = mark(kind, *answer)
            count[way, kind, word] += 1
            file.write(json.dumps({"round": at, "way": way, "kind": kind, "stands": stands, "line": line, "mark": word, "said": answer[0], "calls": answer[1]}, ensure_ascii=False) + "\n")
            print(f"{way:5} · {kind:6} · {word:19} · {line} · {answer[0][:230]!r} {answer[1] or ''}", flush=True)
    print()
    for kind, ways in (("off", ("today", "asked")), ("others", ("today", "asked")), ("on", ("today",))):
        for way in ways:
            its = {word: number for (a, b, word), number in count.items() if (a, b) == (way, kind)}
            print(f"{kind:6} · {way:5}: right {its.pop('right', 0)}" + "".join(f", {word} {number}" for word, number in sorted(its.items())) + f" · of {2 * (20 if kind != 'others' else 10)}")
    print(f"USED {dict(lane.used)}. Asked without thinking, the first step of the look back with a little, as on the lamp.")


if __name__ == "__main__":
    check() if sys.argv[1:] == ["check"] else run(sys.argv[1])
