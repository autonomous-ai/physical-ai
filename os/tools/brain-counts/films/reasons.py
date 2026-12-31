#!/usr/bin/env python3
"""Something happens that somebody waits for the lamp to take up: how soon does a thought begin that is told of it? No model.

    python3 -B reasons.py PLAYED...      folders of `run-scene.py made-film`, best of `reasons-alone`
    python3 -B reasons.py --test

By the recording: each of `world/events` of these kinds, and the first question of the thinking at or behind it whose last message has it as news. A line by its name is the talk's: there it's the first question of the talk. The PM's fourth check (8248941107 on #13331, 31 December):
what somebody waits for isn't later, each within a second of today's lamp. It prints seconds and kinds, and how many thoughts there were and what they cost: questions of each kind an hour."""
import base64
import json
import pathlib
import re
import statistics
import sys
import tempfile

import gathered_whole as g

KINDS = ("arrived", "left", "joined", "sudden_sound", "laughed", "touch", "facing", "conversation_over", "face_came")


def happened(played):
    """[(when it was so, what)] and the recording's first second"""
    out, first = [], None
    with open(pathlib.Path(played) / "rec.jsonl", encoding="utf-8") as file:
        for one in map(json.loads, file):
            topic = (one.get("header") or {}).get("topic")
            if "recv_us" in one and topic:
                first = first or one["recv_us"] / 1e6
            if topic == "world/events":
                event = json.loads(base64.b64decode(one["payload_b64"]))
                if event["kind"] in KINDS:
                    out.append((one["recv_us"] / 1e6, event["kind"]))
    out += [(at, words) for at, words in g.lines(played) if re.match(r"(hey )?lamp\b", words, re.I)]
    return sorted(out), first


def delays(played):
    events, first = happened(played)
    thoughts = [(at, messages[-1]) for at, messages, _ in g.rows(played, "thought.asked.jsonl") if g.STEP in messages[0]]
    talk = [(at, messages[-1]) for at, messages, _ in g.rows(played, "model.asked.jsonl")]
    out = []
    for at, what in events:
        told = next((then for then, news in (thoughts if what in KINDS else talk) if then >= at - 0.3 and g.has(what, news)), None)
        # Whoever joins stands in the view up to half a second before the event that says so, and a thought begun by that has them in its picture (`stream.rs`, `more_together`).
        if what in ("face_came", "facing"):
            told = next((then for then, news in thoughts if at - 0.6 <= then < at and '"people_in_view":' in news and '"people_in_view":0' not in news), told)
        any_ = next((then for then, _ in thoughts if then >= at - 0.3), None)
        out.append((at - first, what, None if told is None else max(0.0, told - at), None if any_ is None else max(0.0, any_ - at)))
    return out, len(thoughts)


def show(played):
    out, thoughts = delays(played)
    print(f"### {thoughts} thoughts")
    for at, what, told, any_ in out:
        print(f"  {at:6.1f} s  {what[:44]:44} told {'never' if told is None else f'after {told:.1f} s'}" + ("" if any_ is None else f", the next thought after {any_:.1f} s"))
    known = [told for _, _, told, _ in out if told is not None]
    print(f"  {len(known)} of {len(out)} told, the middle {statistics.median(known):.1f} s, the longest {max(known):.1f} s" if known else "  none told")
    return out


def test():
    asked = lambda at, *messages: {"scene_us": int(at * 1e6), "turn": 0, "body": {"messages": [{"content": one} for one in messages]}}
    bus = lambda at, topic, body: {"recv_us": int(at * 1e6), "header": {"topic": topic}, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()}
    with tempfile.TemporaryDirectory() as made:
        folder = pathlib.Path(made)
        (folder / "brain").mkdir()
        put = lambda name, ones: (folder / name).write_text("".join(json.dumps(one) + "\n" for one in ones), encoding="utf-8")
        put("rec.jsonl", [{"recording": 1}, bus(0, "world/state", {}), bus(10, "world/events", {"kind": "arrived"}), bus(20, "world/events", {"kind": "sudden_sound"}), bus(21, "world/events", {"kind": "talking"}),
                          bus(30, "hearing/line", {"line": "a", "final": True, "words": "Hey Lamp, hello."}), bus(31, "hearing/line", {"line": "b", "final": True, "words": "Not to it."}), bus(40, "world/events", {"kind": "left"}), bus(50, "world/events", {"kind": "face_came"})])
        put("brain/thought.asked.jsonl", [asked(9, g.STEP, "arrived"), asked(10.4, g.STEP, "  - 0 s ago: arrived"), asked(22, g.STEP, "so far: sudden_sound", "nothing new"), asked(26, g.STEP, "  - 6 s ago: sudden_sound"), asked(30, "a look"), asked(31.5, g.STEP, "their talk"), asked(49.6, g.STEP, '{"people_in_view":2}'), asked(60, g.STEP, "face_came")])
        put("brain/model.asked.jsonl", [asked(30.4, "You talk.", "Hey Lamp, hello.")])
        out = show(folder)[:]
        assert [(what, told and round(told, 1), any_ and round(any_, 1)) for _, what, told, any_ in out] == [("arrived", 0.4, 0.4), ("sudden_sound", 6.0, 2.0), ("Hey Lamp, hello.", 0.4, 1.5), ("left", None, 9.6), ("face_came", 0.0, 10.0)], out
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:]:
        for one in sys.argv[1:]:
            show(one)
    else:
        sys.exit(__doc__)
