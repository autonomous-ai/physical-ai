"""Ask Qwen about the same virtual lamp, serially, without executing tools.

python3 -I round.py --check           validate fixtures offline
python3 -I round.py                   40 choices, 20 answers and 10 controls
python3 -I round.py --sources         just the original 40 with sources beside the camera facts
python3 -I round.py --verify          20 answers and 10 switches, revised notes, no actions
python3 -I round.py --catalog         40 choices with the two descriptions from b185511f55
python3 -I round.py --fresh FILE      only the fresh 40 choices

pages.json holds ten actual synthetic FAQ tool returns at a1b10ba2fd.
The Grok summaries are invented test data at the private reply boundary.
A completion gets its own tool result, no history from any other question.
Answers and switch intents need a human reading. No tool or xAI calls.
"""
import argparse
import json
import os
from pathlib import Path
import runpy

HERE = Path(__file__).resolve().parent
BASE = runpy.run_path(str(HERE / "count.py"))
GROK = [
    ("when is the library reopening", "The library says its main reading room reopens on Tuesday."),
    ("who won the game", "City Radio says the Owls beat the Foxes three to one."),
    ("what changed on the ferry route", "The port authority says ferries now depart from pier four."),
    ("is the launch still on", "The launch team on X says wind delayed takeoff until Friday."),
    ("how busy is the trail", "Hikers on X report thin crowds and muddy ground."),
    ("what is the museum showing", "The museum says it opened a ceramics exhibition."),
    ("what did the orchestra announce", "The orchestra says its Sunday concert is sold out."),
    ("what is the update on the bridge", "The county says only the eastbound lane has reopened."),
    ("what did the club post", "The chess club on X moved practice to room nine."),
    ("what time is the festival", "The festival organisers say gates open at noon. The first act starts at two."),
]
SWITCH = ["is {} on", "pause {} for today", "turn {} off", "turn {} back on",
          "what does your {} skill do"]


def trial(catalog=False):
    scene, original = BASE["inputs"]()
    variant = json.loads((HERE / ("catalog.json" if catalog else "trial.json")).read_text())
    for tool in scene["tools"]:
        fn = tool["function"]
        if fn["name"] in BASE["TARGET"].values():
            fn["description"] = variant[fn["name"]]
        if not catalog and fn["name"] == "lamp_help":
            fn["parameters"]["properties"]["topic"]["description"] = variant["topic"]
        if fn["name"] == "turn_skills":
            lines = fn["description"].splitlines()
            for skill, name in BASE["TARGET"].items():
                index, = [i for i, l in enumerate(lines) if l.startswith("- " + skill + ": ")]
                lines[index] = f"- {skill}: {variant[name]}"
            fn["description"] = "\n".join(lines)
    return scene, original


def after(name, args, result):
    call = dict(type="function", id="call_1_0",
                function=dict(name=name, arguments=json.dumps(args)))
    return [dict(role="assistant", content=None, tool_calls=[call]),
            dict(role="tool", tool_call_id=call["id"], content=json.dumps(result, ensure_ascii=False))]


def questions(cases, fresh):
    for row in cases:
        yield "choice", row["skill"], row["said"], [], row
    if fresh:
        return
    for words, topic, result in json.loads((HERE / "pages.json").read_text()):
        assert result["ok"] and result["state"] == "done"
        yield "answer", "faq", words, after("lamp_help", {"topic": topic}, result), None
    for question, summary in GROK:
        result = dict(ok=True, state="done", result={"quoted": [{"summary": summary}]},
                      next="Give a short spoken answer from Grok's quoted summary, naming sources in words.")
        yield "answer", "ask-grok", "ask Grok " + question + "?", after("ask_grok", {}, result), None
    for skill, name in [("faq", "lamp help"), ("ask-grok", "Ask Grok")]:
        for pattern in SWITCH:
            yield "switch", skill, pattern.format(name) + "?", [], None


FAQ_SOURCE = ("Your own product manual is available through lamp_help. The description of your body "
       "above is a sketch. When someone asks about you, your hardware, what you can do, "
       "how you work or what you keep, you open the manual before you answer. "
       "The manual covers this lamp alone.")
GROK_SOURCE = ("Asking Grok means calling ask_grok. It sends this question to a separate chatbot on "
        "the person's paid account. That's for asking Grok to answer. General news is available "
        "through web search. Questions about Grok itself are yours to answer.")


def verify():
    """Keep the original tools. Only the switch turns try the extra switch fact.

    FAQ uses the two revised paragraphs of 033b0a9ea6. Grok tries separating
    the reporter from the source in the handoff. Nothing here can run a tool.
    """
    for part, skill, words, messages, expected in questions([], False):
        if skill == "faq" and part == "answer":
            content = json.loads(messages[-1]["content"])
            for before, after in json.loads((HERE / "corrections.json").read_text()):
                content["next"] = content["next"].replace(before, after)
            messages[-1]["content"] = json.dumps(content, ensure_ascii=False)
        elif skill == "ask-grok" and part == "answer":
            content = json.loads(messages[-1]["content"])
            content["next"] = ("Grok collected these reports. The sources are the people or "
                               "organisations named in the summary. Give their names with the "
                               "facts in a short spoken answer.")
            messages[-1]["content"] = json.dumps(content, ensure_ascii=False)
        yield part, skill, words, messages, expected


SWITCH_FACT = ("The switches read and changed by turn_skills belong to skills you start "
               "when asked as well as ones you start on your own. The skills program "
               "returns the actual state. A spoken promise leaves it unchanged.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    option = parser.add_mutually_exclusive_group()
    option.add_argument("--fresh", type=Path)
    option.add_argument("--sources", action="store_true")
    option.add_argument("--verify", action="store_true")
    option.add_argument("--catalog", action="store_true")
    args = parser.parse_args()
    if args.sources or args.verify:
        scene, cases = BASE["inputs"]()
        scene["system"] += "\n\n" + FAQ_SOURCE + "\n" + GROK_SOURCE
    else:
        scene, cases = trial(args.catalog)
    if args.fresh:
        prev = {r["said"] for r in cases}
        cases = [r for r in map(json.loads, args.fresh.read_text().splitlines())
                 if r["skill"] in BASE["TARGET"]]
        assert not prev.intersection(r["said"] for r in cases)
    assert len({r["said"] for r in cases}) == 40
    assert all(sum(r["skill"] == s and r["asks_for_it"] is a for r in cases) == 10
               for s in BASE["TARGET"] for a in (True, False))
    choices_only = args.sources or args.catalog or args.fresh
    if args.verify:
        runs = list(verify())
        assert len(runs) == 30
        for before, after in json.loads((HERE / "corrections.json").read_text()):
            replies = [json.loads(m[-1]["content"])["next"] for _, _, _, m, _ in runs if m]
            assert sum(after in reply for reply in replies) == 1
            assert not any(before in reply for reply in replies)
    else:
        runs = list(questions(cases, choices_only))
        assert len(runs) == (40 if choices_only else 70)
    if args.check:
        print(len(runs), "questions,", len(scene["tools"]), "tools, 0 requests")
        return 0
    models = HERE.parents[2] / "deploy/robots/lamp/models"
    _, default, base = next(l.split()[:3] for l in models.read_text().splitlines()
                            if l.startswith("pai-thought "))
    url = os.getenv("URL") or os.getenv("LAMP_SENSOR_RELAY_BASE", base).rstrip("/") + "/chat/completions"
    key = os.getenv("KEY") or os.environ["LAMP_SENSOR_RELAY_KEY"]
    model = os.getenv("MODEL", default)
    failed = 0
    for i, (part, skill, words, messages, expected) in enumerate(runs, 1):
        prompt = scene
        if args.verify and part == "switch":
            prompt = dict(scene, system=scene["system"] + "\n" + SWITCH_FACT)
        record = dict(i=i, part=part, skill=skill, said=words)
        try:
            seen, message = BASE["ask"](prompt, words, url, key, model, 60 if i == 1 else 20, messages)
            record.update(model=seen, text=message.get("content"), calls=message.get("tool_calls") or [])
            if expected:
                record.update(want=expected["asks_for_it"], hit=BASE["count_as"](message, expected)[1])
        except (OSError, KeyError, IndexError, TypeError, ValueError, AttributeError) as exc:
            failed += 1
            print(json.dumps(dict(record, error=type(exc).__name__)), flush=True)
            if failed == 2 or getattr(exc, "code", None) in (401, 403):
                return 1
        else:
            failed = 0
            print(json.dumps(record, ensure_ascii=False), flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
