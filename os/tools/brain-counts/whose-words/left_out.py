#!/usr/bin/env python3
"""Whose words they are: which asks does "the same ask has the answer it had" leave out, and how many of those had another answer?

    left_out.py --test
    left_out.py HEARING_LINE.jsonl.gz CALL_PAUSE.jsonl.gz [--day 2026-12-31 --from 13:30 --to 14:30]

An ask is an open line with `since_name`; its answer is the `call/pause` with the same line and `until_us`. Without a new word `until_us`
stays as it was, so of several with the same the first answer is the first ask's, and so on. Left out is an ask whose words
and whose every field of `name_in_line` are those of the last one asked, once that had an answer. New is an answer that isn't the one kept.
No model, and no word of a line is printed: line numbers and counts alone.
"""
import argparse, base64, collections, datetime, gzip, json, sys


def rows(path, span=None):
    with (gzip.open(path, "rt") if path.endswith("gz") else open(path)) as lines:
        for line in lines:
            row = json.loads(line)
            if "header" not in row:
                continue  # The topic's declaration, first in some records.
            at = row["header"]["at_unix_ms"] / 1000
            if span is None or span[0] <= at < span[1]:
                yield json.loads(base64.b64decode(row["payload_b64"]))


def answer(pause):
    """The whole of what the ear is told: that they have finished and which words are theirs, or that they may go on."""
    return pause.get("finished"), json.dumps(pause.get("theirs"), sort_keys=True)


def count(asks, pauses):
    answers = collections.defaultdict(collections.deque)
    for pause in pauses:
        if pause.get("finished") != "asked":
            answers[pause["line"], pause.get("until_us")].append(answer(pause))
    kept, told, new = {}, collections.Counter(), []
    for ask in asks:
        if ask.get("final") or not ask.get("since_name"):
            continue
        told["asks"] += 1
        its = answers[ask["line"], ask.get("until_us")]
        said = its.popleft() if its else None
        lost = said is None or said[0] in (None, "not_known")
        same = (ask["line"], ask.get("words"), json.dumps(ask.get("name_in_line"), sort_keys=True))
        if same == kept.get("ask"):
            told["left out"] += 1
            told["left out, answer lost"] += lost
            if not lost and said != kept["said"]:
                new.append((ask["line"].split("-")[-1], told["asks"], kept["said"][0], said[0]))
        else:
            kept = {} if lost else {"ask": same, "said": said}
    return told, new


def test():
    def ask(until, words, **more):
        return {"line": "x-line-1", "until_us": until, "since_name": True, "words": words, "name_in_line": {"word": 1}, **more}

    def pause(until, finished, theirs=None):
        return {"line": "x-line-1", "until_us": until, "finished": finished, "theirs": theirs}

    asks = [ask(1, "a b"), ask(2, "a b"), ask(3, "a b"), ask(4, "a b c"), ask(5, "a b c", name_in_line={"word": 2}),
            ask(6, "a b c", name_in_line={"word": 2}), ask(7, "d"), ask(8, "d"), ask(8, "d"), ask(8, "d", final=True)]
    pauses = [pause(1, "no"), pause(2, "no"), pause(3, "yes", [0, 2]), pause(4, "no"), pause(5, "no"), pause(6, "no"),
              pause(7, "not_known"), pause(8, "asked"), pause(8, "no"), pause(8, "yes", [0, 1])]
    told, new = count(asks, pauses)
    # The answer that turned is found; a lost one is asked again, and is not kept.
    assert dict(told) == {"asks": 9, "left out": 4, "left out, answer lost": 0}, told
    assert new == [("1", 3, "no", "yes"), ("1", 9, "no", "yes")], new
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    args = argparse.ArgumentParser()
    args.add_argument("lines"), args.add_argument("pauses")
    args.add_argument("--day"), args.add_argument("--from", dest="since"), args.add_argument("--to")
    args = args.parse_args()
    span = args.day and [datetime.datetime.fromisoformat(f"{args.day}T{t}:00+07:00").timestamp() for t in (args.since, args.to)]
    told, new = count(rows(args.lines, span), list(rows(args.pauses)))
    print(", ".join(f"{name} {n}" for name, n in told.items()) or "no ask")
    print(f"NEW: {len(new)}")
    for line, n, before, now in new:
        print(f"  line {line}, ask {n}: {before} -> {now}")


if __name__ == "__main__":
    main()
