#!/usr/bin/env python3
"""Two or three skills are one now, each kind with its own switch: does the talk turn what they mean, one kind or all of it?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B kinds.py      25 lines twice: 50 calls, up to two more behind each, 150 at most
    python3 -B kinds.py --check                                                            the scoring tried by itself, no model

What counts is how the kinds stand in the end, by whatever names it was turned; and whether it is for today or for good. `asks.json` is made by make.py; another file of it
is named behind the command, as asks-2.json, twelve lines written before the talk was told of its kinds. A line's `may`: another skill that may go with it.
An answer that called nothing is looked back at as the program does it (`undone.rs`): is it counted on, and what is done then.
The first call may take 60 s and each later one 20; two failures end it."""
import collections
import importlib.util
import json
import os
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("yours", HERE.parent / "my-three/yours.py")
yours = importlib.util.module_from_spec(spec)
spec.loader.exec_module(yours)


def stands(case, calls):
    """({kind's switch: how it stands} after `calls`, other skills that were turned)."""
    now, others = {switch: "off" if switch in case["off"] else "on" for switch in case["switches"]}, []
    for name, args in calls:
        if name != "turn_skills" or not args.get("to"):
            continue
        for skill in args.get("skills", []):
            if skill == case["skill"]:
                now.update(dict.fromkeys(now, args["to"]))
            elif skill in now:
                now[skill] = args["to"]
            elif skill not in case.get("may", ()):
                others.append(skill)
    return now, others


def right(case, calls):
    now, others = stands(case, calls)
    today = "today" in case["kind"] or "today" in case["words"].lower()
    for switch, how in now.items():
        wanted = "on" if switch not in case["ends_off"] else "off" if switch in case["off"] or not today else "off_until_tomorrow"
        if how != wanted:
            return False
    return not others


def check(cases, tools):
    turned = next(tool["function"] for tool in tools if tool["function"]["name"] == "turn_skills")
    names = turned["parameters"]["properties"]["skills"]["items"]["enum"]
    whole = lambda case, to: [("turn_skills", {"skills": [case["skill"]], "to": to})]
    each = lambda skills, to: [("turn_skills", {"skills": sorted(skills), "to": to})]
    for case in cases:
        assert {case["skill"], *case["switches"], *case.get("may", ())} <= set(names) and f"\n- {case['skill']} (" in case["system"]
        off, ends = set(case["off"]), set(case["ends_off"])
        to = "off_until_tomorrow" if "today" in case["kind"] or "today" in case["words"].lower() else "off"
        good = (each(ends - off, to) if ends - off else []) + (each(off - ends, "on") if off - ends else [])
        assert right(case, good), case["words"]
        assert right(case, []) == (off == ends), case["words"]
        if ends == set(case["switches"]):
            assert right(case, whole(case, to))
        elif ends:
            assert not right(case, whole(case, "off")) and not right(case, whole(case, "on")), case["words"]
        assert not right(case, [*good, ("turn_skills", {"skills": ["guard-mode"], "to": "off"})])
    print(len(cases), "lines, each scored right for the right switches and wrong for the wrong ones")


def main():
    kept = json.loads((HERE / next((one for one in sys.argv[1:] if one.endswith(".json")), "asks.json")).read_text(encoding="utf-8"))
    cases, tools = kept["asks"], kept["tools"]
    if "--check" in sys.argv:
        return check(cases, tools)
    before, after = (yours.MIND / "counts_on.md").read_text(encoding="utf-8").split("{lamp}")
    sums, spent = collections.defaultdict(collections.Counter), yours.SPENT
    for case in cases * 2:
        if spent["calls"] + 3 > 150:
            print("ended: 150 calls")
            break
        messages = [{"role": "system", "content": case["system"]}, {"role": "user", "content": "What day is it today?"},
                    {"role": "assistant", "content": "It's Monday, the twenty-eighth of December."},
                    {"role": "assistant", "content": case["lamp"]}, {"role": "user", "content": case["words"]}]
        answer = yours.ask(messages, tools)
        if answer is None:
            sums[case["kind"]]["failed"] += 1
            continue
        said, calls = answer
        looked, plain = "", re.sub(r"\[[^\]]*\] *", "", said)
        if not calls and plain:
            word = yours.ask([{"role": "user", "content": before.replace("{they}", f'"{case["words"]}"') + f'"{plain}"' + after.rstrip()}], effort="low")
            looked = f" · counted on: {word and word[0]}"
            if word and word[0].lower().startswith("yes"):
                again = yours.ask([*messages, {"role": "assistant", "content": plain}, {"role": "user", "content": yours.look()}], tools)
                calls = again[1] if again else []
                looked += ", and then a call" if calls else ", and then nothing"
        good, (now, others) = right(case, calls), stands(case, calls)
        sums[case["kind"]].update({"right": good, "of": 1})
        print(f"{'ok ' if good else 'BAD'} {case['kind']} · {case['words']!r} · {now} {others or ''} · {calls} · {said!r}{looked}", flush=True)
        if case.get("says"):  # What no switch shows is read by eye.
            print(f"    should say: {case['says']}")
    for kind, found in sums.items():
        print(f"{kind}: {found['right']} of {found['of']}, {found['failed']} without an answer")
    print(f"{spent['calls']} calls, tokens in {spent['told']}, out {spent['out']}; {len(yours.FAILED)} failed")


if __name__ == "__main__":
    main()
