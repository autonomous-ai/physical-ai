"""The same ten invented hours twice, with the date described by recall (#12992).

Run recall_day.py dry offline. For the assigned Qwen slot only, recall_day.py
uses look_recall's route and limits. At most 60 calls for the 20 cases plus
a small health check after an isolated timeout. A refusal ends the count.
Score a correct day requested AND the words of the answer. Print every case.
The synthetic result is given only on the date, as in look_recall.py. This
tests how the talk asks and answers, not the database's search quality.
"""
import json
import sys
import time
import urllib.error

import look_recall as base

DESCRIPTION = (
    "Think back, when what someone asks about isn't in what you were told here: "
    "what they said, what you answered, what you did together, how a day was. Words search what "
    "was said. To find what happened at a particular time, give its date in the 'from' field. "
    "Each exchange comes back with its time when known."
)
BEFORE = [
    {"role": "user", "content": "What day is it today?"},
    {"role": "assistant", "content": "It's Sunday, the twenty-seventh of December."},
]
TODAY = "2026-12-27"


def sunday(s):
    # Keep the fixture's "today" consistent with the shared preceding exchange.
    return (s.replace("Saturday 26 December", "Sunday 27 December")
             .replace("Friday 25 December", "Saturday 26 December")
             .replace("2026-12-26", TODAY))


def right_day(name, args):
    if name != "recall":
        return False
    try:
        fields = json.loads(args)
    except ValueError:
        return False
    if not isinstance(fields, dict):
        return False
    start = fields.get("from") or fields.get("to")
    return start == TODAY and (fields.get("to") or start) == TODAY


def came(name, args):
    if name != "recall":
        return {"ok": True, "state": "done"}
    if right_day(name, args):
        return base.K["recall"]
    return {"ok": False, "why": "nothing_found"}


def run():
    original = base.post
    base.post = lambda system, messages: original(system, BEFORE + messages)
    base.came = came
    base.K["system"] = sunday(base.K["system"])
    base.K["recall"] = json.loads(sunday(json.dumps(base.K["recall"])))
    recall, = (t["function"] for t in base.TOOLS if t["function"]["name"] == "recall")
    recall["description"] = DESCRIPTION
    cases = base.K["cases"] * 2
    assert len(cases) == 20
    if sys.argv[1:] == ["dry"]:
        assert TODAY in base.K["system"]
        assert "Sunday 27 December" in str(base.K["recall"])
        assert right_day("recall", json.dumps({"from": TODAY}))
        assert not right_day("recall", '{"words":"00:44"}')
        assert not right_day("recall", '{"from":"2026-12-26"}')
        print("20 invented questions, prior exchange and Sunday date checked. No calls.")
        return
    if sys.argv[1:]:
        raise SystemExit("usage: recall_day.py [dry]")
    correct = dated = finished = 0
    try:
        for n, case in enumerate(cases, 1):
            line = case["line"]
            try:
                said, calls = base.post(base.K["system"], [base.user(line)])
                path = "direct"
                if not any(name == "recall" for name, _ in calls):
                    path = "look"
                    calls = base.look(base.K["system"], line, said, "A")
                answer = ""
                if any(name == "recall" for name, _ in calls):
                    answer = base.told_then(line, said, calls)
                day = any(right_day(*call) for call in calls)
                right = day and all(w in answer.lower() for w in case["right"].split())
                print(n, path, line, said, calls, answer, "right", right, flush=True)
                correct += right
                dated += day
                finished += 1
            except (TimeoutError, urllib.error.URLError) as exc:
                if not isinstance(exc, TimeoutError) and not isinstance(exc.reason, TimeoutError):
                    raise
                print(n, "timeout, counted apart", flush=True)
                time.sleep(60)
                original("Answer briefly.", [base.user("What is two plus two?")])
    except (OSError, ValueError, KeyError) as exc:
        print("stopped", type(exc).__name__)
    print("finished", finished, "dated", dated, "right", correct, "of", len(cases))


if __name__ == "__main__":
    run()
