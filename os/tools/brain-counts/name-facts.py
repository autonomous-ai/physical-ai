"""Ablation on the six pairs, 44 questions. Never a model change on a lamp.

'empty' is a separate counterfactual. A missing transcript on the current
lamp never reaches the judge. Each question uses the ordinary Qwen route,
including the formulation normally asked of the talker.
"""
import argparse
import json
from pathlib import Path
import runpy

base = runpy.run_path(str(Path(__file__).with_name("six-calls.py")))
OLD = ("{ms} ms {when} the start of this line you heard something much like your name: "
       "{n} of 100, and from 90 you are sure. A name there may be yours, written down "
       "wrong: that happens often. Or it was somebody's name that sounds like yours.")
EARS = ("Two independent readings of the same sound. The one that listens just for your "
        "name heard what sounded like a call to you {ms} ms {when} the start of this line "
        "(score {n} of 100). The reader that writes down the words often gives that very "
        "call a different spelling, even different words. It can also be a mention, or part "
        "of what people are saying to one another.")
NOTE = ("A call to you can be the whole line. A line to another person can be the whole "
        "line too, even when you haven't heard them speak yet. "
        "Use the sound as well as the written words when both are given.")


def question(variant, words, score, ms):
    context = ["Said before, oldest first:", "- nothing"]
    if score is not None:
        cue = OLD if variant == "often" else EARS
        context.append(cue.format(ms=abs(ms), when="before" if ms < 0 else "after",
                                  n=int(score * 100 + .5)))
    if words is None:
        context.append("The reader found no words in that sound.")
    else:
        context.append("Just now, somebody said: " + json.dumps(words, ensure_ascii=False))
    return chr(10).join(context)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true")
    parser.add_argument("--offsets", type=int, nargs=6, default=[0] * 6)
    parser.add_argument("--lines", type=Path)
    args = parser.parse_args()
    lines = json.loads(args.lines.read_text()) if args.lines else base["WORDS"]
    for kind in ("for_me", "for_me_yours"):
        system = (base["MIND"] / (kind + ".md")).read_text().rstrip()
        for variant in ("often", "both"):
            prompt = system
            if variant == "both":
                prompt = prompt.replace("Answer with one word:", NOTE + " Answer with one word:")
            for i, (s, w, at) in enumerate(zip(base["SCORES"], lines, args.offsets, strict=True), 1):
                for score in (s, None):
                    if score is None and w is None:
                        continue
                    text = question(variant, w, score, at)
                    print(kind, variant, "empty" if w is None else i, score,
                          base["ask"](prompt, text) if args.run else repr(text), flush=True)


if __name__ == "__main__":
    main()
