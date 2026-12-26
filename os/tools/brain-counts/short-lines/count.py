"""Count short follow-ups with the addressee judge, independently of recognition.

python3 count.py --url .../chat/completions --key-file FILE [--at-once 2]
python3 count.py --show animal 1

The ten talks are invented. Each has a known opening and four lines of one to
three words. Every turn is replayed from its fixed prefix, even after a miss.
Same, missing and alone vary the evidence. The neighbour control addresses a person and gives that person the replies.
This measures the judge only. It cannot measure how often a microphone gets
the words or voice right. No lamp is contacted.
"""

import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import re
import time
import urllib.request

HERE = Path(__file__).resolve().parent
MIND = HERE.parents[2] / "crates/mind/src"
TALKS = json.loads((HERE / "talks.json").read_text(encoding="utf8"))
WAYS = ("usual", "same", "missing", "alone", "neighbour")
VALID = {"lamp", "person", "phone", "pet", "self", "radio", "nobody"}


def question():
    # ask_of with person_sure present. Read both versions from the checkout.
    text = (MIND / "for_me.md").read_text().rstrip()
    block = (MIND / "for_me.rs").read_text().split("const OR_NOBODY:", 1)[1]
    words = re.findall(r'"([^"]*)"', block.split("];", 1)[0])
    assert len(words) == 4
    for old, new in zip(words[::2], words[1::2]):
        assert text.count(old) == 1
        text = text.replace(old, new)
    return text


def prompt(talk, turn, way):
    # No face in view. Only the opening is long enough to have a voice
    # number in the baseline. All prompts end at the same simulated time.
    before = []
    for index, (line, answer) in enumerate(talk[:turn]):
        when = 8 * (turn - index)
        who = "voice A" if index == 0 else "somebody"
        if way == "neighbour" and index == 0:
            line = line.replace("Hey Lamp,", "Hey Sam,")
        before.append(f'- {when} s ago, {who} said: "{line}"')
        by = "voice B" if way == "neighbour" else "you"
        before.append(f'- {when - 4} s ago, {by} said: "{answer}"')
    if way == "missing":
        before.pop()  # Its most recent answer has not reached history yet.
    if way == "alone":
        before.clear()
    now = "voice A" if way == "same" else "somebody"
    return "\n".join([
        "In view: nobody.", "Said before, oldest first:",
        *(before or ["- nothing"]),
        f'Just now, {now} said: "{talk[turn][0]}"',
        "By the sound alone you are 97 of 100 sure that a person spoke just now.",
    ])


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--show", nargs=2, metavar=("TALK", "TURN"))
    parser.add_argument("--url")
    parser.add_argument("--key-file", type=Path)
    parser.add_argument("--model", default="qwen/qwen4-35b-a3b")
    parser.add_argument("--at-once", type=int, default=2)
    args = parser.parse_args()
    system = question()
    assert len(TALKS) == 10 and all(len(t) == 5 for t in TALKS.values())
    rows = [(name, turn) for name in TALKS for turn in range(1, 5)]
    for name, turn in rows:
        words = TALKS[name][turn][0].lower().split()
        assert 1 <= len(words) <= 3 and "lamp" not in words
    if args.show:
        name, turn = args.show
        print(system)
        for way in WAYS:
            print(way, prompt(TALKS[name], int(turn), way), sep="\n")
        return
    if not args.url or not args.key_file:
        parser.error("supply --url and --key-file, or --show TALK TURN")
    key = args.key_file.read_text().strip()

    def ask(text):
        data = {"model": args.model, "temperature": 0, "max_tokens": 8,
                "chat_template_kwargs": {"enable_thinking": False},
                "messages": [{"role": "system", "content": system},
                             {"role": "user", "content": text}]}
        req = urllib.request.Request(args.url, json.dumps(data).encode(),
                                     {"Authorization": "Bearer " + key, "Content-Type": "application/json"})
        for attempt in range(3):
            try:
                with urllib.request.urlopen(req, timeout=30) as response:
                    raw = json.load(response)["choices"][0]["message"]["content"] or ""
                first = re.search("[a-z]+", raw.lower())
                return first[0] if first and first[0] in VALID else "invalid"
            except (OSError, KeyError, ValueError, TypeError, IndexError):
                if attempt < 2:
                    time.sleep(2 ** attempt)
        return "unavailable"

    inputs = {(name, turn, way): prompt(TALKS[name], turn, way)
              for name, turn in rows for way in WAYS}
    with ThreadPoolExecutor(args.at_once) as pool:
        results = dict(zip(inputs, pool.map(ask, inputs.values())))
    print("turn", *WAYS, sep="\t")
    for name, turn in rows:
        print(f"{name}.{turn}", *(results[name, turn, way] for way in WAYS), sep="\t")
    for way in WAYS:
        counts = Counter(results[name, turn, way] for name, turn in rows)
        print(way, dict(counts), "for lamp", counts["lamp"], "/", sum(counts[v] for v in VALID))
    if any(v not in VALID for v in results.values()):
        raise SystemExit("Incomplete. Invalid or missing verdicts are separate from misses.")


if __name__ == "__main__":
    main()
