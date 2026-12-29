#!/usr/bin/env python3
"""How does the lamp answer among people: how long, does it say a thing twice, does it always begin the same way, does it always ask back?

    python3 -B how_it_answers.py [--from HH:MM] [--to HH:MM] RUN...        RUN as slow.py reads it
    python3 -B how_it_answers.py --test

It prints numbers, clocks and the lamp's own first sounds ("ooh", "hm"): no word anybody said, no name, and nothing else the lamp said.

Row `pai-talk`, "short, and no parrot". An answer is all that one decision said (`voice/line` of the lamp, by its `ask`), so what it said before and behind a look is one. Three kinds: to a line · telling what it looked up · of its own accord.
Whether an answer is right or warm it can't tell, nor whether a long one was asked for: each over 40 words is given with its clock, for a reader beside the record. "Twice": two sentences of one answer, of three words or more, that are alike
in seven of ten letters or more. That is what was sent to the voice; an answer that was cut off may have been heard in part.
A skill's own words are left out, and so is what was typed. "Twice" also finds a word given back and then asked about ("On the back? What's on the back?"), which is no fault: a reader looks at each clock."""
import argparse
import collections
import difflib
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import slow

slow.WANTED = ("voice/line", "mind/decision", "call/verdict")
LONG, ALIKE = 40, 0.7
SOUNDS = ("ooh", "oh", "hm", "hmm", "mm", "ah", "aw", "okay", "yes", "yeah", "yep", "no", "sure", "sorry", "alright")


def words(text):
    return re.findall(r"[\w'’]+(?:[.,:]\d+)*", text.lower())


def twice(text):
    said = [" ".join(words(one)) for one in re.split(r"(?<=[.!?…])\s+|—", text)]
    said = [one for one in said if len(one.split()) >= 3]
    return any(difflib.SequenceMatcher(None, one, other).ratio() >= ALIKE for i, one in enumerate(said) for other in said[i + 1:])


def found(told):
    """Each answer: when it began, its kind, its words."""
    pieces, cause, typed = {}, {}, set()
    for at, topic, body in told:
        if topic == "mind/decision":
            cause[body["id"]] = str(body.get("cause_id") or "")
        elif topic == "call/verdict" and body["called"].get("why") == "typed":
            typed.add(body["line"])
        elif topic == "voice/line" and body.get("by") == "lamp" and (body.get("text") or "").strip():
            one = pieces.setdefault(re.sub(r"-s\d+.*$", "", body["ask"]), {"at": at, "said": {}, "to": None, "source": body.get("source")})
            one["said"][body["ask"]] = body["text"].strip()
            one["to"] = one["to"] or body.get("answers")
    out = []
    for name, one in sorted(pieces.items(), key=lambda pair: pair[1]["at"]):
        if one["to"] in typed:
            continue
        kind = "what it looked up" if cause.get(name, "").startswith("found-") else "to a line" if one["to"] else "of its own accord"
        out.append((one["at"], kind, " ".join(one["said"].values())))
    return out


def tell(told):
    all_of, out = found(told), []
    out += ["| | answers | words, the middle one | nine in ten are at most | the longest | over 40 | says a thing twice | ends with a question |", "|---|" + "---:|" * 7]
    for kind in ("to a line", "what it looked up", "of its own accord"):
        those = [text for _, its, text in all_of if its == kind]
        if not those:
            out.append(f"| {kind} | 0 |" + " |" * 6)
            continue
        long = sorted(len(words(text)) for text in those)
        out.append(f"| {kind} | {len(those)} | {long[len(long) // 2]} | {long[min(len(long) - 1, int(len(long) * 0.9))]} | {long[-1]} | {sum(one > LONG for one in long)} | {sum(map(twice, those))} | {sum(text.rstrip().endswith('?') for text in those)} |")
    lines = [(at, text) for at, kind, text in all_of if kind == "to a line"]
    first = [(words(text) or ["-"])[0] for _, text in lines]
    same = sum(one == other for one, other in zip(first, first[1:]))
    whole = collections.Counter(" ".join(words(text)) for _, text in lines)
    counted = collections.Counter(one if one in SOUNDS else "something else" for one in first)
    out += ["", "To a line, it begins with: " + " · ".join(f"{one} {count}" for one, count in counted.most_common()),
            f"Begins as the answer before it did: {same} of {max(0, len(first) - 1)} · word for word an answer it had given before: {sum(count - 1 for count in whole.values())} of {len(lines)}"]
    for label, those in ((f"Over {LONG} words", [at for at, _, text in all_of if len(words(text)) > LONG]), ("Says a thing twice", [at for at, _, text in all_of if twice(text)])):
        out.append(f"{label}, by the clock: " + (", ".join(map(slow.clock, those)) or "none"))
    if len(lines) < 20:
        out.append("Under twenty answers to a line: only shown.")
    return "\n".join(out)


def test():
    say = lambda ask, text, to="l": (int(ask.split("-")[1]) * 1000, "voice/line", {"by": "lamp", "ask": ask, "text": text, "answers": to, "source": "reply"})
    told = [(1, "mind/decision", {"id": "d-2", "cause_id": "found-1"}), say("d-1-s1", "Ooh, I'm not watching any more."), say("d-1-s2", "No, I'm not watching any more!"), say("d-2-s1", "It's nine degrees.", None),
            say("d-3-s1", "Ooh, is it?"), say("d-4-s1", "Ooh, is it?"), say("d-5-s1", "word " * 41), (9, "call/verdict", {"line": "t", "called": {"open": True, "why": "typed"}}), say("d-6-s1", "Typed.", "t"), say("d-7-s1", "Pretty evening.", None)]
    assert [(kind, len(words(text))) for _, kind, text in found(told)] == [("to a line", 12), ("what it looked up", 3), ("to a line", 3), ("to a line", 3), ("to a line", 41), ("of its own accord", 2)]
    assert twice("Is this better? I'm at slow. Is this better?") and not twice("Ha! Ha! I like that. You do too?")
    print_of = tell(told)
    assert "| to a line | 4 | 12 | 41 | 41 | 1 | 1 | 2 |" in print_of and "Begins as the answer before it did: 2 of 3 · word for word an answer it had given before: 1 of 4" in print_of, print_of
    print("ok")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--from", dest="since", default="00:00")
    ask.add_argument("--to", default="24:00")
    ask.add_argument("--test", action="store_true")
    ask.add_argument("runs", nargs="*")
    given = ask.parse_args()
    if given.test:
        return test()
    told = []
    for run in given.runs:
        told += slow.rows(run)
    print(tell([row for row in told if given.since <= slow.clock(row[0])[:5] < given.to]))


if __name__ == "__main__":
    main()
