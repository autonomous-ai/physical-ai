#!/usr/bin/env python3
"""Does the lamp's own small model bring the lines that the words miss? The day and the questions of `a_day_of_talks.py`, the same 60 lines at most; asks nobody.

    python3 -B by_meaning.py MODEL_FOLDER        # needs numpy, onnxruntime and tokenizers before 1.0

MODEL_FOLDER holds `model.onnx` and `tokenizer.json` of memory's meaning search (`deploy/product/models.json`, all-MiniLM-L6-v2). A line runs at its own length, cut to 128 tokens, and its
vector is the mean of its tokens' last states, as in `crates/memory/src/semantic/local.rs`. "Both" ranks the two lists together as memory does (reciprocal ranks, k = 60)."""
import pathlib
import sys
import time

import numpy as np
import onnxruntime
from tokenizers import Tokenizer

import a_day_of_talks as A
import asked_later as L

HEARD = pathlib.Path(__file__).resolve().parent.parent / "hear/heard"


class Model:
    def __init__(self, folder):
        self.tokens = Tokenizer.from_file(str(folder / "tokenizer.json"))
        self.tokens.no_padding()
        self.tokens.enable_truncation(128)
        one = onnxruntime.SessionOptions()
        one.intra_op_num_threads = 1
        self.net = onnxruntime.InferenceSession(str(folder / "model.onnx"), one)
        self.took = []

    def __call__(self, text):
        its = self.tokens.encode(text)
        given = {"input_ids": its.ids, "attention_mask": its.attention_mask, "token_type_ids": its.type_ids}
        began = time.perf_counter()
        out = self.net.run(None, {one.name: np.array([given[one.name]], dtype=np.int64) for one in self.net.get_inputs()})[0][0]
        self.took.append((len(its.ids), 1000 * (time.perf_counter() - began)))
        vector = out.mean(0) if out.ndim == 2 else out
        return vector / np.linalg.norm(vector)


def by_words(question, lines):
    """The places of `lines`, best first, as `asked_later.search` weighs them."""
    have, asked = [L.stems(line) for line in lines], L.stems(question)
    weight = {word: 1 / n for word in asked if (n := sum(word in its for its in have))}
    worth = [sum(weight.get(word, 0) for word in its) for its in have]
    return sorted((at for at, its in enumerate(worth) if its), key=lambda at: (-worth[at], at))


def together(*lists):
    worth = {}
    for places in lists:
        for rank, at in enumerate(places, 1):
            worth[at] = worth.get(at, 0) + 1 / (60 + rank)
    return sorted(worth, key=lambda at: (-worth[at], at))


def taken(order, n, most=L.MOST):
    """What `asked_later.search` takes along that order, of `n` lines."""
    if n <= most:
        return set(range(n))
    got = set()
    for at in order:
        near = set(range(max(0, at - L.BESIDE), min(n, at + L.BESIDE + 1)))
        if len(got | near) > 2 * most // 3:
            break
        got |= near
    rest, free = [at for at in range(n) if at not in got], most - len(got)
    return got | {rest[(2 * at + 1) * len(rest) // (2 * free)] for at in range(free)}


def main():
    model = Model(pathlib.Path(sys.argv[1]))
    (day, where, _), rows = A.the_day(HEARD / "lines.jsonl"), L.asked_of(HEARD / "questions.jsonl")
    vectors = np.stack([model(words) for _, words in day])
    tokens, took = zip(*model.took)
    print(f"{len(day)} lines, {sum(tokens) / len(tokens):.1f} tokens each, {sorted(took)[len(took) // 2]:.1f} ms a line in the middle on one core here; a vector has {vectors[0].size * 4} bytes.\n")
    asked = [row for row in rows if row["kind"] in L.SAID and row["lines"]]
    print("| a line the answer rests on is brought, of " + str(len(asked)) + " | words | meaning | both |\n|---|---:|---:|---:|")
    for name, wide in (("the hour known, 10 minutes to each side", False), ("no hour, the whole day", True)):
        hits = [0, 0, 0]
        for row in asked:
            its = where[row["piece"]]
            begin, end = (0, 1440) if wide else (day[its[0]][0] - 10, day[its[-1]][0] + 10)
            within = [at for at, (when, _) in enumerate(day) if begin <= when <= end]
            words = by_words(row["question"], [day[at][1] for at in within])
            meaning = [int(at) for at in np.argsort(-(vectors[within] @ model(row["question"])), kind="stable")]
            got = [{within[at] for at in taken(order, len(within))} for order in (words, meaning, together(words, meaning))]
            assert got[0] == set(A.brought(day, begin, end, row["question"])), "the words' half isn't Brain Loop's"
            hits = [n + bool(A.rests_on(row, where) & one) for n, one in zip(hits, got)]
        print(f"| {name} | " + " | ".join(map(str, hits)) + " |")


if __name__ == "__main__":
    main()
