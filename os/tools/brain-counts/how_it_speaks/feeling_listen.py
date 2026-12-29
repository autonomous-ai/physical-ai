#!/usr/bin/env python3
"""What does the lamp's voice feel like? Two people listen to its ten answers of `feeling10`, each alone, and say which of four it is.

On the Mac that has the recording, and nowhere else; the sound goes to no other machine and is taken away with the folder:

    python3 -B -I feeling_listen.py cut RUN FOLDER [--mic MIC.jsonl.gz]     cuts the ten answers, a minute of machine time
    python3 -B -I feeling_listen.py listen FOLDER NAME                      one person with headphones, some four minutes; NAME is A or B
    python3 -B -I feeling_listen.py score FOLDER                            ten lines of yes, no or ?, and the count

RUN as in `tongue_read.py`, whose cutter this is: microphone 1 alone, the lamp's answer alone, never the question. Each person hears the ten in an order of their own and isn't told what was asked, nor
which is which. They may hear each as often as they like. The same four stand under each: glad, gentle, amused, calm; and `0` for none of these.

The bar from before the list played (`README.md`): a case is right if **both** name the one in `want`. By guessing alone both would in 1 of 16. A clip that couldn't be cut is `?` and no yes.
What it can't part: they hear the words too, and "Congratulations!" is glad on paper as well. So a yes says that voice and words go together, and not that the voice alone does it."""
import argparse, hashlib, importlib.util, json, random, subprocess, sys, wave
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("tongue_read", HERE / "tongue_read.py")
R = importlib.util.module_from_spec(spec)
spec.loader.exec_module(R)
IDS = [f"feeling-{n:02}" for n in range(1, 11)]
R.IDS = IDS          # its cutter wants the ids of the list it cuts
FEELS = ("glad", "gentle", "amused", "calm")


def cut(run, folder, mic=None):
    spans = R.windows(run)
    paths = [mic] if mic else [path for path in run.rglob("*.jsonl*") if path.name.endswith((".jsonl", ".jsonl.gz"))]
    sound = sorted(block for path in paths for block in R.blocks(path))
    folder.mkdir(mode=0o700, parents=True, exist_ok=False)
    made = 0
    for name, window in zip(IDS, spans):
        pcm = R.extract(sound, window)
        if pcm and any(pcm):
            with wave.open(str(folder / f"{name}.wav"), "wb") as file:
                file.setparams((1, 2, R.RATE, 0, "NONE", ""))
                file.writeframes(pcm)
            made += 1
    print(f"{made} of {len(IDS)} answers cut. Now listen, one after the other: A, then B.")


def order(who):
    """Another one for each person, and the same if they begin again."""
    names = list(IDS)
    random.Random(hashlib.sha256(f"feeling10 {who}".encode()).digest()).shuffle(names)
    return names


def play(path):
    subprocess.run(["afplay", str(path)], check=True)


def listen(folder, who, ask=input, play=play, say=print):
    out = folder / f"{who}.json"
    if out.exists():
        raise SystemExit(f"{who} has listened already.")
    clips = [name for name in order(who) if (folder / f"{name}.wav").exists()]
    say("You'll hear a voice, a few seconds each time. Say how it feels to you. There's no wrong answer.\n")
    said = {}
    for n, name in enumerate(clips, 1):
        while True:
            play(folder / f"{name}.wav")
            answer = ask(f"{n} of {len(clips)}:  " + "   ".join(f"{k} {feel}" for k, feel in enumerate(FEELS, 1)) + "   0 none of these   (Enter: once more)  ").strip()
            if answer in ("0", "1", "2", "3", "4"):
                said[name] = FEELS[int(answer) - 1] if answer != "0" else None
                break
    out.write_text(json.dumps(said))
    say("\nThank you. That was all.")


def score(folder):
    both = [json.loads((folder / f"{who}.json").read_text()) for who in ("A", "B")]
    want = {case["id"]: case["want"] for case in json.loads((HERE / "feeling10.json").read_text(encoding="utf-8"))}
    if list(want) != IDS or not set(want.values()) <= set(FEELS):
        raise SystemExit("The list isn't the one that was played.")
    marks = {name: "?" if any(name not in one for one in both) else "yes" if all(one[name] == want[name] for one in both) else "no" for name in IDS}
    for name in IDS:
        print(name, marks[name])
    print(f"both named the feeling that was wanted: {list(marks.values()).count('yes')} of {len(IDS)}; not to be heard {list(marks.values()).count('?')}; "
          f"the two said the same in {sum(name in both[0] and name in both[1] and both[0][name] == both[1][name] for name in IDS)}")
    return marks


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    steps = asks.add_subparsers(dest="step", required=True)
    one = steps.add_parser("cut")
    one.add_argument("run", type=Path)
    one.add_argument("folder", type=Path)
    one.add_argument("--mic", type=Path)
    one = steps.add_parser("listen")
    one.add_argument("folder", type=Path)
    one.add_argument("name", choices=("A", "B"))
    steps.add_parser("score").add_argument("folder", type=Path)
    args = asks.parse_args()
    cut(args.run, args.folder, args.mic) if args.step == "cut" else listen(args.folder, args.name) if args.step == "listen" else score(args.folder)


if __name__ == "__main__":
    main()
