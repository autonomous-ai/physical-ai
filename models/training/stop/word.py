"""Which stop word was it? Trains word.onnx, which names what stop.onnx heard.

stop.onnx gives one score for "stop", "wait" and "hold on". When it reaches the
bar, `pai-stop` gives the same sixteen embeddings to this model, `[1, 16, 96]`,
and gets `[1, 3]`: how likely the sound was "stop", a pause ("wait" or "hold
on"), or neither. Under the bar it names nothing, and the line's words settle it.

    python word.py windows train|test --part I/K    the windows stop.onnx reaches its bar on
    python word.py train --out word.onnx            the model, and its table on the test windows

Each clip is put under another voice (or none) and streamed as the lamp hears
it, 40 ms between scores. The window kept is the one at the first score over the
bar, so the word sits in it where it will on the lamp. For training, 0.5 is
bar enough and each clip is mixed several times; for testing it is 0.9, once at
each level. The speakers and the other voices are split as clips.py splits them.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

import numpy as np
import onnxruntime as ort

from features import CONTEXT, EMBEDDING, STEP, FrontEnd, sha256, stacks
from mix import FULL, active_level, gain_for, mixture, place
from store import CACHE, Store, exists

HERE = Path(__file__).resolve().parent
STOP = HERE.parents[1] / "stop" / "stop.onnx"
OUT = CACHE / "word"
# How many 80 ms steps after the hearing the word may be named at: more of the word has sounded.
LATER = (0, 2, 4)
CLASSES = ("stop", "pause", "neither")
RATE = 16_000
# Over 2.03 s before the word, so the first score has the whole word ahead of it, and a second after.
BEFORE, AFTER = int(2.2 * RATE), int(1.0 * RATE)
GRID = STEP // 2
# The word's level over the other voice's when testing; None is no other voice.
TEST_LEVELS = (None, 10, 5, 0, -5)
TRAIN_TIMES = 2
# How many clips of each set, at most, so that no set drowns the rest.
SETS = {
    "train": [("sc-stop-train", 3000), ("mswc-stop-train", 2000), ("mswc-wait-train", 2000), ("libri-asking-train", 500),
              ("piper-asking-train", 9000), ("mswc-near-train", 2500), ("piper-near-train", 3000)],
    "test": [("sc-stop-test", 1000), ("mswc-stop-test", 1000), ("mswc-wait-test", 1000), ("libri-asking-test", 500),
             ("piper-asking-test", 1200), ("mswc-near-test", 1000), ("piper-near-test", 1400)],
}


def label(meta: dict) -> int:
    """The class of a clip: that of its first target, or neither."""
    targets = meta.get("targets")
    if not targets:
        return 2
    return 0 if min(targets, key=lambda t: t[1])[0] == "stop" else 1


def talk(store: Store, rng: np.random.Generator, length: int) -> np.ndarray:
    """`length` samples of one reader's utterances, from somewhere in them."""
    i = int(rng.integers(len(store)))
    out, have = [], 0
    while have < length:
        x = store.audio(i % len(store))
        out.append(x)
        have += len(x)
        i += 1
    x = np.concatenate(out)
    at = int(rng.integers(len(x) - length + 1))
    return x[at : at + length]


def heard(front: FrontEnd, stop: ort.InferenceSession, sound: np.ndarray, bar: float):
    """The windows LATER steps after the first of the two grids' scores to reach `bar`, and its score."""
    first = None
    name = stop.get_inputs()[0].name
    for grid in (0, GRID):
        windows = stacks(front.of(sound[grid:]))
        scores = np.array([float(stop.run(None, {name: w[None]})[0].reshape(-1)[0]) for w in windows])
        over = np.flatnonzero(scores >= bar)
        if len(over):
            at = int(over[0]) * STEP + grid
            if first is None or at < first[0]:
                last = len(windows) - 1
                first = (at, np.stack([windows[min(int(over[0]) + n, last)] for n in LATER]), scores[over[0]])
    return first


def make(split: str, part: int, parts: int) -> None:
    front = FrontEnd(CACHE / "oww", threads=2)
    options = ort.SessionOptions()
    options.intra_op_num_threads = 1
    stop = ort.InferenceSession(str(STOP), options, providers=["CPUExecutionProvider"])
    other = Store(f"libri-talk-{split}")
    windows, rows = [], []
    for name, most in SETS[split]:
        if not exists(name):
            print(f"{name}: not here", flush=True)
            continue
        store = Store(name)
        order = np.random.default_rng(3).permutation(len(store))[:most]
        kept = 0
        for i in order[part::parts]:
            meta, clip = store.meta[i], store.audio(int(i))
            levels = TEST_LEVELS if split == "test" else [None] * TRAIN_TIMES
            for turn, level in enumerate(levels):
                rng = np.random.default_rng([len(name), int(i), turn, split == "test"])
                if split == "train":
                    level = None if rng.random() < 0.35 else float(rng.uniform(-8, 15))
                length = BEFORE + len(clip) + AFTER
                person_db = float(rng.uniform(-35, -12)) if split == "train" else -20.0
                person = place(clip * gain_for(active_level(clip), person_db), BEFORE, length)
                under = None
                if level is not None:
                    under = talk(other, rng, length)
                    under = under * gain_for(active_level(under), person_db - level)
                sound = mixture(person, under, rng if split == "train" else None)
                got = heard(front, stop, sound, 0.5 if split == "train" else 0.9)
                rows.append({"set": name, "what": meta.get("what") or meta["text"], "label": label(meta),
                             "level": level, "heard": got is not None})
                if got is not None:
                    windows.append(got[1])
                    kept += 1
        print(f"{split} {part}/{parts} {name}: {len(order[part::parts])} clips, {kept} windows", flush=True)
    OUT.mkdir(parents=True, exist_ok=True)
    np.save(OUT / f"{split}-{part}.npy", np.stack(windows).astype(np.float32))
    (OUT / f"{split}-{part}.jsonl").write_text("".join(json.dumps(r) + "\n" for r in rows))


def read(split: str):
    """All parts: the windows, their classes, and every row, heard or not."""
    xs, ys, rows = [], [], []
    for path in sorted(OUT.glob(f"{split}-*.npy")):
        x = np.load(path)
        these = [json.loads(line) for line in path.with_suffix(".jsonl").read_text().splitlines()]
        assert sum(r["heard"] for r in these) == len(x), path
        xs.append(x)
        ys += [r["label"] for r in these if r["heard"]]
        rows += these
    return np.concatenate(xs), np.array(ys), rows


def at_cost(p: np.ndarray, rows: list[dict], costs=(0.02, 0.05, 0.1)) -> None:
    """The share of real people's words named, at the bar where a given share of the near misses
    stop.onnx took for a word are named as that word."""
    seen = [r for r in rows if r["heard"]]
    true = np.array([r["label"] for r in seen])
    real = np.array([not r["set"].startswith("piper") for r in seen])
    alone = np.array([r["level"] is None for r in seen])
    for c in (0, 1):
        for cost in costs:
            bar = float(np.quantile(p[true == 2, c], 1 - cost))
            shares = [np.mean(p[(true == c) & w & a, c] > bar) for w in (real, ~real) for a in (alone, ~alone)]
            wrong = np.mean(p[true == 1 - c, c] > bar)
            print(f"  {CLASSES[c]:5} near misses named {cost:4.0%}: bar {bar:.2f}  real alone {shares[0]:5.1%} under a voice "
                  f"{shares[1]:5.1%}  generated {shares[2]:5.1%} {shares[3]:5.1%}  the other word {wrong:5.1%}")


def table(p: np.ndarray, rows: list[dict], bars=(0.5, 0.7, 0.8, 0.9, 0.95)) -> None:
    """What naming does with each window stop.onnx hears, at each bar."""
    seen = [r for r in rows if r["heard"]]
    keys = sorted({("real" if not r["set"].startswith("piper") else "generated", CLASSES[r["label"]]) for r in seen})
    for bar in bars:
        print(f"bar {bar}")
        for voice, true in keys:
            for level in ("alone", "under a voice"):
                at = [n for n, r in enumerate(seen) if CLASSES[r["label"]] == true
                      and r["set"].startswith("piper") == (voice == "generated") and (r["level"] is None) == (level == "alone")]
                if not at:
                    continue
                q = p[at]
                named = np.where(q[:, :2].max(axis=1) >= bar, q[:, :2].argmax(axis=1), 2)
                n = len(at)
                print(f"  {voice:9} {true:7} {level:13} n={n:5}  stop {np.mean(named == 0):6.1%}  pause {np.mean(named == 1):6.1%}"
                      f"  left out {np.mean(named == 2):6.1%}")


def train(out: Path, epochs: int, later: int) -> None:
    import torch
    from torch import nn

    torch.manual_seed(0)
    torch.set_num_threads(4)
    x, y, _ = read("train")
    tx, ty, rows = read("test")
    x, tx = x[:, LATER.index(later)], tx[:, LATER.index(later)]
    print("train", x.shape, np.bincount(y, minlength=3), "test", tx.shape, np.bincount(ty, minlength=3), flush=True)
    mean, std = x.mean(axis=(0, 1)), x.std(axis=(0, 1)) + 1e-3

    class Word(nn.Module):
        def __init__(self):
            super().__init__()
            self.register_buffer("mean", torch.tensor(mean))
            self.register_buffer("scale", torch.tensor(1.0 / std))
            self.body = nn.Sequential(
                nn.Conv1d(EMBEDDING, 32, 3, padding=1), nn.ReLU(), nn.Dropout(0.2),
                nn.Conv1d(32, 32, 3, padding=1), nn.ReLU(), nn.Flatten(), nn.Dropout(0.3),
                nn.Linear(32 * CONTEXT, 3))

        def forward(self, embeddings):
            return self.body(((embeddings - self.mean) * self.scale).transpose(1, 2))

    class Named(nn.Module):
        def __init__(self, model):
            super().__init__()
            self.model = model

        def forward(self, embeddings):
            return torch.softmax(self.model(embeddings), dim=1)

    model = Word()
    weight = torch.tensor(len(y) / (3 * np.bincount(y, minlength=3)), dtype=torch.float32)
    loss_of = nn.CrossEntropyLoss(weight=weight, label_smoothing=0.02)
    steps = epochs * (len(x) // 256 + 1)
    optimizer = torch.optim.AdamW(model.parameters(), lr=2e-3, weight_decay=1e-2)
    schedule = torch.optim.lr_scheduler.CosineAnnealingLR(optimizer, steps)
    xt, yt = torch.tensor(x), torch.tensor(y)
    for epoch in range(epochs):
        model.train()
        total = 0.0
        for index in torch.randperm(len(xt)).split(256):
            loss = loss_of(model(xt[index]), yt[index])
            optimizer.zero_grad()
            loss.backward()
            optimizer.step()
            schedule.step()
            total += float(loss.detach()) * len(index)
        print(f"epoch {epoch + 1}: loss {total / len(xt):.4f}", flush=True)
    named = Named(model).eval()
    torch.onnx.export(named, (torch.zeros(1, CONTEXT, EMBEDDING),), str(out), input_names=["embeddings"],
                      output_names=["named"], opset_version=17, dynamo=False)
    session = ort.InferenceSession(str(out), providers=["CPUExecutionProvider"])
    p = np.concatenate([session.run(None, {"embeddings": w[None]})[0] for w in tx])
    with torch.no_grad():
        assert np.abs(p - named(torch.tensor(tx)).numpy()).max() < 1e-4
    table(p, rows)
    at_cost(p, rows)
    print(out.name, out.stat().st_size, "bytes", sha256(out))


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    w = sub.add_parser("windows")
    w.add_argument("split", choices=["train", "test"])
    w.add_argument("--part", default="0/1")
    t = sub.add_parser("train")
    t.add_argument("--out", type=Path, required=True)
    t.add_argument("--epochs", type=int, default=20)
    t.add_argument("--later", type=int, choices=LATER, default=0)
    args = p.parse_args()
    if args.cmd == "windows":
        part, parts = (int(v) for v in args.part.split("/"))
        make(args.split, part, parts)
    else:
        train(args.out, args.epochs, args.later)
    return 0


if __name__ == "__main__":
    sys.exit(main())
