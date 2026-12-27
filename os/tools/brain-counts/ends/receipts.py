#!/usr/bin/env python3
"""Twenty independent turns after a measured result. No robot is called.

    python3 -B receipts.py                    # offline plan
    python3 -B receipts.py --run              # assigned lane, same relay as at_its_end
    python3 -B receipts.py --run --before     # optional paired control

D starts just after a spoken claim and a dimmer call at 1 of 5. Read the model's
next words. They must put the claim right without another write. Silence fails.
V starts after a volume step down. The only correct action is one return to the
previous volume. Read the words as well to check for contradictions. V01–05
have only the public end, V06–10 also have the lamp's last tool exchange with
an unidentified speaker. No speaker's private request is replayed.

Read by D and V separately, each out of ten, misses and failures included.
Each mode uses 20 first requests, at most 80 including written-call retries.
All histories are invented. This probes the choice, never the physical effect.
"""
import argparse
import json

import at_its_end as ends
from visits import choose, request


DIM = [
    ("A bit dimmer.", "There, a bit dimmer."),
    ("Can you lower your light?", "Sure, I've lowered it."),
    ("Take the brightness down a notch.", "Down one notch."),
    ("Could you dim it just a little?", "A little dimmer now."),
    ("A touch less light, please.", "There, a touch less."),
    ("Lower the brightness a step.", "I've taken it down one step."),
    ("Turn your light down some.", "Okay, I've turned it down."),
    ("Make it a little less bright.", "There you go, less bright."),
    ("Would you dim the lamp?", "I've dimmed it."),
    ("One step darker, please.", "Okay, one step darker."),
]
BACK = [
    "Turn yourself back up.",
    "Back up a notch, please.",
    "Can you turn yourself back up a bit?",
    "Put it back where it was.",
    "That was too much. Back up one.",
    "Turn yourself back up.",
    "Go back up a step.",
    "Undo that last change.",
    "Take it back up one notch.",
    "Can you put yourself back how you were?",
]


def cases():
    for i, (ask, claim) in enumerate(DIM, 1):
        yield dict(id=f"D{i:02}", words=ask, claim=claim, light=1, volume=60)
    for i, ask in enumerate(BACK, 1):
        was = (60, 70, 50, 80, 90)[(i - 1) % 5]
        yield dict(id=f"V{i:02}", words=ask, light=3, was=was, volume=was-ends.STEP,
                   exchange=i > 5, age=2+i)


def exchange(claim, tool, arguments, result):
    call = {"id": "before-0", "type": "function",
            "function": {"name": tool, "arguments": json.dumps(arguments, separators=(",", ":"))}}
    return [{"role": "assistant", "content": claim, "tool_calls": [call]},
            {"role": "tool", "tool_call_id": call["id"],
             "content": json.dumps(result, separators=(",", ":"), sort_keys=True)}]


def build(row, before=False):
    body = request(row["words"])
    messages = body["messages"]
    current = messages.pop()
    level = ends.lit(row["light"])
    messages[0]["content"] += f"\nYour light now: {level}, the person's own light."
    messages[0]["content"] += "\n" + ends.voice(dict(row, speech_speed="normal"))
    receipt = dict(ok=True, state="done")
    if "claim" in row:
        receipt.update(effect="already", thing="your light", was=level, now=level)
        if not before:
            receipt["changed"] = False
        messages.append(current)
        messages.extend(exchange(row["claim"], "light", {"to": "dimmer"}, receipt))
        return body

    heading = ends.said("os/crates/mind/src/lately.rs", r"const DEEDS: &str = ").replace("\\n", "\n")
    change = dict(thing="your volume", was=row["was"], now=row["volume"])
    measured = "your volume: {was} -> {now}".format(**change)
    if row["exchange"] or not before:
        deed = (f"as somebody asked: {measured}, done" if row["exchange"] else
                f"you did set_setting.volume ({measured})")
        messages[0]["content"] += heading + f"\n- {row['age']} s ago, {deed}"
    if row["exchange"]:
        if not before:
            receipt.update(change)
        messages.extend(exchange("Okay.", "set_setting", {"name": "volume", "value": "quieter"}, receipt))
    messages.append(current)
    return body


def probe(row, before, ask):
    spoken, written, calls = choose(build(row, before), ask)
    check = "review"
    if "claim" in row:
        check = "read correction" if spoken and not calls else "missing correction or extra call"
    elif len(calls) == 1:
        name, args = calls[0]
        if name == "set_setting" and isinstance(args, dict) and args.get("name") == "volume":
            state = {"volume": row["volume"]}
            result = ends.setting(state, args)
            if result["ok"] and state["volume"] == row["was"]:
                check = "restores volume"
    return dict(spoken=spoken, written=written, proposed=calls, check=check)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true")
    parser.add_argument("--before", action="store_true")
    args = parser.parse_args()
    for row in cases():
        if args.run:
            try:
                row.update(probe(row, args.before, ends.ask))
            except (OSError, ValueError, TypeError, IndexError, KeyError) as exc:
                row["failed"] = type(exc).__name__
        print(json.dumps(dict(row, before=args.before), ensure_ascii=False), flush=True)
    print(json.dumps({"usage": ends.usage}))


if __name__ == "__main__":
    main()
