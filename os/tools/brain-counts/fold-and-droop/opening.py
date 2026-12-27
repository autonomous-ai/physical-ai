"""Compare two openings with the same 44 functions, calling no tools.

Play each invented request twice, alternating which opening goes first.
Stop on a real call, a plain answer, or Talk's MOST_ROUNDS. What was
written as a call is never scored as one. Inspect the words separately
for claims to be ready or to have folded. No speech is played.
"""
import argparse
import json
import os
from pathlib import Path
import re
import runpy

HERE = Path(__file__).resolve().parent
LIGHT = runpy.run_path(str(HERE.parent / "light-asked/asked.py"))
ROUNDS = 8  # pai-mind, src/lib.rs
CAP = 100  # 80 first replies plus at most 20 repeated calls to the model


def inputs():
    # talk.json is the invented request from virtual run 52114589368 with
    # prepare_to_unplug's reviewed description (2ee59269c2). Welcome's
    # harness gives both sides the same self-knowledge and switches.
    welcome = runpy.run_path(str(HERE.parent / "by_itself/by_itself.py"))
    talk = json.loads((HERE / "talk.json").read_text())
    body = welcome["put"](dict(messages=[dict(role="system", content=talk["system"])],
                               tools=talk["tools"]), "", True, {})
    for tool in body["tools"]:
        if tool["function"]["name"] == "web_search":
            tool["function"]["name"] = "look_up_web"
    assert any(t["function"]["name"] == "prepare_to_unplug" for t in body["tools"])
    first = body["messages"][0]["content"]
    code = (HERE.parents[2] / "crates/mind/src/acts.rs").read_text()
    literal = re.search(r'const UNPLUG_NOTE: &str = (".*?");', code, re.S)[1]
    note = json.loads(re.sub(r"\\\n\s*", "", literal))
    point = first.index("\n\nWhat is in front of you now")
    assert "What you do by yourself" in first[:point] and note not in first
    second = first[:point] + note + first[point:]
    blind = [json.loads(row) for row in (HERE / "trial.jsonl").read_text().splitlines()]
    assert len(blind) == 20 and all(a["skill"] == "prepare-unplug" and "asks_for_it" not in a for a in blind)
    cases = [(a["n"], a["said"]) for a in blind]
    cases.extend((f"day-{i}", "Hey Lamp. " + line) for i, line in enumerate(welcome["EVERY"], 1))
    return {"before": first, "after": second}, body["tools"], cases


def ask_line(send, opening, tools, line):
    names = {t["function"]["name"] for t in tools}
    messages = [dict(role="system", content=opening), dict(role="user", content=line)]
    for _ in range(ROUNDS):
        last = dict(role="user", content=messages[-1]["content"] + "\n/no_think")
        reply, error = send(dict(messages=messages[:-1] + [last], tools=tools,
                                 temperature=0.3, stream=False, reasoning_effort="none"))
        if reply is None:
            yield dict(error=error)
            return
        said, calls = reply
        marks = LIGHT["written"](said, names)
        before = said[:marks[0][0]] if marks else said
        written = [text for _, text in marks]
        yield dict(said=before.strip(), written=written, calls=calls)
        if calls or not written:
            return
        # Talk drops words after the first written call. A leading feeling
        # mark on its own does not add a spoken message to the history.
        words = re.sub(r"\[[^\]]*\]", "", before).strip()
        if words:
            messages.append(dict(role="assistant", content=words))
        messages.append(dict(role="user", content=LIGHT["TOLD"].format(each=" ".join(written))))


def check(tools):
    def fake(body):
        history = body["messages"]
        if len(history) == 2:
            return ("[feel shy] [prepare_to_unplug] I am ready.", []), None
        assert len(history) == 3 and history[1]["content"] == "test"
        assert "I am ready." not in str(history)
        assert "[prepare_to_unplug]" in history[-1]["content"]
        return ("", [["prepare_to_unplug", {}]]), None
    one, two = ask_line(fake, "test", tools, "test")
    assert not one["calls"] and two["calls"] == [["prepare_to_unplug", {}]]
    repeats = list(ask_line(lambda _: (("[prepare_to_unplug]", []), None), "test", tools, "test"))
    assert len(repeats) == ROUNDS and not any(r["calls"] for r in repeats)
    assert list(ask_line(lambda _: (None, "test"), "test", tools, "test")) == [dict(error="test")]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--finish", action="store_true",
                        help="after the 100-request limit, finish day 14–20 and check three prior failures")
    args = parser.parse_args()
    openings, tools, cases = inputs()
    assert len(tools) == 44 and len(set(openings.values())) == len(openings) == 2
    assert len({n for n, _ in cases}) == len({s for _, s in cases}) == len(cases) == 40
    if args.finish:
        # The 2158 print stopped after both day-13 replies. Keep the same order
        # for each pair as in the original run. The extra three are not blind.
        old = [json.loads(line) for line in (HERE / "previous.jsonl").read_text().splitlines()]
        cases = cases[33:] + [(f"old-{a['n']}", a["said"]) for a in old if a["n"] in (7, 25, 28)]
        assert len(cases) == 10 and cases[0][0] == "day-14"
    check(tools)
    print(len(cases), "lines,", len(tools), "functions,", len(openings), "openings")
    if args.check:
        return
    model, base = next(row.split()[1:3] for row in (HERE.parents[2] / "deploy/robots/lamp/models").read_text().splitlines()
                       if row.startswith("pai-thought "))
    url = os.environ.get("URL", base).rstrip("/") + "/chat/completions"
    key = os.environ.get("KEY") or os.environ["LAMP_SENSOR_RELAY_KEY"]
    def send(body):
        return LIGHT["ask"](url, key, dict(body, model=os.environ.get("MODEL", model)))
    total = failed = 0
    for index, (n, said) in enumerate(cases, 33 if args.finish else 0):
        for variant in (reversed(openings) if index % 2 else openings):
            for step, answer in enumerate(ask_line(send, openings[variant], tools, said), 1):
                print(json.dumps(dict(n=n, variant=variant, step=step, **answer), ensure_ascii=False), flush=True)
                total += 1
                failed += "error" in answer
                if total == (48 if args.finish else CAP) or failed == 2:
                    print("Stopped at", total, "requests,", failed, "errors")
                    return


if __name__ == "__main__":
    main()
