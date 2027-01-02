#!/usr/bin/env python3
"""Which way of searching brings the line a question was made from, for the same number of letters? Asks no model that writes, and is no arm: ways of ours, held against each other.

    python3 -B found_again.py RECORD SEMANTIC odd|even|all[-last] [WAY...]     # needs numpy, onnxruntime and tokenizers
    python3 -B found_again.py --test                                    # needs numpy

RECORD is `egolife.py make`'s, SEMANTIC the folder of memory's small model (`model.onnx`, `tokenizer.json`). The vectors are kept beside the record. "As today" is a copy of what `pai-memory` does,
words and meaning joined by 1 / (60 + place), and not the program itself: with its 200 lines at most it finds the place for 287 of 499, where the program itself had 280.
"-last" takes those alone that ask for the last time or for when. A way is chosen on the odd questions and run once on the even ones."""
import collections
import concurrent.futures
import json
import math
import pathlib
import re
import sys

import numpy as np

ROOM = 31_600  # the letters that the lamp's own memory laid before the model on this record, in the middle
AHEAD = 25  # the time in front of each line
SMALL = set("the and or but of to in on at for with from by about as is are was were be been am it its my me mine you your yours we our us he him his she her they them their what which who when where why "
            "how that this these those do does did have has had can could would should will any some not no so if there tell told remember please an".split())


def words(text):
    def stem(word):
        return next((word[:-len(end)] for end in ("ing", "edly", "ed", "es", "s", "ly") if word.endswith(end) and len(word) - len(end) >= 3), word)
    return [stem(word) for word in re.findall(r"[a-z0-9]+", text.lower()) if len(word) > 1 and word not in SMALL]


def meanings(folder, texts, jobs=8):
    each = sorted(set(texts))
    parts = [part for part in (each[at::jobs * 4] for at in range(jobs * 4)) if part]
    with concurrent.futures.ProcessPoolExecutor(jobs) as pool:
        got = {text: one for part, its in zip(parts, pool.map(part_of, [str(folder)] * len(parts), parts)) for text, one in zip(part, its)}
    return np.stack([got[text] for text in texts])


def part_of(folder, texts):
    import onnxruntime
    from tokenizers import Tokenizer
    tokens = Tokenizer.from_file(f"{folder}/tokenizer.json")
    tokens.no_padding()
    tokens.enable_truncation(128)
    how = onnxruntime.SessionOptions()
    how.intra_op_num_threads = 1
    net = onnxruntime.InferenceSession(f"{folder}/model.onnx", how)
    out = []
    for text in texts:
        its = tokens.encode(text)
        given = {"input_ids": its.ids, "attention_mask": its.attention_mask, "token_type_ids": its.type_ids}
        vector = net.run(None, {one.name: np.array([given[one.name]], dtype=np.int64) for one in net.get_inputs()})[0][0]
        vector = vector.mean(0) if vector.ndim == 2 else vector
        out.append((vector / np.linalg.norm(vector)).astype("float32"))
    return out


def pieces(text):
    """A long line in its half sentences, two by two."""
    its = [one.strip() for one in re.split(r"(?<=[.;,])\s+", text) if one.strip()] if len(text) >= 160 else []
    return [", ".join(one.rstrip(",") for one in its[at:at + 2]) for at in range(len(its))]


class Lines:
    def __init__(self, texts):
        self.size = [len(text) + AHEAD for text in texts]
        its = [words(text) for text in texts]
        self.long, self.where = np.array([len(one) for one in its], float), collections.defaultdict(list)
        for at, one in enumerate(its):
            for word, n in collections.Counter(one).items():
                self.where[word].append((at, n))

    def by_words(self, question, n):
        worth, middle = np.zeros(n), self.long[:n].mean() or 1
        for word in set(words(question)):
            its = [(at, many) for at, many in self.where.get(word, ()) if at < n]
            if its:
                at, many = (np.array(one) for one in zip(*its))
                worth[at] += math.log(1 + (n - len(its) + 0.5) / (len(its) + 0.5)) * many * 2.2 / (many + 1.2 * (0.25 + 0.75 * self.long[at] / middle))
        return worth

    def taken(self, order, n, room=ROOM, near=0):
        got = set()
        for at in order:
            new = [one for one in range(max(0, at - near), min(n, at + near + 1)) if one not in got]
            cost = sum(self.size[one] for one in new)
            if cost > room:
                break
            got.update(new)
            room -= cost
        return got


def joined(*lists):
    worth = 0
    for its in lists:
        place = np.empty(len(its))
        place[np.argsort(-its, kind="stable")] = np.arange(1, len(its) + 1)
        worth = worth + np.where(its > 0, 1 / (60 + place), 0)
    return np.argsort(-worth, kind="stable")


LAST = re.compile(r"\b(last|previous|recent|recently|when)\b", re.I)


def ways(lines, question, vector, n, whole, small, owner):
    said, meant = lines.by_words(question, n), whole[:n] @ vector + 2  # every line has a meaning, so each has its place
    best, upto = meant.copy(), np.searchsorted(owner, n)
    np.maximum.at(best, owner[:upto], small[:upto] @ vector + 2)
    today = joined(said, meant)
    yield "words alone", lines.taken(np.argsort(-said, kind="stable"), n)
    yield "meaning alone", lines.taken(joined(meant), n)
    yield "as today", lines.taken(today, n)
    yield "as today, 200 lines at most", lines.taken(today[:200], n)
    for near in (1, 2, 4, 8):
        yield f"as today, fewer, each with {near} before and after", lines.taken(today, n, near=near)
    yield "words, meaning, its best piece", lines.taken(joined(said, meant, best), n)
    yield "as today, the newest as a third list", lines.taken(joined(said, meant, np.arange(1.0, n + 1)), n)
    for most in (500, 1000):
        yield f"the newest first, of the {most} that fit best", lines.taken(sorted(today[:most], reverse=True), n)
    half = lines.taken(today, n, room=ROOM / 2)
    yield "half as today, half the newest of the best 500", half | lines.taken([at for at in sorted(today[:500], reverse=True) if at not in half], n, room=ROOM - sum(lines.size[at] for at in half))
    for times in (0.25, 0.5, 2, 4, 8):
        yield f"as today, {times} times the room", lines.taken(today, n, room=ROOM * times)


def main(record, semantic, which, *only):
    record, which, last = pathlib.Path(record), which.removesuffix("-last"), which.endswith("-last")
    kept, asked = ([json.loads(row) for row in open(record / name, encoding="utf-8")] for name in ("lines.jsonl", "questions.jsonl"))
    texts = [f"{row['who']}: {row['text']}" for row in kept]
    own, parts = zip(*[(at, one) for at, row in enumerate(kept) for one in pieces(row["text"])])
    have = {}
    for name, its in (("lines", texts), ("questions", [row["text"] for row in asked]), ("parts", parts)):
        path = record / f"found-again-{name}.npy"
        have[name] = np.load(path) if path.exists() else meanings(semantic, list(its))
        np.save(path, have[name])
    lines, at, hits, total = Lines(texts), {row["id"]: n for n, row in enumerate(kept)}, collections.Counter(), 0
    for n, row in enumerate(asked):
        proof = {at[name] for name in row["evidence"] if name in at}
        if not proof or which != "all" and (int(row["id"]) % 2 == 1) != (which == "odd"):
            continue
        if last and not LAST.search(row["text"]):
            continue
        total += 1
        for name, got in ways(lines, row["text"], have["questions"][n], at[row["after"]] + 1, have["lines"], have["parts"], np.array(own)):
            hits[name] += bool(proof & got)
    print(which, "questions", total, "that ask for the last time or for when" if last else "")
    for name, n in hits.items():
        if not only or name in only:
            print(f"{name:45} {n:4} {100 * n / total:5.1f} of 100")


def test():
    assert words("Where was the knives?") == ["kniv"] and pieces("short, one") == [] and len(pieces("He lifts a cup, " * 20)) == 20
    lines = Lines(["Jake: the red cup", "Shure: a red hat", "Lucia: rain"])
    worth = lines.by_words("red cup", 3)
    assert worth[0] > worth[1] > worth[2] == 0 and lines.by_words("rain", 2).sum() == 0
    assert lines.taken([0, 2, 1], 3, room=70) == {0} and lines.taken([1], 3, room=500, near=1) == {0, 1, 2} and lines.taken([2], 3, room=500, near=1) == {1, 2}
    assert list(joined(np.array([3.0, 0, 1]), np.array([2.0, 3, 2.5]))) == [0, 2, 1]
    print("test ok")


if __name__ == "__main__":
    given = sys.argv[1:]
    if given == ["--test"]:
        test()
    elif len(given) >= 3 and given[2].removesuffix("-last") in ("odd", "even", "all"):
        main(*given)
    else:
        sys.exit(__doc__)
