"""From os/ on macOS: python3 tools/brain-counts/voices/table.py MODEL.onnx

Uses only invented sentences, Mac say and the lamp's pinned model. The 45
minutes are clock inputs to Lately. No microphone, speaker or relay is used.
"""
import hashlib
import itertools
import random
import subprocess
import sys
import tempfile
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
PIN = "357a834f702b80161e5b981182c038e18553c1f2ca752ed6cec2052365d4129b"
COUNTS = dict(Daniel=18, Samantha=16, Karen=12, Rishi=12, Moira=12)


def render(folder, sentences):
    folder.mkdir()
    for name, count in COUNTS.items():
        for i, line in enumerate(sentences[:count]):
            subprocess.run(["say", "-v", name, "-o", folder / f"{name}{i}.wav",
                            "--data-format=LEI16@16000", line], check=True)


def table(names, early, trial):
    # Each established voice gets four lines before the newcomers, or all four
    # start together. Shuffle the sentence order independently for each voice.
    order = [(name, i) for i in range(18) for name in names if i < COUNTS[name]]
    first = [(name, i) for name in names[:2] for i in range(early)]
    order = first + [item for item in order if item not in first]
    rng = random.Random(1000 + trial)
    if trial:
        for name in names:
            numbers = list(range(COUNTS[name]))
            rng.shuffle(numbers)
            order = [(n, numbers[i] if n == name else i) for n, i in order]
    return order


def score(order, numbers):
    owners, own = {}, {}
    seen, right = Counter(), Counter()
    split = False
    for (name, _), number in zip(order, numbers, strict=True):
        seen[name] += 1
        if not number or owners.setdefault(number, name) != name:
            continue
        if own.setdefault(name, number) != number:
            split = True
        elif name in ("Daniel", "Samantha") or seen[name] >= 3:
            right[name] += 1
    return right, split


def measure(model, folder):
    rows, tests = [], []
    for early in (4, 0):
        for pair in itertools.combinations(("Karen", "Rishi", "Moira"), 2):
            names = ("Daniel", "Samantha", *pair)
            trials = [table(names, early, trial) for trial in range(30)]
            tests.append((early, names, trials))
            for order in trials:
                for j, (name, i) in enumerate(order):
                    clock = 1 + 2_700_000_000 * j // (len(order) - 1)
                    rows.append(f"{clock}\t{folder / f'{name}{i}.wav'}")
                rows.append("")
    result = subprocess.run(
        ["cargo", "run", "-q", "--locked", "-p", "pai-same-voice", "--example", "voice_table", "--", model],
        input="\n".join(rows), stdout=subprocess.PIPE, text=True, check=True)
    numbers = iter(map(int, result.stdout.splitlines()))
    for early, names, trials in tests:
        passed = splits = 0
        total = Counter()
        for i, order in enumerate(trials):
            right, split = score(order, itertools.islice(numbers, len(order)))
            if i == 0:
                fixed = [right[n] for n in names]
            passed += (right["Daniel"] + right["Samantha"] >= 33 and
                       all(right[n] >= 8 for n in names[2:]) and not split)
            splits += split
            total.update(right)
        print(folder.name, early, *names, "fixed", fixed, "total", [total[n] for n in names],
              "pass", passed, "/30", "split", splits, flush=True)
    if next(numbers, None) is not None:
        raise ValueError("extra answers")


if __name__ == "__main__":
    model = Path(sys.argv[1]).resolve()
    if hashlib.sha256(model.read_bytes()).hexdigest() != PIN:
        raise ValueError("expected the CAM++ model from deploy/product/models.json")
    with tempfile.TemporaryDirectory() as root:
        for key in ("first", "second"):
            folder = Path(root) / key
            render(folder, (HERE / f"{key}.txt").read_text().splitlines())
            measure(model, folder)
