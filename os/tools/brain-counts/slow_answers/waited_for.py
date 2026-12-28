#!/usr/bin/env python3
"""An answer that went on late with all it reads there: what did it wait for?

    python3 -B -I waited_for.py --journal FILE... [--late MS]        FILE as for slow.py: `journalctl` of `pai-mind`, or of all

"model 1: asked at" is when the answer turns to its first piece, not when the model was asked: a talk begun beside the question whom the line was for
has been asked long before. In between the answer may wait for a question of its own (do they want the rest of what was cut? what is this to the
question that is open?). Each question tells itself in the journal as it ends, by its name, so nothing new has to be written down to see it.
For each late answer: which questions ended while it waited, and which of them just as it went on. The bar, set before the first run: one named question ends
within 150 ms of the going on in 12 of the 14 late ones of 28 December's evening. It prints times, line ids, counts and the names of the questions: no word anybody said."""
import argparse, collections, datetime, gzip, re

ZONE = datetime.timezone(datetime.timedelta(hours=7))
LINE = re.compile(r"pai-mind: line (\S+): [a-z_ ]+; first words (?:\d+ ms|none), the end (\d+) ms after it came; \d+ acts.*?; model 1: asked at (\d+) ms(?:, begun at (\d+) ms)?")
ASK = re.compile(r"pai-mind: an ask: (?:([a-z][^,;]*), )?told (\d+) bytes.*?; headers at \d+ ms, (?:begun at (\d+) ms|not begun)")
THOUGHT = re.compile(r"(\d+) in the answer")
LEFT = re.compile(r"pai-mind: an ask was given up(?: at (\d+) ms, without a word yet|, and its answer didn't end): (?:([a-z][^,;]*), )?told (\d+) bytes")
NEAR_MS, THERE_MS = 150, 30


def when(text):
    """The wall's time of a line of the journal, in ms; none if it has none."""
    head = text.split(" ", 1)[0]
    try:
        return float(head) * 1000 if re.fullmatch(r"\d+\.\d+", head) else datetime.datetime.fromisoformat(head).timestamp() * 1000
    except ValueError:
        return None


def told(texts):
    """The answers, (came, line, went on after, first piece after), and the questions that ended, (at, name, bytes told, ms it took, tokens, given up)."""
    answers, asks = {}, set()
    for text in texts:
        if "pai-mind: " not in text or (at := when(text)) is None:
            continue
        if found := LINE.search(text):
            line, end, asked, begun = found.groups()
            answers.setdefault(line, (at - int(end), line, int(asked), int(begun) if begun else None))
        elif found := ASK.search(text):
            thought = THOUGHT.search(text)
            asks.add((at, found[1] or "no name", int(found[2]), int(found[3]) if found[3] else None, int(thought[1]) if thought else None, False))
        elif found := LEFT.search(text):
            asks.add((at, found[2] or "no name", int(found[3]), int(found[1]) if found[1] else None, None, True))
    return sorted(answers.values()), sorted(asks, key=lambda one: one[0])


def waited_for(answer, asks):
    """The questions that ended while `answer` waited, and the one of them that ended last before it went on, if that was just then. The talk is what waits."""
    came, _, asked, _ = answer
    on = came + asked
    during = [one for one in asks if came - NEAR_MS <= one[0] <= on + NEAR_MS and one[1] != "the talk"]
    last = [one for one in during if abs(one[0] - on) <= NEAR_MS]
    # What is given up as it goes on was let go because of the one that ended.
    ended = [one for one in last if not one[5]] or last
    return during, max(ended, key=lambda one: one[0], default=None)


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--journal", action="append", required=True)
    asks.add_argument("--late", type=int, default=500)
    args = asks.parse_args()
    answers, questions = {}, set()
    for name in args.journal:
        with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
            some, of = told(file)
        answers |= {one[1]: one for one in some if one[1] not in answers}
        questions |= set(of)
    answers, questions = sorted(answers.values()), sorted(questions, key=lambda one: one[0])
    late = [one for one in answers if one[2] >= args.late]
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M:%S")
    print(f"{len(answers)} answers, {len(questions)} questions to a model; went on {args.late} ms or more after they came: {len(late)}")
    by, there = collections.defaultdict(list), 0
    for one in late:
        during, last = waited_for(one, questions)
        ready = one[3] is not None and one[3] - one[2] <= THERE_MS
        there += ready
        by[last[1] if last else "nothing that is told"].append(one[2])
        print(f"\n  {clock(one[0])}  went on at {one[2]} ms, its talk {'was there' if ready else 'came later'}   {one[1][-22:]}")
        for at, name, size, ms, thought, left in during:
            print(f"      ended at {at - one[0]:.0f} ms: {name} ({size} bytes" + (f", first word after {ms} ms" if ms is not None else "") + (f", {thought} tokens" if thought is not None else "")
                  + (", given up" if left else "") + ")" + ("   <- it went on" if (at, name, size, ms, thought, left) == last else ""))
    print(f"\nthe talk was there and waited: {there} of {len(late)}\n\n| what it waited for | answers | the longest, ms |\n|---|---:|---:|")
    for name, waits in sorted(by.items(), key=lambda one: -len(one[1])):
        print(f"| {name} | {len(waits)} | {max(waits)} |")
    took = collections.defaultdict(list)
    for _, name, _, ms, _, left in questions:
        if ms is not None and not left:
            took[name].append(ms)
    print("\n| each question, to its first word, ms | asked | the middle | nine in ten | the longest |\n|---|---:|---:|---:|---:|")
    for name, ms in sorted(took.items(), key=lambda one: -len(one[1])):
        ms.sort()
        print(f"| {name} | {len(ms)} | {ms[len(ms) // 2]} | {ms[min(int(len(ms) * 0.9), len(ms) - 1)]} | {ms[-1]} |")


if __name__ == "__main__":
    main()
