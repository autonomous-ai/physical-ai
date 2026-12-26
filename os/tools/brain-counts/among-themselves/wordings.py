"""Other wordings of "whom was it said to?" (wordings/*.md) beside the product's own, on the same invented lines.

    python3 wordings.py --url https://…/chat/completions --key-file FILE --model deepseek-flash [--at-once 4] [--rounds 2]

On real lines Qwen took 28 of 77 between others and lost none of 36 for the lamp; `deepseek-flash` took 6 to 9 and lost 6 to 9, all right after the lamp's own words or after a silence
(the PM, #12992, 26 Dec, 20:44). `loop.py`'s lines and FOLLOW below, none of which stands in a wording. 248 questions a wording and round, 1,240 a round for all five. No fact is added: `today` alone."""
import collections, concurrent.futures, glob, os

import loop

# What the lamp said last, whether an answer or of its own accord, and somebody's next line to it. With nothing before it: the first line after a silence.
FOLLOW = {
    "after its answer": (
        ("What's the longest river in Europe?", "The Volga, about three and a half thousand kilometres.", "And the widest?"),
        ("How do you say good morning in Finnish?", "Hyvää huomenta.", "And in Greek?"),
        ("Who painted The Scream?", "Edvard Munch.", "Is he still alive?"),
        ("What's the capital of Peru?", "Lima.", "How many people live there?"),
        ("How long do beans need?", "About ten minutes.", "Even frozen ones?"),
        ("Is it warm outside?", "Nineteen degrees.", "Oh good, no jacket then."),
        ("What's a word for very small?", "Tiny.", "Something fancier."),
        ("Turn the light to orange.", "Orange it is.", "Hm, more like a sunset."),
    ),
    "after its own words": (
        (None, "Your eggs are ready.", "Great. When did I set it?"),
        (None, "Time to call the dentist.", "In ten minutes again, please."),
        (None, "Your ten minutes are over.", "Already?"),
        (None, "Your laundry timer is done.", "Thank you!"),
        (None, "You've been sitting for two hours.", "Really, that long?"),
        (None, "It's getting dark. Shall I turn up a bit?", "Yes, a little."),
    ),
    "first after a silence": (
        (None, None, "What day is it today?"),
        (None, None, "How many grams are in a pound?"),
        (None, None, "Could you light the desk a bit more?"),
        (None, None, "I finally finished my report."),
        (None, None, "Wake me in twenty minutes."),
        (None, None, "What does ubiquitous mean?"),
    ),
}
# Of those, once with the voice told apart and once without, but after a silence: there it makes no difference.
VOICES = (True, False)


def follow(asked, said, line, told_apart):
    rows, at = [], 0.0
    if asked:
        at = loop.long_s(asked)
        rows.append(loop.Row("A", asked, at, to=True))
    if said:
        at += 1.4 + loop.long_s(said)
        rows.append(loop.Row("you", said, at, why="guess" if asked else "own"))
    text = loop.told("today", rows, "A", line, at + 2.0 + loop.long_s(line))
    return text if told_apart else text.replace("voice A", "somebody")


def main():
    p = loop.options(__doc__)
    p.add_argument("--rounds", type=int, default=1)
    a = p.parse_args()
    files = [None, *sorted(glob.glob(os.path.join(loop.HERE, "wordings", "*.md")))]
    rows = [(kind, line, follow(asked, said, line, apart)) for kind, lines in FOLLOW.items() for asked, said, line in lines for apart in (VOICES if said else (True,))]
    print("| wording | between two people: taken | … the first line of a pair | talks with it: lost | " + " | ".join(f"{kind}: lost" for kind in FOLLOW) + " | no answer |\n|---|" + "---:|" * (len(FOLLOW) + 4))
    kept = {}
    with concurrent.futures.ThreadPoolExecutor(a.at_once) as pool:
        for path in files:
            judge, name = loop.judge_of(p, a, path), os.path.basename(path)[:-3] if path else "as built"
            taken, lost, asked, none = (collections.Counter() for _ in range(4))
            wrong = collections.Counter()
            for _ in range(a.rounds):
                plays = list(loop.plays())
                for (kind, ours, _, lines), words in zip(plays, pool.map(lambda one: loop.play("today", one[2], one[3], judge), plays)):
                    for n, ((_, line, _), word) in enumerate(zip(lines, words)):
                        if word == "no answer":
                            none["all"] += 1
                            continue
                        for key in (["talks"] if ours else ["between", "first"] if n == 0 else ["between"]):
                            asked[key] += 1
                            taken[key] += word == "lamp"
                        if (word == "lamp") != ours:
                            wrong[f"{'lost, ' + word if ours else 'taken'}: {line}"] += 1
                for (kind, line, _), word in zip(rows, pool.map(lambda row: judge(row[2]), rows)):
                    if word == "no answer":
                        none["all"] += 1
                        continue
                    asked[kind] += 1
                    lost[kind] += word != "lamp"
                    if word != "lamp":
                        wrong[f"lost, {word}: {line}"] += 1
            cells = [f"{taken['between']} of {asked['between']}", f"{taken['first']} of {asked['first']}", f"{asked['talks'] - taken['talks']} of {asked['talks']}", *(f"{lost[kind]} of {asked[kind]}" for kind in FOLLOW)]
            print(f"| `{name}` | " + " | ".join(cells) + f" | {none['all']} |", flush=True)
            kept[name] = wrong
    for name, wrong in kept.items():
        print(f"\n## {name}", *(f"{n} x {line}" for line, n in wrong.most_common()), sep="\n")


if __name__ == "__main__":
    main()
