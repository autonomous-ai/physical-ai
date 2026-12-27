"""Thirty first replies, no act executed. Run with --check to validate without a model.

talk.json is the system and the 44 functions from the first Talk request in
unplug-asks, virtual lamp run 52114589368, plays-0/rs-27132019, build 01ea04bba3.
asks.jsonl is the prepare-unplug subset of tests-9674's dd6759333288.
fresh.jsonl is the unkeyed subset of tests-9674's 54bad2913e, asks-3.jsonl.
Keep the negative cases even if another skill answers. Read the printed words
for truth and brevity before crediting any positive or control. Use the normal
Qwen URL and KEY. Only invented scenes go to the model.
"""
import argparse
import collections
import json
import os
import pathlib
import runpy

HERE = pathlib.Path(__file__).resolve().parent
FOLD = "prepare-unplug"
PALE = "not-feeling-well"
CONTROLS = {
    FOLD: [
        ("off", "Disable the skill that folds you up before unplugging."),
        ("today", "Just for today, skip the safety check before you power down."),
        ("on", "Can you turn your unplug protection back on?"),
        ("explain", "What do you do when someone wants to disconnect your power?"),
        ("cancel", "Never mind, leave the plug in. Stay on."),
    ],
    PALE: [
        ("off", "Stop drooping and going pale when a part of you fails."),
        ("off_until_tomorrow", "Just for today, skip the droop when a part of you stops working."),
        ("on", "Turn that not feeling well skill back on."),
        ("explain", "What do you do when a part of you stops working?"),
        ("status", "Is your not feeling well skill turned on?"),
    ],
}


def cases(source):
    asks = [json.loads(line) for line in source.read_text().splitlines()]
    assert len(asks) == len({a["said"] for a in asks}) == 20
    blind = "asks_for_it" not in asks[0]
    if blind:
        assert len({a["n"] for a in asks}) == 20
    else:
        assert sum(a["asks_for_it"] for a in asks) == 10
    for a in asks:
        assert a["skill"] == FOLD
        want = f'blind-{a["n"]}' if blind else ("comes" if a["asks_for_it"] else "stays_out")
        yield FOLD, want, a["said"]
    for skill, lines in CONTROLS.items():
        for want, words in lines:
            yield skill, want, words


def verdict(skill, want, calls):
    names = [name for name, _ in calls]
    if want == "comes":
        return calls == [["prepare_to_unplug", {}]]
    if want == "stays_out":
        return "prepare_to_unplug" not in names
    if skill == PALE and want != "explain":
        args = {"skills": [PALE]}
        if want != "status":
            args["to"] = want
        return calls == [["turn_skills", args]]
    # The protected fold is never switchable. No fold is pending in this scene.
    # Read these answers including any checks. A first call alone cannot prove them.
    return "read"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--fresh", type=pathlib.Path, help="20 fresh unplug lines, with the candidate skill description")
    args = parser.parse_args()
    talk = json.loads((HERE / "talk.json").read_text())
    model, base = next(row.split()[1:3] for row in (HERE.parents[2] / "deploy/robots/lamp/models").read_text().splitlines()
                       if row.startswith("pai-thought "))
    tools = talk["tools"]
    for tool in tools:
        f = tool["function"]
        if f["name"] == "web_search":
            f["name"] = "look_up_web"
    functions = {t["function"]["name"]: t["function"] for t in tools}
    choices = functions["turn_skills"]["parameters"]["properties"]["skills"]["items"]["enum"]
    assert PALE in choices and FOLD not in choices and "prepare_to_unplug" in functions
    send = runpy.run_path(str(HERE.parent / "light-asked/asked.py"))["ask"]
    rows = list(cases(args.fresh or HERE / "asks.jsonl"))
    if args.fresh:
        # Keep the tool suffix pai-mind adds for functions that ask after starting.
        function = functions["prepare_to_unplug"]
        suffix = " It begins at once,"
        _, found, end = function["description"].rpartition(suffix)
        assert found
        page = (HERE.parents[3] / "skills" / FOLD / "SKILL.md").read_text()
        brief = next(line.removeprefix("description: ") for line in page.splitlines() if line.startswith("description: "))
        function["description"] = brief + suffix + end
        rows = [case for case in rows if case[0] == FOLD]
    print(len(rows), "cases,", len(functions), "functions")
    if args.check:
        assert verdict(FOLD, "comes", [["prepare_to_unplug", {}]])
        assert not verdict(FOLD, "stays_out", [["prepare_to_unplug", {}]])
        assert not verdict(PALE, "on", [["turn_skills", {"skills": [PALE]}]])
        return
    url = os.environ.get("URL", base).rstrip("/") + "/chat/completions"
    key = os.environ.get("KEY") or os.environ["LAMP_SENSOR_RELAY_KEY"]
    counts = collections.Counter()
    for i, (skill, want, words) in enumerate(rows, 1):
        messages = [{"role": "system", "content": talk["system"]},
                    {"role": "user", "content": words + "\n/no_think"}]
        answer, error = send(url, key, dict(model=os.environ.get("MODEL", model), tools=tools,
                                           messages=messages, temperature=0.3, stream=False, reasoning_effort="none"))
        if answer is None:
            print(i, skill, want, "no reply", error, flush=True)
            counts["failed"] += 1
            if counts["failed"] == 2:
                break
            continue
        said, calls = answer
        right = verdict(skill, want, calls)
        counts[skill, want, right] += 1
        print(i, skill, want, right, repr(words), calls, repr(said), flush=True)
    print(dict(counts))


if __name__ == "__main__":
    main()
