"""Listen to the lamp's translations on the recording Mac. See README.md."""
import argparse
import json
from pathlib import Path
import subprocess
import sys

LISTS = {"tongue10": "tongue", "tongue10vi": "tonguevi"}        # each with ids of its own, so that no mark of one counts for the other
LANGUAGES = {"de": "German", "vi": "Vietnamese"}
MARKS = {"r": "right", "w": "wrong", "?": "open"}


def questions(which="tongue10"):
    cases = json.loads(Path(__file__).with_name(which + ".json").read_text(encoding="utf-8"))
    if [c["id"] for c in cases] != [f"{LISTS[which]}-{n:02}" for n in range(1, 11)]:
        raise ValueError("Unexpected list")
    result = {}
    for case in cases:
        language, sep, _ = case["want"].partition(":")
        if not sep or language not in LANGUAGES:
            raise ValueError("Unknown language")
        result[case["id"]] = (language, case["say"][0][1])
    return result


def play(path):
    subprocess.run(["/usr/bin/afplay", str(path.resolve())], check=True,
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def listen(folder, language, ask, player=play, which="tongue10"):
    output = folder / f"{language}.json"
    if output.exists():
        raise SystemExit("This language has already been marked.")
    marks, cases = {}, questions(which)
    if not any((folder / f"{name}.wav").is_file() for name in cases):
        raise SystemExit(f"None of {which}'s clips lie there.")
    for name, (lang, question) in cases.items():
        if lang != language:
            continue
        clip = folder / f"{name}.wav"
        if not clip.is_file():
            continue
        player(clip)
        while True:
            answer = ask(f"{question}\nRight [r], wrong [w], can't tell [?], Enter to replay: ").strip().lower()
            if answer in MARKS:
                marks[name] = MARKS[answer]
                break
            if not answer:
                player(clip)
    if marks:
        with output.open("x", encoding="utf-8") as file:
            json.dump(marks, file)


def score(folder, which="tongue10"):
    cases = questions(which)
    marks = dict.fromkeys(cases, "open")
    for language in LANGUAGES:
        path = folder / f"{language}.json"
        if not path.exists():
            continue
        heard = json.loads(path.read_text(encoding="utf-8"))
        if not isinstance(heard, dict):
            raise ValueError("Invalid marks")
        for name, mark in heard.items():
            if name not in cases or cases[name][0] != language or mark not in MARKS.values():
                raise ValueError("Invalid mark for this language")
            if (folder / f"{name}.wav").is_file():
                marks[name] = mark
    for name, mark in marks.items():
        print(name, mark)
    counts = list(marks.values())
    print(f"Language only: {counts.count('right')} of {len(cases)} right, "
          f"{counts.count('wrong')} wrong, {counts.count('open')} open")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    steps = parser.add_subparsers(dest="step", required=True)
    session = steps.add_parser("listen")
    session.add_argument("folder", type=Path)
    session.add_argument("language", choices=LANGUAGES)
    counted = steps.add_parser("score")
    counted.add_argument("folder", type=Path)
    for step in (session, counted):
        step.add_argument("--list", dest="which", choices=LISTS, default="tongue10", help="the list the clips are of")
    args = parser.parse_args()
    if not args.folder.is_dir():
        raise SystemExit("Use the clip folder from own_sound.py.")
    if args.step == "score":
        score(args.folder, args.which)
        return
    if not sys.stdin.isatty() or not sys.stderr.isatty():
        raise SystemExit("Use a private interactive terminal with headphones.")

    def ask(prompt):
        print(prompt, end="", file=sys.stderr, flush=True)
        return input()

    if ask(f"{LANGUAGES[args.language]} with headphones. Type yes to begin: ").strip() == "yes":
        listen(args.folder, args.language, ask, which=args.which)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, EOFError, KeyError, TypeError, IndexError, subprocess.SubprocessError):
        raise SystemExit("Check the clip folder, list, marks and Mac player. No count.") from None
