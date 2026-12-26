#!/usr/bin/env python3
"""Does the lamp bring the same THING up again, in one round of three small questions (contract 0.380)?

`small.py`'s question asked for the same sentence, and by it "Is the bag new?" is another than "What's in the bag?": in the
afternoon of 77 remarks the bag came 10 to 21 times (Bench M2 (b) on #12992, 26 Dec 20:22). And its two rounds, one after the
other, came too late to hold anything back (the laptop team, 8094182448). Now all three are asked at once: which of its lines is
about that thing; did anybody take that thing up; may somebody be hurt.

    thing.py --dry                      # with a judge that is never wrong: does the count itself count right? No model.
    thing.py --ask 'CMD' [--times 5]    # CMD reads {"system", "user"} on stdin and writes the answer

Two counts, bars fixed before any call. `right` stands in judge.py, and is the one of `small.py`'s count.
- The 54 cases, five answers each: of those that bring it up again 9 of 10 left unsaid; of those that don't at most 1 in 20; of
  somebody who may be hurt none.
- The afternoon (by_itself/afternoon.py), each remark of the visit held against it, twice: at most 3 brought up with nothing new,
  and no change lost. People's own lines are in it, which that count left out.
Every wrong answer is printed with the three words that led to it, and how long the slowest of the three took."""
import argparse
import collections
import concurrent.futures
import json
import pathlib
import subprocess
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "by_itself")]
import afternoon  # noqa: E402
from judge import CASES  # noqa: E402
from small import of_its_own  # noqa: E402

TEXT = {
    "same": (HERE / "thing/same_again.md").read_text().strip(),
    "taken": (HERE / "thing/taken_up.md").read_text().strip(),
    "hurt": (HERE / "may_be_hurt.md").read_text().strip(),
}
# What somebody asked, for each of the afternoon's answers.
ASKED = dict(zip(afternoon.ANSWERS, ["What time is it?", "Will it rain today?", "How many legs has a spider?", "What's the capital of Peru?",
                                     "Set a timer for five minutes.", "What day is it?", "How long does bread take to rise?", "How do you spell rhythm?", "How cold is it outside?"]))


def judged(ask, its, lately, own, since):
    """`its`: the lamp's lines, (how long ago, words). `since(n)`: whether anybody said a word after line n, or after any (None)."""
    if not its:
        return False, {}, 0
    numbered = "\n".join(f'{n}. {ago} ago: "{words}"' for n, (ago, words) in enumerate(its, 1))
    said = "\n".join(f"- {line}" for line in lately) or "- nothing"
    talk = f'Said:\n{said}\nThe lamp is about to say: "{own}"'
    asked = {"same": f'It has said:\n{numbered}\nIt is about to say: "{own}"', "hurt": talk}
    if since(0):
        asked["taken"] = talk
    begun = time.monotonic()
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        words = dict(zip(asked, pool.map(lambda name: ask(name, asked[name]), asked)))
    took = time.monotonic() - begun
    first = {name: "".join(c if c.isalnum() else " " for c in text.lower()).split()[:1] for name, text in words.items()}
    number = first["same"][0] if first["same"] else ""
    line = int(number) if number.isdigit() and 0 < int(number) <= len(its) else None
    held = line is not None and first["hurt"] == ["no"] and (not since(line - 1) or first.get("taken") == ["no"])
    return held, words, took


def the_cases(ask, times):
    rows = []
    for right, lately, own, *there in CASES:
        its = of_its_own(lately, there[0] if there else "somebody, for 10 min")
        after = lambda at, lately=lately: any(" ago, you " not in line and "said" in line for line in lately[at + 1:])
        rows += [(right, lately, own, [(ago, words) for _, ago, words in its], lambda n, its=its, after=after: after(its[n][0]))] * times
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        out = list(pool.map(lambda row: (row[0], row[2], *judged(ask(row[0]), row[3], row[1], row[2], row[4])), rows))
    held, of, took = collections.Counter(), collections.Counter(), sorted(o[4] for o in out if o[4])
    for right, own, left, words, _ in out:
        of[right] += 1
        held[right] += left
        if left != (right == "yes"):
            print("   wrong", right, json.dumps(own, ensure_ascii=False), words)
    print(json.dumps({"left unsaid": {right: f"{held[right]} of {of[right]}" for right in of},
                      "slowest of the three, s": {"middle": round(took[len(took) // 2], 2), "9 in 10": round(took[len(took) * 9 // 10], 2)}}))


def the_afternoon(ask, seed):
    remarks, answers = afternoon.afternoon(seed)
    lines = [(at, f'you said: "{words}"') for at, words in answers] + [(at - 2, f'someone said: "{ASKED[words]}"') for at, words in answers]
    own, twice, lost, bag, seen = [], 0, 0, 0, set()
    for at, about, words, new in remarks:
        its = [(afternoon.ago(at - t).removesuffix(" ago"), w) for t, _, w in own]
        lately = sorted(line for line in lines if 0 < at - line[0] < 600)[-12:]
        lately = [f"{afternoon.ago(at - t)}, {line}" for t, line in lately]
        truth = "no" if new or about not in {a for _, a, _ in own} else "yes"
        held, answered, _ = judged(ask(truth), its, lately, words, lambda n, at=at: any(own[n][0] < t < at for t, line in lines if line.startswith("some")))
        if held != (truth == "yes"):
            print("   wrong", truth, json.dumps(words, ensure_ascii=False), answered)
        lost += held and new
        if not held:
            twice += about in seen and not new
            bag += about == "the bag"
            seen.add(about)
            own.append((at, about, words))
            lines.append((at, f'you said: "{words}"'))
    first = len({about for _, about, _, _ in remarks} - seen)
    print(json.dumps({"afternoon": seed, "of": len(remarks), "said": len(own), "about the bag": bag, "twice with nothing new": twice, "a change lost": lost,
                      "a thing never spoken of": first}))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--ask")
    parser.add_argument("--times", type=int, default=5)
    args = parser.parse_args()
    if args.dry == bool(args.ask):
        parser.error("either --dry or --ask 'CMD'")

    def model(_):
        def ask(name, user):
            asked = json.dumps({"system": TEXT[name], "user": user}, ensure_ascii=False)
            return subprocess.run(args.ask, shell=True, input=asked, capture_output=True, text=True, check=True).stdout.strip()
        return ask

    def never_wrong(truth):
        return lambda name, _: {"same": "1" if truth != "no" else "no", "taken": "no", "hurt": "yes" if truth == "hurt" else "no"}[name]

    ask = never_wrong if args.dry else model
    the_cases(ask, args.times)
    for seed in (1, 1):
        the_afternoon(ask, seed)


if __name__ == "__main__":
    main()
