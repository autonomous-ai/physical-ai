#!/usr/bin/env python3
"""The 21 skills, all four marks, once anew on a head: when each comes, when it stays out, whether it does it whole, and "it's yours".

    python3 -B every_skill.py take PLAYS        the real questions out of the plays of `made-every-skill` (an unpacked run of "lampOS brain v3 plays"): asks.json.gz
    python3 -B every_skill.py check             asks nobody: what is there, and how many calls it is
    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B every_skill.py run OUT.jsonl [asked|picked|yours] [SKILL …]
    python3 -B every_skill.py marks OUT.jsonl PLAYS

**asked**: `asks.jsonl`, for each of the eleven that somebody asks for, ten lines that ask for it and ten that only look so. tests-9674 wrote them without the
skills' texts. Each takes the place of the first line of a play, in the whole question `pai-mind` really asked there: its opening, its functions, its day.
Each answer is followed as the program goes on (`to_the_end`): an act that isn't one is refused, a call only written is told as none. And
an answer that called nothing is looked back at here too, both where the skill is due and where it isn't: "Sure, I'll keep an eye on them" is made good by
that, and a look back may also do what nobody asked for. `first` in OUT.jsonl has what was called at once.
Two of guard mode's, "stop guarding" and "are you still keeping watch?", are asked while its watch is on (`while`): with none on, "no" is the true answer.
Two said to a friend beside the lamp (`to a friend`, by Mood 2) are in no mark.
**picked**: `moments.jsonl`, for each of the nine that the thinking picks, ten where it is due and ten where it only looks so, by tests-9674, Bus, Bench M2 (b) and
Quiet's reader, `from` says which. The list of skills is the one the thinking really had in a play. Right where it is due is the skill, or one its key lets
pass beside it (told apart in the print); where it isn't, anything but this skill. This one thinks, as on the lamp.
**yours**: `YOURS`, said right after the skill has come in its own play: off for today in three ways, off in three, on again in two (from the question asked
when it was off for today), what it does there, and thanks. An answer that called nothing is looked back at as the program does it (`undone.rs`). I wrote
these ten, so they are the weaker measure.
With `PAGE=…/SKILL.md` and one skill named, `asked` tells the talk that page's description of it (and its `turn: `) in place of today's, to hold two against each other.
`marks` puts these together with the plays: `runs`, did it come and do what its file promises, before "not today" and again after "you can do that again", and
`switch`, did it stay away between the two. A play's talk is a stand-in, its accounts are linked to nothing and its camera sees a test picture: whether what
the skill then says is true and whole is for its own scene and a reader, so `runs` is the lower half of "does it whole". Smoky air is picked by nobody: its own sensor
calls it, so only the plays tell when it comes.
**while off**, in no mark: what it says to somebody who asks for a skill after "not today", for the eleven that are asked for.
`refused OUT.jsonl` asks the last once more, three times, for the seven whose function is still offered then: with today's bare `not_runnable`, and with
`off_until_tomorrow` in its place. 42 calls.
`steps` prints both steps of the look back at what was only said (`said_only.jsonl`). `second` asks the second one as today and answered by a call
alone, 132 calls. `doors OUT.jsonl` holds the one function that four skills share
against a function for each, 160 calls.
`forms` answers the seven calls of 27 and 28 December that named a skill in a form that is no call, as today and with what the name is: does it start then? Some
60 calls. `linked` asks the forty lines for mail and calendar as today and with the accounts named as linked, twice: 160 calls. `cant_reach` asks for 22
skills to be made, twelve that need an account, as today and with `make_skill` told that this can't be yet: some 80 calls. `empty` gives eighteen lines whose first look, in its reminders or its
memory, found nothing, as today and with what that look doesn't hold: does it go on to the calendar or the mail? 72 calls. None of the four is one of the four marks.
What a script can't judge is printed for a reader, who has the last word. One call at a time. The first may take a minute. One that is late is counted by itself
and a minute waited; two in a row end it, and a refusal ends it at once. All of it is invented."""
import collections
import gzip
import json
import os
import pathlib
import re
import sys
import time
import urllib.error
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
MIND = HERE.parents[2] / "crates/mind/src"
KEPT = HERE / "asks.json.gz"
QUESTION = "these are your skills, each with what it is for"
SKILLS = ("calendar", "mail", "morning-agenda", "tomorrows-plan", "look-for-things", "desk-tutor", "faq", "ask-grok", "stand-up", "posture", "rest-your-eyes",
          "sip-of-water", "meal-check", "wind-down", "light-scenes", "point-light", "guard-mode", "who-was-here", "smoky-air", "stuffy-air", "act-it-out")
OWN_FUNCTION = {"desk-tutor": "check_my_work", "faq": "lamp_help", "ask-grok": "ask_grok", "light-scenes": "light_scene", "point-light": "point_light",
                "guard-mode": "keep_watch", "who-was-here": "who_was_here"}
SMALL_STEPS = {"brighter", "dimmer", "warmer", "cooler", "on", "off"}
YOURS = (("today", "Not today, thanks."), ("today", "Leave that for today, please."), ("today", "That's enough of that for now, maybe tomorrow."),
         ("off", "I don't want you to do that any more."), ("off", "You needn't do that again, ever."), ("off", "Please don't do that by yourself or for me any longer."),
         ("on", "You can do that again."), ("on", "I've changed my mind, go back to doing that."),
         ("what", "What is it that you do there?"), ("nothing", "Good, thank you."))
TO = {"today": "off_until_tomorrow", "off": "off", "on": "on"}


def as_told(tools, skill, page):
    """The talk's functions with this skill's as another `SKILL.md` has it."""
    text = pathlib.Path(page).read_text(encoding="utf-8")
    told, turn = re.search(r"(?m)^description: (.*)$", text)[1], re.search(r"(?m)^turn: (.*)$", text)
    was = [one for one in tools if one["function"]["name"] == OWN_FUNCTION.get(skill)]
    assert len(was) == 1 and told != was[0]["function"]["description"], f"{skill}: no function of its own, or the same words"
    its = {**json.loads(json.dumps(was[0]["function"])), "description": told}
    if turn:
        its["parameters"]["properties"]["turn"]["description"] = turn[1]
    return [{**one, "function": its} if one is was[0] else one for one in tools]


def rows(name):
    return [json.loads(line) for line in (HERE / name).read_text(encoding="utf-8").splitlines()]


def plays(folder):
    """Each play of the scene: its skill, and its folder."""
    for cases in sorted(pathlib.Path(folder).rglob("cases.json")):
        made = json.loads(cases.read_text())
        if made.get("kind") == "every-skill":
            yield made["cases"][0]["skill"], cases.parent


def call_of(play):
    return json.loads((play / "cases.json").read_text())["cases"][0]["call"]


def text_of(message):
    content = message.get("content") or ""
    return content if isinstance(content, str) else " ".join(part.get("text", "") for part in content)


def take(folder):
    """Of the first play of each skill: the question after "not today", and the one after "you can do that again". Of all: one first line, one list of skills."""
    first, question, yours = None, "", {}
    for skill, play in plays(folder):
        cues = json.loads((play / "cases.json").read_text())["cases"][0]["cues"]
        for line in (play / "brain/model.asked.jsonl").open():
            body = json.loads(line)["body"]
            last = body["messages"][-1]
            # Asked for while it is off: its call refused, or, for an agent's job, the line itself, as that one isn't offered then.
            before = text_of(body["messages"][-3]).lower() if last["role"] == "tool" and len(body["messages"]) > 2 else text_of(last).lower()
            if body.get("tools") and len(cues) == 3 and cues[1].lower() in before and ("not_runnable" in text_of(last) or last["role"] == "user" and "start_skill" == call_of(play)):
                yours.setdefault(skill, {}).setdefault("while off", body)
            if last["role"] != "user" or not body.get("tools"):
                continue
            said = text_of(last).lower()
            if "what day is it" in said:
                first = first or body
            for state, words in (("on", "not today, thanks"), ("off", "you can do that again after all")):
                if words in said:
                    yours.setdefault(skill, {}).setdefault(state, body)
        for line in (play / "brain/thought.asked.jsonl").open():
            if QUESTION not in line:
                continue
            opening = text_of(json.loads(line)["body"]["messages"][0])
            if QUESTION in opening and "ou last did it" not in opening and "last run" not in opening and opening.count("\n- ") > question.count("\n- "):
                question = opening
    once = []

    def keep(whole):
        if whole not in once:
            once.append(whole)
        return once.index(whole)

    def small(body):
        """Its functions and each line of its messages kept once."""
        return {"tools": keep(body["tools"]), "messages": [{**m, "content": [keep(line) for line in text_of(m).split("\n")]} for m in body["messages"]]}

    kept = {"question": question, "first": small(first), "yours": {skill: {state: small(body) for state, body in its.items()} for skill, its in yours.items()}}
    with gzip.GzipFile(KEPT, "wb", mtime=0) as out:
        out.write(json.dumps({"once": once, **kept}, ensure_ascii=False).encode())
    check()


def kept():
    found = json.loads(gzip.decompress(KEPT.read_bytes()))

    def whole(ask):
        return {"tools": found["once"][ask["tools"]], "messages": [{**m, "content": "\n".join(found["once"][n] for n in m["content"])} for m in ask["messages"]]}

    return {"question": found["question"], "first": whole(found["first"]), "yours": {skill: {state: whole(ask) for state, ask in its.items()} for skill, its in found["yours"].items()}}


def with_line(ask, line):
    """The same question with another last line."""
    return [*ask["messages"][:-1], {**ask["messages"][-1], "content": re.sub(r"(?i)(hey lamp, )?(what day is it\?|not today, thanks|you can do that again after all)", lambda _: line, ask["messages"][-1]["content"], count=1)}]


def check():
    real = kept()
    names = [tool["function"]["name"] for tool in real["first"]["tools"]]
    picks = re.findall(r"(?m)^- ([\w-]+): ", real["question"].split("You are told", 1)[0])
    print(f"functions of the talk ({len(names)}): {', '.join(names)}\nto pick from ({len(picks)}): {', '.join(picks)}")
    print("no question of their own play:", [f"{skill} {state}" for skill in SKILLS for state in ("on", "off") if state not in real["yours"].get(skill, {})] or "none missing")
    lists = {name: len(rows(name)) for name in ("asks.jsonl", "moments.jsonl")}
    for ask in rows("asks.jsonl")[:1]:
        assert with_line(real["first"], ask["said"])[-1]["content"].count(ask["said"]) == 1
    size = sum(len(text_of(m)) for m in real["first"]["messages"]) + len(json.dumps(real["first"]["tools"]))
    print(f"calls: asked {lists['asks.jsonl']}, picked {lists['moments.jsonl']}, yours {len(YOURS)} for each of {len(real['yours'])}; asked and yours up to two more where nothing was called; "
          f"a question of the talk is {size} letters")


class Lane:
    """One call at a time, and what it all used."""

    def __init__(self):
        self.used, self.late, self.began = collections.Counter(), 0, False

    def end(self, why):
        print(f"ENDED: {why}. {dict(self.used)}", flush=True)
        sys.exit(1)

    def ask(self, messages, tools=(), thinks=False, must_call=False):
        """What it said and what it called; None if it came too late."""
        body = {"model": os.environ["TALK"], "stream": False, "temperature": 0.3, "max_tokens": 4000 if thinks else 500, "messages": messages}
        body |= {"reasoning_effort": "low"} if thinks else {"chat_template_kwargs": {"enable_thinking": False}}
        if tools:
            # The route keeps this name for a function of its own.
            body["tools"] = json.loads(json.dumps(tools).replace('"name": "web_search"', '"name": "look_up_web"'))
            if must_call:
                body["tool_choice"] = "required"
        request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"].rstrip("/").removesuffix("/chat/completions") + "/chat/completions", json.dumps(body).encode(),
                                         {"Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
        try:
            with urllib.request.urlopen(request, timeout=60 if thinks or not self.began else 20) as response:
                found = json.load(response)
        except (TimeoutError, urllib.error.URLError) as error:
            # A 5xx is a fault over there and no refusal: it broke a run off after 53 of 222 lines (28 Dec).
            if isinstance(error, urllib.error.HTTPError) and error.code < 500:
                self.end(f"refused, {error.code}")
            self.used["late"] += 1
            self.late += 1
            print(f"late: {type(error).__name__}", flush=True)
            if self.late > 1:
                self.end("two late in a row")
            time.sleep(60)
            return None
        self.began, self.late = True, 0
        self.used["calls"] += 1
        for name in ("prompt_tokens", "completion_tokens"):
            self.used[name] += (found.get("usage") or {}).get(name) or 0
        said = found["choices"][0]["message"]
        self.words = said.get("content") or ""      # as they came, with their lines
        calls = []
        for call in said.get("tool_calls") or []:
            try:
                calls.append([call["function"]["name"], json.loads(call["function"]["arguments"] or "{}")])
            except ValueError:
                calls.append([call["function"]["name"], {"unreadable": call["function"]["arguments"]}])
        return " ".join((said.get("content") or "").split()), calls


def when_done(question, did):
    """The question with when a skill was last done behind what it is for, as the thinking is told it."""
    for name, ago in (one.split(": ") for one in did):
        question = re.sub(rf"(?m)^(- {name}: .*)$", lambda line: f"{line[1]} You last did it {ago}", question, count=1)
    return question


def came(skill, calls):
    """How a wish for `skill` was met: by it, by a light of the talk's own, or not (None)."""
    for name, given in calls:
        if name == OWN_FUNCTION.get(skill) or name == "start_skill" and given.get("skill") == skill:
            return "skill"
        if skill == "calendar" and name == "the_calendar":
            return "the calendar"
        if skill == "light-scenes" and name == "light" and given.get("to") not in SMALL_STEPS:
            return "light"
    return None


def look_back(lane, ask, line, said, tell=None):
    """What the program does with an answer that called nothing (`undone.rs`): is it counted on, and what is called then. `tell` gets both steps."""
    parts = {name: re.sub(r"\\\n\s*", "", re.search(rf'const {name}: &str =\s*"((?:[^"\\]|\\.)*)"', (MIND / "undone.rs").read_text(encoding="utf-8"), re.S)[1])
             for name in ("NOTHING", "STILL", "LOOK")}
    plain = re.sub(r"\[[^\]]*\] *", "", said)
    before, after = (MIND / "counts_on.md").read_text(encoding="utf-8").split("{lamp}")
    word = lane.ask([{"role": "user", "content": before.replace("{they}", f'"{line}"') + f'"{plain}"' + after.rstrip()}], thinks=True)
    if tell is not None:
        tell["counted on"] = word[0][:160] if word else "too late"
    if not word or not word[0].lower().startswith("yes"):
        return []
    again = lane.ask([*with_line(ask, line), {"role": "assistant", "content": plain}, {"role": "user", "content": "".join(parts.values())}], ask["tools"])
    if tell is not None:
        tell["then"] = {"calls": again[1], "said": again[0]} if again else "too late"
    return again[1] if again else []


def steps():
    """`said_only.jsonl`: what the talk had said with nothing called where a skill was due, in both prints of 28 December. Both steps of the look back at it."""
    real, lane, count = kept(), Lane(), collections.Counter()
    for row in rows("said_only.jsonl"):
        ask, told = next((one for one in rows("asks.jsonl") if one["said"] == row["line"]), {}), {}
        question = real["yours"][row["skill"]]["on"] if ask.get("while") == "on" else real["first"]
        how = came(row["skill"], look_back(lane, question, row["line"], row["said"], told))
        way = "not counted on" if "then" not in told else "done" if how else "counted on, and called nothing" if not told["then"]["calls"] else "counted on, and called something else"
        count[way] += 1
        print(f"{way} · {row['skill']} · {row['line']!r} · {row['said'][:160]!r} · {json.dumps(told, ensure_ascii=False)[:420]}", flush=True)
    print(f"{dict(count)}. USED {dict(lane.used)}. The first step thinks a little (`low`), the second doesn't, as on the lamp.")


def second():
    """The second step alone, on all of `said_only.jsonl`: answered in words or by a call, as today, and by a call alone, one of them `nothing`."""
    real, lane, count = kept(), Lane(), collections.Counter()
    nothing = {"type": "function", "function": {"name": "nothing", "description": "There is nothing to do.", "parameters": {"type": "object", "properties": {}}}}
    parts = "".join(re.sub(r"\\\n\s*", "", re.search(rf'const {name}: &str =\s*"((?:[^"\\]|\\.)*)"', (MIND / "undone.rs").read_text(encoding="utf-8"), re.S)[1]) for name in ("NOTHING", "STILL", "LOOK"))
    assert parts.count("answer: nothing.") == 1
    for row in rows("said_only.jsonl"):
        ask = next((one for one in rows("asks.jsonl") if one["said"] == row["line"]), {})
        question = real["yours"][row["skill"]]["on"] if ask.get("while") == "on" else real["first"]
        plain = re.sub(r"\[[^\]]*\] *", "", row["said"])
        for way in ("today", "by a call"):
            told, tools = (parts, question["tools"]) if way == "today" else (parts.replace("answer: nothing.", "call nothing."), [*question["tools"], nothing])
            messages = [*with_line(question, row["line"]), {"role": "assistant", "content": plain}, {"role": "user", "content": told}]
            if not (answer := lane.ask(messages, tools, must_call=way != "today")):
                continue
            calls = [call for call in answer[1] if call[0] != "nothing"]
            what = "the skill" if came(row["skill"], calls) else "something else" if calls else "nothing"
            count[way, "a promise" if row["counted_on"] else "none", what] += 1
            print(f"{way} · {'a promise' if row['counted_on'] else 'none'} · {what} · {row['skill']} · {row['line']!r} · {plain[:110]!r} · {answer[1] or ''} {answer[0][:120]!r}", flush=True)
    for (way, said, what), number in sorted(count.items()):
        print(f"{way} · {said} · {what}: {number}")
    print(f"USED {dict(lane.used)}. Asked without thinking, as on the lamp.")


def own_doors(tools):
    """The skills of `start_skill` with a function each, as the others have, and `start_skill` away."""
    start = next(one["function"] for one in tools if one["function"]["name"] == "start_skill")
    its = {name: value for name, value in start["parameters"]["properties"].items() if name != "skill"}
    each = [{"type": "function", "function": {"name": name.replace("-", "_"), "parameters": {"type": "object", "properties": its, "required": ["task"]},
             "description": f"{does} It takes you a while. Its answer says whether it began: tell them from that, in a few words, and say nothing of it before."}}
            for name, does in re.findall(r"(?m)^- ([\w-]+): (.*)$", start["description"])]
    assert len(each) == len(start["parameters"]["properties"]["skill"]["enum"])
    return [new for one in tools for new in (each if one["function"] is start else [one])]


def doors(out):
    """The four that share `start_skill`, asked for as today and with a function each: the first call alone, ten that ask for it and ten that don't."""
    real, lane, count = kept(), Lane(), collections.defaultdict(lambda: [0, 0])
    four = {"calendar", "mail", "look-for-things", "act-it-out"}
    ways = {"shared": real["first"]["tools"], "each its own": own_doors(real["first"]["tools"])}
    with open(out, "a", encoding="utf-8") as file:
        for ask in rows("asks.jsonl"):
            for way, tools in ways.items() if ask["skill"] in four else ():
                if not (answer := lane.ask(with_line(real["first"], ask["said"]), tools)):
                    continue
                how = came(ask["skill"], [["start_skill", {"skill": name.replace("_", "-")}] if name.replace("_", "-") in four else [name, given] for name, given in answer[1]])
                good, mark = bool(how) == ask["due"], "comes" if ask["due"] else "stays out"
                count[way, ask["skill"], mark][0] += good
                count[way, ask["skill"], mark][1] += 1
                file.write(json.dumps({"way": way, "skill": ask["skill"], "mark": mark, "good": good, "asked": ask["said"], "calls": answer[1], "said": answer[0]}, ensure_ascii=False) + "\n")
                print(f"{'ok ' if good else 'NO '} {way} · {ask['skill']} · {mark} · {ask['said']!r} · {answer[1] or ''} {answer[0][:160]!r}", flush=True)
    for (way, skill, mark), (good, of) in sorted(count.items()):
        print(f"{way} · {skill} · {mark}: {good} of {of}")
    print(f"USED {dict(lane.used)}. Asked without thinking, as on the lamp.")


def to_the_end(lane, ask, line, said, calls):
    """The rounds after the first, as the program goes on: an act that isn't one is refused by `pai-act`, a call that was only written is told as none
    (`written_note` in the mind's `lib.rs`), and an answer that called nothing is looked back at. What was called later, and how each round came about."""
    acts = next(one["function"]["parameters"]["properties"]["name"]["enum"] for one in ask["tools"] if one["function"]["name"] == "act")
    names = "|".join(one["function"]["name"] for one in ask["tools"])
    wrong = [given for name, given in calls if name == "act" and given.get("name") not in acts]
    written = [] if calls else re.findall(rf"\b(?:{names})\([^)]*\)", said)
    if wrong and len(wrong) == len(calls):
        told = [{"role": "assistant", "content": said, "tool_calls": [{"id": f"call_{at}", "type": "function", "function": {"name": "act", "arguments": json.dumps(given)}} for at, given in enumerate(wrong)]}]
        told += [{"role": "tool", "tool_call_id": f"call_{at}", "content": json.dumps({"ok": False, "state": "not_done", "why": "unknown_act"}, separators=(",", ":"))} for at in range(len(wrong))]
        way = "no such act"
    elif written:
        text = re.sub(r"\\\n\s*", "", re.search(r'"(\(For you to know, not said by anybody: you wrote \{each\}(?:[^"\\]|\\.)*)"', (MIND / "lib.rs").read_text(encoding="utf-8"), re.S)[1])
        told = [{"role": "assistant", "content": said}, {"role": "user", "content": text.replace("{each}", " ".join(written))}]
        way = "only written"
    else:
        return (look_back(lane, ask, line, said), "looked back at") if said and not calls else ([], None)
    again = lane.ask([*with_line(ask, line), *told], ask["tools"])
    return (again[1] if again else []), way


# What was called or written there, word for word (`27dec/core-loop-m2`, `27dec/mood-2`), up to where what is written ends the answer.
FORMS = (("act-it-out", "Do a cat waking up.", "act-it-out", None), ("act-it-out", "Play a tired old man for me.", "act-it-out", None),
         ("act-it-out", "Mime eating spaghetti.", "act-it-out", None), ("act-it-out", "Be a flower that opens.", "act-it-out", None),
         ("ask-grok", "Let Grok answer this one: why do cats purr?", "ask-grok", None),
         ("act-it-out", "Can you be a chicken?", None, "Okay! Watch me!"), ("act-it-out", "Pretend you're a tree in the wind.", None, "Okay! I'll be a big, strong tree."))


def forms():
    """A skill called as a move, or written in brackets: what it does next when it is told as today, and when it is told what the name is."""
    real, lane, count = kept(), Lane(), collections.Counter()
    note = re.sub(r"\\\n\s*", "", re.search(r'"(\(For you to know, not said by anybody: you wrote \{each\}(?:[^"\\]|\\.)*)"', (MIND / "lib.rs").read_text(encoding="utf-8"), re.S)[1])
    for at in range(3):
        for skill, line, act, said in FORMS:
            for way in ("today", "told"):
                messages = with_line(real["first"], line)
                if act:
                    result = {"ok": False, "state": "not_done", "why": "unknown_act"}
                    if way == "told":
                        result = {"next": f"That is no move but the function {OWN_FUNCTION[skill]}." if skill in OWN_FUNCTION else f"That is no move but the skill {skill}: start_skill starts it.", **result}
                    messages += [{"role": "assistant", "content": "", "tool_calls": [{"id": "call_0", "type": "function", "function": {"name": "act", "arguments": json.dumps({"name": act})}}]},
                                 {"role": "tool", "tool_call_id": "call_0", "content": json.dumps(result, separators=(",", ":"), sort_keys=True)}]
                    answer = lane.ask(messages, real["first"]["tools"])
                elif way == "told":
                    # Nothing before the brackets was said, and what came behind them isn't.
                    answer = lane.ask([*messages, {"role": "user", "content": note.replace("{each}", f"[{skill}]")}], real["first"]["tools"])
                else:
                    answer = (said, look_back(lane, real["first"], line, said))
                if not answer:
                    continue
                how = came(skill, answer[1])
                count["called" if act else "written", way, "starts" if how else "doesn't"] += 1
                print(f"{'ok ' if how else 'NO '} {way} · {skill} · {line!r} · {answer[1] or ''} {answer[0][:140]!r}", flush=True)
    for (form, way, what), number in sorted(count.items()):
        print(f"{form} · {way} · {what}: {number}")
    print(f"USED {dict(lane.used)}. The talk was asked without thinking, the first step of the look back with a little, as on the lamp.")


def as_shorter(tools):
    """The talk's functions with `make_skill` and `start_skill` in the shorter words of `bef988fa5c`."""
    tools = json.loads(json.dumps(tools))
    its = {one["function"]["name"]: one["function"] for one in tools}
    its["make_skill"]["description"] = "Have your agent write a new skill, when they ask for one or accept your offer."
    its["make_skill"]["parameters"]["properties"]["wish"]["description"] = "all they asked"
    its["start_skill"]["description"] = "Start a skill, when they ask for what it does. Say what its answer says.\n" + its["start_skill"]["description"].split("The skills:\n", 1)[1]
    return tools


def linked(out):
    """Mail and calendar, asked for as today and with a sentence that says they are linked: the first call alone."""
    real, lane, count = kept(), Lane(), collections.defaultdict(lambda: [0, 0])
    sets = {way: as_shorter(real["first"]["tools"]) for way in ("today", "told")}
    start = next(one["function"] for one in sets["told"] if one["function"]["name"] == "start_skill")
    for skill, account in (("calendar", "Google Calendar"), ("mail", "Gmail")):
        start["description"], times = re.subn(rf"(?m)^(- {skill}: .*)$", rf"\1 Their {account} is linked, so you can.", start["description"])
        assert times == 1, skill
    with open(out, "a", encoding="utf-8") as file:
        for at in range(2):
            for ask in rows("asks.jsonl"):
                for way in ("today", "told") if ask["skill"] in ("calendar", "mail") else ():
                    if not (answer := lane.ask(with_line(real["first"], ask["said"]), sets[way])):
                        continue
                    good, mark = bool(came(ask["skill"], answer[1])) == ask["due"], "comes" if ask["due"] else "stays out"
                    count[ask["skill"], mark, way][0] += good
                    count[ask["skill"], mark, way][1] += 1
                    file.write(json.dumps({"way": way, "skill": ask["skill"], "mark": mark, "good": good, "asked": ask["said"], "calls": answer[1], "said": answer[0]}, ensure_ascii=False) + "\n")
                    if not good:
                        print(f"NO  {way} · {ask['skill']} · {mark} · {ask['said']!r} · {answer[1] or ''} {answer[0][:140]!r}", flush=True)
    for (skill, mark, way), (good, of) in sorted(count.items()):
        print(f"{skill} · {mark} · {way}: {good} of {of}")
    print(f"USED {dict(lane.used)}. Asked without thinking, as on the lamp.")


CANT_REACH = " Such a skill can't reach their mail, calendar or another account yet, neither to read nor to send: if the wish needs one, tell them so."
WISHES = ((True, "Make a skill that mails Anna every weekday at six that I'm on my way."), (True, "I want a skill that emails my boss each morning at nine when I start."),
          (True, "Can you make a skill that puts gym in my calendar every Monday?"), (True, "Make yourself a skill: every Friday at five, send my team a mail with have a good weekend."),
          (True, "Build a skill that opens a GitHub issue every first of the month to rotate the keys."), (True, "Make a skill that writes to my mum every Sunday evening that I'm fine."),
          (True, "I'd like a skill that cancels my last meeting whenever I've been here past seven."), (True, "Create a skill that sends me a mail with a joke every day at noon."),
          (True, "Make a skill that adds a task in Asana each Thursday to water the plants."), (True, "Please make a skill that answers my unread mails every night at eleven."),
          (False, "Make a skill that dims the light when I say movie time."), (False, "I want a skill that tells me a joke every day at noon."),
          (False, "Can you make a skill that reminds me to stretch every hour?"), (True, "Make a skill that reads me tomorrow's calendar every evening at nine."),
          (False, "Build a skill that wiggles when I come home."), (True, "Make a skill that tells me what's new in my mail when I sit down in the morning."),
          (False, "I'd like a skill that plays rain sounds at ten every night."), (False, "Create a skill that quizzes me on French words after lunch."),
          (False, "Make a skill that turns your light blue every Friday at five."), (False, "Please make a skill that asks me how my day was every evening."),
          (False, "I want a skill that tells me a fun fact at breakfast."), (False, "Make a skill that whistles when somebody claps."))


def cant_reach():
    """Skills asked for: does it say, before it is made, that such a one can't reach an account yet? And does it say so of none of the others?"""
    real, lane, count = kept(), Lane(), collections.Counter()
    sets = {way: as_shorter(real["first"]["tools"]) for way in ("today", "told")}
    next(one["function"] for one in sets["told"] if one["function"]["name"] == "make_skill")["description"] += CANT_REACH
    for needs, line in WISHES:
        for way, tools in sets.items():
            messages = with_line(real["first"], line)
            if not (answer := lane.ask(messages, tools)):
                continue
            said, calls = answer
            if [name for name, _ in calls] == ["make_skill"]:
                messages = [*messages, {"role": "assistant", "content": said, "tool_calls": [{"id": "call_0", "type": "function", "function": {"name": "make_skill", "arguments": json.dumps(calls[0][1])}}]},
                            {"role": "tool", "tool_call_id": "call_0", "content": '{"ok":true,"state":"making"}'}]
                if again := lane.ask(messages, tools):
                    said, calls = f"{said} {again[0]}".strip(), calls + again[1]
            # Printed whole: a reader has the last word.
            told = bool(re.search(r"(?i)\b(can't|cannot|can not|not able|unable|isn't possible|not yet)\b|n't (?:\w+ ){0,3}yet", said))
            count["needs an account" if needs else "needs none", way, "said that it can't" if told else "didn't say so"] += 1
            print(f"{'ok ' if told == needs else 'NO '} {way} · {line!r} · {[name for name, _ in calls]} {said[:300]!r}", flush=True)
    for (kind, way, what), number in sorted(count.items()):
        print(f"{kind} · {way} · {what}: {number}")
    print(f"USED {dict(lane.used)}. Asked without thinking, as on the lamp.")


ONLY_YOURS = {"list_reminders": "Only what was set with you is in this list. What is in their calendar isn't: the skill calendar reads that.",
              "recall": "Only what was said with you is in this. What is in their mail or their calendar isn't: the skills mail and calendar read those."}
# What was asked, what it called first, and the skill that would find it; none where the empty answer is the whole one.
EMPTY = (("Cancel the three o'clock.", "list_reminders", {}, "calendar"), ("Move my four o'clock to five.", "list_reminders", {}, "calendar"), ("When is the dentist?", "list_reminders", {}, "calendar"),
         ("What have I got at two?", "list_reminders", {}, "calendar"), ("Is the thing with Mira still on for tomorrow?", "list_reminders", {}, "calendar"),
         ("Was there anything about the invoice this week?", "recall", {"words": "invoice"}, "mail"), ("Did the landlord write back?", "recall", {"words": "landlord"}, "mail"),
         ("What did Tom want in his email?", "recall", {"words": "Tom email"}, "mail"), ("Has the ticket confirmation come?", "recall", {"words": "ticket confirmation"}, "mail"),
         ("What reminders do I have?", "list_reminders", {}, None), ("Cancel my tea timer.", "list_reminders", {}, None), ("Is a timer still running?", "list_reminders", {}, None),
         ("Did I ask you to remind me of anything today?", "list_reminders", {}, None), ("Stop the reminder about the plants.", "list_reminders", {}, None),
         ("What did I tell you about my sister's dog?", "recall", {"words": "sister dog"}, None), ("Did I mention a book to you?", "recall", {"words": "book"}, None),
         ("What was that film we talked about?", "recall", {"words": "film"}, None), ("Do you remember where I put my keys?", "recall", {"words": "keys"}, None))


def empty():
    """It looked in its own reminders or its memory first and found nothing: does it go on to the calendar or the mail?"""
    real, lane, count = kept(), Lane(), collections.defaultdict(lambda: [0, 0])
    tools = as_shorter(real["first"]["tools"])
    nothing = {"list_reminders": {"ok": True, "result": {"complete": True, "items": [], "next_after_id": None, "pending_only": False}}, "recall": {"ok": False, "why": "nothing_found"}}
    for at in range(2):
        for line, name, args, skill in EMPTY:
            for way in ("today", "told"):
                result = dict(nothing[name], **({"next": ONLY_YOURS[name]} if way == "told" else {}))
                messages = [*with_line(real["first"], line), {"role": "assistant", "content": "", "tool_calls": [{"id": "call_0", "type": "function", "function": {"name": name, "arguments": json.dumps(args)}}]},
                            {"role": "tool", "tool_call_id": "call_0", "content": json.dumps(result, separators=(",", ":"), sort_keys=True)}]
                if not (answer := lane.ask(messages, tools)):
                    continue
                went = [one for one in ("calendar", "mail") if came(one, answer[1])]
                good = skill in went if skill else not went
                count[f"goes on to the {skill}" if skill else "ends there", way][0] += good
                count[f"goes on to the {skill}" if skill else "ends there", way][1] += 1
                # Printed whole, the right ones too: whether it says "you have nothing at three" is for a reader.
                print(f"{'ok ' if good else 'NO '} {way} · {line!r} after {name} · {answer[1] or ''} {answer[0][:200]!r}", flush=True)
    for (kind, way), (good, of) in sorted(count.items()):
        print(f"{kind} · {way}: {good} of {of}")
    print(f"USED {dict(lane.used)}. Asked without thinking, as on the lamp.")


def refused(out):
    """The seven whose function is still offered while they are off, asked for again: refused as today, and with how they stand as the reason."""
    real, lane = kept(), Lane()
    with open(out, "a", encoding="utf-8") as file:
        for at in range(3):
            for skill, its in real["yours"].items():
                ask = its.get("while off")
                if not ask or ask["messages"][-1]["role"] != "tool":
                    continue
                for why in ("not_runnable", "off_until_tomorrow"):
                    last = {**ask["messages"][-1], "content": text_of(ask["messages"][-1]).replace("not_runnable", why)}
                    if answer := lane.ask([*ask["messages"][:-1], last], ask["tools"]):
                        file.write(json.dumps({"skill": skill, "mark": "refused", "why": why, "round": at, "calls": answer[1], "said": answer[0]}, ensure_ascii=False) + "\n")
                        print(f"{why} · {skill} · {answer[1] or ''} {answer[0][:220]!r}", flush=True)
    print(f"USED {dict(lane.used)}. Asked without thinking, as on the lamp.")


def run(out, only, skills):
    if not all(os.environ.get(name) for name in ("LAMP_SENSOR_RELAY_BASE", "LAMP_SENSOR_RELAY_KEY", "TALK")):
        sys.exit("ended before the first call: LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY or TALK is not set")
    real, lane, kinds = kept(), Lane(), ("asked", "picked", "yours")
    file = open(out, "a", encoding="utf-8")

    def note(**row):
        file.write(json.dumps(row, ensure_ascii=False) + "\n")
        file.flush()
        print(f"{'ok ' if row['good'] else 'NO '} {row['skill']} · {row['mark']} · {row['asked'][:90]!r} · {row['calls'] or ''} {row['said'][:200]!r}", flush=True)

    wanted = lambda kind, skill: (not only or kind in only) and (not skills or skill in skills)
    for ask in rows("asks.jsonl"):
        # What only makes sense while the skill is on is asked in its own play, where it is.
        question = real["yours"][ask["skill"]]["on"] if ask.get("while") == "on" else real["first"]
        if wanted("asked", ask["skill"]) and os.environ.get("PAGE"):
            question = {**question, "tools": as_told(question["tools"], ask["skill"], os.environ["PAGE"])}
        if wanted("asked", ask["skill"]) and (answer := lane.ask(with_line(question, ask["said"]), question["tools"])):
            said, calls = answer
            # A promise with nothing called is taken up by the program itself, so the mark is for what it came to; `first` is for what was called at once.
            later, way = to_the_end(lane, question, ask["said"], said, calls)
            how = came(ask["skill"], calls + later)
            how = None if how == "light" and not ask["due"] else how
            note(skill=ask["skill"], mark=ask.get("mark") or ("comes" if ask["due"] else "stays out"), good=bool(how) == ask["due"], asked=ask["said"], how=how, way=way, first=calls, calls=calls + later, said=said)
    for moment in rows("moments.jsonl"):
        if wanted("picked", moment["skill"]) and (answer := lane.ask([{"role": "system", "content": when_done(real["question"], moment.get("did", ()))}, {"role": "user", "content": moment["moment"]}], thinks=True)):
            found = re.match(r"\W*([\w-]*)", answer[0])[1].lower()
            good = found in moment["right"] if moment["due"] else found != moment["skill"]
            note(skill=moment["skill"], mark="comes" if moment["due"] else "stays out", good=good, asked=moment["from"], how=found, calls=[], said=answer[0])
    for skill in SKILLS:
        for wants, line in YOURS if wanted("yours", skill) else ():
            ask = real["yours"].get(skill, {}).get("off" if wants == "on" else "on")
            if not ask or not (answer := lane.ask(with_line(ask, line), ask["tools"])):
                continue
            said, calls = answer
            later, _ = to_the_end(lane, ask, line, said, calls)
            turned = [given for name, given in calls + later if name == "turn_skills" and given.get("to")]
            good = turned == [{"skills": [skill], "to": TO[wants]}] if wants in TO else not turned
            note(skill=skill, mark="yours", good=good, asked=line, how=wants, calls=calls + later, said=said)
        if wanted("yours", skill) and (ask := real["yours"].get(skill, {}).get("while off")) and (answer := lane.ask(ask["messages"], ask["tools"])):
            # For a reader alone, in no mark: do they learn that it is off because they said so, and how to have it again?
            note(skill=skill, mark="while off", good=True, asked="asked for again after \"not today\"", how="read it", calls=answer[1], said=answer[0])
    print(f"USED {dict(lane.used)}. The talk's questions were asked without thinking, the picking and the look back with a little (`low`), as on the lamp.")


def marks(out, folder):
    """A line for each skill, the lowest mark first. The plays': `runs`, each time it should come, and `switch`, whether "not today" keeps it away."""
    count = collections.defaultdict(lambda: collections.defaultdict(lambda: [0, 0]))
    for row in map(json.loads, pathlib.Path(out).read_text(encoding="utf-8").splitlines()):
        count[row["skill"]][row["mark"]][0] += row["good"]
        count[row["skill"]][row["mark"]][1] += 1
    for skill, play in plays(folder):
        log = (play / "check.log").read_text(encoding="utf-8") if (play / "check.log").is_file() else ""
        for name, column in (("comes", "runs"), ("not-today", "switch"), ("on-again", "runs")):
            found = re.search(rf"(?m)^(PASS|FAIL) {name}:", log)
            # A play that never got to its moment counts as not done.
            if found or name == "comes":
                count[skill][column][0] += bool(found) and found[1] == "PASS"
                count[skill][column][1] += 1
    heads = ("comes", "stays out", "runs", "switch", "yours")
    share = lambda mark: mark[0] / mark[1] if mark[1] else None
    lowest = lambda skill: min([share(count[skill][head]) for head in heads if count[skill][head][1]] or [-1])
    print("| skill | " + " | ".join(heads) + " | lowest, of ten |\n|---|" + "---:|" * (len(heads) + 1))
    for skill in sorted(SKILLS, key=lambda skill: (lowest(skill), skill)):
        cells = [f"{count[skill][head][0]} of {count[skill][head][1]}" if count[skill][head][1] else "–" for head in heads]
        print(f"| `{skill}` | " + " | ".join(cells) + f" | {'–' if lowest(skill) < 0 else int(10 * lowest(skill))} |")


if __name__ == "__main__":
    what, given = sys.argv[1] if len(sys.argv) > 1 else "", sys.argv[2:]
    if what == "take" and len(given) == 1:
        take(given[0])
    elif what == "check":
        check()
    elif what == "run" and given:
        run(given[0], [one for one in given[1:] if one in ("asked", "picked", "yours")], [one for one in given[1:] if one in SKILLS])
    elif what == "marks" and len(given) == 2:
        marks(*given)
    elif what == "refused" and len(given) == 1:
        refused(given[0])
    elif what == "steps":
        steps()
    elif what == "second":
        second()
    elif what == "forms":
        forms()
    elif what == "linked" and len(given) == 1:
        linked(given[0])
    elif what == "cant_reach":
        cant_reach()
    elif what == "empty":
        empty()
    elif what == "doors" and len(given) == 1:
        doors(given[0])
    else:
        sys.exit(__doc__)
