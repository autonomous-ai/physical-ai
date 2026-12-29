#!/usr/bin/env python3
"""Why does "whose words are these" sometimes write 470 tokens where 13 do, and does `/no_think` behind the question end it?

    URL=… KEY=… MODEL=… python3 -B at_length.py BUS...
    python3 -B at_length.py --test

`pai-mind`'s question (`caller_words.md`) as it stands in this checkout, thinking off, temperature 0, at most 500 tokens, as
the lamp asks it, over the questions of played lists (`hearing/line` with `name_in_line`): each asked as it is, and with `/no_think` behind it,
which `model.rs` puts there only where functions are offered. BUS: a bus.jsonl or .gz of such a list. **No word of a line or an answer is printed.**
Of each long answer (over 150 tokens): where in it the first whole answer stood, and whether something stood before it.
At most 150 questions, 300 calls, one after the other, some five minutes: about 3 in 70 went long, and fewer say nothing. Two late in a row, or a refusal, end it."""
import gzip
import json
import os
import re
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

LONG, MOST_LINES, MOST_OUT, WITHIN_S = 150, 150, 500, 20
WAYS = ("as it is", "with /no_think")


def lines(paths):
    """Each question as `pai-hear` put it: the words of an open line, where in them its name was, and whose voices those were."""
    found = {}
    for path in paths:
        for row in gzip.open(path, "rt") if path.endswith(".gz") else open(path):
            if '"hearing/line"' not in row:
                continue
            row = json.loads(row)
            line = row.get("b") or row.get("body") or {}
            words, name = (line.get("words") or "").split(), line.get("name_in_line")
            if name and name["word"] < len(words):
                found[" ".join(words), json.dumps(name, sort_keys=True)] = None
    every = max(1, -(-len(found) // MOST_LINES))
    return [(words, json.loads(name)) for words, name in found][::every]


def quoted(words):
    return '"' + words.replace('"', "'") + '"'


def told(words, name):
    """As `caller_words` in `for_me.rs` tells it."""
    voice, at = {True: "different", False: "same", None: "unknown"}, name["word"]
    count, after = len(words.split()), name.get("after_words")
    compared = f"the latest voice is {voice[name.get('after_other')]}"
    if after and after[1] < count:
        compared = (f"the voice in words {after[0] + 1} to {after[1]} is {voice[name.get('after_other')]}. Whose voice the words after those are in "
                    "isn't known yet")
    called = quoted(words.split()[at])
    return (f"Your name sounded near word {at + 1} (counting from one), {called}.\nCompared with the caller, the first voice is "
            f"{voice[name.get('before_other')]} and {compared}.\nHeard: {quoted(words)}")


def whole(text):
    """The first whole answer in `text`: what it says, and where it begins and ends. None: there is none."""
    for start in (found.start() for found in re.finditer(r"\{", text)):
        try:
            answer, length = json.JSONDecoder().raw_decode(text[start:])
        except ValueError:
            continue
        if isinstance(answer, dict) and "theirs" in answer and "finished" in answer:
            return answer, start, start + length
    return None


def read_by_the_mind(text):
    """What `pai-mind` makes of it: from the first `{` to the last `}`."""
    try:
        return json.loads(text[text.index("{"):text.rindex("}") + 1])
    except ValueError:
        return None


def ask(system, user):
    body = {"model": os.environ["MODEL"], "reasoning_effort": "none", "temperature": 0, "max_tokens": MOST_OUT, "stream": True,
            "stream_options": {"include_usage": True}, "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}]}
    request = urllib.request.Request(os.environ["URL"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "at-length-count", "Authorization": f"Bearer {os.environ['KEY']}"})
    began, pieces, tokens = time.monotonic(), [], None
    with urllib.request.urlopen(request, timeout=WITHIN_S) as reply:
        for row in reply:
            if time.monotonic() - began > WITHIN_S:
                raise TimeoutError
            row = row.decode().strip()
            if not row.startswith("data:") or row == "data: [DONE]":
                continue
            row = json.loads(row[5:])
            tokens = (row.get("usage") or {}).get("completion_tokens", tokens)
            for choice in row.get("choices") or []:
                pieces.append((choice.get("delta") or {}).get("content") or "")
    return "".join(pieces), tokens or sum(map(bool, pieces)), time.monotonic() - began


def look(text, tokens, took):
    """What is told of one answer, without a word of it."""
    first, read = whole(text), read_by_the_mind(text)
    share = first and first[2] / max(1, len(text.rstrip()))
    return {"tokens": tokens, "took": took, "stood_at": first and round(tokens * share), "before": first and bool(text[:first[1]].strip("` \njson")),
            "read": read is not None, "answer": first and first[0], "same": first is not None and read == first[0]}


def tell(rows):
    print("| | asked | tokens, middle | nine in ten | **over 150** | s, middle | longest | no answer it can read |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    for way in WAYS:
        some = [row[way] for row in rows]
        size, took = sorted(one["tokens"] for one in some), sorted(one["took"] for one in some)
        if some:
            print(f"| {way} | {len(some)} | {size[len(size) // 2]} | {size[len(size) * 9 // 10]} | **{sum(n > LONG for n in size)}** | {took[len(took) // 2]:.2f} "
                  f"| {took[-1]:.1f} | {sum(not one['read'] for one in some)} |")
    for way in WAYS:
        long = [row[way] for row in rows if row[way]["tokens"] > LONG]
        early = sum(one["stood_at"] is not None and one["stood_at"] <= 40 for one in long)
        print(f"\n{way}, the {len(long)} long ones: the whole answer stood within 40 tokens in {early}; something stood before it in "
              f"{sum(bool(one['before']) for one in long)}; no whole answer at all in {sum(one['stood_at'] is None for one in long)}")
        print("  tokens, and where the first whole answer ended:", ", ".join(f"{one['tokens']}/{one['stood_at'] or 'none'}" for one in long) or "none")
    both = [row for row in rows if all(row[way]["answer"] for way in WAYS)]
    alike = sum(row[WAYS[0]]["answer"] == row[WAYS[1]]["answer"] for row in both)
    print(f"\nBoth ways gave a whole answer {len(both)} times, the same one {alike} times.")


def main(paths):
    system = (Path(__file__).resolve().parents[3] / "crates/mind/src/caller_words.md").read_text().rstrip()
    some, rows, late = lines(paths), [], 0
    print(f"{len(some)} lines")
    for words, name in some:
        row, user = {}, told(words, name)
        try:
            for way in WAYS:
                row[way] = look(*ask(system, user + ("\n/no_think" if way == WAYS[1] else "")))
            rows.append(row)
            late = 0
        except urllib.error.HTTPError as error:
            print(f"**Ended: refused ({error.code}).**")
            break
        except (OSError, ValueError) as error:
            late += 1
            print(f"left out: {type(error).__name__}", flush=True)
            if late == 2:
                print("**Ended: two in a row had no answer.**")
                break
    if rows:
        tell(rows)


def test():
    good = '{"theirs":"hey lamp what time is it","finished":true}'
    assert whole(good)[2] == len(good) and look(good, 14, 1.0)["stood_at"] == 14 and not look(good, 14, 1.0)["before"]
    behind = look(good + " because the radio" * 40, 200, 4.0)
    assert behind["stood_at"] < 40 and behind["read"] and not behind["before"]
    before = look("First I read the line {word by word}. " * 9 + good, 200, 4.0)
    assert before["before"] and before["stood_at"] == 200 and not before["read"]
    twice = look(good + "\n" + good, 30, 1.0)
    assert twice["stood_at"] == 15 and not twice["read"]
    never = look("thinking " * 90, 180, 4.0)
    assert never["stood_at"] is None and never["before"] is None and not never["read"] and not never["same"]
    assert not look("```json\n" + good + "\n```", 20, 1.0)["before"]
    assert told("a b lamp c", {"word": 2, "before_other": True}) == (
        'Your name sounded near word 3 (counting from one), "lamp".\nCompared with the caller, the first voice is different and the latest voice is '
        'unknown.\nHeard: "a b lamp c"')
    assert "the voice in words 4 to 5 is same. Whose" in told("a b lamp c d e", {"word": 2, "after_words": [3, 5], "after_other": False})
    tell([{WAYS[0]: behind, WAYS[1]: look(good, 14, 1.0)}, {WAYS[0]: never, WAYS[1]: before}])
    print("test ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
