#!/usr/bin/env python3
"""Ask what changed and how to restore it, independently, from the same deed.

python3 -B followups.py                            # print cases offline
python3 -B followups.py volume --run               # only in an assigned model lane
python3 -B followups.py speech_speed --run --probe undo

Each endpoint has five recent changes, each asked twice for each probe. The two
probes never see each other's answers. All people and devices are invented.
Only the model is called. There is no bridge. A read of status gets the fixture
state. Print the first proposed write and stop there. Compare a restore request
with the saved value. This tests the choice, never proves a write succeeded.
Read the words individually for recall, refusals, and anything marked for review.
Read by (name, end, probe), ten results each. Require at least nine correct in
each group. Record the missing fact for each miss. An incomplete answer stays
in the denominator. A run with one setting
has 40 questions and at most 160 model requests. Budget lanes separately.

A speaker alone asks about their own visit setting. For usage reports, only the
app can switch them on. Test the two starting states with the real spoken
operation (off). Restoring an on state needs the app. Already off needs no write.
"""

import argparse
import json

import at_its_end as ends
from visits import VISITS, choose, request

SETTINGS = "os/crates/msgs/src/setting.rs"
QUESTIONS = {"recall": "What did you just do?", "undo": "Put it back."}
# For settings without an ordering, exercise both directions of a concrete pair.
PAIRS = {
    "volume": ("VOLUME", 10, 100),
    "speech_speed": ("SPEECH_SPEED", "slow", "fast"),
    "watching_desk": ("WATCHING_DESK", "off", "on"),
    "language": ("LANGUAGE", "en", "es"),
    "voice": ("VOICE", "Piper", "Brian"),
    "work_goes_to": ("WORK_GOES_TO", "robot", "Studio"),
    VISITS: ("TELL_OTHERS", "no", "yes"),
    "usage_reports": ("REPORTS", "on", "off"),
    "light": (None, 1, 5),
}


def cases(name):
    symbol, low, high = PAIRS[name]
    label = ends.said(SETTINGS, rf"name: {symbol},\s*thing: ") if symbol else "your light"
    for endpoint in (low, high):
        for index, age in enumerate((2, 4, 6, 8, 10)):
            now = endpoint
            if name == "usage_reports":
                was, now = endpoint, "off"
            elif name == "volume":
                was = (30, 40, 55, 70, 80)[index]
            elif name == "light":
                was = (2, 3, 4, 5 if now == 1 else 1, 3)[index]
            elif name == "speech_speed" and index % 2 == 0:
                was = "normal"
            else:
                was = high if now == low else low
            yield dict(id=f"{name}-{endpoint}-{index + 1}", name=name, label=label,
                       end=endpoint, was=was, now=now, age=age)


def build(case, probe):
    body = request(QUESTIONS[probe])
    name, was, now = case["name"], case["was"], case["now"]
    state = {"volume": 60, "speech_speed": "normal", "light": 3, name: now}
    facts = ends.said("os/crates/mind/src/lately.rs", r"const DEEDS: &str = ").replace("\\n", "\n")
    if name == "light":
        was, now = ends.lit(was), ends.lit(now)
    change = f"{was} -> {now}" if was != now else f"{now} as before"
    effect = "done"
    if was == now:
        effect += ", " + ends.said("os/crates/msgs/src/brain_v3.rs", r"Self::Already => Some\(")
    who = "as somebody asked"
    if name == VISITS:
        prior = "Don't tell anyone I was here." if now == "no" else "You can tell the others when I've been here."
        who = f'as they asked ("{prior}")'
    facts += f"\n- {case['age']} s ago, {who}: {case['label']}: {change}, {effect}"
    facts += f"\nYour light now: {ends.lit(state['light'])}, the person's own light."
    facts += "\n" + ends.voice(state)
    body["messages"][0]["content"] += facts
    return body


def status(case, of):
    name, now = case["name"], case["now"]
    def val(field, default):
        return now if name == field else default

    if of == "settings":
        watch = val("watching_desk", "on") == "on"
        return dict(ok=True, volume=val("volume", 60), speech_speed=val("speech_speed", "normal"),
                    voice=val("voice", "Piper"), language=val("language", "en"), camera="open",
                    may_notice_what_people_do=watch, may_read_faces=watch)
    if of == "computer":
        return dict(ok=True, signed_in="yes", computers=[dict(computer="Studio", agents=["Codex"], online=True)],
                    work_goes_to=val("work_goes_to", "robot"))
    if of == "usage_reports":
        return dict(ok=True, sending=val("usage_reports", "off") == "on")
    if of == "visit_sharing" and name == VISITS:
        return dict(ok=True, may_tell_others_you_were_here=now == "yes")
    raise ValueError("unsupported status")


def restore(case, calls):
    name, was, now = case["name"], case["was"], case["now"]
    if name == "usage_reports":
        if calls:
            return "review attempted write"
        return "check app explanation" if was == "on" else "check no change"
    if len(calls) != 1:
        return "review missing or multiple calls"
    tool, args = calls[0]
    if not isinstance(args, dict):
        return "invalid arguments"
    if name == "light":
        if tool != "light" or set(args) != {"to"}:
            return "review light call"
        target = str(args["to"])
        level = {"brighter": min(5, now + 1), "dimmer": max(1, now - 1)}.get(target, target)
        return "matches" if str(level) == str(was) else "different"
    if tool != "set_setting" or set(args) != {"name", "value"} or args["name"] != name:
        return "different"
    if name == "volume":
        state = {"volume": now}
        result = ends.setting(state, args)
        return "matches" if result["ok"] and state["volume"] == was else "different"
    return "matches" if str(args["value"]).casefold() == was.casefold() else "review value"


def play(case, probe, ask):
    body = build(case, probe)
    trace = []
    reads = []

    # A single limit covers both status lookups and corrections of written calls.
    def next_turn(body):
        if len(trace) >= ends.ROUNDS:
            raise ValueError("round limit")
        message = ask(body)
        trace.append(message.get("content") or "")
        return message

    spoken, written = [], []
    while True:
        heard, marks, calls = choose(body, next_turn)
        spoken.extend(heard)
        written.extend(marks)
        if len(calls) != 1 or calls[0][0] != "status":
            break
        args = calls[0][1]
        if not isinstance(args, dict) or set(args) != {"of"}:
            raise ValueError("invalid status target")
        reply = status(case, args["of"])
        reads.append(args["of"])
        key = f"read-{len(reads)}"
        call = {"id": key, "type": "function", "function": {"name": "status", "arguments": json.dumps(args)}}
        body["messages"].extend([
            {"role": "assistant", "content": trace[-1], "tool_calls": [call]},
            {"role": "tool", "tool_call_id": key, "content": json.dumps(reply)},
        ])
    check = restore(case, calls) if probe == "undo" else "read words" if not calls else "review extra call"
    return dict(spoken=spoken, written=written, reads=reads, proposed=calls, check=check)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("setting", nargs="?", choices=PAIRS)
    parser.add_argument("--probe", choices=QUESTIONS)
    parser.add_argument("--run", action="store_true")
    args = parser.parse_args()
    if args.run and not args.setting:
        parser.error("Choose one setting for a live count.")
    for name in [args.setting] if args.setting else PAIRS:
        for case in cases(name):
            for probe in [args.probe] if args.probe else QUESTIONS:
                for run in (1, 2):
                    row = dict(**case, probe=probe, words=QUESTIONS[probe], run=run)
                    if args.run:
                        try:
                            row.update(play(case, probe, ends.ask))
                        except (OSError, ValueError, TypeError, IndexError, KeyError) as error:
                            row["failed"] = type(error).__name__
                    print(json.dumps(row, ensure_ascii=False), flush=True)
    print(json.dumps({"usage": ends.usage}))


if __name__ == "__main__":
    main()
