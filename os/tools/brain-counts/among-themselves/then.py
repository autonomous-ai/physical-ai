"""Somebody answers before the lamp has said a word. Does that tell whom the line was for?

    python3 then.py --url https://…/chat/completions --key-file FILE [--model NAME] [--at-once 4]
    python3 then.py --judge yes|no        without a model; --show prints what it is told
    python3 then.py --runs RUNDIR …       no model: of the lines the lamp took in real runs, before how many of its first words did somebody speak?

By its own words "What's another word for quick?" can't be told apart: the first line of a pair was taken in 17 of 30 (Bench M2 (b), #12992 c8094077743, 26 Dec). A person waits a moment, hears somebody
else answer, and knows. The lamp needs a second or two before its first word, and people answer each other sooner.
`today`: a line is asked about once. `then`: one it takes is asked about again with what was said right after it, if that comes before the lamp's first word; it answers only if both are for it.
The lines are said.py's pairs, after the same three beginnings as in loop.py. The price: AFTER, lines for the lamp with something said right after them that is no answer to them: by the same person, or by another."""
import collections, concurrent.futures, json, os

import loop
import said

# For the lamp; then what is said right after it, by whom.
AFTER = (
    ("What can I cook with two eggs?", "A", "Something quick."), ("What can I cook with two eggs?", "B", "Good idea, I'm hungry."),
    ("How far is the moon?", "A", "In kilometres, I mean."), ("How far is the moon?", "B", "Oh, I've always wondered."),
    ("Can you do green?", "A", "Dark green."), ("Can you do green?", "B", "Yes, green!"),
    ("Do you know a good book for the train?", "A", "Nothing sad."), ("Do you know a good book for the train?", "B", "I need one too."),
    ("Is it going to snow tonight?", "A", "I have to drive."), ("Is it going to snow tonight?", "B", "I hope so."),
    ("Set a timer for eight minutes.", "A", "For the pasta."), ("Set a timer for eight minutes.", "B", "Is the pasta in already?"),
    ("Who won the match last night?", "A", "The one in Rome."), ("Who won the match last night?", "B", "Don't say it, I haven't seen it!"),
    ("Tell us a story.", "A", "A short one."), ("Tell us a story.", "B", "With a dragon."),
    ("Turn the light down a bit.", "A", "My eyes hurt."), ("Turn the light down a bit.", "B", "Thanks, that was bright."),
    ("Remind me to call my sister tomorrow.", "A", "In the morning."), ("Remind me to call my sister tomorrow.", "B", "Say hello from me."),
)


def followed(text, who, words):
    """`text` with what came right after the line, in the place where it belongs."""
    head, ears = text.rsplit("\n", 1)
    by = "somebody" if loop.long_s(words) < loop.VOICE_FROM_S else "another voice" if who == "B" else "the same voice"
    return f'{head}\nRight after that, before you have said anything, {by} said: "{words}"\n{ears}\nThe question is only whom the line before that was said to.'


def pairs(judge, way):
    """(which of the pair's lines, taken?) for each, with the lamp's own answers standing before the next line, as in loop.py."""
    def one(job):
        start, lines = job
        rows, at, found = list(start), start[-1].end_s, []
        for n, (who, words, answer) in enumerate(lines):
            at += (2.5 if rows[-1].who == "you" else 0.8) + loop.long_s(words)
            text = loop.told("today", rows, who, words, at)
            word = judge(text)
            if word == "lamp" and way == "then" and n + 1 < len(lines):
                # Told by its voice against this line's: the pair takes turns, so it is always the other one.
                word = judge(followed(text, "B", lines[n + 1][1]))
            found.append((n, word))
            rows.append(loop.Row(who, words, at, to=word == "lamp"))
            if word == "lamp":
                at += 1.4 + loop.long_s(answer)
                rows.append(loop.Row("you", answer, at, why="guess"))
        return found
    return one


def before_its_words(rows):
    """Of real rows (`at` ms, topic, body): (lines taken with no name, those of them after which another line began before the lamp spoke)."""
    begun, spoke, taken = [], [], []
    seen = set()
    for at, topic, body in sorted(rows, key=lambda row: row[0]):
        if topic == "hearing/turn" and body.get("line") and body["line"] not in seen:
            seen.add(body["line"])
            begun.append((at, body["line"]))
        elif topic == "voice/state" and body.get("state") == "speaking":
            spoke.append(at)
        # A settled verdict is said again for the line's second reading: each line counts once.
        elif topic == "call/verdict" and body.get("settled") and (body.get("called") or {}).get("why") == "for_me" and all(line != body["line"] for _, line in taken):
            taken.append((at, body["line"]))
    sooner = 0
    for at, line in taken:
        starts = [when for when, its in begun if its == line]
        first = next((when for when in spoke if when > at), None)
        sooner += any((starts or [at])[0] < when and (first is None or when < first) and when < at + 10_000 for when, its in begun if its != line)
    return len(taken), sooner


def real(folder):
    path = os.path.join(folder, "bus.jsonl") if os.path.isdir(folder) else folder
    with open(path, encoding="utf-8") as rows:
        for row in rows:
            try:
                row = json.loads(row)
            except ValueError:
                continue
            if row.get("t") in ("hearing/turn", "voice/state", "call/verdict") and isinstance(row.get("b"), dict) and row.get("at"):
                yield row["at"], row["t"], row["b"]


def main():
    p = loop.options(__doc__)
    p.add_argument("--runs", nargs="+")
    a = p.parse_args()
    if a.runs:
        for run in a.runs:
            taken, sooner = before_its_words(real(run))
            print(f"{taken} lines taken with no name; after {sooner} of them somebody began to speak before the lamp's first word")
        return
    judge = loop.judge_of(p, a)
    line = "In view: nobody.\nSaid before, oldest first:\n- nothing\nJust now, voice A said: \"{}\"\nBy the sound alone you are 97 of 100 sure that a person spoke just now."
    if a.show:
        print(followed(line.format(AFTER[1][0]), *AFTER[1][1:]))
        return
    jobs = [(kind, (start, lines)) for kind, ours, start, lines in loop.plays() if not ours]
    print("| way | first lines taken | later lines taken | together | no answer |\n|---|---:|---:|---:|---:|")
    with concurrent.futures.ThreadPoolExecutor(a.at_once) as pool:
        for way in ("today", "then"):
            found = [one for play in pool.map(pairs(judge, way), [job for _, job in jobs]) for one in play]
            took = collections.Counter((n == 0) for n, word in found if word == "lamp")
            none = sum(word == "no answer" for _, word in found)
            print(f"| `{way}` | {took[True]} of {len(jobs)} | {took[False]} of {len(found) - len(jobs)} | {took[True] + took[False]} of {len(found)} | {none} |")
        alone = list(pool.map(lambda row: judge(line.format(row[0])), AFTER))
        then = list(pool.map(lambda row: judge(followed(line.format(row[0]), *row[1:])), AFTER))
    print("\n| for the lamp, and something said right after | lost today | lost with `then`, of those it had |\n|---|---:|---:|")
    for who, by in (("A", "by the same person"), ("B", "by another")):
        rows = [n for n, row in enumerate(AFTER) if row[1] == who]
        had = [n for n in rows if alone[n] == "lamp"]
        print(f"| {by} | {len(rows) - len(had)} of {len(rows)} | {sum(then[n] != 'lamp' for n in had)} of {len(had)} |")
    print("\nlost with `then`:", *(f"{AFTER[n][0]} / {AFTER[n][2]}" for n in range(len(AFTER)) if alone[n] == "lamp" and then[n] != "lamp"), sep="\n")


if __name__ == "__main__":
    main()
