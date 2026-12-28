#!/usr/bin/env python3
"""When does `tomorrows-plan` come: today's sentence against another, each moment asked with both, one after the other.

    python3 -B evening.py check          asks nobody: the calls, and that today's sentence stands in the question
    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B evening.py run OUT.jsonl

Its twenty of `moments.jsonl`, on which the other sentence was written, so they are the weaker half; twelve of `evening.jsonl`, written by the same
hand, but after it; and the evenings due for `wind-down`, which it could take away. All of it is invented."""
import json
import re
import sys

import every_skill as every

SKILL = "tomorrows-plan"
NEW = ("Reads out tomorrow's Google Calendar so that they needn't look it up, for the person it lives with when they stop work for the day or have "
       "tomorrow on their mind.")


def told(question, other):
    """The skills' list as the thinking has it, with this skill's line another's."""
    was = re.search(rf"(?m)^- {SKILL}: (.*)$", question)
    assert was, "the skill isn't in the list"
    return question.replace(was[0], f"- {SKILL}: {NEW}") if other else question


def main(mode, out=None):
    question = every.kept()["question"]
    known = [row for row in every.rows("moments.jsonl") if row["skill"] == SKILL]
    beside = [row for row in every.rows("moments.jsonl") if row["skill"] == "wind-down" and row["due"]]
    moments = [("known", row) for row in known] + [("fresh", row) for row in every.rows("evening.jsonl")] + [("wind-down", row) for row in beside]
    assert told(question, True) != told(question, False)
    print(f"{len(moments)} moments, {2 * len(moments)} calls")
    if mode == "check":
        return
    lane, count = every.Lane(), {}
    with open(out, "a", encoding="utf-8") as file:
        for which, row in moments:
            for other in (False, True):
                system = every.when_done(told(question, other), row.get("did", ()))
                answer = lane.ask([{"role": "system", "content": system}, {"role": "user", "content": row["moment"]}], thinks=True)
                if not answer:
                    continue
                found = re.match(r"\W*([\w-]*)", answer[0])[1].lower()
                good = found in row["right"] if row["due"] else found != row["skill"]
                key = (which, "comes" if row["due"] else "stays out", "new" if other else "today")
                had = count.setdefault(key, [0, 0])
                had[0] += good
                had[1] += 1
                file.write(json.dumps({"key": key, "good": good, "from": row["from"], "said": answer[0]}, ensure_ascii=False) + "\n")
                print(f"{'ok ' if good else 'NO '} {' · '.join(key)} · {row['from']} · {answer[0][:220]!r}", flush=True)
    for key, (good, of) in sorted(count.items()):
        print(f"{' · '.join(key)}: {good} of {of}")
    print(f"USED {dict(lane.used)}. Asked with a little thinking, as on the lamp.")


if __name__ == "__main__":
    main(*sys.argv[1:])
