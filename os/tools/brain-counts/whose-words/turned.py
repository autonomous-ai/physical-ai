#!/usr/bin/env python3
"""The same words had another answer the next time: was the one before it "nobody called", or "they may go on"? (31 December, #13331)

    URL=... KEY=... python3 -B turned.py HEARING_LINE.jsonl.gz CALL_PAUSE.jsonl.gz [the next day's two ...]   # our Qwen, 10 calls a case
    python3 -B turned.py --test

`b6d1459f07` keeps "nobody called" for the same words and asks again wherever they may go on. The three whole calls that came of the very same
words (`left_out.py`, 29 to 31 December) are safe with it only if the answer before each was "they may go on". `call/pause` has the same for
both, and the journal tells them apart since the 31st, 6:53. So the ask before each is sent again, ten times, as `caller_words` writes it.
Bar, set before any call: of no case "nobody called" once. Numbers and line numbers only, no word of a line."""
import collections
import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "qwen")]
import left_out  # noqa: E402
import waits_for  # noqa: E402

QUESTION = HERE.parents[2] / "crates/mind/src/caller_words.md"
TIMES = 10


def quoted(text):
    return '"{}"'.format(" ".join(text.split()).replace('"', "'"))


def ask(line):
    """As `caller_words` in `for_me.rs` writes it."""
    words, name = line["words"].split(), line["name_in_line"]
    voice = lambda other: {True: "different", False: "same", None: "unknown"}[other]
    compared, after = f"the latest voice is {voice(name.get('after_other'))}", name.get("after_words")
    if after and after[1] < len(words):
        compared = (f"the voice in words {after[0] + 1} to {after[1]} is {voice(name.get('after_other'))}. "
                    "Whose voice the words after those are in isn't known yet")
    at = name["word"]
    told = (f"Your name sounded near word {at + 1} (counting from one), {quoted(words[at])}.\nCompared with the caller, the first voice is "
            f"{voice(name.get('before_other'))} and {compared}.\nHeard: {quoted(' '.join(words))}")
    return [{"role": "system", "content": QUESTION.read_text(encoding="utf-8").rstrip()}, {"role": "user", "content": told}]


def what(text):
    try:
        got = json.loads(text[text.index("{"):text.rindex("}") + 1])
        if got["finished"] is True:
            return "whole"
        return "may go on" if got["theirs"].strip() else "nobody"
    except (ValueError, KeyError, TypeError, AttributeError):
        return "unread"


def turned(lines, pauses):
    """(the line's number, the ask) of each whose answer turned, by `left_out.py`'s own count."""
    asks = [line for line in lines if line.get("since_name") and not line.get("final")]
    _, new = left_out.count(asks, pauses)
    return [(line, asks[n - 1]) for line, n, *_ in new]


def run(cases, call):
    bad = unread = 0
    for number, line in cases:
        said = collections.Counter()
        for _ in range(TIMES):
            try:
                said[what(call(ask(line), 0, 500)[1])] += 1
            except waits_for.FAULTS:
                said["unread"] += 1
        bad += said["nobody"] > 0
        unread += said["unread"]
        print(f"line {number}, {len(line['words'].split())} words: " + ", ".join(f"{name} {n}" for name, n in said.most_common()))
    verdict = "NO VERDICT" if not cases or unread > len(cases) else "MISSED" if bad else "HELD"
    print(f"{len(cases)} cases, {bad} with \"nobody called\" · **{verdict}**")
    return verdict


def test():
    import contextlib
    import io
    line = {"line": "x-line-7", "until_us": 1, "since_name": True, "words": 'Yes. Hey Lamp, who wrote "Emma"? No.', "name_in_line": {"word": 2}}
    pause = {"line": "x-line-7", "until_us": 1}
    cases = turned([line, line], [{**pause, "finished": "no"}, {**pause, "finished": "yes", "theirs": [1, 6]}])
    assert cases == [("7", line)]
    told = ask(line)[1]["content"]
    assert told.startswith('Your name sounded near word 3 (counting from one), "Lamp,".') and told.endswith("who wrote 'Emma'? No.\""), told
    after = ask({**line, "name_in_line": {"word": 2, "after_other": True, "after_words": [3, 5]}})[1]["content"]
    assert "the voice in words 4 to 5 is different. Whose voice the words after" in after
    source = (HERE.parents[2] / "crates/mind/src/for_me.rs").read_text(encoding="utf-8")
    for part in ("Your name sounded near word {} (counting from one), {}.\\nCompared with the caller, the first voice is {} and {compared}.\\nHeard: {}",
                 "the voice in words {} to {to} is {}. Whose voice the words after those are in isn't known yet"):
        assert part in source, part
    for theirs, finished, verdict in (("", False, "MISSED"), ("Hey Lamp,", False, "HELD"), ("Hey Lamp,", True, "HELD")):
        with contextlib.redirect_stdout(io.StringIO()) as out:
            assert run(cases, lambda *_: (0, json.dumps({"theirs": theirs, "finished": finished}))) == verdict
        assert "Emma" not in out.getvalue()
    with contextlib.redirect_stdout(io.StringIO()):
        assert run(cases, lambda *_: (0, "no")) == run([], None) == "NO VERDICT"
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) < 3 or len(sys.argv) % 2 == 0:
        sys.exit(__doc__)
    else:
        files = sys.argv[1:]
        run([case for lines, pauses in zip(files[::2], files[1::2]) for case in turned(list(left_out.rows(lines)), list(left_out.rows(pauses)))], waits_for.call)
