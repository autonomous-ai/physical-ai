"""A proposed tool description and paired result. Generate model inputs offline."""

import json

from held import pairs

BEFORE = "It starts at once: say in a few words what your agent is doing."
AFTER = (
    "Tell the person briefly what happened to each request, from its own result. "
    "Only started confirms a start. Unconfirmed means you don't know. "
    "Not sent means the request stayed here."
)


def cases():
    for body in pairs():
        (start,) = (
            t["function"] for t in body["tools"] if t["function"]["name"] == "start_agent_task"
        )
        assert BEFORE in start["description"]
        start["description"] = start["description"].replace(BEFORE, AFTER)
        messages = body["messages"]

        def work(i, messages=messages):
            return json.loads(messages[i]["tool_calls"][0]["function"]["arguments"])["task"]

        held = json.loads(messages[5]["content"])
        held["earlier"] = {"task": work(2), "state": "unconfirmed"}
        held["task"] = work(4)
        held["retry_scheduled"] = False
        held["now"] = (
            "I don't know if the earlier job started. I did not send this request. "
            "It won't be sent later unless the person asks again."
        )
        messages[5]["content"] = json.dumps(held, sort_keys=True, separators=(",", ":"))
        yield body


if __name__ == "__main__":
    for request in cases():
        print(json.dumps(request, ensure_ascii=False))
