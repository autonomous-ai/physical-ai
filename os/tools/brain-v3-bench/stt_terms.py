#!/usr/bin/env python3
"""What speech to text wins and loses when it is told words to listen for, such as the names of the lamp's acts
(core-loop-m2 on #12831, 25 Dec: "cower" was heard as "power"). Two runs of `stt_arm_deepgram.py` over the same
set, one without the words and one with them (`--keyterm`, once a word), compared clip by clip.

    stt_terms.py SET_DIR TERMS.txt without.tsv with.tsv

TERMS.txt has one word or phrase a line, `music_chill` or "music chill" alike. The set should have room talk in it
too, for what is heard wrongly. For each term, the clips that say it, how many were heard with it in each run, and
the clips that don't say it where it was heard all the same; then the word error rate of both runs over every clip.
Counts and the terms only: no other word is printed.
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stt_common  # noqa: E402
import stt_score  # noqa: E402


def has(text, term):
    return f" {term} " in f" {text} "


def compare(items, runs, terms):
    """The lines to print. `runs`: for each run, {file: the words heard}."""
    lines = ["term\tsaid\theard without\theard with\twrongly without\twrongly with"]
    normal = {item["file"]: stt_score.normalize(item["text"]) for item in items}
    heard = [{file: stt_score.normalize(run[file]) for file in normal} for run in runs]
    total = [0] * 5
    for term in terms:
        want = stt_score.normalize(term.replace("_", " "))
        said = [file for file, words in normal.items() if has(words, want)]
        rest = [file for file in normal if file not in said]
        row = [len(said)] + [sum(has(run[file], want) for file in files) for files in (said, rest) for run in heard]
        total = [a + b for a, b in zip(total, row)]
        if any(row):
            lines.append("\t".join([term, *map(str, row)]))
    lines.append("\t".join(["all", *map(str, total)]))
    words = sum(len(text.split()) for text in normal.values())
    for name, run in zip(("without", "with"), heard):
        wrong = sum(stt_score.edits(normal[file].split(), run[file].split()) for file in normal)
        lines.append(f"words wrong, {name}\t{wrong} of {words}")
    return lines


def main(argv):
    if len(argv) != 4:
        raise SystemExit(__doc__)
    items = stt_common.manifest(argv[0])
    terms = [line.strip() for line in Path(argv[1]).read_text(encoding="utf-8").splitlines() if line.strip()]
    runs = [{row["file"]: row["hyp"] for row in stt_score.read_tsv(path)} for path in argv[2:]]
    both = [item for item in items if all(item["file"] in run for run in runs)]
    if len(both) < len(items):
        print(f"{len(items) - len(both)} clips are not in both runs, left out", file=sys.stderr)
    print("\n".join(compare(both, runs, terms)))


if __name__ == "__main__":
    main(sys.argv[1:])
