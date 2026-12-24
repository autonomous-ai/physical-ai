"""Stop words right after loud scraps of another voice, on speakers it never heard.

    python scraps.py NAME=MODEL.onnx [NAME=MODEL.onnx ...] [--every N]

While the lamp speaks, its canceller leaves scraps of the lamp's own voice
between silences. On 24 December a real "Stop." as loud as any went unheard
over a story because of two such scraps in the second before it.

Held-out clips of "stop" and "wait" (Speech Commands and MSWC), each alone at
-20 dBFS, then with 0.3 or 0.7 s of a LibriSpeech test reader in one to three
pieces before it, the last ending 0.05 s before the word, 6 dB under the
word, as loud, and 6 dB over. Nothing is heard over the word itself. In
brackets, the scraps alone taken for a stop.
"""

from __future__ import annotations

import argparse
from pathlib import Path

import numpy as np

from evaluate import CLEAN_DB, Model, at_level, seen_until
from features import FrontEnd, stacks
from mix import RATE, active_level, mixture, place
from store import CACHE, Store

SETS = [("sc-stop-test", 3), ("mswc-stop-test", 1), ("mswc-wait-test", 1)]
KINDS = [(seconds, db) for seconds in (0.3, 0.7) for db in (-6, 0, 6)]
BARS = (0.7, 0.8, 0.9)
LENGTH = 5 * RATE
ENDS_AT = 3.2


def scraps(voice: np.ndarray, rng: np.random.Generator, until: int, seconds: float, db: float) -> np.ndarray:
    """`seconds` of the voice in one to three pieces, the last ending 0.05 s before `until`."""
    out = np.zeros(len(voice), np.float32)
    end = until - int(0.05 * RATE)
    for share in rng.dirichlet(np.ones(int(rng.integers(1, 4))) * 3):
        start = max(0, end - int(share * seconds * RATE))
        if end - start > 400:
            piece = at_level(voice[start:end], db)
            piece[:80] *= np.linspace(0, 1, 80)
            piece[-80:] *= np.linspace(1, 0, 80)
            out[start:end] = piece
        end = start - int(rng.uniform(0.03, 0.2) * RATE)
    return out


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("models", nargs="+")
    p.add_argument("--every", type=int, default=2)
    args = p.parse_args()
    models = {name: Model(Path(path)) for name, path in (m.split("=", 1) for m in args.models)}
    front = FrontEnd(CACHE / "oww", threads=4)
    readers = Store("libri-talk-test")
    heard = {}
    words = 0
    for set_name, every in SETS:
        store = Store(set_name)
        for i in range(0, len(store), every * args.every):
            words += 1
            _, start, end = store.meta[i]["targets"][0]
            clip = store.audio(i)
            word = clip[int(start * RATE) : int(end * RATE)]
            at = int(round((ENDS_AT - end) * RATE))
            person = place(clip * 10 ** ((CLEAN_DB - active_level(word)) / 20), at, LENGTH)
            rng = np.random.default_rng([i, len(set_name)])
            voice = np.zeros(0, np.float32)
            while len(voice) < LENGTH:
                voice = np.concatenate([voice, readers.audio(int(rng.integers(len(readers))))])
            sounds = {("alone", True): person}
            for seconds, db in KINDS:
                before = scraps(voice[:LENGTH], np.random.default_rng([i, 7]), at + int(start * RATE), seconds, CLEAN_DB + db)
                sounds[(f"{seconds} s before, {db:+d} dB", True)] = person + before
                sounds[(f"{seconds} s before, {db:+d} dB", False)] = before
            for kind, sound in sounds.items():
                x = stacks(front.of(mixture(sound, None)))
                seen = seen_until(np.arange(len(x)))
                x = x[(seen >= start + at / RATE) & (seen <= ENDS_AT + 1.0)]
                for name, model in models.items():
                    best = model.scores(x).max()
                    count = heard.setdefault((name, *kind), [0] * len(BARS))
                    for k, bar in enumerate(BARS):
                        count[k] += int(best >= bar)
    print(f"{words} words; heard at {'/'.join(map(str, BARS))} [scraps alone taken for a stop]")
    for kind in ["alone", *(f"{s} s before, {db:+d} dB" for s, db in KINDS)]:
        row = [f"{n}: {'/'.join(map(str, heard[n, kind, True]))} [{'/'.join(map(str, heard.get((n, kind, False), ['-'])))}]" for n in models]
        print(f"{kind:22s}", "  ".join(row), flush=True)


if __name__ == "__main__":
    main()
