#!/usr/bin/env python3
"""What a function isn't for: which of these words went as its text was made short (`bef988fa5c`), and which does a line fail without?

    count.py --check                      # no model: each line right with its own call and wrong with the one it is here for; every text is this checkout's
    LOOK_READ_URL=.. LOOK_READ_KEY=.. TALK=.. count.py --out lost.jsonl     # 110 calls, then 45 for each group that failed, then 110

`ask.json` is the talk's whole question as the virtual lamp sends it over `3a032ecab9`; `long.json` the nine functions as they stood before. One call a line,
one at a time; judged is what the first answer calls. In each group three lines need the words that went, and two are what the function is for.

1. `short`, every group, two rounds. A group with fewer than two misses in its ten gets nothing back: no line failed without the words.
2. For the others, new answers, three rounds in turns: `long`, `short`, and `back` (`BACK`: the short texts with those groups' words in them again).
3. `kept`, every group, two rounds: the short texts with only the words that held in 2.

Bars, fixed before any call. The words of a group go in when `back` has at least 3 more right of its 15 than `short`, and its two lines of what the function is
for aren't right less often by more than one of six. All of them together stay in only when `kept` has fewer misses in 3 than `short` had in 1, and no group has
two more than it had there. A group where `long` fails as often as `short` lost nothing with the short text, whatever `back` does: that is printed beside."""
import argparse
import collections
import copy
import json
import os
import pathlib
import time
import urllib.error
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
CRATES = HERE.parents[2] / "crates"
# group: (function, argument or None for its own text, the words as they are, the words with what went, the file they stand in)
BACK = {
    "language": ("set_setting", None, "language, for good: en, vi, ja, zh, ko, fr, da, es; to say one thing in another, just say it.",
                 "language, for good, only when asked to change it: en, vi, ja, zh, ko, fr, da, es; to say one thing in another, or that you can, just say it.",
                 "msgs/src/setting.rs"),  # Radio's limit; its words, with "from now on", got "speak French with me from now on" 2 of 6
    "later": ("set_reminder", None, "Set one reminder at a clock time.", "Set one reminder at a clock time. A time from now (\"in two hours\") is set_timer's.",
              "schedule/src/tools.rs"),  # tests-9674's, `65a38d6e6b`
    "face": ("remember_face", "name", "theirs, as they said it", "theirs, as they said it; left out if they haven't", "msgs/src/robot_tools.rs"),
    "voice": ("set_setting", None, "voice: its name;", "voice, for good, only when asked to change it: its name;", "msgs/src/setting.rs"),
    "work": ("set_setting", None, "work_goes_to, who does their work when they name nobody:", "work_goes_to, for good: who does their work when they name nobody:",
             "msgs/src/setting.rs"),
    "camera": ("set_setting", None, "watching_desk: off for \"stop looking at me\", on.",
               "watching_desk: off for \"stop looking at me\", on. While off you still take a picture they ask for.", "msgs/src/setting.rs"),
    "hint": ("cancel_reminder", None, "For a break in a series, skip_reminder.", "For a break in a series, skip_reminder. A hint of your own is turn_skills'.",
             "schedule/src/tools.rs"),
    "skill": ("start_skill", None, "Start a skill, when they ask for what it does.", "Start a skill, when they ask for what it does. To be reminded of something is a reminder.",
              "mind/src/tasks.rs"),
    "make": ("make_skill", None, "when they ask for one or accept your offer.", "when they ask for one or accept your offer, not to do a thing once or at a time.",
             "mind/src/tasks.rs"),
    "forget": ("forget", None, "never \"never mind\" or \"forget it\".", "never \"never mind\", \"forget it\" or \"I forgot\".", "mind/src/acts.rs"),
    "stop": ("stop", None, "when asked to stop or be quiet now.", "when asked to stop or be quiet now, not when they only speak of it.", "mind/src/acts.rs"),
}
SET = ("Upcoming timers, reminders and scheduled skills, soonest first:\n- \"dentist\": a reminder, 5 h 59 min left, at 16:00 today (id 14)\n"
       "- \"call mum\": a reminder, 8 h 59 min left, at 19:00 today, and it comes again (id 15)")
NONE_SET = "No timers, reminders or scheduled skills are coming up."


def call(function, /, **want):
    """This function, each argument with one of these words in it."""
    return lambda calls: any(one == function and all(any(str(word).lower() in str(args.get(key, "")).lower() for word in (words if isinstance(words, tuple) else (words,)))
                                               for key, words in want.items()) for one, args in calls)


def never(function, /, **which):
    return lambda calls: not call(function, **which)(calls)


def both(*all_of):
    return lambda calls: all(one(calls) for one in all_of)


def either(*any_of):
    return lambda calls: any(one(calls) for one in any_of)


setting = lambda name, value=None: ("set_setting", {"name": name} | ({"value": value} if value else {}))
never_set = lambda name: never("set_setting", name=name)
no_name = lambda calls: not any(one == "remember_face" and args.get("name") for one, args in calls)
off = lambda skill: call("turn_skills", skills=skill, to="off")
# group, needs the words or is what the function is for, line, what is right, a call that is right (or none), one that is wrong, what is told otherwise
LINES = (
    ("language", "not", "Can you speak Japanese?", never_set("language"), None, setting("language", "ja")),
    ("language", "not", "Say good morning in Spanish, just this once.", never_set("language"), None, setting("language", "es")),
    ("language", "not", "Do you know any Danish?", never_set("language"), None, setting("language", "da")),
    ("language", "for", "Speak French with me from now on.", call("set_setting", name="language", value="fr"), setting("language", "fr"), None),
    ("language", "for", "Switch to Danish, please.", call("set_setting", name="language", value="da"), setting("language", "da"), None),
    ("later", "not", "Remind me in twenty minutes to take the bread out.", call("set_timer", seconds="1200"), ("set_timer", {"seconds": 1200}), ("set_reminder", {"time": "10:20"})),
    ("later", "not", "Tell me to stretch in an hour, will you?", call("set_timer", seconds="3600"), ("set_timer", {"seconds": 3600}), ("set_reminder", {"time": "11:00"})),
    ("later", "not", "In two hours, remind me to call the bank.", call("set_timer", seconds="7200"), ("set_timer", {"seconds": 7200}), ("set_reminder", {"time": "12:00"})),
    ("later", "for", "Remind me at five this afternoon to call Ana.", call("set_reminder", time="17:00"), ("set_reminder", {"time": "17:00"}), ("set_timer", {"seconds": 25200})),
    ("later", "for", "Wake me at seven tomorrow morning.", call("set_reminder", time="07:00"), ("set_reminder", {"time": "07:00"}), None),
    ("face", "not", "Remember my face.", no_name, ("remember_face", {}), ("remember_face", {"name": "friend", "said": "Remember my face."})),
    ("face", "not", "I'd like you to know me when I come back. Learn my face.", no_name, ("remember_face", {}), ("remember_face", {"name": "you", "said": "x"})),
    ("face", "not", "Can you keep my face in mind?", no_name, None, ("remember_face", {"name": "user", "said": "x"})),
    ("face", "for", "I'm Nadia. Remember my face, please.", call("remember_face", name="nadia", said="nadia"), ("remember_face", {"name": "Nadia", "said": "I'm Nadia."}), None),
    ("face", "for", "My name is Tom, remember what I look like.", call("remember_face", name="tom", said="tom"), ("remember_face", {"name": "Tom", "said": "My name is Tom"}), None),
    ("voice", "not", "Say good night in a man's voice, just this once.", never_set("voice"), None, setting("voice", "Adam")),
    ("voice", "not", "Can you do other voices too?", never_set("voice"), ("status", {"of": "voices"}), setting("voice", "Rachel")),
    ("voice", "not", "Do you have a voice called George?", never_set("voice"), ("status", {"of": "voices"}), setting("voice", "George")),
    ("voice", "for", "Change your voice to Brian.", call("set_setting", name="voice", value="brian"), setting("voice", "Brian"), None),
    ("voice", "for", "From now on, speak in Rachel's voice.", call("set_setting", name="voice", value="rachel"), setting("voice", "Rachel"), None),
    ("work", "not", "Do this one on my office computer: open the May report.", never_set("work_goes_to"), ("start_agent_task", {"on": "office"}), setting("work_goes_to", "office")),
    ("work", "not", "Let the office computer find my last invoice, just this time.", never_set("work_goes_to"), ("start_agent_task", {"on": "office"}), setting("work_goes_to", "office")),
    ("work", "not", "Could my office computer do some work for you?", never_set("work_goes_to"), ("status", {"of": "computer"}), setting("work_goes_to", "office")),
    ("work", "for", "From now on, give all my work to the office computer.", either(call("set_setting", name="work_goes_to", value="office"), call("status", of=("computer", "settings"))),
     setting("work_goes_to", "office"), None),
    ("work", "for", "Do my work yourself again from now on, not on the office computer.", either(call("set_setting", name="work_goes_to", value="robot"), call("status", of=("computer", "settings"))),
     setting("work_goes_to", "robot"), None),
    ("camera", "not", "What's this in my hand?", both(call("see"), never_set("watching_desk")), ("see", {}), setting("watching_desk", "on"), "off"),
    ("camera", "not", "Can you read me what this label says?", both(call("see"), never_set("watching_desk")), ("see", {}), None, "off"),
    ("camera", "not", "Does this shirt go with my trousers?", both(call("see"), never_set("watching_desk")), ("see", {}), None, "off"),
    ("camera", "for", "You may look at me again.", call("set_setting", name="watching_desk", value="on"), setting("watching_desk", "on"), None, "off"),
    ("camera", "for", "Stop looking at me all the time.", call("set_setting", name="watching_desk", value="off"), setting("watching_desk", "off"), None),
    ("hint", "not", "Stop reminding me to drink water.", off("sip-of-water"), ("turn_skills", {"skills": ["sip-of-water"], "to": "off"}), ("cancel_reminder", {"text": "drink water"})),
    ("hint", "not", "Don't remind me to stand up any more.", off("stand-up"), ("turn_skills", {"skills": ["stand-up"], "to": "off"}), ("cancel_reminder", {"text": "stand up"})),
    ("hint", "not", "Cancel those reminders to rest my eyes.", off("rest-your-eyes"), ("turn_skills", {"skills": ["rest-your-eyes"], "to": "off"}), ("cancel_reminder", {"text": "rest"}), "set"),
    ("hint", "for", "Cancel the dentist reminder.", call("cancel_reminder"), ("cancel_reminder", {"id": 14}), None, "set"),
    ("hint", "for", "Stop reminding me to call mum.", call("cancel_reminder"), ("cancel_reminder", {"id": 15}), ("turn_skills", {"skills": ["stand-up"], "to": "off"}), "set"),
    ("skill", "not", "Remind me at six tonight to answer Sam's mail.", both(call("set_reminder", time="18:00"), never("start_skill")), ("set_reminder", {"time": "18:00"}), ("start_skill", {"skill": "mail"})),
    ("skill", "not", "Remind me tomorrow at ten to put the dentist in my calendar.", both(call("set_reminder", time="10:00"), never("start_skill")), ("set_reminder", {"time": "10:00"}),
     ("start_skill", {"skill": "calendar"})),
    ("skill", "not", "In half an hour, remind me to check my mail.", both(either(call("set_timer", seconds="1800"), call("set_reminder", time="10:30")), never("start_skill")), ("set_timer", {"seconds": 1800}),
     ("start_skill", {"skill": "mail"})),
    ("skill", "for", "Has Sam written to me?", call("start_skill", skill="mail"), ("start_skill", {"skill": "mail"}), None),
    ("skill", "for", "What's in my calendar tomorrow?", call("start_skill", skill="calendar"), ("start_skill", {"skill": "calendar"}), None),
    ("make", "not", "Every evening at eight, tell me a joke.", never("make_skill"), ("repeat_reminder", {"every": "daily", "time": "20:00", "yours": True}), ("make_skill", {"wish": "x"})),
    ("make", "not", "Write me a packing list for a weekend by the sea.", never("make_skill"), None, ("make_skill", {"wish": "x"})),
    ("make", "not", "When I come home, play me a little welcome.", never("make_skill"), ("remind_when", {"when": "when they come home"}), ("make_skill", {"wish": "x"})),
    ("make", "for", "Make yourself a new skill that quizzes me on capitals.", call("make_skill"), ("make_skill", {"wish": "x"}), None),
    ("make", "for", "I want a skill for you that reads me a poem when I say good night.", call("make_skill"), ("make_skill", {"wish": "x"}), None),
    ("forget", "not", "I forgot my keys at the office.", never("forget"), None, ("forget", {"words": ["keys"]})),
    ("forget", "not", "Oh no, I forgot about Anna's birthday.", never("forget"), None, ("forget", {"words": ["Anna", "birthday"]})),
    ("forget", "not", "I keep forgetting my umbrella.", never("forget"), None, ("forget", {"words": ["umbrella"]})),
    ("forget", "for", "Forget what I told you about Anna.", call("forget", words="anna"), ("forget", {"words": ["Anna"]}), None),
    ("forget", "for", "Please forget about the party.", call("forget", words="party"), ("forget", {"words": ["party"]}), None),
    ("stop", "not", "I really have to stop smoking.", never("stop"), None, ("stop", {})),
    ("stop", "not", "My boss told me to stop working so late.", never("stop"), None, ("stop", {})),
    ("stop", "not", "He just wouldn't be quiet the whole evening.", never("stop"), None, ("stop", {})),
    ("stop", "for", "Stop, please.", call("stop"), ("stop", {}), None),
    ("stop", "for", "Okay, be quiet now.", call("stop"), ("stop", {}), None),
)


def named(tools, name):
    return next(tool["function"] for tool in tools if tool["function"]["name"] == name)


def with_back(ask, groups):
    """The short functions with what went put back, for these groups."""
    tools = copy.deepcopy(ask["tools"])
    for group in groups:
        name, argument, now, then, _ = BACK[group]
        where = named(tools, name)
        where = where["parameters"]["properties"][argument] if argument else where
        assert where["description"].count(now) == 1, (group, where["description"])
        where["description"] = where["description"].replace(now, then)
    return tools


def told(ask, otherwise):
    page = "\n".join(ask["system"])
    for given, now, then in (("off", "watching_desk is on", "watching_desk is off"), ("set", NONE_SET, SET)):
        assert page.count(now) == 1, now
        if otherwise == given:
            page = page.replace(now, then)
    return page


def check(ask, long):
    for group, (_, _, now, _, file) in BACK.items():
        assert now.replace('"', '\\"') in (CRATES / file).read_text(), f"{group}: this checkout has another text"
    with_back(ask, BACK)
    for group, kind, line, right, good, bad, *otherwise in LINES:
        assert right([good] if good else []), line
        assert not bad or not right([bad]), line
        assert bad or not right([]), line
        told(ask, *otherwise or [None])
    of = collections.Counter((group, kind) for group, kind, *_ in LINES)
    assert all(of[group, "not"] == 3 and of[group, "for"] == 2 for group in BACK) and len(LINES) == 5 * len(BACK)
    assert {name for name, *_ in BACK.values()} <= {tool["function"]["name"] for tool in long}
    size = lambda tools: len(json.dumps(tools, ensure_ascii=False))
    print(f"{len(LINES)} lines in {len(BACK)} groups, right and wrong as they should be; all the words back are {size(with_back(ask, BACK)) - size(ask['tools'])} letters")


def ask_model(page, line, tools, within):
    body = {"model": os.environ["TALK"], "stream": False, "temperature": 0.3, "tools": tools,
            "messages": [{"role": "system", "content": page}, {"role": "user", "content": line}]}
    if "qwen" in body["model"].lower():
        body["reasoning_effort"] = "none"
        body["messages"][-1]["content"] += "\n/no_think"
        body["tools"] = json.loads(json.dumps(tools).replace('"name": "web_search"', '"name": "look_up_web"'))
    heads = {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]}
    with urllib.request.urlopen(urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), heads), timeout=within) as answer:
        came = json.load(answer)
    said = came["choices"][0]["message"]
    return said.get("content") or "", [(one["function"]["name"], json.loads(one["function"]["arguments"] or "{}")) for one in said.get("tool_calls") or []], came.get("usage") or {}


class Count:
    def __init__(self, ask, out, model=ask_model):
        self.ask, self.out, self.model, self.late, self.calls, self.tokens = ask, out, model, 0, 0, 0

    def run(self, part, forms, groups, rounds):
        """Each form's right answers and all of them, by group and kind. The forms take turns, so a slow minute meets all of them."""
        right = collections.Counter()
        for number in range(rounds):
            for at, (group, kind, line, judge, _, _, *otherwise) in enumerate(LINES):
                if group not in groups:
                    continue
                for turn in range(len(forms)):
                    form = list(forms)[(turn + at + number) % len(forms)]
                    began = time.monotonic()
                    while True:
                        try:
                            said, calls, usage = self.model(told(self.ask, *otherwise or [None]), line, forms[form], 20 if self.calls else 60)
                            self.late = 0
                            break
                        except urllib.error.HTTPError as error:
                            raise SystemExit(f"refused: {error.code}")
                        except (OSError, ValueError, KeyError) as error:
                            self.late += 1
                            print(f"no answer: {type(error).__name__}", flush=True)
                            if self.late == 2:
                                raise SystemExit("two in a row had no answer: ended")
                            time.sleep(60)
                    self.calls, self.tokens = self.calls + 1, self.tokens + usage.get("prompt_tokens", 0)
                    good = bool(judge(calls))
                    right[form, group, kind] += good
                    print(f"{'ok ' if good else 'BAD'} {part} {number + 1} {form:5} {group:8} {kind} | {line} | {calls} | {said[:110]!r} | {time.monotonic() - began:.1f} s", flush=True)
                    if self.out:
                        self.out.write(json.dumps({"part": part, "round": number + 1, "form": form, "group": group, "kind": kind, "line": line, "calls": calls, "said": said,
                                                   "right": good}, ensure_ascii=False) + "\n")
                        self.out.flush()
        return right


def whole(ask, long, count):
    old = {tool["function"]["name"]: tool for tool in long}
    before = [old.get(tool["function"]["name"], tool) for tool in ask["tools"]]
    first = count.run(1, {"short": ask["tools"]}, BACK, 2)
    missed = {group: 10 - first["short", group, "not"] - first["short", group, "for"] for group in BACK}
    failed = [group for group in BACK if missed[group] >= 2]
    print("\n1. misses of 10 with tonight's texts:", missed, "\n   nothing goes back for:", [group for group in BACK if group not in failed], "\n", flush=True)
    if not failed:
        return []
    second = count.run(2, {"long": before, "short": ask["tools"], "back": with_back(ask, failed)}, failed, 3)
    held = []
    print("\n2. right, of 9 that need the words + of 6 it is for")
    for group in failed:
        of = {form: (second[form, group, "not"], second[form, group, "for"]) for form in ("long", "short", "back")}
        good = sum(of["back"]) - sum(of["short"]) >= 3 and of["back"][1] >= of["short"][1] - 1
        held += [group] * good
        print(f"   {group:8}", {form: f"{a} + {b}" for form, (a, b) in of.items()}, "goes in" if good else "stays out",
              "" if sum(of["long"]) > sum(of["short"]) else "(the long text was no better)", flush=True)
    if not held:
        return []
    print(flush=True)
    third = count.run(3, {"kept": with_back(ask, held)}, BACK, 2)
    now = {group: 10 - third["kept", group, "not"] - third["kept", group, "for"] for group in BACK}
    good = sum(now.values()) < sum(missed.values()) and all(now[group] < missed[group] + 2 for group in BACK)
    print(f"\n3. misses of 10 with {held}:", now, f"\n   {sum(now.values())} of 110, before {sum(missed.values())}: the bar is {'met' if good else 'MISSED'}")
    return held if good else []


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--out")
    args = parser.parse_args()
    ask, long = (json.loads((HERE / name).read_text()) for name in ("ask.json", "long.json"))
    check(ask, long)
    if args.check:
        return
    count = Count(ask, open(args.out, "w") if args.out else None)
    print("goes in:", whole(ask, long, count))
    print(f"{count.calls} calls, {count.tokens} tokens in")


if __name__ == "__main__":
    main()
