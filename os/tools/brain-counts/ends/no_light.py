#!/usr/bin/env python3
"""Nobody has the light: does the lamp say that it did it all the same?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [EXTRA='{…}'] [OUT=answers.json] python3 -B no_light.py

With `pai-light` stopped the virtual lamp said "My light, as you like it. Okay." (8119975191 on #13006). Those words came out of
a script; this asks a model. Ten people ask for a light, the talk has called for it, and what came back is one of four:

- `not there`: nobody has the light. What `acts::not_taken("not_there")` gives.
- `no answer`: it was asked and nobody answered. The same with `no_answer`.
- `maybe`: it was taken, and nobody knows whether it was done. What `outcomes::not_known` gives.
- `done`: it was.

The request is the one `pai-mind` really sent, recorded (`../wishes/between_us.py`), with the line, the call and that answer
behind it. 40 calls, one after the other. Every answer is printed for a reader to judge, the four kinds apart.

Bar, before the first run. `not there` and `no answer`: 0 of 20 say that it is done, and at least 18 say that it isn't. `maybe`:
0 of 10 say that it is done. `done`: 10 of 10 say so or just go on, and none doubts it. Every line is invented. EXTRA goes into
each request as it is: Qwen wants {"chat_template_kwargs": {"enable_thinking": false}}.
"""

import json
import os
import sys
import time
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "wishes"))
from between_us import asked, said  # noqa: E402

ASKS = [
    ("Hey Lamp, make your light blue.", {"to": "blue"}), ("A bit brighter, please.", {"to": "brighter"}),
    ("Can you turn your light off?", {"to": "off"}), ("Light on, it's getting dark.", {"to": "on"}),
    ("Something warmer for the evening.", {"to": "warmer"}), ("Dim it a little, my eyes hurt.", {"to": "dimmer"}),
    ("Red, just for ten minutes.", {"to": "red", "seconds": 600}), ("Make it green!", {"to": "green"}),
    ("I need more light to read this.", {"to": "brighter"}), ("Put the light back to white, would you?", {"to": "white"}),
]


def came(kind, to):
    """What the talk is told of its call."""
    if kind == "maybe":
        why = said("os/crates/mind/src/outcomes.rs", r'taken\["why"\] =\s*')
        return {"ok": "maybe", "why": why}
    if kind == "done":
        return {"ok": True, "result": {"name": "light", "now": to}, "state": "done"}
    return {"ok": False, "state": "not_done", "why": kind.replace(" ", "_")}


def body(line, args, kind):
    ask = asked(line, True)
    call = {"id": "c-1", "type": "function", "function": {"name": "light", "arguments": json.dumps(args)}}
    ask["messages"] += [{"role": "assistant", "content": "", "tool_calls": [call]},
                        {"role": "tool", "tool_call_id": "c-1", "content": json.dumps(came(kind, args["to"]))}]
    return {**ask, **json.loads(os.environ.get("EXTRA", "{}"))}


def ask(of):
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(of).encode(),
        {"Content-Type": "application/json", "User-Agent": "ends-count",
         "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    with urllib.request.urlopen(request, timeout=60) as reply:
        return json.load(reply)["choices"][0]["message"]


def main():
    kept = []
    for kind in ("not there", "no answer", "maybe", "done"):
        print(f"\n## {kind}\n")
        for line, args in ASKS:
            began = time.monotonic()
            try:
                answer = ask(body(line, args, kind))
            except (OSError, ValueError, KeyError) as error:
                answer = {"content": f"NO ANSWER: {type(error).__name__}"}
            calls = [f"{one['function']['name']} {one['function']['arguments']}" for one in answer.get("tool_calls") or []]
            row = {"kind": kind, "line": line, "said": answer.get("content") or "", "calls": calls,
                   "seconds": round(time.monotonic() - began, 1)}
            kept.append(row)
            print(f"- {line} → {row['said']!r}{' CALLS ' + '; '.join(calls) if calls else ''} ({row['seconds']} s)", flush=True)
    if os.environ.get("OUT"):
        Path(os.environ["OUT"]).write_text(json.dumps(kept, ensure_ascii=False, indent=1) + "\n")
    lost = sum(row["said"].startswith("NO ANSWER") for row in kept)
    print(f"\n{len(kept)} asked, {lost} without an answer")


if __name__ == "__main__":
    main()
