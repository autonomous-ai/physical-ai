"""The words behind a played line: were they truly said by another line of the lists, or are they in none?

  words_behind.py FOLDER ... [--day 2026-12-28]      as words_right.py reads them

Of every line with all its words and more behind them, the others are looked for, as one run of words, in the line played next, the one played
before, and any other line of the folders. "Had begun": the next one was playing before this line's words came. Counts only, never a word.
"""
import collections, datetime, difflib, sys

import words_right as w


def behind_words(heard, said):
    want, got = w.plain(said), w.plain(heard)
    if w.CALL.match(said):
        want = want[want.index("lamp") + 1:]
        got = got[got.index("lamp") + 1:] if "lamp" in got[:4] else got
    for what, a, b, c, d in difflib.SequenceMatcher(None, want, got, autojunk=False).get_opcodes():
        if what != "equal" and a == len(want) and d > c:
            return got[c:d]
    return []


def holds(line, run):
    words = w.plain(line)
    return any(words[k:k + len(run)] == run for k in range(len(words) - len(run) + 1))


def main(arguments):
    day = arguments[arguments.index("--day") + 1] if "--day" in arguments else None
    files = sorted(set(w.lists([a for a in arguments if a not in ("--day", day)])))
    all_said = sorted((s for _, file in files for case in w.cases(file) for s in case["said"] if s.get("from") and s.get("to") and s.get("words")), key=lambda s: s["from"])
    at = {s["from"]: k for k, s in enumerate(all_said)}
    plays = [p for name, file in files for p in w.played(name, file) if p["voice"] != w.TYPED]
    if day:
        plays = [p for p in plays if str(datetime.datetime.fromtimestamp(p["at"] / 1000).date()) == day]
    for which, title in (("parakeet", "Parakeet, the first words"), ("ends", "pai-hear, the words that count")):
        table = collections.Counter()
        for p in plays:
            heard, after = p[which]
            if not heard or w.judge(heard, p["said"])[0] != "more words" or not (run := behind_words(heard, p["said"])):
                continue
            k = at[p["at"]]
            here = all_said[k]
            following = all_said[k + 1] if k + 1 < len(all_said) else None
            if following and holds(following["words"], run):
                where = "in the line played next"
            elif k and holds(all_said[k - 1]["words"], run):
                where = "in the line played before"
            elif any(holds(s["words"], run) for n, s in enumerate(all_said) if n != k):
                where = "in another line of the lists"
            else:
                where = "in no line of the lists"
            begun = bool(following and after is not None and following["from"] < here["to"] + after)
            table[(where, "1 word" if len(run) == 1 else "2 and more", "had begun" if begun else "had not")] += 1
        print(f"\n## {title}: {sum(table.values())} of {len(plays)} played lines have words behind them")
        print("| the words behind | how many words | the next line | lines |\n|---|---|---|---:|")
        for key, n in sorted(table.items()):
            print("| " + " | ".join(key) + f" | {n} |")


if __name__ == "__main__":
    main(sys.argv[1:])
