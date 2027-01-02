#!/usr/bin/env python3
"""How much is it the room? The lines themselves, found as the lamp's memory finds them (words and meaning together), for as many letters as ROOM says. No system of anybody's, and no model that writes.

    room.py FOLDER     ROOM is the letters before the model; SEMANTIC the folder of memory's small model; ROOM_JOBS so many of it side by side (2)

It is the copy of our search in `found_again.py` and not `pai-memory` itself: nothing stands before every line, each line has a short head, and it doesn't end at 200 lines.
What is found is told oldest first, each day once with its name. A forget isn't tried: "cannot"."""
import json
import os
import pathlib
import sys
from datetime import datetime
from zoneinfo import ZoneInfo

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent))
import found_again as search  # noqa: E402

ROOM, JOBS = int(os.environ["ROOM"]), int(os.environ.get("ROOM_JOBS", "2"))
ZONE = ZoneInfo(os.environ.get("BENCH_ZONE", "Asia/Ho_Chi_Minh"))


class Kept:
    def __init__(self, meanings=search.meanings):
        self.lines, self.vectors, self.found, self.meanings = [], None, None, meanings

    def vector(self, texts):
        return self.meanings(os.environ.get("SEMANTIC", ""), texts, JOBS)

    def settle(self):
        """Each new line gets its meaning, all that wait together."""
        have = 0 if self.vectors is None else len(self.vectors)
        texts = [f"{line['who']}: {line['text']}" for line in self.lines]
        if len(texts) > have:
            new = self.vector(texts[have:])
            self.vectors = new if have == 0 else np.vstack([self.vectors, new])
            self.found = search.Lines(texts)

    def ask(self, question):
        if not self.lines:
            return "", []
        self.settle()
        n = len(self.lines)
        order = search.joined(self.found.by_words(question, n), self.vectors @ self.vector([question])[0] + 2)
        return self.told(sorted(self.found.taken(order, n, room=ROOM)))

    def told(self, places):
        day, out = None, []
        for at in places:
            line = self.lines[at]
            when = datetime.fromtimestamp(line["at_ms"] / 1000, ZONE)
            its = f"{when:%A, %Y-%m-%d}"
            out += ([f"{its}:"] if its != day else []) + [f"  {when:%H:%M} {line['who']}: {line['text']}"]
            day = its
        return "\n".join(out), [self.lines[at]["id"] for at in places]


def main():
    kept = Kept()
    for asked in map(json.loads, sys.stdin):
        op, answer = asked["op"], {"ok": True}
        if op == "load":
            kept.lines += asked["lines"]
        elif op == "settle":
            kept.settle()
        elif op == "ask":
            answer = dict(zip(("found", "ids"), kept.ask(asked["text"])))
        elif op == "look":
            answer = {"cannot": "no look", "lines": len(kept.lines)}
        elif op == "about":
            answer = {"name": f"room-{ROOM}", "version": "a copy of our search, no system", "settings": {"letters": ROOM, "meaning": "all-MiniLM-L6-v2"}}
        else:
            answer = {"cannot": f"no op {op}"}
        print(json.dumps(answer, ensure_ascii=False), flush=True)


def test():
    kept = Kept(lambda _, texts, __: np.stack([np.array([1.0, "cup" in text], dtype="float32") for text in texts]))
    at = int(datetime(2026, 12, 30, 23, 50, tzinfo=ZONE).timestamp() * 1000)
    kept.lines = [{"id": f"l{n}", "at_ms": at + n * 600_000, "who": who, "text": text} for n, (who, text) in enumerate((("camera", "the red cup stands left"), ("Ana", "it rains"), ("Ana", "my cup broke")))]
    found, ids = kept.ask("Where is the cup?")
    assert ids == ["l0", "l1", "l2"] and found.splitlines()[0] == "Wednesday, 2026-12-30:" and "  23:50 camera: the red cup stands left" in found and "Thursday, 2026-12-31:" in found, found
    global ROOM
    was, ROOM = ROOM, 100
    assert "it rains" not in kept.ask("Where is the cup?")[0]
    ROOM = was
    kept.lines.append({"id": "l3", "at_ms": at, "who": "Ana", "text": "later"})
    kept.settle()
    assert len(kept.vectors) == 4
    print("test ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
