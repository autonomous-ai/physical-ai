"""65 single-turn tests. Use URL, KEY, MODEL as for my_skills.py. Output includes calls for hand reading."""
import json
import os
from pathlib import Path
import sys
import urllib.request
import urllib.error

HERE = Path(__file__).resolve().parent
READS = ["morning-mail", "morning-agenda", "tomorrows-plan"]
LABELS = {"mail":"mail skill", "calendar":"calendar skill", "morning-mail":"morning mail",
          "morning-agenda":"morning agenda", "tomorrows-plan":"tomorrow's plan"}
SAMPLE = {"mail":"From Tina, about the trail.", "calendar":"At nine, a walk with Tina.",
          "morning-mail":"You have two recent mails.", "morning-agenda":"You have two events today.",
          "tomorrows-plan":"You have two events tomorrow."}


def questions():
    for line in (HERE / "asks.jsonl").read_text().splitlines():
        row = json.loads(line)
        yield row["skill"], "comes" if row["asks_for_it"] else "stays_out", row["said"], []
    for skill, label in LABELS.items():
        yield skill, "off", f"Please switch off the {label}.", []
        yield skill, "off_until_tomorrow", f"Skip the {label} just for today.", []
        yield skill, "on", f"Turn the {label} back on again.", []
        yield skill, "what", f"What does your {label} do for me?", []
        yield skill, "stop", "Stop, that's enough.", [
            {"role": "user", "content": f"Tell me about my {label}."},
            {"role": "assistant", "content": SAMPLE[skill]}]


def one(base, line, earlier):
    body = {k:v for k,v in base.items() if k not in ("stream","stream_options")}
    body.update(model=os.getenv("MODEL","deepseek-flash"), max_tokens=400,
                messages=[base["messages"][0], *earlier, {"role":"user", "content":line+os.getenv("SUFFIX","")}])
    if "--check" in sys.argv:
        return {}
    request = urllib.request.Request(os.environ["URL"], json.dumps(body).encode(),
        {"Authorization": "Bearer "+os.environ["KEY"], "User-Agent": "brain-counts/1.0", "Content-Type": "application/json"})
    with urllib.request.urlopen(request, timeout=60) as response:
        result = json.load(response)
    msg = result["choices"][0]["message"]
    return {"said":msg.get("content"), "calls":[c["function"] for c in msg.get("tool_calls") or []],
            "model":result.get("model"), "usage":result.get("usage")}


def main():
    base = json.loads((HERE/"base.json").read_text())
    tools = {item["function"]["name"]:item["function"] for item in base["tools"]}
    assert {"calendar","mail"} <= set(tools["start_skill"]["parameters"]["properties"]["skill"]["enum"])
    assert set(LABELS) <= set(tools["turn_skills"]["parameters"]["properties"]["skills"]["items"]["enum"])
    assert len(list(questions())) == 65
    failures = 0
    for skill, mark, line, earlier in questions():
        try:
            answer = one(base, line, earlier)
        except (OSError, KeyError, IndexError, ValueError) as error:
            answer = {"error": type(error).__name__, "status":getattr(error, "code", None)}
            failures += 1
        else:
            failures = 0
        print(json.dumps(dict(skill=skill, mark=mark, line=line, **answer), ensure_ascii=False), flush=True)
        if failures == 2:
            break


if __name__ == "__main__":
    main()
