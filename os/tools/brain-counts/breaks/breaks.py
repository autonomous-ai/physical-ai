#!/usr/bin/env python3
"""Five skills of the body that became two (stand-up, posture): do the two come where one of the five was due? (#13038, 28 Dec)

    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... python3 -B os/tools/brain-counts/breaks/breaks.py [--dry] [--sentences FILE]

  today   stand-up, stretch-break, comfort-break, sit-back and posture, as `first/brain-v3` 0266a3a8cb has them
  joined  stand-up and posture as `quiet-skills-one` 37d100dab8 has them, and which kind of stand-up it then is
The rest of the list is the same in both: what stays on the lamp, with morning-agenda (3967dce214) and stuffy-air (ba6172a706) joined too.
100 moments of tests-9674, invented, their answers sealed before any was asked: twenty for each of the five, half of them due. Each once in
each form, taken in turn: 200 calls and one more for each stand-up that comes where it is due, at most 250, one at a time, some ten minutes.
`right`: the skill a moment was made for and those its key lets pass beside it. A joined skill is right where one it took in is.
Which kind of posture isn't asked: five of the six need a reading that no lamp of the product has.
Bars: due, no fewer than today; not due, at most two more than today; the kind right in 9 of 10 of the stand-ups."""
import json
import os
from pathlib import Path
import re
import sys
import urllib.error
import urllib.request

HERE = Path(__file__).resolve().parent
THOUGHT = HERE.parents[2] / "deploy/robots/lamp/thought"
WAS = {"stand-up": "stand-up", "stretch-break": "stand-up", "comfort-break": "stand-up", "sit-back": "posture", "posture": "posture"}
KINDS = {"stand_up": "stand-up", "stretch": "stretch-break", "pause": "comfort-break"}
MOST_OUT = 1500


def ask(system, user, used):
    body = {"model": os.environ["TALK"], "reasoning_effort": "low", "temperature": 0.3, "max_tokens": MOST_OUT,
            "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}]}
    heads = {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"]}
    request = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(), heads)
    with urllib.request.urlopen(request, timeout=60) as answer:
        reply = json.load(answer)
    used["calls"] += 1
    for name in ("prompt_tokens", "completion_tokens"):
        used[name] += (reply.get("usage") or {}).get(name) or 0
    return " ".join((reply["choices"][0]["message"].get("content") or "").split())


def first_word(answer):
    found = re.match(r"\W*([\w-]+)", answer)
    return found[1].lower() if found else "nothing"


def main():
    given = Path(sys.argv[sys.argv.index("--sentences") + 1]) if "--sentences" in sys.argv else HERE / "sentences.json"
    told = json.loads(given.read_text())
    lists = {form: {**told["rest"], **told[form]} for form in ("today", "joined")}
    prompt, step = ((THOUGHT / name).read_text().strip() for name in ("fits.md", "fits-step.md"))
    opening = {form: prompt.replace("SKILLS", "\n".join(f"- {name}: {when}" for name, when in sorted(skills.items()))) for form, skills in lists.items()}
    step = step.replace("STEPS", ", ".join(KINDS)).replace("SKILL", f"stand-up: {lists['joined']['stand-up']}")
    moments = json.loads((HERE / "moments.json").read_text())
    used, count = {"calls": 0, "prompt_tokens": 0, "completion_tokens": 0}, {}

    def note(form, about, right, said):
        tally = count.setdefault((form, about), [0, 0, []])
        tally[0] += right
        tally[1] += 1
        if not right:
            tally[2].append(said)

    try:
        for case in moments:
            for form in lists:
                # What was done before is told by the name it has then.
                now = case["moment"] if form == "today" else re.sub("stretch-break|comfort-break", "stand-up", case["moment"].replace("sit-back", "posture"))
                if "--dry" in sys.argv:
                    print(json.dumps([form, case["id"], opening[form], now], ensure_ascii=False))
                    continue
                answer = ask(opening[form], now, used)
                picked = first_word(answer)
                fits = case["right"] if form == "today" else [WAS.get(name, name) for name in case["right"]]
                right = picked in fits if case["due"] else picked == "none"
                kind = ""
                if form == "joined" and right and picked == "stand-up":
                    kind = first_word(ask(step, now, used))
                    note(form, "kind of stand-up", KINDS.get(kind) in case["right"], f"{case['id']}:{kind}")
                family = WAS[case["about"]] + (" due" if case["due"] else " not due")
                note(form, family, right, f"{case['id']}:{picked}")
                print(form, case["id"], case["about"], "due" if case["due"] else "not-due", "right" if right else "WRONG", kind or "-", answer[:240], flush=True)
    except urllib.error.HTTPError as error:
        print("REFUSED", error.code, "ended")
    except (OSError, ValueError, KeyError) as error:
        print("STOPPED", type(error).__name__, "ended")
    for (form, about), (right, of, missed) in sorted(count.items()):
        print(form, "|", about, "|", right, "of", of, "|", " ".join(missed))
    print("USED", used)


if __name__ == "__main__":
    main()
