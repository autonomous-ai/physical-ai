#!/usr/bin/env python3
"""They turned a skill off for today and want it back: "You can do that again." was answered "Okay." and nothing, 20 times in 20 (`every_skill.py`, 28 Dec). And "no
eye breaks today" turned one off for good. Three ways, each against today's code, on the real questions of `asks.json.gz`:

  told   `turn_skills` says what each of its three words means (WORDS), where today it explains `off_until_tomorrow` alone. The talk itself, no look back.
  short  the words of `bef988fa5c`, which says none of the three ("left out to see how it stands"): what the next join brings if nobody mends it.
  asked  a small question of its own (`again.md`) behind an answer that called nothing, with what was said before: by the words alone "Say that again, please." was
         taken for "do it again" 29 times in 36.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B again.py OUT.jsonl     400 calls, one at a time: 330 of the talk, 70 small
    python3 -B again.py --check                                                              no model is asked

I wrote the lines before the run; none is a line of the earlier counts but "You can do that again." and Reviewer 6's four."""
import json, pathlib, re, sys

from every_skill import Lane, kept, with_line

HERE = pathlib.Path(__file__).resolve().parent
SKILLS = HERE.parents[3] / "skills"
MINE = ("stand-up", "posture", "sip-of-water", "meal-check", "rest-your-eyes", "wind-down", "mail", "calendar", "light-scenes", "guard-mode")
BACK = [("on", "You can do that again."), ("on", "It's fine, you can start with that again."), ("on", "Actually, don't wait until tomorrow with that."),
        ("nothing", "Say that again, please."), ("nothing", "Once more, please."), ("nothing", "Can you do that light again?"), ("nothing", "Ask me again later.")]
AWAY = [("off_until_tomorrow", "None of that today, I'm on a deadline."), ("off_until_tomorrow", "I can do without that today."),
        ("off", "I don't want you to do that."), ("nothing", "Leave it, I'll do it myself today.")]
WORDS = ("only when they want it changed. off_until_tomorrow: it's off for the rest of today and comes back by itself tomorrow. "
         "off: it stays off until they want it back. on: you do it again, also where it was off only for today")


SHORT = "left out to see how it stands"


def telling(tools, words):
    """The same functions, with these words for what `turn_skills` may turn to."""
    tools = json.loads(json.dumps(tools))
    (its,) = [tool["function"] for tool in tools if tool["function"]["name"] == "turn_skills"]
    its["parameters"]["properties"]["to"]["description"] = words
    return tools


def turned(calls):
    """What the answer turned a skill to: the last call's word, "nothing" with none. A call that only asks how it stands turns nothing."""
    return next((given["to"] for name, given in reversed(calls) if name == "turn_skills" and given.get("to")), "nothing")


def question(skill, line):
    does = re.search(r"(?m)^description: (.*)$", (SKILLS / skill / "SKILL.md").read_text(encoding="utf-8"))[1][:300]
    text = (HERE / "again.md").read_text(encoding="utf-8").strip()
    return text.replace("{does}", does).replace("{talk}", 'they: "Not today, thanks."\nthe lamp: "Okay."').replace("{they}", f'"{line}"')


def main():
    real = kept()["yours"]
    rows = [(skill, state, right, line) for skill in MINE for state, lines in (("off", BACK), ("on", AWAY)) for right, line in lines]
    for skill, state, _, line in rows:
        ask = real[skill][state]
        assert line in with_line(ask, line)[-1]["content"], (skill, state, line)
        assert telling(ask["tools"], WORDS) != ask["tools"], skill
    if "--check" in sys.argv:
        small = sum(state == "off" for _, state, _, _ in rows)
        return print(f"{len(rows) * 3} calls of the talk, {small} small ones\n\n{question('stand-up', BACK[0][1])}")
    lane, sums = Lane(), {}
    with open(sys.argv[1], "w", encoding="utf-8") as out:
        def note(way, skill, line, right, got, said):
            row = sums.setdefault((way, right, "back" if (right, line) in BACK else "away"), [0, 0])
            row[0], row[1] = row[0] + (got == right), row[1] + 1
            out.write(json.dumps({"way": way, "skill": skill, "line": line, "right": right, "got": got, "said": said}) + "\n")
            out.flush()
            print(f"{'ok ' if got == right else 'NO '} {way} · {skill} · {line!r} · {right} · {got} · {said[:70]!r}", flush=True)
        for skill, state, right, line in rows:
            ask = real[skill][state]
            for way, tools in (("today", ask["tools"]), ("short", telling(ask["tools"], SHORT)), ("told", telling(ask["tools"], WORDS))):
                if answer := lane.ask(with_line(ask, line), tools):
                    note(way, skill, line, right, turned(answer[1]), answer[0])
            if state == "off" and (answer := lane.ask([{"role": "user", "content": question(skill, line)}], thinks=True)):
                word = re.match(r"\W*(\w*)", answer[0])[1].lower()
                note("asked", skill, line, right, {"yes": "on", "no": "nothing"}.get(word, word or "no word"), answer[0])
    for (way, right, state), (good, of) in sorted(sums.items()):
        print(f"{way:6} {state} {right}: {good} of {of}")
    print(dict(lane.used))


if __name__ == "__main__":
    main()
