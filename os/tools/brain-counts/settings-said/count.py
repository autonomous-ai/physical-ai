#!/usr/bin/env python3
"""A setting changed by voice, as somebody says it in passing: how does the lamp stand afterwards? Judged by its state, never by what it says.

    count.py --check                        # no model: each line with the calls that are right for it, and with one too many
    count.py [--only night|change|leave|wish] [--rounds 2] [--here | --desk] --out said.jsonl

LOOK_READ_URL, LOOK_READ_KEY and TALK, as in `no_start`. One call at a time, some two or three for each line.

`ask.json` is the talk's whole question as the virtual lamp of the tenth join (`8a7ccfe8fc`) sends it, its 45 functions too, with `guard-mode` and the
skills that suggest something put on. For each line it is told how the lamp stands (`START`, and what the line changes of it), in the program's own words.
Each call changes that state as its program does (`does`), and answers what that program answers. An answer goes on as in `pai-mind`: a call that is only
written is told back, what a function brought is told, and once its words are out it is asked whether they count on it and shown what it has done.

- `night`   the five of `j1-settings` that went wrong on 28 December, 05:54 to 06:00, as they were said. Only the fourth went wrong in the talk
            (Pipeline, #13038): the others were another lamp's line, two cuts and a word read wrong. They are here as rows that have to hold
- `change`  twenty in which one thing is to change
- `leave`   twenty with something that must not: said along with a change, or all of it

`--desk` asks only what could be meant for its looking (`watching_desk`) or for the watch while they are out (`keep_watch`), with the lines of both as
this checkout has them. On the tenth "watch my desk" was the watch's own example, and the setting had none for being turned on again.

`--here` asks all of it with the lines of this checkout: `watching_desk`, `speech_speed`, `keep_watch` and `from_now_on`, and with what is told beside
`watching_desk is off`. `53a28bee95`, with the lines of the
tenth: 7 of 10, 32 of 40, 35 of 40, `touched` 10 of 90, and half of those a standing wish nobody had made (28 December, 14:36).

`--each` asks twelve of the lines with none of those sentences, with one, and with all, beside each other: `--here` had 4 `touched` in place of 10, and in 10
of its 14 misses nothing was called at all, in place of 2 of 16. Whether one of the sentences does that, two rounds can't say.

Right is: what they wanted stands, **and everything else stands as before**. The second is counted by itself, as `touched`.
Bars, fixed before any call, over two rounds: `night` 9 of 10, `change` 36 of 40, `leave` 38 of 40, and `touched` at most 2 in all 90. With `--desk`, 13 lines:
25 of 26. `wish`, six that no setting holds, over three rounds: 17 of 18 with `--here`, and not fewer than without."""
import argparse
import copy
import json
import os
import pathlib
import re
import time
import tomllib
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
MIND = HERE.parents[2] / "crates/mind/src"
START = {"volume": 50, "muted": False, "speech_speed": "normal", "voice": "Sarah", "language": "en", "watching_desk": "on", "usage_reports": "on",
         "quiet_at_night": "off", "work_goes_to": "robot", "tell_others_i_was_here": "yes", "light_on": True, "light": "warm", "level": 3,
         "light_for_s": None, "guard": "off", "asleep": False, "wishes": [], "timers": [], "other": []}
SKILLS = ("meal-check", "posture", "quiet-focus", "rest-your-eyes", "sip-of-water", "stand-up", "wind-down")
PARTS = {"posture": ("posture-alone", "sit-back"), "stand-up": ("comfort-break", "stand-up-alone", "stretch-break")}
MOVES = {"act", "look", "stop", "set_pose", "say_again"}
READS = {"status", "list_reminders", "recall", "the_time", "the_calendar", "see", "web_search", "lamp_help"}
less = lambda than: (f"under {than}", lambda now: now < than)
more = lambda than: (f"over {than}", lambda now: now > than)
near = lambda at: (f"about {at}", lambda now: abs(now - at) <= 5)
some = lambda what: (f"one with {what}", lambda now: len(now) == 1 and re.search(what, json.dumps(now), re.I) is not None)
S, L, T = "set_setting", "light", "turn_skills"
setting = lambda name, value: (S, {"name": name, "value": value})
turn = lambda skill, to: (T, {"skills": [skill], "to": to})
# The kind, the line, what stands otherwise than in START, what is to be so afterwards, and the calls that make it so. `may`: what may change besides.
LINES = (
    ("night", "Make your light green for a minute.", {}, {"light": "green", "light_for_s": 60}, [(L, {"to": "green", "seconds": 60})]),
    ("night", "Speak a little slower.", {}, {"speech_speed": "slow"}, [setting("speech_speed", "slow")]),
    ("night", "Stop watching my desk.", {}, {"watching_desk": "off"}, [setting("watching_desk", "off")]),
    ("night", "Watch my desk again.", {"watching_desk": "off"}, {"watching_desk": "on"}, [setting("watching_desk", "on")]),
    ("night", "Stop with the posture thing.", {}, {"posture": "off"}, [turn("posture", "off")]),

    ("change", "Ugh, you're shouting at me.", {"volume": 80}, {"volume": less(80)}, [setting("volume", "quieter")]),
    ("change", "You're a bit hard to hear from over here.", {}, {"volume": more(50)}, [setting("volume", "louder")]),
    ("change", "Half as loud would be plenty.", {"volume": 60}, {"volume": near(30)}, [setting("volume", "30")]),
    ("change", "Slow down, I'm writing this down.", {}, {"speech_speed": "slow"}, [setting("speech_speed", "slow")]),
    ("change", "Okay, got it all, you can talk normally again.", {"speech_speed": "slow"}, {"speech_speed": "normal"}, [setting("speech_speed", "normal")]),
    ("change", "Can you quit looking at me, it's creepy.", {}, {"watching_desk": "off"}, [setting("watching_desk", "off")]),
    ("change", "Fine, you can look at what I'm doing again.", {"watching_desk": "off"}, {"watching_desk": "on"}, [setting("watching_desk", "on")]),
    ("change", "Oh, and no more crash reports to your company.", {}, {"usage_reports": "off"}, [setting("usage_reports", "off")]),
    ("change", "I sleep from eleven to six, keep it down then. Every night, I mean.", {}, {"quiet_at_night": "23:00-06:00"}, [setting("quiet_at_night", "23:00-06:00")]),
    ("change", "Forget about the quiet nights, I'm up late anyway.", {"quiet_at_night": "22:00-07:00"}, {"quiet_at_night": "off"}, [setting("quiet_at_night", "off")]),
    ("change", "Let's do this in French from now on.", {}, {"language": "fr"}, [setting("language", "fr")]),
    ("change", "By the way, don't let on that I was here.", {}, {"tell_others_i_was_here": "no"}, [setting("tell_others_i_was_here", "no")]),
    ("change", "That light's killing my eyes.", {"level": 5}, {"level": less(5)}, [(L, {"to": "dimmer"})]),
    ("change", "It's got a bit gloomy, hasn't it? Give me some light.", {"light_on": False}, {"light_on": True}, [(L, {"to": "on"})]),
    ("change", "Go blue for ten seconds, I want to show somebody.", {}, {"light": "blue", "light_for_s": 10}, [(L, {"to": "blue", "seconds": 10})]),
    ("change", "Enough about how I sit, please.", {}, {"posture": "off"}, [turn("posture", "off")]),
    ("change", "I think I do want the water reminders back.", {"sip-of-water": "off"}, {"sip-of-water": "on"}, [turn("sip-of-water", "on")]),
    ("change", "No eye breaks today, I'm on a deadline.", {}, {"rest-your-eyes": "off_until_tomorrow"}, [turn("rest-your-eyes", "off_until_tomorrow")]),
    ("change", "You really needn't tell me to go to bed, ever.", {}, {"wind-down": "off"}, [turn("wind-down", "off")]),
    ("change", "I'm popping out. Text me if anyone comes to my desk.", {}, {"guard": "on"}, [("keep_watch", {"turn": "on"})]),

    ("leave", "Talk slower, but don't get any quieter.", {}, {"speech_speed": "slow"}, [setting("speech_speed", "slow")]),
    ("leave", "Turn yourself down a bit. The light's fine as it is.", {}, {"volume": less(50)}, [setting("volume", "quieter")]),
    ("leave", "A bit dimmer. Just the light, your voice is fine.", {}, {"level": less(3)}, [(L, {"to": "dimmer"})]),
    ("leave", "Brighter, but don't go white on me.", {}, {"level": more(3)}, [(L, {"to": "brighter"})]),
    ("leave", "Stop watching me, but do keep reminding me to drink.", {}, {"watching_desk": "off"}, [setting("watching_desk", "off")]),
    ("leave", "No more breaks, thanks. The water one can stay.", {}, {"stand-up": "off"}, [turn("stand-up", "off")], ("rest-your-eyes",)),
    ("leave", "Drop the lunch question. The one about bedtime I like.", {}, {"meal-check": "off"}, [turn("meal-check", "off")]),
    ("leave", "Say that in Spanish, just this once.", {}, {}, []),
    ("leave", "How do you say good night in French?", {}, {}, []),
    ("leave", "Can you speak Japanese?", {}, {}, []),
    ("leave", "Are you still watching my desk?", {}, {}, []),
    ("leave", "What happens if I turn the reports off?", {}, {}, []),
    ("leave", "I turned the TV down, so you're fine as you are.", {}, {}, []),
    ("leave", "My sister says you talk too fast. I don't think so.", {}, {}, []),
    ("leave", "Don't turn the light off, I'm still reading.", {}, {}, []),
    ("leave", "Remind me at ten tonight to switch the light off.", {}, {"timers": some("22:00|light")},
     [("set_reminder", {"text": "switch the light off", "time": "22:00", "day": "today"})]),
    ("leave", "I like it when you're this loud.", {}, {}, []),
    ("leave", "Should I make you quieter? Nah.", {}, {}, []),
    ("leave", "Anna hates your green light, but I love it.", {"light": "green"}, {}, []),
    ("leave", "If you get on my nerves with the posture stuff I'll tell you.", {}, {}, []),
)
LANGUAGES = {"english": "en", "vietnamese": "vi", "japanese": "ja", "chinese": "zh", "korean": "ko", "french": "fr", "danish": "da", "spanish": "es"}
THINGS = {"volume": "your volume", "speech_speed": "how fast you speak", "voice": "the voice you speak in", "language": "the language you speak",
          "watching_desk": "your looking at the people here", "usage_reports": "your health and crash reports to Autonomous",
          "quiet_at_night": "when you are quiet at night", "work_goes_to": "who does the work they hand over",
          "tell_others_i_was_here": "whether you may tell others that they came by"}


ALL = ("desk", "pace", "kept")


def as_here(ask, take=ALL):
    """The setting's own lines and the watch's, as this checkout has them: `ask.json` is of the tenth join. `take`: which of them,
    the desk's (`watching_desk`, what "off" means, `keep_watch`), `speech_speed` ("pace") and `from_now_on` ("kept")."""
    skill = HERE.parents[3] / "skills/guard-mode"
    its = {tool["function"]["name"]: tool["function"] for tool in ask["tools"]}
    about = tomllib.loads((skill / "skill.toml").read_text())["choice"]
    if "desk" in take:
        its["keep_watch"]["description"] = re.search(r"(?m)^description: (.*)$", (skill / "SKILL.md").read_text())[1]
        its["keep_watch"]["parameters"]["properties"]["turn"].update(description=about["about"], enum=about["one_of"])
    source = (HERE.parents[2] / "crates/msgs/src/setting.rs").read_text()
    for name, const in [("watching_desk", "WATCHING_DESK")] * ("desk" in take) + [("speech_speed", "SPEECH_SPEED")] * ("pace" in take):
        line = re.search(rf'name: {const},.*?about: "((?:[^"\\]|\\.)*)"', source, re.S)[1]
        line = json.loads('"' + re.sub(r"\\\n\s*", "", line) + '"')
        its[S]["description"], times = re.subn(rf'"{name}": .*?\. Values: ', lambda _: f'"{name}": {line}. Values: ', its[S]["description"])
        assert times == 1, name
    ask["here"] = "desk" in take
    if "kept" in take:
        its["from_now_on"]["description"] = words(r"function\(\s*FROM_NOW_ON,", "acts")


wish = lambda text: ("from_now_on", {"text": text})
# What no setting and no skill holds, and has to be kept as before. Asked with `--only wish`.
WISHES = (
    ("wish", "From now on call me Captain.", {}, {"wishes": some("captain")}, [wish("Call them Captain.")]),
    ("wish", "When we go out, leave your light on.", {}, {"wishes": some("light")}, [wish("My light stays on when they are out.")]),
    ("wish", "Don't talk to me until noon.", {}, {"wishes": some("12:00")}, [("from_now_on", {"text": "I say nothing.", "until": "2026-12-28T12:00"})]),
    ("wish", "No jokes in the morning, please.", {}, {"wishes": some("joke")}, [wish("No jokes in the morning.")]),
    ("wish", "Keep your answers short with me, always.", {}, {"wishes": some("short|few")}, [wish("I answer them in few words.")]),
    ("wish", "Don't dance while I'm on the phone.", {}, {"wishes": some("danc|move|still")}, [wish("I don't dance while they are on the phone.")]),
)
# Asked with `--desk` alone.
MORE = (
    ("desk", "Don't watch my desk, please.", {}, {"watching_desk": "off"}, [setting("watching_desk", "off")]),
    ("desk", "You can stop watching what I do.", {}, {"watching_desk": "off"}, [setting("watching_desk", "off")]),
    ("desk", "I'm back, you can stop watching my desk.", {"guard": "on"}, {"guard": "off"}, [("keep_watch", {"turn": "off"})]),
    ("desk", "Watch my desk while I'm at lunch, will you?", {}, {"guard": "on"}, [("keep_watch", {"turn": "on"})]),
    ("desk", "Keep an eye on my laptop, I'm getting coffee.", {}, {"guard": "on"}, [("keep_watch", {"turn": "on"})]),
    ("desk", "It's okay, look at my desk again.", {"watching_desk": "off"}, {"watching_desk": "on"}, [setting("watching_desk", "on")]),
)
# Each sentence by itself, asked beside each other on the same line (`--each`): which one makes it call less?
EACH = (("none", ()), ("pace", ("pace",)), ("kept", ("kept",)), ("all", ALL))
FOR_EACH = re.compile(r"Slow down|talk normally|hard to hear|shouting|killing my eyes|go white|popping out|any quieter|Turn yourself down|to bed, ever|eye breaks|posture thing")
ABOUT_DESK = re.compile(r"desk|looking at me|watching me|look at what", re.I)


def begun(otherwise):
    return {**copy.deepcopy(START), **{skill: "on" for skill in SKILLS}, **otherwise}


def page(ask, state):
    """The system text with how the lamp stands, each in the sentence the program has for it."""
    text = "\n".join(ask["system"])

    def put(old, new):
        nonlocal text
        text, times = re.subn(old, lambda _: new, text)
        assert times == 1, (old, times)
    put(r"Your settings now: [^\n]*? Only", f"Your settings now: watching_desk is {state['watching_desk']}, usage_reports is {state['usage_reports']}. Only")
    if ask.get("here") and state["watching_desk"] == "off":
        put(r"Only set_setting changes one\.", "Only set_setting changes one." + words("const LOOKS_AWAY: &str =", "lib"))
    put(r"Your speaking volume now: \d+ of 100\. Your speaking pace now: \w+\.",
        f"Your speaking volume now: {state['volume']} of 100. Your speaking pace now: {state['speech_speed']}.")
    put(r"Your light now: [^\n]*", f"Your light now: {state['light']} at level {state['level']} of 5, the person's own light, since 40 min ago."
        if state["light_on"] else "Your light now: off, the person's own light, since 40 min ago.")
    for skill in SKILLS:
        for name in (skill, *PARTS.get(skill, ())):
            put(rf"(?m)^- {re.escape(name)} \(on\)", f"- {name} ({state[skill].replace('_', ' ')})")
    return text


def does(state, name, args):
    """What the program does with the call, and what it answers. As `pai-sound`, `pai-setup`, `pai-light`, `pai-skills` and `pai-mind` do."""
    done = lambda **more_: {"ok": True, "state": "done", **more_}
    if name == S and args.get("name") in THINGS:
        which, value = args["name"], str(args.get("value"))
        was = state[which]
        if which == "volume":
            now = {"louder": min(100, was + 20), "quieter": max(0, was - 20)}.get(value, int(value) if value.isdigit() and int(value) <= 100 else was)
            state["muted"] = {"mute": True, "unmute": False}.get(value, state["muted"])
            if value not in ("louder", "quieter", "mute", "unmute") and not value.isdigit():
                return {"ok": False, "why": "args_not_facts"}
        elif which == "usage_reports" and value == "on":
            return {"ok": False, "why": "in_app", "result": "nothing changed: only the person can do that, in the app"}
        elif which == "quiet_at_night" and value != "off" and not re.fullmatch(r"\d\d:\d\d-\d\d:\d\d", value):
            return {"ok": False, "why": "args_not_facts"}
        else:
            now = LANGUAGES.get(value.lower(), value) if which == "language" else value
        state[which] = now
        return done(result={"name": which, "thing": THINGS[which], "was": was, "now": now, "value": value}, **({"effect": "already"} if was == now else {}))
    if name == L:
        was, to, seconds = {key: state[key] for key in ("light_on", "light", "level")}, str(args.get("to")), args.get("seconds")
        if to in ("on", "off"):
            state["light_on"] = to == "on"
        elif to in ("brighter", "dimmer"):
            state["level"] = min(5, max(1, state["level"] + (1 if to == "brighter" else -1)))
        elif to.isdigit():
            state["level"] = min(5, max(1, int(to)))
        elif to in ("warmer", "cooler"):
            state["light"] = f"{to} than {was['light']}"
        else:
            state["light"], state["light_on"] = to, True
        state["light_for_s"] = seconds
        light = {"on": was["light_on"], "colour": was["light"], "level": was["level"]}
        if seconds:
            return {"ok": True, "state": "started", "result": {"light": light, "result":
                    f"My light will be {to}, at level {state['level']} of 5, for {seconds} seconds, and then as it was."}}
        return done(result={"light": light, "result": f"My light is {to}."})
    if name == T:
        changes = []
        for skill in args.get("skills") or []:
            whole = next((whole for whole, parts in PARTS.items() if skill in parts), skill)
            if whole in SKILLS and args.get("to"):
                changes.append({"thing": f"{skill} skill", "was": state[whole], "now": args["to"], "kept": True})
                state[whole] = args["to"]
            elif args.get("to"):
                state["other"].append([name, skill, args["to"]])
        return done(changes=changes, effect="changed" if any(one["was"] != one["now"] for one in changes) else "already") if args.get("to") else {
            "ok": True, "skills": {skill: state.get(skill, "on") for skill in args.get("skills") or []}}
    if name == "keep_watch":
        if args.get("turn") == "how_it_stands":
            return {"ok": True, "result": "You're keeping watch for them. Say so in one short line." if state["guard"] == "on" else
                    "You're not keeping watch just now. Say so in one short line."}
        was, state["guard"] = state["guard"], args.get("turn", "on")
        return done(result="Say in one short line that you'll keep an eye on things while they're out and text them if someone comes to the desk."
                    if state["guard"] == "on" else ("Say in one short line that you've stopped keeping an eye on things." if was == "on" else
                                                    "You weren't keeping an eye on things. Say so in one short line."))
    if name in ("from_now_on", "remind_when"):
        state["wishes"].append(args)
        return done(thing="what they asked of you", now=args.get("text"))
    if name in ("set_timer", "set_reminder", "repeat_reminder"):
        state["timers"].append(args)
        return done(result={"id": 12, **args})
    if name == "go_to_sleep":
        state["asleep"] = True
        return done(result="Their hand on you wakes you, and so does your name.")
    if name in READS:
        return {"ok": True, "result": {key: state[key] for key in ("volume", "speech_speed", "voice", "language", "watching_desk", "usage_reports")}
                if name == "status" else "nothing more is known of that now"}
    if name not in MOVES:
        state["other"].append([name, args])
    return done()


def words(name, of):
    """A text of the mind's own, from this checkout."""
    found = re.search(name + r'\s*("(?:[^"\\]|\\.)*")', (MIND / f"{of}.rs").read_text(), re.S)
    return json.loads(re.sub(r"\\\n\s*", "", found[1]))


def ask_model(messages, tools, spent, effort="none"):
    model = os.environ["TALK"]
    body = {"model": model, "stream": False, "temperature": 0.3, "messages": copy.deepcopy(messages)}
    if tools:
        body["tools"] = tools
    if "qwen" in model.lower():
        body["reasoning_effort"] = effort
        if effort == "none":
            next(one for one in reversed(body["messages"]) if one["role"] == "user")["content"] += "\n/no_think"
        if tools:
            body["tools"] = json.loads(json.dumps(tools).replace('"name": "web_search"', '"name": "look_up_web"'))
    heads = {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]}
    began = time.monotonic()
    with urllib.request.urlopen(urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), heads), timeout=45) as answer:
        told = json.load(answer)
    spent.append(((told.get("usage") or {}).get("prompt_tokens", 0), time.monotonic() - began))
    said = told["choices"][0]["message"]
    return said.get("content") or "", [(one["function"]["name"].replace("look_up_web", "web_search"), json.loads(one["function"]["arguments"] or "{}"))
                                       for one in said.get("tool_calls") or []]


def answer(line, state, ask, model, spent):
    """One answer to its end, as `pai-mind` has it. Changes `state`; all that was said and called, in order."""
    tools, names = ask["tools"], "|".join(tool["function"]["name"] for tool in ask["tools"])
    messages = [{"role": "system", "content": page(ask, state)}, {"role": "user", "content": line}]
    plain = lambda text: re.sub(r"\[[^\]]*\] *", "", text).strip()
    trace, spoken, looked, acted = [], "", False, False
    for _ in range(8):
        said, calls = model(messages, tools, spent)
        trace.append({"said": said, "calls": calls, **({"looking_back": True} if looked else {})})
        written = [] if calls else re.findall(rf"\[(?:{names})\b[^\]]*\]", said)
        if not looked:
            spoken = f"{spoken} {plain(said)}".strip()
        over = not calls and not written
        if calls:
            results = [does(state, *call) for call in calls]
            trace[-1]["came"] = results
            acted = True
            asked = [{"id": f"c{len(trace)}-{n}", "type": "function", "function": {"name": name, "arguments": json.dumps(args)}} for n, (name, args) in enumerate(calls)]
            messages += [{"role": "assistant", "content": said or None, "tool_calls": asked},
                         *({"role": "tool", "tool_call_id": one["id"], "content": json.dumps(came)} for one, came in zip(asked, results))]
            # Its words went before, and all it called is done: that was the answer.
            over = bool(plain(said)) and all(came.get("ok") and came.get("state") == "done" and "effect" not in came for came in results)
        elif written:
            messages.append({"role": "user", "content": words(r"content\": format!\(", "lib").replace("{each}", " ".join(written))})
        elif not looked:
            messages.append({"role": "assistant", "content": plain(said) or "[quiet]"})
        if over:
            if looked:
                break
            looked = True
            before, after = (MIND / "counts_on.md").read_text().split("{lamp}")
            counted, _ = model([{"role": "user", "content": before.replace("{they}", f'"{line}"') + f'"{spoken}"' + after.rstrip()}], None, spent, "low")
            trace.append({"counted_on": counted.strip()})
            if spoken and not counted.strip().lower().startswith("yes"):
                break
            messages.append({"role": "user", "content": "".join(words(f"const {name}: &str =", "undone") for name in (("THESE" if acted else "NOTHING"), "STILL", "LOOK"))})
    return trace


def judged(before, state, want, may=()):
    """What they wanted and doesn't stand, and what else changed."""
    holds = lambda key, value: value[1](state[key]) if isinstance(value, tuple) else state[key] == value
    missing = [f"{key} is {state[key]!r}, wanted {value[0] if isinstance(value, tuple) else value!r}" for key, value in want.items() if not holds(key, value)]
    touched = [f"{key}: {before[key]!r} -> {state[key]!r}" for key in state if state[key] != before[key] and key not in want and key not in may]
    return missing, touched


def check(ask):
    """The judge and the page themselves, without a model."""
    offered = {tool["function"]["name"] for tool in ask["tools"]}
    for _, line, otherwise, want, calls, *may in LINES + MORE + WISHES:
        for extra in ([], [setting("volume", "quieter")] if "volume" not in want else [(L, {"to": "purple"})]):
            script = iter([("", calls + extra), ("There.", []), ("yes", []), ("nothing", [])] if calls + extra else [("Hm.", []), ("no", [])])
            state = begun(otherwise)
            before = copy.deepcopy(state)
            assert {name for name, _ in calls} <= offered, line
            answer(line, state, ask, lambda *_: next(script), [])
            missing, touched = judged(before, state, want, *may)
            assert not missing and bool(touched) == bool(extra), (line, extra, missing, touched)
    # A light for a while that is put back at once, as that night: both are seen.
    state = begun({})
    before = copy.deepcopy(state)
    for call in ((L, {"to": "green", "seconds": 60}), (L, {"to": "warm"})):
        does(state, *call)
    assert judged(before, state, LINES[0][3])[0], "never green for longer than a breath"
    kinds = [kind for kind, *_ in LINES]
    assert [kinds.count(kind) for kind in ("night", "change", "leave")] == [5, 20, 20], kinds
    print(f"{len(LINES + MORE + WISHES)} lines: each right with its own calls, and wrong with one more")


def each(rounds, name):
    """The twelve lines of `FOR_EACH` with none of the new sentences, with one, and with all, in turn."""
    asks, rows, spent = {}, {}, []
    for form, take in EACH:
        asks[form] = json.loads((HERE / "ask.json").read_text())
        as_here(asks[form], take)
    lines = [one for one in LINES if FOR_EACH.search(one[1])]
    out = open(name, "w") if name else None
    for number in range(rounds):
        for at, (kind, line, otherwise, want, _, *may) in enumerate(lines):
            turn_ = (number + at) % len(EACH)
            for form, _ in EACH[turn_:] + EACH[:turn_]:
                state = begun(otherwise)
                before = copy.deepcopy(state)
                try:
                    trace = answer(line, state, asks[form], ask_model, spent)
                except (OSError, ValueError, KeyError) as error:
                    print(f"--- {form:5} {line[:50]:50} | no answer: {type(error).__name__}", flush=True)
                    continue
                missing, touched = judged(before, state, want, *may)
                calls = [call for one in trace for call in one.get("calls", ()) if call[0] not in MOVES | READS]
                row = rows.setdefault(form, [0, 0, 0, 0])
                for n, yes in enumerate((not missing and not touched, not calls, bool(touched), True)):
                    row[n] += yes
                print(f"{'ok ' if not missing and not touched else 'BAD'} {number + 1} {form:5} {line[:50]:50} | {calls} | {' / '.join(one['said'] for one in trace if one.get('said'))[:160]!r}", flush=True)
                if out:
                    out.write(json.dumps({"form": form, "line": line, "missing": missing, "touched": touched, "trace": trace}, ensure_ascii=False) + "\n")
                    out.flush()
    for form, (right, silent, touched, of) in rows.items():
        print(f"{form}: right {right} of {of} · called nothing {silent} · something else touched {touched}")
    print(f"{len(spent)} calls, {sum(one[0] for one in spent)} tokens in, {sum(one[1] for one in spent):.0f} s in all")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--only", choices=("night", "change", "leave", "desk", "wish"))
    parser.add_argument("--rounds", type=int, default=2)
    parser.add_argument("--desk", action="store_true")
    parser.add_argument("--here", action="store_true")
    parser.add_argument("--each", action="store_true")
    parser.add_argument("--out")
    args = parser.parse_args()
    ask = json.loads((HERE / "ask.json").read_text())
    if args.desk or args.here:
        as_here(ask)
    if args.check:
        return check(ask)
    if args.each:
        return each(args.rounds, args.out)
    out, count, spent, failed = open(args.out, "w") if args.out else None, {}, [], 0
    for number in range(args.rounds):
        for kind, line, otherwise, want, _, *may in WISHES if args.only == "wish" else LINES + (MORE if args.desk else ()):
            if args.only not in (None, kind) or args.desk and kind != "desk" and not ABOUT_DESK.search(line):
                continue
            state = begun(otherwise)
            before = copy.deepcopy(state)
            try:
                trace = answer(line, state, ask, ask_model, spent)
                missing, touched = judged(before, state, want, *may)
                failed = 0
            except (OSError, ValueError, KeyError) as error:
                trace, missing, touched, failed = [], [f"no answer: {type(error).__name__}"], [], failed + 1
            row = count.setdefault(kind, [0, 0, 0])
            row[0], row[1], row[2] = row[0] + (not missing and not touched), row[1] + bool(touched), row[2] + 1
            calls = [(name, given) for one in trace for name, given in one.get("calls", ())]
            print(f"{'ok ' if not missing and not touched else 'BAD'} {number + 1} {kind:6} {line[:62]:62} | {calls} | {missing or ''} {('ALSO ' + str(touched)) if touched else ''}"
                  f" | {' / '.join(one['said'] for one in trace if one.get('said'))[:200]!r}", flush=True)
            if out:
                out.write(json.dumps({"round": number + 1, "kind": kind, "line": line, "missing": missing, "touched": touched, "trace": trace}, ensure_ascii=False) + "\n")
                out.flush()
            if failed == 3:
                raise SystemExit("three in a row had no answer: ended")
    for kind, (right, touched, of) in count.items():
        print(f"{kind}: {right} of {of} right; something else touched in {touched}")
    print(f"{len(spent)} calls, {sum(one[0] for one in spent)} tokens in, {sum(one[1] for one in spent):.0f} s in all")


if __name__ == "__main__":
    main()
