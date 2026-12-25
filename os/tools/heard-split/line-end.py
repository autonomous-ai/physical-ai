#!/usr/bin/env python3
"""What each line's words waited for once the line had closed, from the voice's journal. Numbers only.

    journalctl -u pai-voice -o cat --since 13:33 --until 14:16 | python3 -I line-end.py      README.md says what it counts
"""
import collections
import re
import statistics
import sys

END = re.compile(r"request (\d+)\b.*, words from=(\w+)")
WAITED = re.compile(r"request (\d+) heard (\d+) words, the last (\d+) ms after the line ended")
SHORT = re.compile(r"finalize answered in (\d+) ms to (\d+) ms")
SOUND = re.compile(r"sound to (\d+) ms")
CLOSE = re.compile(r"close asked: last words (?:in (\d+) ms|none), last final (?:in \d+ ms to \d+ ms|none), "
                   r"the close (came|not waited for) at (\d+) ms")
CUT = {
    "a kept answer begun in a later sound's place": "answer from the agent was heard: that answer, read on past it, is said in its place",
    "cut with its sound sent and no word heard, kept for the next line": "was cut before a word of it was heard: kept for this line",
    "let go: begun too long ago": "no kept answer of the agent's is said for it: it was begun too long ago",
    "let go for another reason": "no kept answer of the agent's is said for it",
    "waited for a sound to end": "a sound with no words so far, and an older line's answer is ready",
}


def middle(numbers):
    return f"{statistics.median(numbers):.0f}" if numbers else "-"


def main():
    ends, waits, cuts = {}, {}, collections.Counter()
    for line in sys.stdin:
        if "pai-voice second: request " not in line:
            continue
        for name, said in CUT.items():
            if said in line:
                cuts[name] += 1
                break
        if waited := WAITED.search(line):
            waits[waited[1]] = int(waited[3]), int(waited[2]) > 0
        elif end := END.search(line):
            ends[end[1]] = end[2], SHORT.search(line), SOUND.search(line), CLOSE.search(line)
    paths = collections.defaultdict(list)
    for request, (path, short, sound, close) in ends.items():
        if request in waits:
            paths[path].append((waits[request][0], short, sound, close, waits[request][1]))
    print("| words taken from | lines | with words | wait, middle ms | longest | finalize's answer, middle ms "
          "| short of the sound by, middle ms | then the last words, middle ms | then done, middle ms |")
    print("|---|" + "---:|" * 8)
    for path, lines in sorted(paths.items(), key=lambda one: -len(one[1])):
        took = [line[0] for line in lines]
        print(f"| {path} | {len(lines)} | {sum(line[4] for line in lines)} | {middle(took)} | {max(took)} | "
              f"{middle([int(line[1][1]) for line in lines if line[1]])} | "
              f"{middle([int(line[2][1]) - int(line[1][2]) for line in lines if line[1] and line[2]])} | "
              f"{middle([int(line[3][1]) for line in lines if line[3] and line[3][1]])} | "
              f"{middle([int(line[3][3]) for line in lines if line[3]])} |")
    print("\nAnswers and the sounds after them:")
    for name in CUT:
        print(f"- {name}: {cuts[name]}")


if __name__ == "__main__":
    main()
