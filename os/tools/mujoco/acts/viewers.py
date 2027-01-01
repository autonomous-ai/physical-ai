"""Ask viewers who aren't told its name what an act shows.

  python viewers.py deal NAME [NAME ...] [--viewers 3] [--to FOLDER]     pictures without names, for each viewer in another order
  python viewers.py count [--to FOLDER]                                  what they said, by act

`deal` takes the pictures that `strip.py --front` has put into out/. Mix yours with four or more others, or its viewers know that
all of them are one thing. It prints the question: a viewer gets that and a folder, and nothing else. What each answers goes into
FOLDER/a.txt, b.txt and so on, one line for each picture: `NN | their words | number`.

Write down before anybody looks which words you'd count as right. Who drew it doesn't look, and nobody looks twice."""
import argparse, json, pathlib, random, shutil, sys

HERE = pathlib.Path(__file__).resolve().parent
QUESTION = """A desk lamp stands on a table. Open the {many} pictures in {folder}, film-01.png through film-{many:02}.png.
Each sheet shows one movement. Read the frames left to right, top row first. For each sheet, what does the lamp
do or feel? Give your first impression in up to eight words. How alive does it look from 1 (a machine running
a pattern) to 10 (a living thing)? Write one line per sheet in the form NN | your words | number."""


def deal(names, viewers, to):
    if not names or len(set(names)) != len(names):
        sys.exit("Give each act name once, e.g. viewers deal sparrow droop startle bob yawn")
    if (to / "key.json").exists() or any(to.glob("?.txt")):
        sys.exit(f"Keep the existing round in {to}. Use --to with a fresh directory for another round.")
    missing = [name for name in names if not (HERE / "out" / f"{name}.png").exists()]
    if missing: sys.exit(f"no picture yet of {', '.join(missing)}: strip.py --front {' '.join(missing)}")
    key = {}
    for viewer in "abcdefghijkl"[:viewers]:
        folder = to / viewer
        folder.mkdir(parents=True, exist_ok=True)
        for n, name in enumerate(random.sample(names, len(names)), 1):
            shutil.copy(HERE / "out" / f"{name}.png", folder / f"film-{n:02}.png")
            key[f"{viewer}{n:02}"] = name
        print(QUESTION.format(many=len(names), folder=folder), end="\n\n")
    (to / "key.json").write_text(json.dumps(key, indent=1))


def count(to):
    if not (to / "key.json").is_file():
        sys.exit(f"No round in {to}. Run viewers deal first.")
    key = json.loads((to / "key.json").read_text())
    said, seen = {}, set()
    for viewer in sorted({code[0] for code in key}):
        file = to / f"{viewer}.txt"
        if not file.is_file():
            sys.exit(f"Save the answers for {viewer}/ in {file}, one per line like 01 | leans forward | 7")
        for number, line in enumerate(file.read_text().splitlines(), 1):
            if not line.strip():
                continue
            try:
                n, words, alive = (part.strip() for part in line.split("|"))
                score = float(alive)
            except ValueError:
                sys.exit(f"{file} line {number} needs NN | words | number")
            code = viewer + n
            if code not in key or code in seen or not words or not 1 <= score <= 10:
                sys.exit(f"{file} line {number} needs a unique sheet number, words and a score from 1 to 10")
            seen.add(code)
            said.setdefault(key[code], []).append((words, score))
        missing = sorted(code[1:] for code in key if code.startswith(viewer) and code not in seen)
        if missing:
            sys.exit(f"{file} needs answers for {', '.join(missing)}")
    print("| act | what viewers said | alive |\n|---|---|---:|")
    for name, all_ in sorted(said.items()):
        print(f"| `{name}` | {' · '.join(words for words, _ in all_)} | {sum(n for _, n in all_) / len(all_):.1f} |")


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("do", choices=("deal", "count")); ap.add_argument("names", nargs="*")
    ap.add_argument("--viewers", type=int, choices=range(1, 13), default=3); ap.add_argument("--to", type=pathlib.Path, default=HERE / "out" / "viewers")
    a = ap.parse_args()
    deal(a.names, a.viewers, a.to.resolve()) if a.do == "deal" else count(a.to.resolve())
