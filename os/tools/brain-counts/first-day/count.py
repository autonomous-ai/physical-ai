"""Count only the first tool choice, with no action or service calls.

python3 -I count.py --check           offline fixture and scoring checks
python3 -I count.py                   40 requests, serial, LAMP_SENSOR_RELAY_KEY
URL (complete chat/completions URL), KEY, MODEL override the team's Qwen.

asks.jsonl is the unedited faq/ask-grok subset of tests-9674's dd67593332.
simulated.json is the first fresh virtual talk request from a1b10ba2fd,
with Ask Grok installed. Only the synthetic system, tools and temperature
are kept. Each question stands alone. Expected labels never go to the model.
"""
import argparse
import collections
import json
import os
from pathlib import Path
import urllib.error
import urllib.request

HERE = Path(__file__).resolve().parent
TARGET = {"faq": "lamp_help", "ask-grok": "ask_grok"}


def count_as(message, row):
    names = [c["function"]["name"] for c in message.get("tool_calls") or []]
    hits = names.count(TARGET[row["skill"]])
    return names, hits == int(row["asks_for_it"])


def inputs():
    scene = json.loads((HERE / "simulated.json").read_text())
    cases = [json.loads(line) for line in (HERE / "asks.jsonl").read_text().splitlines()]
    sizes = collections.Counter((r["skill"], r["asks_for_it"]) for r in cases)
    assert sizes == {(s, wanted): 10 for s in TARGET for wanted in (False, True)}
    assert len({r["said"] for r in cases}) == 40
    # Qwen's server reserves web_search. Keep that competing choice available.
    for tool in scene["tools"]:
        if tool["function"]["name"] == "web_search":
            tool["function"]["name"] = "look_up_on_the_web"
    names = {t["function"]["name"] for t in scene["tools"]}
    assert names.issuperset(TARGET.values()) and len(names) == 45
    return scene, cases


def ask(scene, words, url, key, model, timeout, continuation=()):
    body = dict(model=model, stream=False, reasoning_effort="none", max_tokens=400,
                tools=scene["tools"], temperature=scene["temperature"],
                messages=[{"role": "system", "content": scene["system"]},
                          {"role": "user", "content": "Hey Lamp, " + words}, *continuation])
    request = urllib.request.Request(url, json.dumps(body).encode(), {
        "Content-Type": "application/json", "Authorization": "Bearer " + key,
        "User-Agent": "brain-counts/1.0"})
    with urllib.request.urlopen(request, timeout=timeout) as answer:
        reply = json.load(answer)
    choice = reply["choices"][0]
    message = choice["message"]
    if (message.get("refusal") or choice.get("finish_reason") in ("length", "content_filter")
            or not (message.get("tool_calls") or (message.get("content") or "").strip())):
        raise ValueError("no complete choice")
    return reply.get("model", "unknown"), message


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    scene, cases = inputs()
    if args.check:
        for row in cases:
            call = {"function": {"name": TARGET[row["skill"]]}}
            for n in (0, 1, 2):
                assert count_as({"tool_calls": [call] * n}, row)[1] == (n == int(row["asks_for_it"]))
        print("40 independent lines, 45 tools, scoring checks passed, 0 calls")
        return 0
    models = HERE.parents[2] / "deploy/robots/lamp/models"
    _, default, base = next(l.split()[:3] for l in models.read_text().splitlines()
                            if l.startswith("pai-thought "))
    url = os.getenv("URL") or os.getenv("LAMP_SENSOR_RELAY_BASE", base).rstrip("/") + "/chat/completions"
    key = os.getenv("KEY") or os.environ["LAMP_SENSOR_RELAY_KEY"]
    model = os.getenv("MODEL", default)
    stats = {s: {"comes": [0, 0], "stays_out": [0, 0]} for s in TARGET}
    failures = consecutive = 0
    for i, row in enumerate(cases, 1):
        skill = row["skill"]
        part = "comes" if row["asks_for_it"] else "stays_out"
        try:
            seen, reply = ask(scene, row["said"], url, key, model, 60 if i == 1 else 20)
            names, right = count_as(reply, row)
        except (OSError, KeyError, IndexError, TypeError, ValueError, AttributeError) as error:
            print(i, skill, part, "unscored", type(error).__name__, getattr(error, "code", ""), flush=True)
            consecutive += 1
            failures += 1
            if consecutive == 2 or getattr(error, "code", None) in (401, 403):
                break
            continue
        consecutive = 0
        result = stats[skill][part]
        result[0] += int(right)
        result[1] += 1
        print(i, skill, part, seen, "OK" if right else "MISS", names, row["said"], flush=True)
    print(json.dumps({"scores": stats, "calls": i, "unscored": failures, "not_run": len(cases)-i}))
    return int(failures > 0)


if __name__ == "__main__":
    raise SystemExit(main())
