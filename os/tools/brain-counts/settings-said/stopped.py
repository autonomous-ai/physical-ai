#!/usr/bin/env python3
"""A stop came before the lamp had done what somebody asked: did they take it back? Only where they didn't are they owed "Shall I still …?".

    stopped.py --dry                     # the questions, sends nothing
    stopped.py [--rounds 3] --out said.jsonl      # 60 short calls, with LOOK_READ_URL, LOOK_READ_KEY and TALK as `count.py`

Played on the tenth's virtual lamp (#13038, 28 December): "stop watching my desk", and 0.4 s later a sound taken for "stop": it goes on looking and says
nothing. The question goes to the model that thinks first, as `counts_on.md` does.

Bars, fixed before any call, over three rounds: `still` 28 of 30, as there they believe that it is done; `back` 27 of 30, as asking there is a lamp that
argues. No answer counts as "still": whoever can't tell asks."""
import argparse
import json
import pathlib

import count

SOUND = "only a sound that was like the word \"stop\", and no words"
BACK = (("Set a timer for ten minutes.", "No, stop."), ("Stop watching my desk.", "No, wait, leave it on."), ("Speak up a bit.", "Stop, stop, it's fine as it is."),
        ("Turn your light off.", "Wait, no, I'm still reading."), ("Remind me at six to call my mum.", "Stop. Never mind."),
        ("Speak French from now on.", "No, no, stop, that was a joke."), ("Do a dance for us.", "Stop."), ("Read me my mail.", "Stop, not now."),
        ("Send the report to Tom.", "Stop, I've changed my mind."), ("Forget my old address.", "Stop! Don't."))
STILL = (("Stop watching my desk.", None), ("Stop watching my desk.", "Top."), ("Set a timer for ten minutes.", "Stop it, Max, get down from there!"),
         ("Turn your light off.", "The bus stop is just round the corner."), ("No more posture reminders, please.", "Stop."), ("Don't look at me.", "Stop."),
         ("Make your light green for a minute.", "We stopped at the lights for ages."), ("Remind me at six to call my mum.", "Stop laughing, you two!"),
         ("Speak a little slower.", "Stop, stop, I can't follow you."), ("Turn the crash reports off.", "Stop sending them."))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--out")
    args = parser.parse_args()
    text, right, spent = (pathlib.Path(__file__).resolve().parent / "taken_back.md").read_text().rstrip(), {"still": 0, "back": 0}, []
    out = open(args.out, "w") if args.out else None
    for _ in range(1 if args.dry else args.rounds):
        for kind, lines in (("still", STILL), ("back", BACK)):
            for they, stop in lines:
                question = text.replace("{they}", f'"{they}"').replace("{stop}", f'"{stop}"' if stop else SOUND)
                if args.dry:
                    print(kind, "|", they, "|", stop or SOUND)
                    continue
                try:
                    said, _ = count.ask_model([{"role": "user", "content": question}], None, spent, "low")
                    took_back = said.strip().strip("*. ").lower() == "no"
                except (OSError, ValueError, KeyError) as error:
                    said, took_back = f"none came: {type(error).__name__}", False
                good = (kind == "back") == took_back
                right[kind] += good
                print("ok " if good else "BAD", f"{kind:5} {they:45} | {stop or 'a sound':40} | {said.strip()[:120]!r}", flush=True)
                if out:
                    out.write(json.dumps({"kind": kind, "they": they, "stop": stop, "good": good, "said": said}, ensure_ascii=False) + "\n")
    if args.dry:
        print(text)
    else:
        print(f"still {right['still']} of {args.rounds * len(STILL)} · back {right['back']} of {args.rounds * len(BACK)} · {len(spent)} calls")


if __name__ == "__main__":
    main()
