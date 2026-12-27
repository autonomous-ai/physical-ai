"""Ask viewers who aren't told its name what an act shows.

  python viewers.py deal NAME [NAME ...] [--viewers 3] [--to FOLDER]     pictures without names, for each viewer in another order
  python viewers.py count [--to FOLDER]                                  what they said, by act

`deal` takes the pictures that `strip.py --front` has put into out/. Mix yours with four or more others, or its viewers know that
all of them are one thing. It prints the question: a viewer gets that and a folder, and nothing else. What each answers goes into
FOLDER/a.txt, b.txt and so on, one line for each picture: `NN | their words | number`.

Write down before anybody looks which words you'd count as right. Who drew it doesn't look, and nobody looks twice."""
import argparse, json, pathlib, random, shutil, sys

HERE = pathlib.Path(__file__).resolve().parent
QUESTION = """A small desk lamp with an arm, a head and a ring of light stands on a table, seen from where you sit. {many} silent films of
it lie in {folder}, film-01.png to film-{many:02}.png, each as one picture of stills in their order, with the time in each. Look
at them in that order and at nothing else. Judge each by itself. For each: what does the lamp do or feel? In your own words, at
most eight, the first thing that comes to you. And how alive does it look, from 1 (a machine running a pattern) to 10 (a living
thing)? Answer with one line for each: `NN | your words | number`."""


def deal(names, viewers, to):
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
    key, said = json.loads((to / "key.json").read_text()), {}
    for file in sorted(to.glob("?.txt")):
        for line in filter(None, map(str.strip, file.read_text().splitlines())):
            n, words, alive = (part.strip() for part in line.split("|"))
            said.setdefault(key[file.stem + n], []).append((words, float(alive)))
    print("| act | what viewers said | alive |\n|---|---|---:|")
    for name, all_ in sorted(said.items()):
        print(f"| `{name}` | {' · '.join(words for words, _ in all_)} | {sum(n for _, n in all_) / len(all_):.1f} |")


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("do", choices=("deal", "count")); ap.add_argument("names", nargs="*")
    ap.add_argument("--viewers", type=int, default=3); ap.add_argument("--to", type=pathlib.Path, default=HERE / "out" / "viewers")
    a = ap.parse_args()
    deal(a.names, a.viewers, a.to.resolve()) if a.do == "deal" else count(a.to.resolve())
