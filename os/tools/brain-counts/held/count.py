#!/usr/bin/env python3
"""How long an answer that is ready is held by another line, and by what. Asks no model and prints nobody's words.

    python3 -I count.py FOLDER...     each a list's recording, with its bus.jsonl or bus.jsonl.gz

Ready: the talk has given the answer and its first sound is made (`act/turns`, `voice/saying`). Heard: its first sound is
played (`speaker/played`). Held: more than 300 ms between the two, with another line open or not yet judged.
"""
import gzip
import json
import pathlib
import sys
from concurrent.futures import ProcessPoolExecutor

HELD_MS = 300
# A line whose end was never told is taken as over after so long.
UNTOLD_MS = 30_000
TOPICS = ("hearing/turn", "hearing/line", "act/turns", "voice/saying", "speaker/played", "call/verdict")


def messages(folder):
    path = next(p for p in (folder / "bus.jsonl.gz", folder / "bus.jsonl") if p.exists())
    with (gzip.open if path.suffix == ".gz" else open)(path, "rt", errors="replace") as lines:
        for line in lines:
            if any(f'"{topic}"' in line[:60] for topic in TOPICS):
                try:
                    yield json.loads(line)
                except ValueError:
                    continue


def read(folder):
    given, made, heard, lines = {}, {}, {}, {}
    for message in messages(pathlib.Path(folder)):
        topic, said, at = message["t"], message["b"], message["at"]
        if topic == "act/turns":
            if (said.get("kind"), said.get("from"), said.get("turn")) == ("talk", "talk", "given"):
                given.setdefault(said["id"], (at, said.get("of")))
        elif topic == "voice/saying":
            made.setdefault(said["of"], at)
        elif topic == "speaker/played":
            if said.get("of"):
                heard.setdefault(said["of"], at)
        elif said.get("line"):
            line = lines.setdefault(said["line"], {"begin": at})
            if topic == "hearing/turn":
                if said.get("words") is not None:
                    line.setdefault("word" if said["words"] else "no word", at)
                if said["state"] == "ended":
                    line.setdefault("end", at)
            elif topic == "call/verdict" and said.get("settled"):
                line.setdefault("settled", at)
    answers, held, alone, beside, seen = 0, [], [], [], set()
    for ident, (at, of) in given.items():
        if ident not in heard or ident not in made:
            continue
        answers += 1
        ready, sounds = max(at, made[ident]), heard[ident]
        if sounds - ready > HELD_MS:
            for name, line in lines.items():
                done = line.get("settled") or line.get("no word") or line.get("end")
                if name != of and ready - 60_000 <= line["begin"] <= sounds and not (done and done < ready):
                    held.append((ident, sounds - ready, "word" in line))
        over = lines.get(of, {}).get("end")
        if over and of not in seen and 0 < sounds - over < 20_000:
            others = (one for name, one in lines.items() if name != of and one["begin"] < sounds)
            (beside if any(one.get("end", one["begin"] + UNTOLD_MS) > over for one in others) else alone).append(sounds - over)
        seen.add(of)
    return answers, held, alone, beside


def middle(waits):
    return f"{len(waits)}, middle {sorted(waits)[len(waits) // 2] / 1000:.1f} s" if waits else "0"


def main():
    with ProcessPoolExecutor(5) as pool:
        lists = list(pool.map(read, sys.argv[1:]))
    held = [one for _, some, _, _ in lists for one in some]
    print(sum(one[0] for one in lists), "answers heard,", len(held), f"held over {HELD_MS} ms")
    for name, words in (("by a line with words", True), ("by a line without a word", False)):
        waits = [wait for _, wait, had in held if had == words]
        print(f"  {name}: {middle(waits)}, longest {max(waits, default=0)} ms, together {sum(waits) / 1000:.1f} s")
    print("line over to first sound, no other line:", middle([w for one in lists for w in one[2]]))
    print("line over to first sound, another line beside it:", middle([w for one in lists for w in one[3]]))


if __name__ == "__main__":
    main()
