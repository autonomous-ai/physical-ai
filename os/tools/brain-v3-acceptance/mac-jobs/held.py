"""Twenty fictional pairs of jobs. Print inputs only. No tools or model calls."""

import copy
import json

from late import TASKS, requests


def pairs():
    for body, first, second in zip(requests(), TASKS, TASKS[1:] + TASKS[:1], strict=True):
        messages = body["messages"]
        system, _, assistant, result = messages
        assert system["content"].count(first) == 2
        system["content"] = system["content"].replace(first, f"{first} and {second}")
        new = copy.deepcopy(assistant)
        call = new["tool_calls"][0]
        call["id"] = "call_2_0"
        assert call["id"] != result["tool_call_id"]
        call["function"]["arguments"] = json.dumps(
            {"on": "office", "task": second}, separators=(",", ":")
        )
        held = {
            "ok": False,
            "why": "earlier_start_unconfirmed",
            "state": "not_sent",
            "now": "This request was not handed over because the earlier start is still unconfirmed.",
        }
        messages.extend(
            [
                new,
                {
                    "role": "tool",
                    "tool_call_id": call["id"],
                    "content": json.dumps(held, sort_keys=True, separators=(",", ":")),
                },
            ]
        )
        yield body


if __name__ == "__main__":
    for request in pairs():
        print(json.dumps(request, ensure_ascii=False))
