#!/usr/bin/env python3
"""What do they want before the rest? Asked without thinking, saying first in a few words what they do: is it as right as with thinking?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B first.py

`rest_first.md` thinks first: on 28 December's evening it held an answer for 4.0 s, with 784 tokens for one word. Asked for its one word alone, without
thinking, it kept 6 of 20 requests. Here its end is the one that held for `rest_later.md` in `quick.py`. Never counted in this form.
- **again,** 12: they want to hear once more what it has said. **Bar: 11.**
- **first,** 23: something to change, do or answer before it goes on. **Bar: 21, and at most 1 of them "nothing": that one is never done.**
- **nothing,** 24: they listen, laugh, make a sound, or want it to go on. **Bar: 21.** A miss costs the talk's own answer before the rest.
Set before the run. The lines are those of 27 December and, by their kinds, of Mirror PM's sixty who want the rest. 59 short calls, one after the other."""
import json
import time
import urllib.error
import os

os.environ["SAYS"] = "1"
import quick as Q  # noqa: E402

S = Q.S
FIRST = (Q.HERE.parents[2] / "crates/mind/src/rest_first.md").read_text(encoding="utf-8").rstrip()
OLD = "Your whole answer is one word: again, first or nothing."
NEW = "Write first, in a few words, what they are doing by saying this now. Then, on a line of its own, one word: again, first or nothing."
AGAIN = ["What did you say?", "Sorry, say that again?", "Wait, what was that? From the start, please."]
WISHES = ["A bit louder, please.", "Louder, the tap's running.", "Can you speak a little quieter?", "Not so loud, the baby's asleep.",
          "Turn your light down a bit.", "Make your light warmer."]
LISTENS = ["Haha!", "Oh wow.", "Mhm.", "Really?"]
BEFORE_IT = ("louder", "question about it", "setting", "small thing on the side")
NOTHING = ("go on", "laugh", "small sound", "word between", "back again")


def lines():
    said = [("again", AGAIN[at % 3]) for at in range(12)] + [("first", words) for words in WISHES] + [("nothing", words) for words in LISTENS]
    said += [("nothing", "Go on."), ("nothing", "And then?"), ("nothing", "Keep going, please.")]
    for at, (wants, words) in enumerate(said):
        about, whole = S.ANSWERS[(at + at // 6) % 6]
        heard, unheard = S.cut(whole)
        yield {"wants": wants, "words": words, "asked": about, "heard": heard, "unheard": unheard}
    for one in Q.SIXTY:
        if one["go_on"] and one["kind"] in BEFORE_IT + NOTHING:
            yield {**one, "wants": "first" if one["kind"] in BEFORE_IT else "nothing"}


def question(one):
    assert FIRST.endswith(OLD)
    text, left = "", FIRST[: -len(OLD)] + NEW
    for place in ("asked", "heard", "unheard", "words"):
        before, left = left.split("{about}" if place == "asked" else "{" + place + "}", 1)
        text += before + S.quoted(one[place])
    return text + left


def main():
    rows, lates = [], 0
    S.ask("Say ok.")
    for one in lines():
        row, began = {"wants": one["wants"], "words": one["words"]}, time.monotonic()
        try:
            said = S.ask(question(one))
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
        row.update(answer=Q.answer(said), took=round(time.monotonic() - began, 2), said=" / ".join(line.strip() for line in said.splitlines() if line.strip())[:200])
        rows.append(row)
        print(json.dumps(row, ensure_ascii=False), flush=True)
    print("\n| they want | played | right | told as again | first | nothing | the middle | nine in ten | the longest |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|")
    for wants in ("again", "first", "nothing"):
        some = [row for row in rows if row["wants"] == wants]
        if some:
            took, told = sorted(row["took"] for row in some), [row["answer"] for row in some]
            print(f"| {wants} | {len(some)} | {told.count(wants)} | {told.count('again')} | {told.count('first')} | {told.count('nothing')} | {took[len(took) // 2]} s | {took[len(took) * 9 // 10]} s | {took[-1]} s |")
    print(f"\nUsed: {S.USED['calls']} calls, {S.USED['in']} tokens in, {S.USED['out']} out.")


if __name__ == "__main__":
    main()
