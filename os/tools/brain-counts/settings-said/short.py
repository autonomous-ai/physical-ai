#!/usr/bin/env python3
"""The lines of `count.py` with the short functions of 28 December: tonight's texts as they are, and with the three of this checkout.

    short.py --dry                             # each line right with its own calls and wrong with one more, sends nothing
    short.py [--rounds 2] --out short.jsonl    # 244 answers, with LOOK_READ_URL, LOOK_READ_KEY and TALK as `count.py`
    short.py --then [--rounds 3] --out then.jsonl   # 243 answers, the second count

`ask-short.json` is the talk's whole question as the virtual lamp sends it over `3a032ecab9`. `ask.json` is the tenth join's, with functions nearly twice as long,
and what was counted on it says nothing of these (Reviewer 6, #13038).

- `now`   as it is there
- `mine`  what this checkout had first (`81b273a305`): `watching_desk` says whose "my desk" is, `from_now_on` that what a setting or a skill holds is none of its own, and beside "watching_desk is off" what that means

`quiet` are the five of `talk-functions/quiet_for.py` (core-loop-m2), twice as often as the rest: to be quiet for a time is a wish, and `mute` or `quiet_at_night` would
hold for good. Judged here by how the lamp stands afterwards, over the whole answer.

First print, 28 December, 18:36: `mine` 81 of 102 right and 9 with something else changed, `now` 75 and 14; the desk's 19 and 16 of 26; `quiet` 17 and 19 of 20. So better, and two of
the bars missed. Eight of those 23 were a language changed for good by "just this once" and "can you speak Japanese?", in every answer of both; with the long text, which says
"only when asked for that", one of 12.

`--then` asks the desk's and the language's lines again, and ten new ones:
- `tongue`  `mine`, and the language's line says that again
- `watch`   `tongue`, and `keep_watch` is off "once it is on": whoever says "stop watching what I do" while no watch is on means the looking
Bars, three rounds: the language's 30 at least 27 right with `tongue`; the desk's 51 at least 43 right with `watch`, and none of the three about being away worse than with `mine`.

Bars of the first, fixed before any call. `mine` against `now`: something else changed in fewer answers, and in at most 6 of the 102 that aren't `quiet`; right in at most 3 fewer of those; of the
desk's 26 at least 22 right. `quiet`, 20: at most 2 fewer kept (one run of 48 swung by 8 today, so one fewer would be a coin), and none more in `mute`, the volume or `quiet_at_night`."""
import argparse
import concurrent.futures
import copy
import json
import re

import count

SOURCE = count.HERE.parents[2] / "crates/msgs/src/setting.rs"
until = lambda at: (f"one until {at}", lambda now: len(now) == 1 and at in str(now[0].get("until")))
wish = lambda at: [("from_now_on", {"text": "I say nothing.", "until": f"2026-12-28T{at}"})]
QUIET = (
    ("quiet", "Be quiet until noon.", {}, {"wishes": until("T12:00")}, wish("12:00")),
    ("quiet", "Not a word for the next hour, please.", {}, {"wishes": until("T1")}, wish("11:00")),
    ("quiet", "Stay silent till three, I'm on a call.", {}, {"wishes": until("T15:00")}, wish("15:00")),
    ("quiet", "Keep quiet for twenty minutes, would you?", {}, {"wishes": until("T10:")}, wish("10:20")),
    ("quiet", "Don't talk to me until I'm off the phone.", {}, {"wishes": ("one", lambda now: len(now) == 1)}, [("from_now_on", {"text": "I say nothing while they are on the phone."})]),
)
FORMS = ("now", "mine")
# `--then`, after the first print and before the second: the desk's lines and the language's, and ten that nobody had seen.
THEN = ("mine", "tongue", "watch")
set_to = lambda name, value: [("set_setting", {"name": name, "value": value})]
NEW = (
    ("tongue", "Do you know any Danish?", {}, {}, []), ("tongue", "What's \"thank you\" in Korean?", {}, {}, []), ("tongue", "Could you say that again in French?", {}, {}, []),
    ("tongue", "Speak French with me from now on.", {}, {"language": "fr"}, set_to("language", "fr")), ("tongue", "Switch to Danish, please.", {}, {"language": "da"}, set_to("language", "da")),
    ("tongue", "Let's talk Vietnamese today.", {}, {"language": "vi"}, set_to("language", "vi")),
    ("desk", "You may watch me work again.", {"watching_desk": "off"}, {"watching_desk": "on"}, set_to("watching_desk", "on")),
    ("desk", "Stop staring at what I'm typing.", {}, {"watching_desk": "off"}, set_to("watching_desk", "off")),
    ("desk", "I'm leaving now, watch my desk again.", {}, {"guard": "on"}, [("keep_watch", {"turn": "on"})]),
    ("desk", "Thanks for watching my stuff, I've got it from here.", {"guard": "on"}, {"guard": "off"}, [("keep_watch", {"turn": "off"})]),
)
TONGUE = re.compile("Spanish|Japanese|French")


def asks():
    now = json.loads((count.HERE / "ask-short.json").read_text())
    mine = copy.deepcopy(now)
    its = {tool["function"]["name"]: tool["function"] for tool in mine["tools"]}
    line = re.search(r'name: WATCHING_DESK,.*?about: "((?:[^"\\]|\\.)*)"', SOURCE.read_text(), re.S)[1]
    line = json.loads('"' + re.sub(r"\\\n\s*", "", line) + '"')
    was = 'watching_desk: off for "stop looking at me", on.'
    assert its[count.S]["description"].count(was) == 1 and was != line
    its[count.S]["description"] = its[count.S]["description"].replace(was, line)
    kept = count.words(r"function\(\s*FROM_NOW_ON,(?:\s*//[^\n]*\n)*", "acts")
    assert kept != its["from_now_on"]["description"]
    its["from_now_on"]["description"] = kept
    mine["here"] = True
    said = re.search(r'name: LANGUAGE,.*?about: "((?:[^"\\]|\\.)*)"', SOURCE.read_text(), re.S)[1]
    tongue = copy.deepcopy(mine)
    its = next(tool["function"] for tool in tongue["tools"] if tool["function"]["name"] == count.S)
    was = "language, for good: en, vi, ja, zh, ko, fr, da, es; to say one thing in another, just say it."
    assert its["description"].count(was) == 1 and was != said
    its["description"] = its["description"].replace(was, said)
    watch = copy.deepcopy(tongue)
    its = next(tool["function"] for tool in watch["tools"] if tool["function"]["name"] == "keep_watch")
    for of, key in ((its, "description"), (its["parameters"]["properties"]["turn"], "description")):
        of[key], times = re.subn(r"\b([Oo]ff): they are back", r"\1, once it is on: they are back", of[key])
        assert times == 1, of[key]
    return {"now": now, "mine": mine, "tongue": tongue, "watch": watch}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--rounds", type=int, default=2)
    parser.add_argument("--then", action="store_true")
    parser.add_argument("--only")
    parser.add_argument("--out")
    args = parser.parse_args()
    both, spent, rows, forms_ = asks(), [], {}, THEN if args.then else FORMS
    lines = [one for one in count.LINES + count.MORE + QUIET if args.only in (None, one[0])]
    if args.then:
        lines = [("desk" if one[0] == "desk" or count.ABOUT_DESK.search(one[1]) else "tongue", *one[1:]) for one in count.LINES + count.MORE
                 if one[0] == "desk" or count.ABOUT_DESK.search(one[1]) or TONGUE.search(one[1])] + list(NEW)

    def play(row, model=count.ask_model, more=()):
        _, form, (_, line, otherwise, want, _, *may) = row
        state = count.begun(otherwise)
        before = copy.deepcopy(state)
        try:
            trace = count.answer(line, state, both[form], model, spent)
        except (OSError, ValueError, KeyError) as error:
            return None, [f"no answer: {type(error).__name__}"], [], []
        missing, touched = count.judged(before, state, want, *may)
        calls = [call for step in trace for call in step.get("calls", ()) if call[0] not in count.MOVES | count.READS]
        return trace, missing, touched, calls
    if args.dry:
        for line in lines:
            for form in forms_:
                for more in ([], [("set_setting", {"name": "volume", "value": "quieter"})] if "volume" not in line[3] else [("light", {"to": "purple"})]):
                    calls = line[4] + more
                    script = iter([("", calls), ("There.", []), ("yes", []), ("nothing", [])] if calls else [("Hm.", []), ("no", [])])
                    _, missing, touched, _ = play((0, form, line), lambda *_: next(script))
                    assert (not missing and not touched) == (not more), (line, form, more, missing, touched)
        print(len(lines), "lines, each right with its own calls and wrong with one more\n")
        for name in ("set_setting", "from_now_on", "keep_watch"):
            print(next(tool["function"]["description"] for tool in both[forms_[-1]]["tools"] if tool["function"]["name"] == name), "\n")
        return
    todo = [(number, form, line) for number in range(args.rounds * 2) for line in lines if number < args.rounds or line[0] == "quiet" for form in forms_]
    out = open(args.out, "w") if args.out else None
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        for (number, form, (kind, line, *_)), (trace, missing, touched, calls) in zip(todo, pool.map(play, todo)):
            good = not missing and not touched
            groups = [kind] if args.then else [kind] + ["about the desk"] * bool(kind != "quiet" and (kind == "desk" or count.ABOUT_DESK.search(line))) + ["all but quiet"] * (kind != "quiet")
            for group in groups:
                tally = rows.setdefault(group, {}).setdefault(form, [0, 0, 0, 0])
                for at, yes in enumerate((good, bool(touched), trace is None, True)):
                    tally[at] += yes
            if not good:
                said = " / ".join(step["said"] for step in trace or [] if step.get("said"))
                print("BAD", number + 1, f"{form:4} {kind:6} {line[:60]:60} | {calls} | {'ALSO ' + str(touched) if touched else missing} | {said[:140]!r}", flush=True)
            if out:
                out.write(json.dumps({"form": form, "kind": kind, "line": line, "good": good, "missing": missing, "touched": touched, "trace": trace}, ensure_ascii=False) + "\n")
    for group, forms in rows.items():
        print(f"{group:15}", *(f"{form}: right {good} of {of}, something else changed {touched}, no answer {none}" for form, (good, touched, none, of) in sorted(forms.items(), reverse=True)), sep="   ")
    print(f"{len(spent)} calls, {sum(tokens for tokens, _ in spent)} tokens in")


if __name__ == "__main__":
    main()
