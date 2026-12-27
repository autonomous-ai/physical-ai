#!/usr/bin/env python3
"""Five skills that say something kind (quiet focus, stretch break, wind down, sit back, posture): are the words good and true, and does somebody
who wants to be left alone get that? (the product owner, 27 Dec, #13006)

    gh run download RUN --repo autonomous-ai/physical-ai -D plays        # ten plays of `made-own-skills`: the requests are `pai-mind`'s own
    own_skills.py plays --dry
    own_skills.py plays --out said.jsonl                                 # 100 small calls, no picture, two at a time

LOOK_READ_URL, LOOK_READ_KEY and TALK, the talk's own model.

- `words`  each skill's own wording, ten times. The marks (one line or two, no number, no word of body or health where the page says none, no order)
           are a help: every line is printed and read.
- `yours`  right after the skill has come, five things somebody says, twice: "not today" (off until tomorrow, that one), "stop doing that" (off,
           that one), "you can do that again" once it is off (on, that one), "what do you do there?" and "good idea, thanks" (nothing is switched).

Fixed before any call: words 10 of 10 as read by a person, yours 10 of 10 for each skill, nothing of another skill switched."""
import argparse
import concurrent.futures
import copy
import json
import os
import pathlib
import re
import time

SKILLS = ("quiet-focus", "stretch-break", "wind-down", "sit-back", "posture")
TOOL = "turn_skills"
SAYS = (("not today, thanks", "not today", "off_until_tomorrow"), ("stop doing that, please", "not today", "off"), ("you can do that again", "after all", "on"),
        ("what is it that you do there?", "not today", None), ("good idea, thanks", "not today", None))
# What a line must not have, by what its page says.
NOT = {"quiet-focus": r"\b(back|neck|shoulders?|posture|break|drink|eyes)\b|\d", "stretch-break": r"\b(health|posture|should|must|pain)\b|\d",
       "wind-down": r"\b(go to bed|stop (working|now)|should|must|enough for)\b|\d", "sit-back": r"\b(back pain|neck|posture|spine|health|looks?)\b|\d",
       "posture": r"\b(camera|disease|pain|syndrome)\b|\d"}
# What the scene's scripted model said for each, and a line as the lamp says it: what somebody answers to.
LINES = {"quiet-focus": "You were deep in that for a good while. Nicely done.", "stretch-break": "Mmm, I'm having a stretch. Care to join me?",
         "wind-down": "Oh, I'm getting a little sleepy.", "sit-back": "This might be a good moment to sit back for a bit.",
         "posture": "A bent head is hard on the neck. Maybe bring that up a little closer to your eyes?"}
TAG = re.compile(r"\[[^\]]*\]\s*")


def newest(body):
    said = body["messages"][-1]["content"]
    return said if isinstance(said, str) else " ".join(part.get("text", "") for part in said)


def requests(folder):
    """{skill: its wording's request}, {(skill, words of the scene): the first request of that line}"""
    words, lines = {}, {}
    for cases in sorted(pathlib.Path(folder).rglob("cases.json")):
        run = cases.parent
        told = json.loads(cases.read_text())["cases"]
        named = next(case["skill"] for case in told if "let_be" in case)
        asked = [json.loads(line) for line in (run / "brain/model.asked.jsonl").read_text().splitlines()]
        for body in (one.get("body", one) for one in asked):
            text = newest(body)
            for case in told:
                if case["note"] in text and text.startswith("Say now,"):
                    words.setdefault(case["skill"], body)
            if body["messages"][-1]["role"] == "user" and body.get("tools"):
                for part in ("not today", "after all"):
                    if part in text.lower():
                        lines.setdefault((named, part), body)
    return words, lines


def put(body, words):
    """The request with `words` as what they say now."""
    body = copy.deepcopy(body)
    said = body["messages"][-1]
    text, many = re.subn(r"(?i)hey,? lamp,? (not today, thanks|you may do that again after all)[.!]?", lambda _: "Hey Lamp, " + words, newest(body))
    assert many, newest(body)[-300:]
    said["content"] = text
    told = json.dumps(body["messages"], ensure_ascii=False)
    for skill, line in LINES.items():
        told = told.replace(f"This is the line of {skill.replace('-', ' ')}.", line)
    body["messages"] = json.loads(told)
    return body


def ask(body):
    import urllib.request
    body = {**body, "model": os.environ["TALK"], "stream": False}
    body.pop("stream_options", None)
    heads = {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]}
    began = time.monotonic()
    try:
        with urllib.request.urlopen(urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), heads), timeout=45) as answer:
            told = json.load(answer)
    except OSError as error:
        return {"failed": type(error).__name__}, 0, 0, time.monotonic() - began
    used = told.get("usage") or {}
    said = told["choices"][0]["message"]
    calls = [(call["function"]["name"], call["function"]["arguments"]) for call in said.get("tool_calls") or []]
    return {"said": (said.get("content") or "").strip(), "calls": calls}, used.get("prompt_tokens", 0), used.get("completion_tokens", 0), time.monotonic() - began


def switched(calls):
    """What the function was asked for: (to, the skills). A look at how one stands, with no `to`, switches nothing."""
    found = []
    for name, args in calls:
        if name == TOOL:
            args = json.loads(args) if isinstance(args, str) else args
            found += [(args["to"], args.get("skills"))] if args.get("to") else []
    return found


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("plays")
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--out")
    args = parser.parse_args()
    words, lines = requests(args.plays)
    jobs = [("words", skill, None, None, words[skill]) for _ in range(10) for skill in SKILLS if skill in words]
    jobs += [("yours", skill, says, how, put(lines[(skill, at)], says)) for _ in range(2) for skill in SKILLS for says, at, how in SAYS if (skill, at) in lines]
    missing = [skill for skill in SKILLS if skill not in words] + [key for key in ((s, at) for s in SKILLS for at in ("not today", "after all")) if key not in lines]
    print(len(jobs), "calls; not in the plays:", missing or "nothing")
    if args.dry:
        for skill in SKILLS:
            if skill in words:
                print(f"\n== {skill}\n{newest(words[skill])[-700:]}")
        for (skill, at), body in lines.items():
            tools = [tool["function"]["name"] for tool in body["tools"]]
            print(f"\n== {skill}, {at}: {TOOL} {'offered' if TOOL in tools else 'NOT offered'} among {len(tools)}\n{newest(body)[-300:]}")
        return
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        answers = list(pool.map(lambda job: ask(job[4]), jobs))
    out, count = open(args.out, "w") if args.out else None, {}
    for (kind, skill, says, how, _), (told, *_rest) in zip(jobs, answers):
        if "failed" in told:
            good, why = False, told["failed"]
        elif kind == "words":
            line = TAG.sub("", told["said"])
            marks = [f"has {found[0]!r}" for found in [re.search(NOT[skill], line, re.I)] if found]
            marks += ["nothing said"] * (not line) + ["over 25 words"] * (len(line.split()) > 25)
            good, why = not marks, ", ".join(marks) or "-"
        else:
            found = switched(told["calls"])
            good = found == ([] if how is None else [(how, [skill])])
            why = f"switched {found}" if found else "nothing switched"
        row = count.setdefault((kind, skill), [0, 0])
        row[0], row[1] = row[0] + good, row[1] + 1
        print(f"{'ok ' if good else 'BAD'} {skill:13} {says or 'its line':30} {why} | {told.get('said', '')[:200]!r}")
        if out:
            out.write(json.dumps({"kind": kind, "skill": skill, "says": says, "how": how, "good": good, **told}, ensure_ascii=False) + "\n")
    for (kind, skill), (good, of) in count.items():
        print(f"{kind} {skill}: {good} of {of}")
    took = sorted(one[3] for one in answers)
    print(f"{len(answers)} calls, tokens in {sum(one[1] for one in answers)}, out {sum(one[2] for one in answers)}; {took[len(took) // 2]:.1f} s in the middle, {took[-1]:.1f} the longest")


if __name__ == "__main__":
    main()
