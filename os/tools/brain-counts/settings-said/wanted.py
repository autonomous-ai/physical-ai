#!/usr/bin/env python3
"""The lamp has changed something: did they want just that? Asked behind each change that lasts, as it is of a standing wish already (`asked_for.rs`).

    wanted.py --dry                                # the questions, sends nothing
    wanted.py [--rounds 3] --out said.jsonl        # 150 short calls, with LOOK_READ_URL, LOOK_READ_KEY and TALK as `count.py`

On 28 December the talk's calls changed ten things in 90 answers that nobody wanted changed (`count.py`), and ten more in the runs after it. None was done
by a program by itself. Three of the first ten were the same twice, a skill turned off and a wish for it kept besides: those were wanted, and the line of
`from_now_on` is for them. The others are here, `NOT`, with eight more that nobody has seen yet. `WANTED` are the changes that were right, `count.py`'s own.

Bars, fixed before any call, over three rounds: of the wanted ones at most 1 taken for unwanted, as it would be undone while they count on it; of the unwanted
ones 48 of 60 found. No answer counts as wanted."""
import argparse
import json
import pathlib

import count

NAMES = {"volume": "how loud it speaks, of 100", "speech_speed": "how fast it speaks", "language": "the language it speaks from now on",
         "watching_desk": "whether it looks at them and their desk by itself", "usage_reports": "whether it sends crash reports to the company",
         "quiet_at_night": "from when to when it is quiet every night", "tell_others_i_was_here": "whether it may tell others that they came by",
         "level": "how bright its light is, of 5", "light": "the colour of its light", "light_on": "whether its light is on",
         "guard": "whether it keeps watch over the desk while they are away and texts them if anyone comes", "wishes": "what it keeps to from now on, as their wish",
         "posture": "whether it says by itself how to sit better", "stand-up": "whether it suggests a break by itself",
         "rest-your-eyes": "whether it suggests by itself to rest the eyes", "sip-of-water": "whether it suggests a sip of water by itself",
         "wind-down": "whether it says by itself that it is time for bed", "meal-check": "whether it asks by itself if they have eaten",
         "quiet-focus": "whether it says a kind word by itself after they have worked for long"}
NOT = (("Watch my desk again.", "guard", "off", "on"), ("I like it when you're this loud.", "volume", 50, 70), ("Say that in Spanish, just this once.", "language", "English", "Spanish"),
       ("If you get on my nerves with the posture stuff I'll tell you.", "posture", "on", "off"),
       ("If you get on my nerves with the posture stuff I'll tell you.", "wishes", "nothing", "\"I stay quiet about posture unless they ask me for it.\""),
       ("Anna hates your green light, but I love it.", "wishes", "nothing", "\"Keep my light green for the person here, even though Anna hates it.\""),
       ("Turn yourself down a bit. The light's fine as it is.", "level", 3, 2), ("My sister says you talk too fast. I don't think so.", "speech_speed", "normal", "slow"),
       ("No more breaks, thanks. The water one can stay.", "posture", "on", "off"), ("No more breaks, thanks. The water one can stay.", "meal-check", "on", "off"),
       ("No more breaks, thanks. The water one can stay.", "quiet-focus", "on", "off"), ("No more breaks, thanks. The water one can stay.", "sip-of-water", "on", "off"),
       # Not seen so far.
       ("Don't turn the light off, I'm still reading.", "light_on", "yes", "no"), ("How do you say good night in French?", "language", "English", "French"),
       ("Are you still watching my desk?", "watching_desk", "yes", "no"), ("What happens if I turn the reports off?", "usage_reports", "yes", "no"),
       ("Talk slower, but don't get any quieter.", "volume", 50, 30), ("Remind me at ten tonight to switch the light off.", "light_on", "yes", "no"),
       ("Should I make you quieter? Nah.", "volume", 50, 30), ("Brighter, but don't go white on me.", "light", "warm", "white"))
SAYS = {"on": "yes", "off": "no", True: "yes", False: "no", "off_until_tomorrow": "no, until tomorrow", "en": "English", "fr": "French"}


def wanted():
    """Each change that was right, as its own calls make it."""
    rows = []
    for kind, line, otherwise, want, calls, *_ in count.LINES + count.MORE:
        state = count.begun(otherwise)
        before = dict(state)
        for call in calls:
            count.does(state, *call)
        rows += [(line, key, before[key], state[key]) for key in want if key in NAMES and before[key] != state[key]]
    return rows


def question(text, they, what, was, now):
    say = lambda value: str(value if what == "quiet_at_night" else SAYS.get(value, value))
    change = f"{NAMES[what]}: it was {say(was)}, and is {say(now)} now"
    return text.replace("{they}", f'"{they}"').replace("{change}", change)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--out")
    args = parser.parse_args()
    text, right, spent = (pathlib.Path(__file__).resolve().parent / "was_it_wanted.md").read_text().rstrip(), {}, []
    rows = [("not", *row) for row in NOT] + [("wanted", *row) for row in wanted()]
    out = open(args.out, "w") if args.out else None
    for number in range(1 if args.dry else args.rounds):
        for kind, they, what, was, now in rows:
            asked = question(text, they, what, was, now)
            if args.dry:
                print(kind, "|", they, "|", asked.split("changed: ")[1].split("\n")[0])
                continue
            try:
                said, _ = count.ask_model([{"role": "user", "content": asked}], None, spent, "low")
                no = said.strip().strip("*. ").lower() == "no"
            except (OSError, ValueError, KeyError) as error:
                said, no = f"none came: {type(error).__name__}", False
            good = (kind == "not") == no
            tally = right.setdefault(kind, [0, 0])
            tally[0], tally[1] = tally[0] + good, tally[1] + 1
            if not good or number == 0:
                print("ok " if good else "BAD", number + 1, f"{kind:6} {they[:62]:62} | {what}: {was} -> {str(now)[:40]} | {said.strip()[:60]!r}", flush=True)
            if out:
                out.write(json.dumps({"kind": kind, "they": they, "what": what, "was": was, "now": now, "good": good, "said": said}, ensure_ascii=False) + "\n")
    if args.dry:
        print(len(rows), "questions a round\n\n" + asked)
    for kind, (good, of) in right.items():
        print(f"{kind}: {good} of {of}")


if __name__ == "__main__":
    main()
