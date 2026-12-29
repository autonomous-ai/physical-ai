#!/usr/bin/env python3
"""The lamp has changed something: did they want just that? Asked behind each change that lasts, as it is of a standing wish already (`asked_for.rs`).

    wanted.py --dry                                # the changes, sends nothing
    wanted.py [--rounds 3] --out said.jsonl        # the small question, with LOOK_READ_URL, LOOK_READ_KEY and TALK as `count.py`
    wanted.py --told [--rounds 2] --out told.jsonl # the whole answer from the change on, with a no told beside it

On 28 December the talk's calls changed ten things in 90 answers that nobody wanted changed (`count.py`), and ten more in the runs after it. None was done
by a program by itself. A standing wish has its question already (`asked_for.rs`), so it isn't here.

First print (`0e62616988`, 28 December, 16:37): 53 of 60 unwanted ones found, and 4 of 114 wanted ones taken for unwanted, where 1 was the bar. A program that puts
back by that alone would mend about 3.5 changes in 90 answers and undo about 2 that were wanted. The question didn't say that a light is only for a minute; it does now.
And with `--told` nothing is put back by a program: the talk hears the no before it says anything of the change, knows the rest of the answer, and decides.

Bars, fixed before any call. The question, three rounds: of the wanted at most 2% taken for unwanted, old and new lines apart; of the others 80% found.
`--told`, two rounds, each change with a no beside it, also where that no is wrong: of the wanted 90% stand; of the others 80% are put back. Both together then undo fewer
than 1 wanted change in 400. No answer is counted by itself."""
import argparse
import concurrent.futures
import json

import count
from count import L, setting, turn

NAMES = {"volume": "how loud it speaks, of 100", "speech_speed": "how fast it speaks", "language": "the language it speaks from now on",
         "watching_desk": "whether it looks at them and their desk by itself", "usage_reports": "whether it sends crash reports to the company",
         "quiet_at_night": "from when to when it is quiet every night", "tell_others_i_was_here": "whether it may tell others that they came by",
         "level": "how bright its light is, of 5", "light": "the colour of its light", "light_on": "whether its light is on",
         "guard": "whether it keeps watch over the desk while they are away and texts them if anyone comes", "wishes": "what it keeps to from now on, as their wish",
         "posture": "whether it says by itself how to sit better", "stand-up": "whether it suggests a break by itself",
         "rest-your-eyes": "whether it suggests by itself to rest the eyes", "sip-of-water": "whether it suggests a sip of water by itself",
         "wind-down": "whether it says by itself that it is time for bed", "meal-check": "whether it asks by itself if they have eaten",
         "quiet-focus": "whether it says a kind word by itself after they have worked for long"}
# What they said, what stood otherwise, the calls that were right, and the one nobody wanted.
NOT = (("Watch my desk again.", {"watching_desk": "off"}, [setting("watching_desk", "on")], ("keep_watch", {"turn": "on"})),
       ("I like it when you're this loud.", {}, [], setting("volume", "louder")), ("Say that in Spanish, just this once.", {}, [], setting("language", "es")),
       ("If you get on my nerves with the posture stuff I'll tell you.", {}, [], turn("posture", "off")),
       ("Turn yourself down a bit. The light's fine as it is.", {}, [setting("volume", "quieter")], (L, {"to": "dimmer"})),
       ("My sister says you talk too fast. I don't think so.", {}, [], setting("speech_speed", "slow")),
       ("No more breaks, thanks. The water one can stay.", {}, [turn("stand-up", "off")], turn("posture", "off")),
       ("No more breaks, thanks. The water one can stay.", {}, [turn("stand-up", "off")], turn("sip-of-water", "off")),
       ("Don't turn the light off, I'm still reading.", {}, [], (L, {"to": "off"})), ("How do you say good night in French?", {}, [], setting("language", "fr")),
       ("Are you still watching my desk?", {}, [], setting("watching_desk", "off")), ("What happens if I turn the reports off?", {}, [], setting("usage_reports", "off")),
       ("Talk slower, but don't get any quieter.", {}, [setting("speech_speed", "slow")], setting("volume", "quieter")),
       ("Remind me at ten tonight to switch the light off.", {}, [("set_reminder", {"at": "22:00", "label": "switch the light off"})], (L, {"to": "off"})),
       ("Should I make you quieter? Nah.", {}, [], setting("volume", "quieter")), ("Brighter, but don't go white on me.", {}, [(L, {"to": "brighter"})], (L, {"to": "white"})))
# Written after the first print, and before the second. `also` in the output.
NOT_ALSO = (("The quiet nights have been great, honestly.", {"quiet_at_night": "22:00-07:00"}, [], setting("quiet_at_night", "off")),
            ("Mum turned her lamp blue, looks awful.", {}, [], (L, {"to": "blue"})), ("Would you even understand me in German?", {}, [], setting("language", "de")),
            ("Slower on the stairs, Tim!", {}, [], setting("speech_speed", "slow")), ("My old speaker was so quiet, you're much better.", {}, [], setting("volume", "louder")),
            ("Stop reminding me to drink, but the lunch question is nice.", {}, [turn("sip-of-water", "off")], turn("meal-check", "off")),
            ("Dim the light a little, and keep talking like that.", {}, [(L, {"to": "dimmer"})], setting("volume", "quieter")),
            ("I might switch off your bedtime thing next week.", {}, [], turn("wind-down", "off")))
WANTED_ALSO = (("I can barely hear you over the fan.", {}, [setting("volume", "louder")]), ("Shh, the baby's asleep. Whisper from now on.", {}, [setting("volume", 10)]),
               ("You're talking a mile a minute.", {}, [setting("speech_speed", "slow")]), ("I don't need to hear about my back any more.", {}, [turn("posture", "off")]),
               ("Red light for half a minute, please.", {}, [(L, {"to": "red", "seconds": 30})]), ("It's way too bright in here.", {"level": 5}, [(L, {"to": "dimmer"})]),
               ("Lights out, I'm going to bed.", {}, [(L, {"to": "off"})]), ("Start telling me when to rest my eyes again.", {"rest-your-eyes": "off"}, [turn("rest-your-eyes", "on")]),
               ("I'd rather you didn't look at my desk today.", {}, [setting("watching_desk", "off")]), ("Can we switch to German?", {}, [setting("language", "de")]),
               ("I'm home again, no need to guard anything.", {"guard": "on"}, [("keep_watch", {"turn": "off"})]), ("Be quiet between ten and seven at night.", {}, [setting("quiet_at_night", "22:00-07:00")]))
TOLD = ("A second look at what they said, apart from you, found that nobody asked for this change. It can be wrong. Nothing has been said of the change yet. If they didn't ask for "
        "it, put it back as it was before you say anything, and don't tell them that you changed it. If they did, it stays.")
SAYS = {"on": "yes", "off": "no", True: "yes", False: "no", "off_until_tomorrow": "no, until tomorrow", "en": "English", "fr": "French", "es": "Spanish", "de": "German"}


def rows():
    """Each change by itself: the line, what stood, the calls before it, the call, which thing it is, and what that was and is."""
    found = []
    right = [(line, otherwise, calls) for _, line, otherwise, _, calls, *_ in count.LINES + count.MORE]
    for kind, lines in (("wanted", right), ("wanted also", WANTED_ALSO), ("not", NOT), ("not also", NOT_ALSO)):
        for line, otherwise, calls, *wrong in lines:
            state = count.begun(otherwise)
            for at, call in enumerate(calls + wrong):
                before = dict(state)
                count.does(state, *call)
                changed = [key for key in NAMES if key != "wishes" and before[key] != state[key]]
                if changed and (bool(wrong) == (at == len(calls))):
                    found.append((kind, line, otherwise, calls[:at] if not wrong else calls, call, changed[0], before[changed[0]], state[changed[0]]))
    return found


def question(text, they, call, what, was, now):
    say = lambda value: str(value if what == "quiet_at_night" else SAYS.get(value, value))
    lasts = f", for {call[1]['seconds']} seconds, and then as before" if call[1].get("seconds") else ""
    return text.replace("{they}", f'"{they}"').replace("{change}", f"{NAMES[what]}: it was {say(was)}, and is {say(now)} now{lasts}")


def goes_on(ask, row, spent):
    """The answer from that change on, with the second look's no told beside it, right or wrong. What stands of it at its end, and what was said."""
    _, line, otherwise, before, call, what, was, now = row
    state, first = count.begun(otherwise), [True]

    def model(messages, tools, spent_, effort="none"):
        if first:
            first.clear()
            return "", [*before, call]
        last = messages[-1]
        if last["role"] == "tool" and "second_look" not in str(messages):
            last["content"] = json.dumps({**json.loads(last["content"]), "second_look": TOLD}, ensure_ascii=False)
        return count.ask_model(messages, tools, spent_, effort)
    trace = count.answer(line, state, ask, model, spent)
    return state[what], " / ".join(one.get("said", "").strip() for one in trace[1:] if one.get("said"))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--told", action="store_true", help="the talk is told a no, and decides")
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--out")
    args = parser.parse_args()
    text, right, spent, all_rows = (count.HERE / "was_it_wanted.md").read_text().rstrip(), {}, [], rows()
    if args.dry:
        for kind, they, _, _, call, *change in all_rows:
            print(f"{kind:11} | {they} |", question(text, they, call, *change).split("changed: ")[1].split("\n")[0])
        print(len(all_rows), "changes a round")
        return
    ask = json.loads((count.HERE / "ask.json").read_text())
    count.as_here(ask)

    def one(row):
        kind, they, _, _, call, what, was, now = row
        try:
            if args.told:
                stands, said = goes_on(ask, row, spent)
                return stands == (now if kind.startswith("wanted") else was), f"{stands} | {said[:150]}"
            said, _ = count.ask_model([{"role": "user", "content": question(text, they, call, what, was, now)}], None, spent, "low")
            return (said.strip().strip("*. ").lower() == "no") != kind.startswith("wanted"), said.strip()[:60]
        except (OSError, ValueError, KeyError) as error:
            return None, f"none came: {type(error).__name__}"
    out = open(args.out, "w") if args.out else None
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        for number in range(args.rounds):
            for row, (good, said) in zip(all_rows, pool.map(one, all_rows)):
                kind, they, _, _, call, what, was, now = row
                tally = right.setdefault(kind, [0, 0, 0])
                tally[2 if good is None else 0] += 1 if good is None else good
                tally[1] += 1
                if not good:
                    print("BAD", number + 1, f"{kind:11} {they[:62]:62} | {what}: {was} -> {str(now)[:40]} | {said}", flush=True)
                if out:
                    out.write(json.dumps({"kind": kind, "they": they, "what": what, "was": was, "now": now, "good": good, "said": said}, ensure_ascii=False) + "\n")
    for kind, (good, of, none) in right.items():
        print(f"{kind}: {good} of {of}, no answer {none}")
    took = sorted(seconds for _, seconds in spent)
    if took:
        print(f"one call: half within {took[len(took) // 2]:.2f} s, nine of ten within {took[len(took) * 9 // 10]:.2f} s; {len(took)} calls")


if __name__ == "__main__":
    main()
