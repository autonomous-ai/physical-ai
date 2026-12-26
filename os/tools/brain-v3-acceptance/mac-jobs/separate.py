"""Isolate the held reply. Describe the duplicate risk without offering a retry."""
import json

from outcomes import cases


def separate():
    for body in cases():
        result = body["messages"][-1]
        held = json.loads(result["content"])
        held["earlier"]["retry_risk"] = "The same job could run twice."
        held["queued"] = False
        held["now"] = (
            "I tried only the earlier request. Its start is unknown. "
            "Repeating it could run it twice. I did not send this job. "
            "It is not in a queue. Nothing will retry automatically."
        )
        result["content"] = json.dumps(held, sort_keys=True, separators=(",", ":"))
        yield body


if __name__ == "__main__":
    for request in separate():
        print(json.dumps(request, ensure_ascii=False))
