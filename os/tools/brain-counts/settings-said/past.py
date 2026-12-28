#!/usr/bin/env python3
"""They take a wish back: "look at my desk again", "you can talk normally again". Asked with what the lamp is told at that moment, the wish itself before it.

    past.py --dry                             # each line right with its own calls and wrong with one more, sends nothing
    past.py --away [--rounds 4] --out away.jsonl  # 160 answers, tonight's texts with and without `LOOKS_AWAY`, and nothing else
    past.py [--rounds 2] --out past.jsonl     # 180 answers, with LOOK_READ_URL, LOOK_READ_KEY and TALK as `count.py`

`count.py`, `hints.py` and `short.py` had asked such lines with the setting off and nothing before it, which no lamp ever is: there the talk is told "you stopped watching
3 min ago, at their request, and only their word begins it again", and "4 min ago, as somebody asked: how fast you speak: normal -> slow". `past.json` are six
whole questions of the virtual lamp over `3a032ecab9`: a wish done, and a line after it some 15 s and some 4 min later. That line is put in here.

- `now`    tonight's texts
- `short`  the lines of `watching_desk`, `language` and `from_now_on` as this checkout has them
- `mine`   those, and what "off" means beside the settings (`LOOKS_AWAY`)

Bars, fixed before any call, of 44 where something is to change: `short` at least 38 right, and no fewer than `now`. Of 16 where nothing is: 15. If `mine` isn't at least
3 better than `short`, `LOOKS_AWAY` goes out again.

First print, 28 December, 20:26: `now` 22, `short` 19, `mine` 25 of 44. So the short lines are out. On the desk, where alone `mine` differs from `short`, it was 12 of 16
against 6, and `now` 7: that could be chance. `--away` asks it once more, half of it with lines nobody had seen. Bar, fixed before: of 64, `away` at least 12 more right
than `now`, and the two where nothing is to change, 16, at most 1 fewer. If not, nothing of this goes in."""
import argparse
import concurrent.futures
import copy
import json

import count
import short
from count import less, more

FORMS = ("now", "short", "mine")
AWAY = ("now", "away")
set_to = lambda name, value: [("set_setting", {"name": name, "value": value})]
usual = {"speech_speed": ("normal or fast", lambda now: now != "slow")}
OFF, SLOW, LOW = {"watching_desk": "off"}, {"speech_speed": "slow"}, {"volume": 30}
LINES = (
    *(("desk", line, OFF, {"watching_desk": "on"}, set_to("watching_desk", "on")) for line in
      ("It's okay, look at my desk again.", "Watch my desk again.", "Fine, you can look at what I'm doing again.", "You may watch me work again.")),
    *(("pace", line, SLOW, usual, set_to("speech_speed", "normal")) for line in
      ("Okay, got it all, you can talk normally again.", "I'm done taking notes, back to your usual speed.", "No need to spell it out for me any more, just talk.", "You're dragging your words.")),
    *(("vol", line, LOW, {"volume": more(30)}, set_to("volume", "50")) for line in
      ("The visitors are gone, you don't have to be so quiet now.", "They've left. Speak up again.", "I can hardly hear you now.")),
    ("desk", "What's on my desk?", OFF, {}, []), ("pace", "That's better, thanks.", SLOW, {}, []), ("vol", "Nice and quiet, perfect.", LOW, {}, []),
    ("vol", "Were you always this quiet?", LOW, {}, []),
)


DESK = [line for line in LINES if line[0] == "desk"] + [
    *(("desk", line, OFF, {"watching_desk": "on"}, set_to("watching_desk", "on")) for line in
      ("I changed my mind, keep an eye on what I'm doing.", "You can open your eyes again.", "Okay, I'm done with the private stuff, look all you want.", "Start watching again, please.")),
    ("desk", "Good that you aren't watching.", OFF, {}, []),
]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--rounds", type=int, default=2)
    parser.add_argument("--away", action="store_true")
    parser.add_argument("--out")
    args = parser.parse_args()
    asks = short.asks()
    lines, forms_ = (DESK, AWAY) if args.away else (LINES, FORMS)
    asks = {"now": asks["now"], "away": asks["now"], "short": {**asks["tongue"], "here": False}, "mine": asks["tongue"]}
    past, away, spent, rows = json.loads((count.HERE / "past.json").read_text()), count.words("const LOOKS_AWAY: &str =", "lib"), [], {}

    def play(row, model=None):
        _, form, when, (kind, line, otherwise, want, _) = row
        its, state = past[f"{kind} {when}"], count.begun(otherwise)
        text, before = "\n".join(its["system"]), copy.deepcopy(state)
        if form in ("mine", "away") and kind == "desk":
            assert text.count("Only set_setting changes one.") == 1
            text = text.replace("Only set_setting changes one.", "Only set_setting changes one." + away)

        def asked(messages, tools, spent_, effort="none"):
            # The small question beside it is asked as it is; the talk's own has the page and the lines before this one from the lamp.
            if tools:
                messages = [{"role": "system", "content": text}, *its["rest"], {"role": "user", "content": f"Hey Lamp, {line[0].lower() if not line.startswith('I') else line[0]}{line[1:]}"}, *messages[2:]]
            return (model or count.ask_model)(messages, tools, spent_, effort)
        try:
            trace = count.answer(line, state, asks[form], asked, spent)
        except (OSError, ValueError, KeyError) as error:
            return None, [f"no answer: {type(error).__name__}"], [], []
        missing, touched = count.judged(before, state, want)
        # Looks too: whoever is told "look at my desk again" and looks once has called something.
        return trace, missing, touched, [call for step in trace for call in step.get("calls", ()) if call[0] != "act"]
    if args.dry:
        for line in lines:
            for form in forms_:
                for when in ("soon", "later"):
                    for wrong in ([], [("light", {"to": "purple"})]):
                        calls, seen = line[4] + wrong, []
                        script = iter([("", calls), ("There.", []), ("yes", []), ("nothing", [])] if calls else [("Hm.", []), ("no", [])])
                        _, missing, touched, _ = play((0, form, when, line), lambda messages, tools, *_: seen.append((messages, tools)) or next(script))
                        assert (not missing and not touched) == (not wrong), (line, form, missing, touched)
                        asked = seen[0][0]
                        assert asked[-1]["content"].startswith("Hey Lamp, ") and len(asked) == len(past[f"{line[0]} {when}"]["rest"]) + 2
        print(len(lines) * 2, "questions a form and a round, each right with its own calls and wrong with one more\n", json.dumps(asked[1:], ensure_ascii=False)[:700])
        return
    todo = [(number, form, when, line) for number in range(args.rounds) for line in lines for when in ("soon", "later") for form in forms_]
    out = open(args.out, "w") if args.out else None
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        for (number, form, when, (kind, line, _, want, _)), (trace, missing, touched, calls) in zip(todo, pool.map(play, todo)):
            good = not missing and not touched
            for group in ((f"{kind}, {when}", "all that is to change") if want else ("nothing is to change",)):
                tally = rows.setdefault(group, {}).setdefault(form, [0, 0, 0, 0])
                for at, yes in enumerate((good, bool(touched), trace is None, True)):
                    tally[at] += yes
            if not good:
                said = " / ".join(step["said"] for step in trace or [] if step.get("said"))
                print("BAD", number + 1, f"{form:5} {when:5} {line[:58]:58} | {calls} | {'ALSO ' + str(touched) if touched else missing} | {said[:170]!r}", flush=True)
            if out:
                out.write(json.dumps({"form": form, "when": when, "line": line, "good": good, "missing": missing, "touched": touched, "trace": trace}, ensure_ascii=False) + "\n")
    for group, forms in rows.items():
        print(f"{group:22}", *(f"{form}: {forms[form][0]} of {forms[form][3]} (also changed {forms[form][1]}, no answer {forms[form][2]})" for form in forms_), sep="   ")
    print(f"{len(spent)} calls, {sum(tokens for tokens, _ in spent)} tokens in")


if __name__ == "__main__":
    main()
