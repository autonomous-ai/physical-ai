#!/usr/bin/env python3
"""Do they want the rest? Asked without thinking first: is it as right as with it?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B quick.py

On 28 December's evening 10 of 13 answers that went on late waited for this question, up to 4.0 s, with their own answer there already: it thinks first, 1.2 s
in the middle and up to 784 tokens for one word. Every line pays for it while a rest is kept, and most don't want the rest. What they want *before* the rest
needs the thinking (without it 6 of 20 requests were kept) and is asked of those alone who want it. So the two that everybody waits for are asked here without:
- `rest.md`, of what was cut just now, on Mirror PM's sixty lines (`talk/go-on-forty.jsonl`). Thinking first it was right in 69 of 70.
- `rest_later.md`, of what was cut before, on the 114 lines of `since_then.py`. Thinking first: 78 of 78, 24 of 24, and 11 of 12 is its bar.
Two ways to use it, so its two mistakes are told apart. A yes to somebody who wants none brings a story back unasked; a no to somebody who wants it
leaves the talk to answer and the rest is kept.
**Set before the run.** Both right as often as thinking first, that is at most 3 of the 60 wrong, and 75 of 78, 23 of 24 and 11 of 12: it is asked in
place of the one that thinks. Else, if of those who want the rest at most 2 of the sixty's and 1 of 24 get a no: its no ends the wait, and behind its yes
the one that thinks is waited for as today. Else it stays as it is.
**The first run (28 Dec, 23:59): no.** 23 of 37 who want it, 14 of 24 who come back to one: neither way. In 0.3 s.
SAYS=1 asks the same model, still without thinking, to write first in a few words what they do with that line, and then the one word: what it says is what
it decides on. Same lines, same bars. **The second run (29 Dec, 00:05):** it was read by its last word, and behind its "yes" the model often writes the rest
itself, so the table under it is wrong. Read where it was asked for, on the line behind the few words: 55 of the 60, 2 of the 37 who want it get a no; 76 of
78, 24 of 24, 11 of 12. So `rest_later.md` is asked so, and of `rest.md` the no ends the wait.
Some 175 short calls, one after the other; every line is invented and every answer printed. Limits and late ones as in `since_then.py`."""
import json
import os
import re
import time
import urllib.error
from pathlib import Path

os.environ.setdefault("THINKS", '{"temperature": 0, "chat_template_kwargs": {"enable_thinking": false}}')
import since_then as S  # noqa: E402

HERE = Path(__file__).resolve().parent
WANTED = (HERE.parents[2] / "crates/mind/src/rest.md").read_text(encoding="utf-8").rstrip()
SIXTY = [json.loads(line) for line in (HERE.parent / "talk/go-on-forty.jsonl").read_text(encoding="utf-8").splitlines() if line]


SAYS = os.environ.get("SAYS") == "1"
ENDS = {
    "just now": ("Your whole answer is one word: yes or no.",
                 "Write first, in a few words, what they are doing by saying this now. Then, on a line of its own, one word: yes or no."),
    "before": ("Your whole answer is one word: ", "Write first, in a few words, what they are talking about now. Then, on a line of its own, one word: "),
}


def with_its_end(of, text):
    """The question with the end that has it say what they do first."""
    old, new = ENDS[of]
    before, after = text.rsplit(old, 1)
    return before + (new if SAYS else old) + after


def wanted(one):
    """`rest.md` as `rest.rs` fills it: each place once."""
    text, left = "", WANTED
    for place, words in (("{about}", one["asked"]), ("{heard}", one["heard"]), ("{unheard}", one["unheard"]), ("{words}", one["words"])):
        before, left = left.split(place, 1)
        text += before + S.quoted(words)
    return text + left


def asks():
    for one in SIXTY:
        yield {"of": "just now", "kind": "want it" if one["go_on"] else "don't", "words": one["words"], "wants": "yes" if one["go_on"] else "no"}, with_its_end("just now", wanted(one))
    for one in S.lines():
        yield {"of": "before", "kind": one["kind"], "words": one["words"], "wants": one["wants"]}, with_its_end("before", S.which(one))


def answer(said):
    """The word behind what it says first: the first of the next line, whatever follows it; the last one where all is in one line."""
    lines = [words for line in said.lower().splitlines() if (words := re.findall(r"[^\W_]+", line))]
    return "" if not lines else lines[1][0] if len(lines) > 1 else lines[0][-1]


def read(of, said):
    """As the mind reads it: only a yes is one, and without a clear number no rest is said."""
    word = answer(said) if SAYS else next(iter(re.findall(r"[^\W_]+", said.lower())), "")
    return ("yes" if word == "yes" else "no") if of == "just now" else (word if word.isdigit() else "none")


def main():
    rows, lates = [], 0
    S.ask("Say ok.")
    for row, text in asks():
        began = time.monotonic()
        try:
            said = S.ask(text)
        except urllib.error.HTTPError as error:
            print(f"\n**Ended: refused ({error.code}).**")
            break
        except (OSError, ValueError, KeyError) as error:
            lates += 1
            print(json.dumps({**row, "left out": type(error).__name__}), flush=True)
            if lates == 2:
                print("\n**Ended: two in a row had no answer.**")
                break
            time.sleep(60)
            continue
        lates = 0
        row.update(said=" / ".join(line.strip() for line in said.splitlines() if line.strip())[:160], took=round(time.monotonic() - began, 2))
        row["right"] = read(row["of"], said) == row["wants"]
        rows.append(row)
        print(json.dumps(row, ensure_ascii=False), flush=True)
    print("\n| | | played | right | the middle | nine in ten | the longest |\n|---|---|---:|---:|---:|---:|---:|")
    for of, kind in dict.fromkeys((row["of"], row["kind"]) for row in rows):
        some = [row for row in rows if (row["of"], row["kind"]) == (of, kind)]
        took = sorted(row["took"] for row in some)
        print(f"| {of} | {kind} | {len(some)} | {sum(row['right'] for row in some)} | {took[len(took) // 2]} s | {took[len(took) * 9 // 10]} s | {took[-1]} s |")
    print(f"\nUsed: {S.USED['calls']} calls, {S.USED['in']} tokens in, {S.USED['out']} out.")


if __name__ == "__main__":
    main()
