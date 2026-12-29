#!/usr/bin/env python3
"""It said aloud that it does a thing, somebody said something in between, and it never did it. How often?

    promised_and_gone.py --test
    promised_and_gone.py JOURNAL.txt[.gz] [MORE ...]     # the journal of pai-mind, one file a day; no model, seconds; times, ids and codes, no word

An answer superseded by a newer line still owes what its heard words promised (`act_stopped`, `lib.rs`): "Let me look." and then nothing is what nobody does. But that is known only where the newer line comes while the model still writes. Once it has written, its acts wait
until a newer line that is under way is over (`wait_on_newer_lines`); if that line has words, the answer is superseded and the acts are let go, also where the words before them were heard (#13122 8184243944, by reading).

By the journal: each answer whose acts waited, how long, how it ended, how many acts it asked, and whether it had words before the wait began.
- **gone behind words**: it had said something before the wait, and ended superseded with no act asked. Whether those words promised the act, only somebody who reads the line can say: they are listed by time and id
- gone, nothing said before: nothing was promised
- asked all the same: the newer line had no words, or was somebody else's

**Bar, set before the first run:** from three "gone behind words" a day on, or one in ten of the answers whose acts waited, whichever is more, they are read by hand; if in half of those the words promised it, it's worth a mend. Fewer: it stays as it is, and is said so."""
import collections
import gzip
import re
import sys
import tempfile

WHEN = re.compile(r"(\d\d:\d\d:\d\d)(?:[.,]\d+)?")
WAITS = re.compile(r"pai-mind: line (\S+): its acts wait: a newer line")
WAITED = re.compile(r"pai-mind: line (\S+): its acts waited (\d+) ms on a newer line(, still under way: asked)?")
ENDED = re.compile(r"pai-mind: line (\S+): ([a-z_]+); first words (none|\d+ ms), the end (\d+) ms after it came; (\d+) acts")


def answers(path):
    """One for each answer whose acts waited, in the order in which they ended."""
    waiting, out = {}, []
    with (gzip.open if str(path).endswith("gz") else open)(path, "rt", errors="replace") as stream:
        for text in stream:
            if found := WAITS.search(text):
                waiting.setdefault(found[1], {"line": found[1], "waited": 0, "to the end": False})
            elif found := WAITED.search(text):
                one = waiting.setdefault(found[1], {"line": found[1], "waited": 0, "to the end": False})
                one["waited"] += int(found[2])
                one["to the end"] |= bool(found[3])
            elif (found := ENDED.search(text)) and found[1] in waiting:
                one = waiting.pop(found[1])
                first, end = (None if found[3] == "none" else int(found[3].split()[0])), int(found[4])
                # Its words came before the wait began, or behind it, as an answer's last ones do.
                before = first is not None and first <= end - one["waited"]
                clock = WHEN.search(text)
                out.append({**one, "ended": found[2], "acts": int(found[5]), "before": before, "at": clock[1] if clock else "?"})
    return out


def kind(one):
    if one["ended"] == "superseded" and not one["acts"]:
        return "gone behind words" if one["before"] else "gone, nothing said before"
    if one["ended"] == "superseded":
        return "some asked, then superseded"
    return "asked all the same" if one["acts"] else f"no act, ended {one['ended']}"


def report(paths):
    worth = False
    for path in paths:
        all_of = answers(path)
        by = collections.Counter(kind(one) for one in all_of)
        gone = [one for one in all_of if kind(one) == "gone behind words"]
        print(f"{len(all_of)} answers whose acts waited on a newer line" + (f", {sorted(one['waited'] for one in all_of)[len(all_of) // 2]} ms in the middle" if all_of else ": nothing to say by this journal"))
        for name, count in by.most_common():
            print(f"  {name:30} {count}")
        for one in gone:
            print(f"    {one['at']}  {one['line']}  waited {one['waited']} ms")
        many = len(gone) >= max(3, len(all_of) / 10)
        worth |= many
        print("  to be read by hand\n" if many else "  under the bar: it stays as it is\n")
    return worth


def test():
    def line(name, waited, ended, first, end, acts, more=""):
        head = "Dec 29 11:02:03.120 lamp pai-mind[7]: pai-mind: line "
        return (f"{head}{name}: its acts wait: a newer line of the voice's is under way\n{head}{name}: its acts waited {waited} ms on a newer line{more}\n"
                f"{head}{name}: {ended}; first words {first}, the end {end} ms after it came; {acts} acts; model 1: asked at 3 ms\n")
    gone = "".join(line(f"l-{n}", 900, "superseded", "700 ms", 2_000, 0) for n in range(3))
    rest = line("a", 900, "superseded", "none", 2_000, 0) + line("b", 900, "whole", "700 ms", 2_000, 1) + line("c", 900, "superseded", "1500 ms", 2_000, 0) + line("d", 15_000, "whole", "700 ms", 16_000, 1, ", still under way: asked")
    never = "11:02:09 pai-mind: line z: superseded; first words 9 ms, the end 20 ms after it came; 0 acts\n"
    for text, worth, counts in ((gone + rest + never, True, {"gone behind words": 3, "gone, nothing said before": 2, "asked all the same": 2}), (gone[: len(gone) // 3 * 2] + rest, False, {"gone behind words": 2}), ("", False, {})):
        with tempfile.NamedTemporaryFile("w", suffix=".txt") as file:
            file.write(text)
            file.flush()
            assert report([file.name]) is worth
            by = collections.Counter(kind(one) for one in answers(file.name))
            assert all(by[name] == count for name, count in counts.items()) and not any(one["line"] == "z" for one in answers(file.name)), by
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) < 2:
        sys.exit("which journal?")
    else:
        report(sys.argv[1:])
