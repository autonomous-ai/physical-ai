#!/usr/bin/env python3
"""How often does the lamp write "a man" or "she" of somebody it has only seen? Nobody can see that, and it was the first thing one of them heard about themselves (28 Dec, #13038 8149695628).

    somebody.py FOLDER      # memory's `day.*.jsonl`, packed or plain: asks no model, prints numbers alone, writes nothing
    somebody.py --test

By who wrote it, as the record names them: the steps, the look at a picture, the talk, and so on. A word can be right where somebody has said it of themselves; this doesn't know.
**Bar, before the texts of the look have changed on a lamp:** of 100 looks that tell of somebody, a tenth at most of what it was on 28 December."""
import collections
import json
import pathlib
import re
import sys
import zlib

GENDER = re.compile(r"\b(man|men|woman|women|boy|girl|guy|lady|gentleman|he|she|him|his|her|hers|himself|herself)\b", re.I)
SOMEBODY = re.compile(r"\b(someone|somebody|person|people|they|them|their|colleague)\b", re.I)


def lines(path):
    data = path.read_bytes()
    if data[:2] != b"\x1f\x8b":
        yield from data.splitlines()
        return
    while data:
        unpack = zlib.decompressobj(31)
        try:
            yield from unpack.decompress(data).splitlines()
        except zlib.error:
            return
        data = unpack.unused_data


def count(folder):
    got = collections.defaultdict(lambda: [0, 0])
    for path in sorted(pathlib.Path(folder).glob("day.*.jsonl*")):
        for line in lines(path):
            try:
                row = json.loads(line)
            except ValueError:
                continue
            text = (row.get("words") or {}).get("text") if row.get("what") == "answered" else None
            if isinstance(text, str) and (GENDER.search(text) or SOMEBODY.search(text)):
                got[row.get("by") or "?"][0] += 1
                got[row.get("by") or "?"][1] += bool(GENDER.search(text))
    return dict(got)


def main(given):
    if given == ["--test"]:
        import tempfile
        with tempfile.TemporaryDirectory() as folder:
            texts = [("look", "seen: a man in white"), ("look", "seen: somebody in white, their back turned"), ("look", "seen: a mug"), ("stream", "thought: who is she"), ("stream", "seeing: the shelf, here")]
            pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(json.dumps({"what": "answered", "by": by, "words": {"text": text}}) for by, text in texts))
            assert count(folder) == {"look": [2, 1], "stream": [1, 1]}, count(folder)
        return print("ok")
    if len(given) != 1:
        sys.exit(__doc__)
    for by, (some, of) in sorted(count(given[0]).items()):
        print(f"{by}: tells of somebody {some} times, by a gender {of}, {100 * of / some:.0f} of 100")
    return None


if __name__ == "__main__":
    main(sys.argv[1:])
