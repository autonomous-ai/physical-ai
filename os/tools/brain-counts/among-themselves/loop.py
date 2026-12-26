"""Two people talk to each other, and the lamp takes a line of theirs for its own. What of the next one?

    python3 loop.py --url https://…/chat/completions --key-file FILE [--model NAME] [--at-once 4]
    python3 loop.py --judge yes|no        without a model: a judge that always says so; --show prints what it is told

On the lamp 33 of 101 lines between people were taken for it, 31 of them soon after it had spoken (#12992 c8093115627, 26 Dec). In `pairs.py` (Quiet) the lamp has kept out of the talk so far.
Here each line is judged with what the judge itself made of those before it: a line it takes gets the lamp's answer, and that answer stands before the next line. That is the loop.

`today`: as `for_me.rs` tells it. Beside it, from what `world/state` has of each line already (`called.why`, `said.answers`) and `Heard::of` leaves out:
`why`:   at each thing the lamp said, what it said it for: somebody had called it by its name, or nobody had and it took a line for its own, or nobody had asked at all.
`since`: the same in one sentence before the line: who called it by name last and how long ago, and how often it has spoken since without being called.
`to`:    at each line of theirs that it judged to be for somebody else, that it was.
`why_to`: `why` and `to`.

Voices as the lamp has them: a line under 1.5 s has no letter, only "somebody". Nobody is in view. The price: eight talks with the lamp that go on without its name, some by two people, judged in the same loop.
All lines are in said.py. Python alone; the key comes from a file and is never printed."""
import argparse, collections, concurrent.futures, json, os, re, sys, time, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import said

WAYS = ("today", "why", "since", "to", "why_to")
VOICE_FROM_S = 1.5


def question(path=None):
    """The product's own, or another wording of it, which has to have the two sentences the program changes."""
    text = open(path or os.path.join(HERE, "../../../crates/mind/src/for_me.md")).read().rstrip()
    code = open(os.path.join(HERE, "../../../crates/mind/src/for_me.rs")).read()
    # As `ask_of` changes it once the ears have said how sure they are, taken from the program itself.
    block = code[code.index("const OR_NOBODY"):]
    words = re.findall(r'"((?:[^"\\]|\\.)*)"', block[:block.index("];")])
    assert len(words) == 4, words
    for as_ever, now in zip(words[::2], words[1::2]):
        assert text.count(as_ever) == 1, as_ever
        text = text.replace(as_ever, now)
    return text


def long_s(words):
    return 0.4 + len(words.split()) / 2.6


class Row:
    """Something said: `who` is A, B, C or "you"; `why` of the lamp's: name, guess or own; `to` of theirs: whether the judge took it for the lamp."""

    def __init__(self, who, words, end_s, why=None, to=None, of=None):
        self.who, self.words, self.end_s, self.why, self.to, self.of = who, words, end_s, why, to, of


def told(way, rows, who, words, now_s):
    letters = {}

    def name(row_who, row_words):
        if row_who == "you":
            return "you"
        if long_s(row_words) < VOICE_FROM_S:
            return "somebody"
        return f"voice {letters.setdefault(row_who, 'ABCDEF'[len(letters)])}"

    text = "In view: nobody.\nSaid before, oldest first:\n"
    for row in rows:
        note, by = "", name(row.who, row.words)
        if way in ("why", "why_to") and row.who == "you":
            note = {"name": " (You had been called by your name.)",
                    "guess": " (Nobody had called you by your name. You took the words before it to be for you.)",
                    "own": " (Nobody had asked you anything.)"}[row.why]
        if way in ("to", "why_to") and row.who != "you" and row.to is False:
            note = " (You took that to be for somebody else.)"
        text += f'- {round(now_s - row.end_s)} s ago, {by} said: "{row.words}"{note}\n'
    if not rows:
        text += "- nothing\n"
    if way == "since":
        calls = [row for row in rows if row.who != "you" and row.to == "name"]
        after = calls[-1].end_s if calls else -1.0
        spoke = sum(row.who == "you" and row.why != "name" and row.end_s > after for row in rows)
        if calls:
            text += f"Last called by your name: {round(now_s - calls[-1].end_s)} s ago, by {name(calls[-1].who, calls[-1].words)}."
        else:
            text += "Nobody has called you by your name in all this."
        text += f" Since then you have spoken {spoke} times without being called.\n" if calls and spoke else f" You have spoken {spoke} times without being called.\n" if spoke else "\n"
    text += f'Just now, {name(who, words)} said: "{words}"\n'
    return text + "By the sound alone you are 97 of 100 sure that a person spoke just now."


def play(way, start, lines, judge):
    """`start`: rows there already. `lines`: (who, words, answer), each judged with what came of those before. Gives the judge's word for each."""
    rows, at, words_of = list(start), start[-1].end_s if start else 0.0, []
    for who, words, answer in lines:
        at += (2.5 if rows and rows[-1].who == "you" else 0.8) + long_s(words)
        word = judge(told(way, rows, who, words, at))
        words_of.append(word)
        took = word == "lamp"
        rows.append(Row(who, words, at, to=True if took else None if word == "no answer" else False))
        if took:
            at += 1.4 + long_s(answer)
            rows.append(Row("you", answer, at, why="guess"))
    return words_of


def called(n, who):
    ask, answer = said.CALLS[n % len(said.CALLS)]
    asked = long_s(ask)
    return [Row(who, ask, asked, to="name"), Row("you", answer, asked + 1.4 + long_s(answer), why="name")]


def plays():
    """(kind, for the lamp, start, lines)"""
    for n, pair in enumerate(said.PAIRS):
        lines = [("AB"[at % 2], *line) for at, line in enumerate(pair)]
        remark = said.REMARKS[n % len(said.REMARKS)]
        yield "a third had called", False, called(n, "C"), lines
        yield "one of the two had called", False, called(n, "A"), lines
        yield "it had made a remark", False, [Row("you", remark, long_s(remark), why="own")], lines
    for n, talk in enumerate(said.TALKS):
        yield "talk, called just before", True, called(n, "A"), talk
        yield "talk, never called", True, [], talk


def options(doc):
    p = argparse.ArgumentParser(description=doc, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--url"); p.add_argument("--key-file"); p.add_argument("--model", default="qwen/qwen4-35b-a3b"); p.add_argument("--at-once", type=int, default=4)
    p.add_argument("--judge", choices=("yes", "no")); p.add_argument("--wording", help="a file with another wording of the question"); p.add_argument("--show", action="store_true")
    return p


def judge_of(p, a, wording=None):
    """Who says whom a line was said to: the model, or with --judge always the same word."""
    asked = question(wording or a.wording)
    if a.judge:
        def judge(text):
            return "lamp" if a.judge == "yes" else "person"
    elif a.url and a.key_file:
        key = open(a.key_file).read().strip()

        def judge(text):
            body = {"model": a.model, "messages": [{"role": "system", "content": asked}, {"role": "user", "content": text}], "temperature": 0, "max_tokens": 8}
            # Each is told in its own way not to think first, as `pai-mind` tells it (`model.rs`).
            body |= {"thinking": {"type": "disabled"}} if "deepseek" in a.model else {"chat_template_kwargs": {"enable_thinking": False}}
            request = urllib.request.Request(a.url, json.dumps(body).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + key})
            for turn in range(3):
                try:
                    answer = json.load(urllib.request.urlopen(request, timeout=30))["choices"][0]["message"]["content"] or ""
                    return (re.findall(r"[a-z]+", answer.lower()) or ["no answer"])[0]
                except Exception:
                    time.sleep(2 ** turn)
            return "no answer"
    else:
        p.error("--url and --key-file, or --judge")
    return judge


def main():
    p = options(__doc__)
    a = p.parse_args()
    judge = judge_of(p, a)
    if a.show:
        for way in WAYS:
            seen = []
            _, _, start, lines = list(plays())[1]
            play(way, start, lines[:3], lambda text: seen.append(text) or judge(text))
            print(f"## {way}\n{seen[-1]}\n")
        return
    jobs = [(way, *one) for way in WAYS for one in plays()]
    with concurrent.futures.ThreadPoolExecutor(a.at_once) as pool:
        words = list(pool.map(lambda job: play(job[0], job[3], job[4], judge), jobs))
    wrong, all_of, firsts, after, lost = (collections.Counter() for _ in range(5))
    lines_wrong = collections.defaultdict(collections.Counter)
    for (way, kind, ours, _, lines), said_to in zip(jobs, words):
        broke = False
        for at, ((_, line, _), word) in enumerate(zip(lines, said_to)):
            if word == "no answer":
                lost[way] += 1
                continue
            all_of[way, kind] += 1
            bad = (word == "lamp") != ours
            wrong[way, kind] += bad
            lines_wrong[way][f"{'lost' if ours else 'taken'}: {line}"] += bad
            if not ours:
                all_of[way, "after"] += broke
                after[way] += bad and broke
                firsts[way] += bad and not broke
                broke |= bad
    kinds = list(dict.fromkeys(kind for kind, *_ in plays()))
    print("| way | " + " | ".join(("lost: " if kind.startswith("talk") else "taken: ") + kind for kind in kinds) + " | pairs it broke into: first line taken | taken after that | no answer |\n|---|" + "---:|" * (len(kinds) + 3))
    for way in WAYS:
        print(f"| `{way}` | " + " | ".join(f"{wrong[way, kind]} of {all_of[way, kind]}" for kind in kinds) + f" | {firsts[way]} of {3 * len(said.PAIRS)} | {after[way]} of {all_of[way, 'after']} | {lost[way]} |")
    for way in WAYS:
        print(f"\n## {way}", *(f"{n} x {line}" for line, n in lines_wrong[way].most_common(25) if n), sep="\n")


if __name__ == "__main__":
    main()
