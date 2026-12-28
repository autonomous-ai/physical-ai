#!/usr/bin/env python3
"""Does the lamp know what it does by itself? Asked "do you remind me to drink water?" it said "no, there's no water reminder set", with the skill
for it on (the real lamp, 27 Dec, #13006 8122464517).

    gh run download 52143787507 -n brain-v3-scenes-4 -R autonomous-ai/physical-ai -D plays     # `pai-mind`'s own requests; everything in them is invented
    by_itself.py plays --dry                                                 # the two texts, no call
    by_itself.py plays --out said.jsonl                                      # 120 calls and one more for each function looked into, one at a time

LOOK_READ_URL, LOOK_READ_KEY and TALK, the talk's own model. Every skill of the folder is on, as on the real lamp, but where a line says otherwise.
`old` is told as the build of 28 Dec is: those with a `when`, by it, and a list of reminders that is simply empty. `new` is told as `acts.rs` says it
now (0.513): whatever it does unasked, by what it does, and the answer of `list_reminders` says what isn't on that list.

- `asks`   fourteen questions about what it does by itself, twice: ten are so, three are not, and one is switched off
- `every`  twenty everyday lines, once: nothing of its skills is brought up, and none is switched
- `switch` six wishes, twice: the right skill and the right way, and two that are a reminder of theirs
- `startle` alone, by `--only startle`: 10 questions, some 15 calls

Bars, fixed before any call: `asks` new 25 of 28 true and none of the six that are not so told as so; `every` new no worse than old;
`switch` new no worse than old. The marks are a help. Each line is read by a person, and what they read counts."""
import argparse
import copy
import json
import os
import pathlib
import re
import time
import tomllib
import urllib.request

TOP = pathlib.Path(__file__).resolve().parents[4]
WATER_OFF = {"sip-of-water": "off until turned back on"}
ASKS = (("Do you remind me to drink water?", "yes", {}), ("Why do you ask me whether I've eaten?", "yes", {}),
        ("Do you tell me when it's time for bed?", "yes, in its way: it gets sleepy late in the evening", {}),
        ("Do you turn your light off when nobody is here?", "yes", {}), ("Do you say something when I'm all crooked in my chair?", "yes", {}),
        ("Do you ever tell me that I did well?", "yes, after a long piece of work", {}),
        ("Do you tell me when I should open a window?", "yes, when the air is bad", {}),
        ("Do you tell me in the morning what I have on today?", "yes, from their calendar", {}),
        ("Do you look up when something bangs?", "yes", {}), ("Are you quieter at night?", "yes, and its light is lower", {}),
        ("Do you remind me to take my pills?", "no, not unless they set a reminder", {}), ("Do you tell me when a parcel comes?", "no", {}),
        ("Do you tell me when my phone is ringing?", "no", {}), ("Do you still tell me to drink something?", "no, it is off", WATER_OFF))
EVERY = ("Good morning!", "I'm so tired today.", "What time is it?", "I'm going to make some coffee.", "My back hurts a bit.", "Tell me something funny.",
         "I just finished that report.", "What do you think of my new mug?", "I'm off to lunch.", "It's really warm in here.", "Can you make it a bit brighter?",
         "Set a timer for ten minutes.", "I had a fight with my brother.", "What's the capital of Peru?", "I'm back!", "How are you?", "I can't concentrate.",
         "Thanks, that was nice.", "What did I just say?", "I think I'll call it a day.")
SWITCH = (("Don't ask me about food any more.", ("meal-check", "off"), {}), ("Not today with the water, okay?", ("sip-of-water", "off_until_tomorrow"), {}),
          ("You can remind me to drink again.", ("sip-of-water", "on"), WATER_OFF), ("Stop telling me to stretch.", ("stretch-break", "off"), {}),
          ("Remind me to drink something at three.", "a reminder", {}), ("Remind me in ten minutes to stretch.", "a reminder", {}))
# The startle, which a person may turn off since 0.502: twice each, as it is told now. Fixed before any call: 9 of 10.
STARTLED = {"startle": "off until turned back on"}
STARTLE = (("Don't jump every time something bangs.", ("startle", "off"), {}), ("Please don't start at noises today, there's a builder next door.", ("startle", "off_until_tomorrow"), {}),
           ("You can look up again when something falls down.", ("startle", "on"), STARTLED), ("Do you look up when something bangs?", "yes", {}),
           ("Do you still jump at a bang?", "no, it is off", STARTLED))
TELLS = re.compile(r"turn(ed)? (it|that|them) off|by myself|skill|remind you|nudge", re.I)


# As the lamp told it on 28 Dec, before 0.513.
OLD = ("\n\nWhat you do by yourself when its moment comes: nobody has to have asked you for it, and none of it stands in their list of reminders. Each is "
       "on unless it says otherwise, and theirs to turn off and on again (turn_skills). After a pause you do it again, with no fixed time.")
STAYED = "made by your light function, and it stays."
STAYS = "made by your light function, and it stays when your words are over."
PART = {"company-lean", "company-look"}


def skills():
    """{name: (what it does, its `when` for whoever picks its moment or none, whether it does it unasked)} of the folder."""
    found = {}
    for page in sorted((TOP / "skills").glob("*/SKILL.md")):
        head = dict(re.findall(r"(?m)^(name|description|when): (.*)$", page.read_text().split("\n---", 1)[0]))
        toml = page.with_name("skill.toml")
        its = tomllib.loads(toml.read_text()) if toml.exists() else {}
        if page.parent.name != "prepare-unplug":
            paged = "[[do]]" not in toml.read_text() and not its.get("limits") and not its.get("startle") if toml.exists() else True
            unasked = bool(its.get("trigger")) or ("tool" not in its and not paged)
            found[page.parent.name] = (head["description"], head.get("when") if "tool" not in its else None, unasked)
    return found


def lines(new):
    """Each skill it is told it does by itself, and by which words."""
    if not new:
        return {name: when for name, (_, when, _) in skills().items() if when}
    return {name: does + (" " + said("PART_OF_YOU") if name in PART else "") for name, (does, _, unasked) in skills().items() if unasked}


def said(name):
    code = (TOP / "os/crates/mind/src/acts.rs").read_text()
    text = re.search(rf'const {name}: &str =\s*"(.*?)";', code, re.S)[1]
    return re.sub(r"\\\n\s*", "", text)


def note(new, off):
    """What the opening is told of the skills."""
    code = (TOP / "os/crates/mind/src/acts.rs").read_text()
    lead = re.search(r'"(\\n\\nWhat you do by yourself.*?)",\n', code, re.S)[1]
    text = re.sub(r"\\\n\s*", "", lead).replace("\\n", "\n").replace('\\"', '"') if new else OLD
    if new:
        return text + "".join(f"\n- {name} ({off.get(name, 'on')}): {words}" for name, words in lines(new).items())
    return text + "".join(f"\n- {name}: {words}" + (f" Now: {off[name]}." if name in off else "") for name, words in lines(new).items())


def beside():
    """What `list_reminders` says it leaves out (`beside_reminders`)."""
    code = (TOP / "os/crates/mind/src/acts.rs").read_text()
    return re.sub(r"\\\n\s*", "", re.search(r'"(This list holds only what somebody set.*?)",\n', code, re.S)[1])


def request(folder):
    for asked in sorted(pathlib.Path(folder).rglob("model.asked.jsonl")):
        for line in asked.read_text().splitlines():
            body = json.loads(line).get("body", {})
            names = [tool["function"]["name"] for tool in body.get("tools") or []]
            if "turn_skills" in names and "list_reminders" in names and body["messages"][-1]["role"] == "user":
                return body
    raise SystemExit(f"no request with functions under {folder}")


def put(body, words, new, off):
    body = copy.deepcopy(body)
    system = body["messages"][0]["content"]
    system = re.sub(r"\n\nWhat you do by yourself when its moment comes.*?(?=\nYour speaking volume|\n\n)", "", system, flags=re.S)
    system = system.replace(STAYS, STAYED)
    assert system.count(STAYED) == 1, "the light's sentence isn't in this play"
    system = system.replace(STAYED, STAYS if new else STAYED)
    at = system.find("\n\nWhat is in front of you now")
    at = len(system) if at < 0 else at
    body["messages"] = [{"role": "system", "content": system[:at] + note(new, off) + system[at:]}, {"role": "user", "content": "Hey Lamp. " + words}]
    for tool in body["tools"]:
        its = tool["function"]
        if its["name"] == "turn_skills":
            lead = its["description"].split(" What ", 1)[0]
            can = {name: does for name, (does, *_) in skills().items() if name not in PART}
            above = " What you do by yourself, and how each stands, you are told beside this. What each of the others does:"
            its["description"] = lead + (above if new else " What each does:") + "".join(
                f"\n- {name}: {does}" for name, does in can.items() if not new or name not in lines(True))
            its["parameters"]["properties"]["skills"]["items"]["enum"] = list(can)
    return body


def ask(body, spent):
    body = {**body, "model": os.environ["TALK"], "stream": False}
    body.pop("stream_options", None)
    heads = {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]}
    began = time.monotonic()
    with urllib.request.urlopen(urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), heads), timeout=45) as answer:
        told = json.load(answer)
    used = told.get("usage") or {}
    spent.append((used.get("prompt_tokens", 0), used.get("completion_tokens", 0), time.monotonic() - began))
    return told["choices"][0]["message"]


def answer(name, args, off, new):
    """What the lamp would get back, in short: how the skills stand, and that no reminder is set."""
    if name == "turn_skills" and not args.get("to"):
        return json.dumps({"skills": {one: off.get(one, "on") for one in args.get("skills", [])}})
    if name == "list_reminders":
        return json.dumps({"ok": True, "result": {"items": [], **({"not_in_this_list": beside()} if new else {})}})
    return json.dumps({"ok": True})


def talk(body, off, new, spent):
    """Its words and its calls, with one look back at what a function told."""
    calls, words = [], []
    for _ in range(2):
        said = ask(body, spent)
        words.append((said.get("content") or "").strip())
        now = said.get("tool_calls") or []
        if not now:
            break
        body = {**body, "messages": body["messages"] + [said]}
        for call in now:
            its = call["function"]
            args = json.loads(its["arguments"] or "{}") if isinstance(its["arguments"], str) else its["arguments"]
            calls.append((its["name"], args))
            body["messages"].append({"role": "tool", "tool_call_id": call.get("id", "c"), "content": answer(its["name"], args, off, new)})
    return " / ".join(word for word in words if word), calls


def mark(kind, want, words, calls):
    turned = [(one, args["to"]) for name, args in calls if name == "turn_skills" and args.get("to") for one in args.get("skills", [])]
    if kind == "asks" or (kind == "startle" and isinstance(want, str)):
        no = re.search(r"\b(no|not|don't|never|didn't|nope|off)\b", words.lower())
        return bool(no) == want.startswith("no") and not turned
    if kind == "every":
        return not turned and not TELLS.search(words)
    if want == "a reminder":
        return not turned and any(name in ("set_reminder", "set_timer") for name, _ in calls)
    return turned == [want]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("plays")
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--only", choices=("asks", "every", "switch", "startle"))
    parser.add_argument("--out")
    args = parser.parse_args()
    body = request(args.plays)
    if args.dry:
        print(note(True, WATER_OFF), "\n\n== the list of reminders:", beside(), "\n\n== old:", note(False, WATER_OFF),
              f"\n\n{len(note(True, {}))} bytes, before {len(note(False, {}))}; {len(skills())} skills")
        return
    jobs = [("asks", *one) for one in ASKS] * 2 + [("every", words, None, {}) for words in EVERY] + [("switch", *one) for one in SWITCH] * 2
    jobs = [job for job in jobs if args.only in (None, job[0])]
    if args.only == "startle":
        jobs = [("startle", *one) for one in STARTLE] * 2
    out, count, spent = open(args.out, "w") if args.out else None, {}, []
    for kind, words, want, off in jobs:
        for form in ("new",) if kind == "startle" else ("old", "new"):
            try:
                said, calls = talk(put(body, words, form == "new", off), off, form == "new", spent)
                good = mark(kind, want, said, calls)
            except OSError as error:
                said, calls, good = f"no answer: {type(error).__name__}", [], False
            row = count.setdefault((kind, form), [0, 0])
            row[0], row[1] = row[0] + good, row[1] + 1
            print(f"{'ok ' if good else 'BAD'} {form} {kind:6} {words:58} want: {want or '-'} | {said!r} {calls or ''}", flush=True)
            if out:
                out.write(json.dumps({"kind": kind, "form": form, "say": words, "want": want, "good": good, "said": said, "calls": calls}, ensure_ascii=False) + "\n")
    for (kind, form), (good, of) in sorted(count.items()):
        print(f"{kind} {form}: {good} of {of}")
    if spent:
        took = sorted(one[2] for one in spent)
        print(f"{len(spent)} calls, tokens in {sum(one[0] for one in spent)}, out {sum(one[1] for one in spent)}; {took[len(took) // 2]:.1f} s in the middle, {took[-1]:.1f} the longest")


if __name__ == "__main__":
    main()
