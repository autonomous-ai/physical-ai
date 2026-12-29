#!/usr/bin/env python3
"""An answer that went on late with all it reads there: what did it wait for?

    python3 -B -I waited_for.py --journal FILE... [--late MS] [--line END]...        FILE as for slow.py: `journalctl` of `pai-mind`, or of all

An answer in which no model was asked, the rest of a story said as it was written, counts too where the journal says its waits. Without that nothing tells how long it waited:
such are only counted.

"model 1: asked at" is when the answer turns to its first piece, not when the model was asked: a talk begun beside the question whom the line was for
has been asked long before. In between the answer may wait for a question of its own (do they want the rest of what was cut? what is this to the
question that is open?). Each question tells itself in the journal as it ends, by its name, so nothing new has to be written down to see it.
For each late answer: which questions ended while it waited, and which of them just as it went on. The bar, set before the first run: one named question ends
within 150 ms of the going on in 12 of the 14 late ones of 28 December's evening.

From `ef9928e3b5` on the journal says each wait itself, "waits for LINE: ... the rest 3950 ms, not to be heard 1 ms", and then nothing is guessed: the table goes by that.
"the same request" is two things: a wait for that question where the talk begun is taken after it, and where the journal says `other_words` the new talk's own time, which
nobody could have had sooner. The second has a row of its own and is no wait (29 December, 10 of 36 answers of that morning; the bars stay).
"not to be heard" is none of them. It ends with the talk's own first piece, so its time is the talk's, and on builds with that question "asked at" is as late as the first
word though nobody waited. On 29 December's 1:04 evening the first form of this script named it for 3 of 7 (the PM found it). Where the journal doesn't say the waits, it is
never named, and an answer whose talk began just then with that question asked is told as "its own first word, or a wait that isn't told". `--line END` shows one answer whole instead: its own two or three lines of times, and every question that ended from 3 s before it came until it was
over. It prints times, line ids, counts and the names of the questions: no word anybody said."""
import argparse, collections, datetime, gzip, re

ZONE = datetime.timezone(datetime.timedelta(hours=7))
LINE = re.compile(r"pai-mind: line (\S+): [a-z_ ]+; first words (?:\d+ ms|none), the end (\d+) ms after it came; \d+ acts.*?; model 1: asked at (\d+) ms(?:, begun at (\d+) ms)?")
# As above without a model asked in it: what was said is what stood written already, the rest of a story.
WRITTEN = re.compile(r"pai-mind: line (\S+): [a-z_ ]+; first words \d+ ms, the end (\d+) ms after it came; \d+ acts(?!.*; model 1: )")
ASK = re.compile(r"pai-mind: an ask: (?:([a-z][^,;]*), )?told (\d+) bytes.*?; headers at \d+ ms, (?:begun at (\d+) ms|not begun)")
THOUGHT = re.compile(r"(\d+) in the answer")
WAITS = re.compile(r"pai-mind: waits for (\S+): (.+)$")
NO_WAIT = "not to be heard"
# Their better words asked something else: the answer was asked anew beside the question, and its time to its first words is written down as that wait.
ANEW = re.compile(r"pai-mind: line (\S+): the talk begun beside the question is thrown away: other_words\s*$")
SAME, NEW_TALK = "the same request", "no wait: a new talk's own first words, as the better reading asks something else"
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
    """The answers, (came, line, went on after, first piece after; both none if no model was asked in it), and the questions that ended, (at, name, bytes told, ms it took, tokens, given up)."""
    answers, asks, waits, anew = {}, set(), {}, set()
    for text in texts:
        if "pai-mind: " not in text or (at := when(text)) is None:
            continue
        if found := LINE.search(text):
            line, end, asked, begun = found.groups()
            answers.setdefault(line, (at - int(end), line, int(asked), int(begun) if begun else None))
        elif found := WRITTEN.search(text):
            answers.setdefault(found[1], (at - int(found[2]), found[1], None, None))
        elif found := WAITS.search(text):
            waits.setdefault(found[1], {name: int(ms) for name, ms in re.findall(r"([a-z' ]+?) (\d+) ms", found[2])})
        elif found := ANEW.search(text):
            anew.add(found[1])
        elif found := ASK.search(text):
            thought = THOUGHT.search(text)
            asks.add((at, found[1] or "no name", int(found[2]), int(found[3]) if found[3] else None, int(thought[1]) if thought else None, False))
        elif found := LEFT.search(text):
            asks.add((at, found[2] or "no name", int(found[3]), int(found[1]) if found[1] else None, None, True))
    named = lambda line, name: NEW_TALK if name == SAME and line in anew else name
    return sorted(answers.values()), sorted(asks, key=lambda one: one[0]), {line: {named(line, name.strip()): ms for name, ms in one.items()} for line, one in waits.items()}


def waited_for(answer, asks):
    """The questions that ended while `answer` waited, and the one of them that ended last before it went on, if that was just then. The talk is what waits."""
    came, _, asked, _ = answer
    on = came + asked
    during = [one for one in asks if came - NEAR_MS <= one[0] <= on + NEAR_MS and one[1] != "the talk"]
    last = [one for one in during if abs(one[0] - on) <= NEAR_MS]
    # What is given up as it goes on was let go because of the one that ended.
    ended = [one for one in [one for one in last if not one[5]] or last if NO_WAIT not in one[1]]
    return during, max(ended, key=lambda one: one[0], default=None)


def shown(texts, ending):
    """All the journal timed for the one answer whose line's id ends in `ending`: what names that line, and each question that ended meanwhile. What stands in quotes is left out."""
    texts = [(at, text.rstrip("\n").split("pai-mind: ", 1)[1]) for text in texts if "pai-mind: " in text and (at := when(text)) is not None]
    named = [(at, line) for at, text in texts for line in re.findall(r"[\w-]*-line-\d+", text) if line.endswith(ending)]
    if not named:
        return print(f"\n## {ending}: nothing in the journal names it")
    line = named[0][1]
    its = re.compile(rf"{re.escape(line)}(?!\d)")
    over = [at - int(found[2]) for at, text in texts if (found := LINE.search("pai-mind: " + text) or WRITTEN.search("pai-mind: " + text)) and found[1] == line]
    came, until = over[0] if over else named[0][0], max(at for at, one in named if one == line)
    print(f"\n## {datetime.datetime.fromtimestamp(came / 1000, ZONE):%H:%M:%S}  {line[-22:]}, its times from " + ("when it came" if over else "the first that names it: the journal has no end of an answer to it"))
    for at, text in texts:
        if its.search(text) or text.startswith("an ask") and came - 3000 <= at <= until + NEAR_MS:
            print(f"  {at - came:6.0f} ms  " + re.sub(r'"[^"]*"', '"..."', its.sub("LINE", text)))


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--journal", action="append", required=True)
    asks.add_argument("--late", type=int, default=500)
    asks.add_argument("--line", action="append", default=[])
    args = asks.parse_args()
    if args.line:
        for name in args.journal:
            with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
                texts = list(file)
            for ending in args.line:
                shown(texts, ending)
        return
    answers, questions, says = {}, set(), {}
    for name in args.journal:
        with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
            some, of, waits = told(file)
        says |= waits
        answers |= {one[1]: one for one in some if one[1] not in answers}
        questions |= set(of)
    answers, questions = sorted(answers.values()), sorted(questions, key=lambda one: one[0])
    real = lambda line: {name: ms for name, ms in says[line].items() if name != NO_WAIT}
    in_words = [one for one in answers if one[1] in says]
    if in_words:
        print(f"{len(in_words)} answers whose waits the journal says, {sum(one[2] is None for one in in_words)} of them with no model asked in it\n\n| waited {args.late} ms or more for | answers | of 100 | the longest, ms |\n|---|---:|---:|---:|")
        for name in sorted({name for one in in_words for name in real(one[1])}):
            some = [real(one[1])[name] for one in in_words if real(one[1]).get(name, 0) >= args.late]
            print(f"| {name} | {len(some)} | {100 * len(some) / len(in_words):.1f} | {max(some, default=0)} |")
        some = [max((ms for name, ms in real(one[1]).items() if name != NEW_TALK), default=0) for one in in_words]
        long = [ms for ms in some if ms >= args.late]
        print(f"| **any wait** | {len(long)} | {100 * len(long) / len(in_words):.1f} | {max(long, default=0)} |")
        for one in in_words:
            if max(real(one[1]).values(), default=0) >= args.late:
                print(f"  {datetime.datetime.fromtimestamp(one[0] / 1000, ZONE):%H:%M:%S}  " + ", ".join(f"{name} {ms} ms" for name, ms in real(one[1]).items() if ms >= 30) + f"   {one[1][-22:]}")
        answers = [one for one in answers if one[1] not in says]
        print(f"\n{len(answers)} answers whose waits it doesn't say")
        if not answers:
            return
    if written := [one for one in answers if one[2] is None]:
        print(f"{len(written)} said as they were written, no model asked: how long they waited isn't told")
        answers = [one for one in answers if one[2] is not None]
    late = [one for one in answers if one[2] >= args.late]
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M:%S")
    print(f"{len(answers)} answers, {len(questions)} questions to a model; went on {args.late} ms or more after they came: {len(late)}")
    by, there = collections.defaultdict(list), 0
    for one in late:
        during, last = waited_for(one, questions)
        ready = one[3] is not None and one[3] - one[2] <= THERE_MS
        there += ready
        maybe = any(NO_WAIT in ask[1] for ask in during)
        by[last[1] if last else "its own first word, or a wait that isn't told" if maybe else "nothing that is told"].append(one[2])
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
