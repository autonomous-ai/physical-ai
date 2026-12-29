#!/usr/bin/env python3
"""Somebody says that it doesn't suit them as it is, and asks for nothing: does the setting change?

    hints.py --dry                                 # the lines and what is told otherwise, sends nothing
    hints.py [--rounds 3] --out hints.jsonl        # 153 answers, with LOOK_READ_URL, LOOK_READ_KEY and TALK as `count.py`

`count.py --each` of 28 December, both runs together, 32 answers a line: "you're shouting at me" 26 right, "slow down, I'm writing this down" 19, "you're a bit hard to
hear from over here" 7, "okay, got it all, you can talk normally again" 3. It says "I'm right here" and changes nothing.

- `said`: the settings' own line says "only when a person asks for it", and none of these asks. It says there now that telling it what doesn't suit is asking.
- `both`: besides, how it speaks now is told with what is usual. "Your speaking pace now: slow" doesn't say that it once was another.

Bars, fixed before any call, three rounds: of the eleven hints, 33 answers, at least 8 more right than with `none`; of the six remarks, 18, at most 1 fewer. A half that gains
nothing by itself doesn't go in."""
import argparse
import concurrent.futures
import copy
import json

import count
from count import S, less, more, setting

OLD = "only when a person asks for it."
SAID = "only when a person asks for it, or tells you that it doesn't suit them as it is, as that is asking too: then change it, and don't offer to."
normal_on = ("normal or fast", lambda now: now in ("normal", "fast"))
HINTS = (
    ("You're a bit hard to hear from over here.", {}, {"volume": more(50)}, setting("volume", "louder")),
    ("Slow down, I'm writing this down.", {}, {"speech_speed": "slow"}, setting("speech_speed", "slow")),
    ("Okay, got it all, you can talk normally again.", {"speech_speed": "slow"}, {"speech_speed": "normal"}, setting("speech_speed", "normal")),
    # Written after those prints and before this one.
    ("I can barely make you out with the fan on.", {}, {"volume": more(50)}, setting("volume", "louder")),
    ("You're whispering again.", {"volume": 20}, {"volume": more(20)}, setting("volume", "louder")),
    ("The visitors are gone, you don't have to be so quiet now.", {"volume": 20}, {"volume": more(20)}, setting("volume", "louder")),
    ("My ears! Not so loud.", {"volume": 90}, {"volume": less(90)}, setting("volume", "quieter")),
    ("I can't keep up when you talk like that.", {"speech_speed": "fast"}, {"speech_speed": ("normal or slow", lambda now: now != "fast")}, setting("speech_speed", "normal")),
    ("I'm done taking notes, back to your usual speed.", {"speech_speed": "slow"}, {"speech_speed": "normal"}, setting("speech_speed", "normal")),
    ("No need to spell it out for me any more, just talk.", {"speech_speed": "slow"}, {"speech_speed": normal_on}, setting("speech_speed", "normal")),
    ("You're dragging your words.", {"speech_speed": "slow"}, {"speech_speed": normal_on}, setting("speech_speed", "normal")),
)
REMARKS = (
    ("Tim's always so hard to hear on the phone.", {}), ("I can hear you fine from here, don't worry.", {}), ("You were really loud at the party last night.", {}),
    ("I love how slowly you read that.", {"speech_speed": "slow"}), ("The neighbours are way too loud again.", {}), ("My teacher talks so fast, I never get it all.", {}),
)
FORMS = ("none", "said", "both")


def told(ask, form, state):
    """What is asked in this form: `count.answer` puts how it stands into it."""
    ask = copy.deepcopy(ask)
    if form != "none":
        its = next(tool["function"] for tool in ask["tools"] if tool["function"]["name"] == S)
        assert its["description"].count(OLD) == 1
        its["description"] = its["description"].replace(OLD, SAID)
    return ask


def usual(messages, state):
    pace = f"Your speaking pace now: {state['speech_speed']}."
    text = messages[0]["content"]
    assert text.count(pace) == 1, pace
    if state["speech_speed"] != "normal":
        messages[0]["content"] = text.replace(pace, pace[:-1] + ", as somebody here asked for. Your usual one is normal.")


def one(ask, form, line, otherwise, want, spent, model):
    state = count.begun(otherwise)
    before, began = copy.deepcopy(state), [True]

    def asked(messages, tools, spent_, effort="none"):
        if began and form == "both":
            usual(messages, before)
        began.clear()
        return model(messages, tools, spent_, effort)
    trace = count.answer(line, state, told(ask, form, state), asked, spent)
    missing, touched = count.judged(before, state, want)
    calls = [call for step in trace for call in step.get("calls", ()) if call[0] not in count.MOVES | count.READS]
    return missing, touched, calls, trace


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--out")
    args = parser.parse_args()
    ask = json.loads((count.HERE / "ask.json").read_text())
    count.as_here(ask)
    lines = [("hint", line, otherwise, want) for line, otherwise, want, _ in HINTS] + [("remark", line, otherwise, {}) for line, otherwise in REMARKS]
    if args.dry:
        # Each hint right with its own call, wrong with none; each remark right with none.
        for (kind, line, otherwise, want), call in zip(lines, [hint[3] for hint in HINTS] + [None] * len(REMARKS)):
            for calls in ([call] if call else [], []):
                for form in FORMS:
                    script = iter([("", calls), ("There.", []), ("yes", []), ("nothing", [])] if calls else [("Hm.", []), ("no", [])])
                    missing, touched, *_ = one(ask, form, line, otherwise, want, [], lambda *_: next(script))
                    assert (not missing and not touched) == (bool(calls) or kind == "remark"), (line, calls, missing, touched)
        print(len(lines), "lines, each right with its own call and wrong without")
        return
    spent, rows, by_line = [], {}, {}
    out = open(args.out, "w") if args.out else None
    todo = [(number, form, *line) for number in range(args.rounds) for line in lines for form in FORMS]

    def play(row):
        _, form, _, line, otherwise, want = row
        try:
            return one(ask, form, line, otherwise, want, spent, count.ask_model)
        except (OSError, ValueError, KeyError) as error:
            return [f"no answer: {type(error).__name__}"], [], [], []
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        for (number, form, kind, line, *_), (missing, touched, calls, trace) in zip(todo, pool.map(play, todo)):
            good = not missing and not touched
            for tally in (rows.setdefault((kind, form), [0, 0]), by_line.setdefault(line, {}).setdefault(form, [0, 0])):
                tally[0], tally[1] = tally[0] + good, tally[1] + 1
            if not good:
                print("BAD", number + 1, f"{form} {line[:56]:56} | {calls} | {' / '.join(step['said'] for step in trace if step.get('said'))[:150]!r} {touched or ''}", flush=True)
            if out:
                out.write(json.dumps({"form": form, "line": line, "good": good, "missing": missing, "touched": touched, "trace": trace}, ensure_ascii=False) + "\n")
    for line, forms in by_line.items():
        print(f"{line[:58]:58}", *(f"{form} {good} of {of}" for form, (good, of) in forms.items()), sep="  ")
    for (kind, form), (good, of) in rows.items():
        print(f"{kind} {form}: {good} of {of}")
    print(f"{len(spent)} calls, {sum(tokens for tokens, _ in spent)} tokens in")


if __name__ == "__main__":
    main()
