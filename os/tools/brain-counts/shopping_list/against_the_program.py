#!/usr/bin/env python3
"""Holds `shopping_list.py`'s stand-in for memory against `pai-memory` itself: the same keeps, corrections and forgets on both, then what is still kept.

    cargo build -p pai-memory
    against_the_program.py target/debug/pai-memory             # 40 stories by dice
    against_the_program.py target/debug/pai-memory said.jsonl  # what the model called in a count
"""
import concurrent.futures
import json
import os
import random
import socket
import subprocess
import sys
import tempfile
import time

from shopping_list import Memory

ANA = "p-24d4b96f58da6d4a"
OTHERS = ["The paint in the hall is called Oat Milk", "Their son can't drink milk", "They are allergic to walnuts", "The list of guests is in the drawer"]
THINGS = ["milk", "eggs", "bread", "walnuts", "lemons", "coffee", "batteries", "rice"]


class Program:
    def __init__(self, binary):
        self.folder = tempfile.mkdtemp(prefix="m", dir=os.environ.get("TMPDIR", "/tmp"))
        os.chmod(self.folder, 0o700)
        self.now = int(time.time() * 1000) - 86_400_000
        self.run = subprocess.Popen([binary, "--dir", self.folder + "/d", "--socket", self.folder + "/s", "--memory-days"], stderr=subprocess.DEVNULL)
        while not os.path.exists(self.folder + "/s"):
            time.sleep(0.05)

    def ask(self, **body):
        self.now += 1000
        with socket.socket(socket.AF_UNIX) as one:
            one.settimeout(60)
            one.connect(self.folder + "/s")
            one.sendall((json.dumps(body) + "\n").encode())
            return json.loads(one.makefile().readline())

    def keep(self, text, old=None):
        more = {"replaces": old, "shown": [old]} if old else {}
        return self.ask(op="remember", person="everyone", speaker=ANA, at_unix_ms=self.now, text=text, **more)["id"]

    def forget(self, words):
        return self.ask(op="forget_about", about=[words], speaker=ANA)["removed"]

    def kept(self):
        words = " ".join(THINGS + ["paint", "son", "allergic", "guests", "shopping", "list", "empty", "packing"])
        told = self.ask(op="recall", person=ANA, with_room=True, fused=True, limit=200, max_bytes=32768, recall_v2=True, stem=True, told_first=True, query=words)
        return sorted(one["text"] for one in told["entries"] if one["kind"] == "kept")


def both(binary, ops):
    """Whether both keep the same after `ops`: ["keep", text, the text it takes the place of or None] or ["forget", word..]."""
    program, ours, numbers = Program(binary), Memory(), {}
    try:
        for op in ops:
            if op[0] == "keep":
                old = numbers.get(op[2])
                ours.keep(2, "Ana", op[1], old and old[0])
                numbers[op[1]] = (ours.next - 1, program.keep(op[1], old and old[1]))
                numbers.pop(op[2], None)
            else:
                ours.forget(op[1:], [])
                program.forget(op[1:])
                left = [one["id"] for one in ours.entries]
                numbers = {text: number for text, number in numbers.items() if number[0] in left}
        return sorted(one["text"] for one in ours.entries), program.kept()
    finally:
        program.run.terminate()


def by_dice(seed):
    dice = random.Random(seed)
    ops, kept = [["keep", text, None] for text in OTHERS], []
    for _ in range(8):
        what = dice.random()
        if what < 0.4 or not kept:
            text = dice.choice([f"{thing.capitalize()} is on the shopping list" for thing in THINGS] + [f"Shopping list: {', '.join(dice.sample(THINGS, 3))}"])
            if text not in kept:
                ops.append(["keep", text, None])
                kept.append(text)
        elif what < 0.6:
            old, text = dice.choice(kept), f"Shopping list: {', '.join(dice.sample(THINGS, 2))}"
            if text not in kept:
                ops.append(["keep", text, old])
                kept[kept.index(old)] = text
        else:
            thing = dice.choice(THINGS)
            words = dice.choice([[thing], [thing, "shopping"], [thing.removesuffix("s"), "list"], ["shopping"], ["shopping", "list"], ["lists"]])
            ops.append(["forget", *words])
            gone = Memory()
            kept = [text for text in kept if not gone.has(text, words)]
    return ops


def main():
    if len(sys.argv) > 2:
        plays = [one["ops"] for one in map(json.loads, open(sys.argv[2])) if "ops" in one]
    else:
        plays = [by_dice(seed) for seed in range(40)]
    alike = 0
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        kept = list(pool.map(lambda ops: both(sys.argv[1], ops), plays))
    for ops, (ours, theirs) in zip(plays, kept):
        alike += ours == theirs
        if ours != theirs:
            print("not alike:", json.dumps(ops, ensure_ascii=False), "\n  ours   ", ours, "\n  program", theirs)
    print(f"{alike} of {len(plays)} alike")


if __name__ == "__main__":
    main()
