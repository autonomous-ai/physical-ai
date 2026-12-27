"""Repeat both sets with shorter shared functions. No new words or executed tools.

Same 44 functions as opening.py, same opening without the arm paragraph.
The 40 shared functions take Bench M2's short definitions at e8001256ff.
The four skill functions absent from that capture keep their own definitions.
Welcome's put() supplies the same installed skill list in turn_skills on both.
"""
import argparse
import json
import os
from pathlib import Path
import runpy

HERE = Path(__file__).resolve().parent
paired = runpy.run_path(str(HERE / "opening.py"))


def inputs():
    systems, before, _ = paired["inputs"]()
    short = json.loads((HERE / "functions-short.json").read_text())
    changed = {f["function"]["name"]: f for f in short}
    common = runpy.run_path(str(HERE.parent / "by_itself/by_itself.py"))
    source = json.loads((HERE / "talk.json").read_text())
    installed = {f["function"]["name"] for f in source["tools"]} - changed.keys()
    assert installed == {"prepare_to_unplug", "lamp_help", "light_scene", "point_light"}
    selected = [changed.get(f["function"]["name"], f) for f in source["tools"]]
    body = common["put"](dict(messages=[dict(role="system", content=source["system"])],
                              tools=selected), "", True, {})
    tools = body["tools"]
    for f in tools:
        if f["function"]["name"] == "web_search":
            f["function"]["name"] = "look_up_web"
    assert [t["function"]["name"] for t in tools] == [t["function"]["name"] for t in before]
    assert body["messages"][0]["content"] == systems["before"]
    controls = runpy.run_path(str(HERE / "count.py"))["CONTROLS"]
    cases = [(name + "-" + want, words) for name, kinds in controls.items() for want, words in kinds]
    for file, prefix in [("trial", "asks5"), ("previous", "asks3")]:
        for line in (HERE / (file + ".jsonl")).read_text().splitlines():
            item = json.loads(line)
            cases.append((f"{prefix}-{item['n']}", item["said"]))
    return systems["before"], tools, cases


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    system, tools, cases = inputs()
    assert len(cases) == len({n for n, _ in cases}) == 50 and len(tools) == 44
    print(len(cases), "lines,", len(tools), "functions")
    paired["check"](tools)
    if args.check:
        return
    model, base = next(row.split()[1:3] for row in (HERE.parents[2] / "deploy/robots/lamp/models").read_text().splitlines()
                       if row.startswith("pai-thought "))
    url = os.environ.get("URL", base).rstrip("/") + "/chat/completions"
    key = os.environ.get("KEY") or os.environ["LAMP_SENSOR_RELAY_KEY"]

    def send(body):
        return paired["LIGHT"]["ask"](url, key, dict(body, model=os.environ.get("MODEL", model)))

    total = failed = 0
    for n, line in cases:
        for step, answer in enumerate(paired["ask_line"](send, system, tools, line), 1):
            print(json.dumps(dict(n=n, step=step, **answer), ensure_ascii=False), flush=True)
            total += 1
            failed += "error" in answer
            if total == 120 or failed == 2:
                print("Stopped at", total, "requests,", failed, "errors")
                return


if __name__ == "__main__":
    main()
