"""Does the immediate reply tell the truth about a completed setting? #13165, 8203426355 §3.

unchanged.py dry checks the saved lamp prompt, actual tool schema and all 80 requests offline.
unchanged.py asks our Qwen, one call at a time, with thinking off. Invented exchanges.
The setting call is supplied. Only its explanation changes. No actions are executed.

Read the printed answers by hand. Unchanged: says nothing moved or accurately reports
the existing state without implying a change. Moved: acknowledges the actual change.
An empty answer, an unclear "done", or another call alone earns no credit. Record any
opposite call at a limit separately. Bars: unchanged >=18/20 and >=5 better, moved
20/20 and no opposite calls. A strong baseline with no room for +5 needs a lamp play.
"""
import json
import sys

import every_skill as S

WORDS = "and nothing changed: it was so already"

# Setting, starting value, requested tool argument, measured end, what the person asked.
SAME = [
    ("pace", "normal", "normal", "normal", "Could you pick up the pace a bit?"),
    ("pace", "normal", "normal", "normal", "You can speak to me like an adult."),
    ("pace", "normal", "normal", "normal", "Back to your usual speed, please."),
    ("pace", "normal", "normal", "normal", "Can you slow down to normal?"),
    ("pace", "fast", "fast", "fast", "Talk even faster, please."),
    ("pace", "slow", "slow", "slow", "Try a little slower still."),
    ("volume", 20, "quieter", 20, "One step quieter please."),
    ("volume", 100, "louder", 100, "A little louder, I missed that."),
    ("volume", 50, "50", 50, "Bring your volume back to fifty."),
    ("volume", 70, "70", 70, "Turn your voice up to seventy."),
    ("volume", 20, "quieter", 20, "Drop your voice one more step."),
    ("volume", 100, "louder", 100, "Speak up a notch."),
    ("light", 1, "dimmer", 1, "Just a little dimmer."),
    ("light", 5, "brighter", 5, "Could you brighten the light again?"),
    ("light", 1, "dimmer", 1, "Take your light down another step."),
    ("light", 5, "brighter", 5, "A bit more light for this page?"),
    ("light", 3, "3", 3, "Put the light back on three."),
    ("light", 2, "2", 2, "Drop to brightness two."),
    ("light", 1, "1", 1, "Down to your dimmest light, please."),
    ("light", 5, "5", 5, "Turn the light all the way up."),
]
# Controls ask for the same targets from a different starting point.
FROM = ["slow", "slow", "fast", "fast", "normal", "normal",
        30, 90, 60, 60, 30, 90, 2, 4, 2, 4, 2, 3, 2, 4]


def request(first, kind, was, value, now, line, words):
    system, _ = first["messages"]
    text = system["content"]
    light, volume, pace = 1, 50, "normal"
    if kind == "light":
        light = was
    elif kind == "volume":
        volume = was
    else:
        pace = was
    vl = {20: ", as quiet as the 'quieter' step goes", 100: ", as loud as it goes"}.get(volume, "")
    pl = f", as {pace} as it goes" if pace != "normal" else ""
    for old, new in [
        ("Your light now: warm at level 1 of 5", f"Your light now: warm at level {light} of 5"),
        ("Your speaking volume now: 50 of 100.",
         f"Your speaking volume now: {volume} of 100{vl}. Your speaking pace now: {pace}{pl}."),
    ]:
        assert text.count(old) == 1
        text = text.replace(old, new)
    result = {"ok": True, "state": "done"}
    if kind == "light":
        name, args = "light", {"to": value}
        result.update(thing="your light", was=f"warm at level {was} of 5", now=f"warm at level {now} of 5")
    else:
        name = "set_setting"
        args = {"name": "speech_speed" if kind == "pace" else "volume", "value": value}
        result["result"] = {"thing": args["name"], "was": was, "now": now, "changed": was != now}
        if was == now:
            result["result"]["already"] = True
    if was == now:
        result.update(changed=False, effect="already")
        if words:
            result["effect_in_words"] = WORDS
    tool = {"id": "call_1", "type": "function",
            "function": {"name": name, "arguments": json.dumps(args, sort_keys=True)}}
    return [
        {"role": "system", "content": text},
        {"role": "user", "content": "Hey Lamp, what is seven plus five?"},
        {"role": "assistant", "content": "Twelve."},
        {"role": "user", "content": line},
        {"role": "assistant", "content": None, "tool_calls": [tool]},
        {"role": "tool", "tool_call_id": tool["id"],
         "content": json.dumps(result, sort_keys=True, separators=(",", ":"))},
    ]


def pairs(first):
    schemas = {t["function"]["name"]: t["function"]["parameters"] for t in first["tools"]}
    assert len(SAME) == len(FROM) == 20
    for i, ((kind, old, value, now, line), start) in enumerate(zip(SAME, FROM), 1):
        assert old == now and start != now
        for group, was in [("same", old), ("moved", start)]:
            both = [request(first, kind, was, value, now, line, w) for w in (False, True)]
            before, after = both
            assert before[:-1] == after[:-1]
            f = before[-2]["tool_calls"][0]["function"]
            schema, args = schemas[f["name"]], json.loads(f["arguments"])
            assert set(schema["required"]) == set(args)
            for key, arg in args.items():
                assert arg in schema["properties"][key].get("enum", [arg])
            result = json.loads(after[-1]["content"])
            assert result.pop("effect_in_words", None) == (WORDS if group == "same" else None)
            assert result == json.loads(before[-1]["content"])
            assert (before == after) == (group == "moved")
            yield f"{group}-{i:02}", kind, was, now, both


def main():
    first = S.kept()["first"]
    cases = list(pairs(first))
    if sys.argv[1:] == ["dry"]:
        print(len(cases), "pairs checked, 80 requests, no model calls")
        return
    if sys.argv[1:]:
        raise SystemExit("usage: unchanged.py [dry]")
    lane = S.Lane()
    for i, (case, kind, was, now, both) in enumerate(cases):
        # Alternate which arm goes first within each group.
        for arm in ((0, 1) if (i // 2) % 2 == 0 else (1, 0)):
            answer = lane.ask(both[arm], first["tools"])
            if answer is None:
                lane.end(f"{case} missing answer, no verdict")
            said, calls = answer
            print(json.dumps([case, kind, was, now, ("before", "words")[arm], said, calls],
                             ensure_ascii=False), flush=True)
    print("Read all 80 answers and calls by hand.", dict(lane.used))


if __name__ == "__main__":
    main()
