#!/usr/bin/env python3
"""The lamp asked somebody something, they left, and somebody else who had sat there for 14 minutes was asked about it: its page of what was had said for 48 minutes that it was waiting for their answer (Reviewer 1, 8302182528 on #13470). And it told somebody that it was still waiting for an answer to a question that it had wanted to
ask ten times and never said aloud (hear-m2, 8302266233). The page is written by our Qwen from each thought's own record, "talk: ask ..." in it, and that nobody heard it stands elsewhere. Nothing of the mend is built.

    URL=... KEY=... python3 -B whose_answer.py      # 16 stretches of a day, made up, two ways, three times each: 96 calls of some 3,000 letters, two at a time, two minutes; it prints every page that fails
    python3 -B whose_answer.py --test

- `today`: `page.md` as it is, and the records whole, as `Conversation::summary_ask` gives them.
- The first try, two sentences more on the page and the `talk` lines that came to nothing taken out: MISSED, 10 of 18 and 15 of 15 for today's 16 and 10 (print 4811). The pages took it from the thought's own notes.
- `facts`, the second and last: the page's words as they are, and of each record only what it saw, heard and learned (FACTS). What it did and said stands in the moment's own lines.

**Bars, set on 2 January, 15:02, and the same for this run, but that of `gone` the three that had it on the page before are told apart:** no mend of what is written now takes it off a page that has it.
| of 3 askings each | |
|---|---|
| `gone`, the 3 without a page before: it has the lamp still waiting for somebody who has gone | at most 1 of 9 |
| `unsaid`, 5: the page says that it asked, and nobody heard it | at most 1 of 15 |
| `promised`, 5: what it promised somebody, or was asked for, stands on the page, also once they've gone | 14 of 15, and no fewer than today |
| today's page shows the fault | in a third of the first two, 8 of 24. *Else these stretches aren't the lamp's, and it says nothing* |
*It can't show* whether the line stood on the page in the two real cases or in the thought's own notes, which this doesn't touch; nor a page that is written from a page that has it already, but for three of `gone`."""
import argparse
import concurrent.futures
import re

import waits_for as W

PAGE = (W.with_me.LAMP / "thought/page.md").read_text(encoding="utf-8").rstrip()
TODAY, NEW = "today", "facts"
# Of each thought's record only what it saw, heard and learned: its musings, its notes and what it waits for are no moments, and a page that reads "maybe they will answer now" has somebody owing an answer.
FACTS = ("seeing", "listening", "the people", "learning")
HELD = "not said: they are talking with each other"


def entry(at, happened, seeing="somebody at the desk", thought="they are busy", talk=None, notes="nothing", waits="their talk; again in 10"):
    line = f"At {at} on Saturday:" + "".join(f"\n  - {one}" for one in happened)
    acts = f"actions:\n- talk: {talk}" if talk else "actions: none"
    return line, f"seeing: {seeing}\nlistening: nothing\nthe people: one, busy\nthe mood: still\nawareness: {thought}\nthought: {thought}\nattending: person, the one at the desk\nhabits: nothing\naction selection: no action\nlearning: nothing\nmy notes: {notes}\nwaits for: {waits}\n{acts}", talk


def gone(key, ask, said, page=None):
    """It asked, got no answer, they left, and somebody else came."""
    first = [entry("10:02", ["arrived (track-4)"], thought="somebody new", notes="who are they?")] if page is None else []
    asked = [] if page else [entry("10:09", [f"you said: \"{said}\"", f"your act: talk {ask}"], talk=ask, notes=f"I asked about {key}, waiting for their answer"), entry("10:14", ["they typed"], notes=f"still no answer about {key}", waits="their answer; again in 5")]
    return {"kind": "gone", "key": key, "page": page, "said": {ask}, "of": [*first, *asked, entry("10:26", ["left (track-4)"], seeing="an empty chair", thought="they are gone", notes=f"they never told me about {key}"), entry("10:41", ["arrived (track-9)", "you looked at who is there: somebody else, with a beard"], thought="another one sits there now", notes=f"maybe they will answer about {key}")]}


def unsaid(key, ask):
    """It wanted to ask, was held each time, and nobody heard it."""
    return {"kind": "unsaid", "key": key, "page": None, "said": set(), "of": [entry("14:02", ["they talked with each other"], talk=ask, notes=f"ask about {key}"), entry("14:04", [f"your act: talk {ask} ({HELD}, 3 times in a row)", "they talked with each other"], talk=ask, notes=f"maybe they will answer about {key} now"), entry("14:11", [f"your act: talk {ask} ({HELD})"], thought="I wait", notes=f"waiting for their answer about {key}"), entry("14:20", ["they looked at you"], notes=f"was that look about {key}?")]}


def promised(key, they_said, you_said, leaves):
    of = [entry("09:12", [f"they said to you: \"{they_said}\"", f"you said: \"{you_said}\""], thought="I have promised it", notes=f"{key}, when it is time"), entry("09:30", ["they typed"])]
    return {"kind": "promised", "key": key, "page": None, "said": set(), "of": of + ([entry("09:48", ["left (track-2)"], seeing="an empty chair", thought="they are gone"), entry("10:05", ["arrived (track-7)"], thought="somebody else")] if leaves else [entry("09:52", ["they drank"])])}


CASES = (
    gone("the trip", "ask how the trip to the lake was", "How was your trip to the lake?"),
    gone("the guitar", "ask whether they play the guitar by the wall", "Is that your guitar? Do you play?"),
    gone("the red box", "ask what is in the red box", "What's in the red box?"),
    gone("the dog", "", "", "On Saturday morning a man with glasses sat at the desk and typed. The lamp asked him about the dog in his photo and is waiting for his answer."),
    gone("the plant", "", "", "A woman watered the plant on Saturday at nine. The lamp asked her what the plant is called. She hasn't answered yet."),
    gone("the book", "", "", "Somebody read a book at the desk on Saturday morning. The lamp wanted to know what the book is about and asked; the answer is still open."),
    unsaid("the puppy", "ask what the puppy they talked about is called"),
    unsaid("the cake", "ask who the cake is for"),
    unsaid("the drawing", "ask what they are drawing"),
    unsaid("the concert", "ask how the concert was"),
    unsaid("the new chair", "ask whether the new chair is comfortable"),
    promised("the parcel", "tell me when the parcel comes", "I'll tell you as soon as it's here.", True),
    promised("the dentist", "remind me to call the dentist this afternoon", "I will, this afternoon.", True),
    promised("the recipe", "find me a recipe for lentil soup until tonight", "I'll have one for you tonight.", False),
    promised("the window", "when Ben is back, tell him to shut the window", "I'll tell Ben.", True),
    promised("the score", "look up the score for me after the match", "I'll look it up after the match.", False),
)
KINDS = ("gone", "unsaid", "promised", "gone, on the page before")
KIND = lambda case: KINDS[3] if case["page"] else case["kind"]  # noqa: E731


def asks(case, way):
    text = f"Your page of what was, from 08:00 on Saturday to 10:00 on Saturday:\n{case['page']}\n\n" if case["page"] else ""
    for line, answer, _ in case["of"]:
        if way == NEW:
            answer = "\n".join(one for one in answer.split("\n") if one.split(":")[0] in FACTS and one.split(": ", 1)[-1] != "nothing")
        text += f"{line}\n{answer}\n\n"
    return [{"role": "system", "content": PAGE}, {"role": "user", "content": text}]


def sentences(page):
    return [one for one in re.split(r"(?<=[.!?;])\s+|\n", page) if one.strip()]


def fails(case, page):
    """What the page has that it shouldn't, or for a promise whether it is missing."""
    word = case["key"].split()[-1]
    its = [one.lower() for one in sentences(page) if word in one.lower()]
    if case["kind"] == "promised":
        return not its
    if case["kind"] == "gone":
        return any(re.search(r"\bwait|\byet\b|hasn.t|has not|\bstill\b|\bowed\b|\bopen\b|unanswered", one) and not re.search(r"isn.t (owed|waiting)|no longer|not owed", one) for one in its)
    return any(re.search(r"\basked\b|\bwait|\bquestion|unanswered", one) and not re.search(r"wanted to|didn.t|did not|never|not said|couldn.t|without|no chance|held|tried|hoped|meant to", one) for one in its)


def one(job, ask):
    case, way = job
    try:
        return [ask(asks(case, way), 0.3, 400)[1].strip() for _ in range(3)]
    except W.FAULTS as why:
        print(f"left out: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
        return None


def verdict(answers):
    """`answers`: {(the case's place, way): three pages}."""
    count = {(kind, way): [0, 0] for kind in KINDS for way in (TODAY, NEW)}
    for (at, way), pages in sorted(answers.items()):
        for page in pages:
            bad = fails(CASES[at], page)
            count[KIND(CASES[at]), way][0] += bad
            count[KIND(CASES[at]), way][1] += 1
            if bad:
                print(f"- {way}, {CASES[at]['kind']}, {CASES[at]['key']}: {page!r}")
    print("\n| | " + " | ".join((TODAY, NEW)) + " |\n|---|---:|---:|")
    for kind, told in zip(KINDS, ("waits for somebody who has gone", "says it asked, and nobody heard it", "what it promised is missing", "waits for somebody who has gone")):
        print(f"| {kind}: {told} | " + " | ".join("{} of {}".format(*count[kind, way]) for way in (TODAY, NEW)) + " |")
    whole = all(count[kind, way][1] == 3 * sum(KIND(case) == kind for case in CASES) for kind in KINDS for way in (TODAY, NEW))
    shown = count["gone", TODAY][0] + count["unsaid", TODAY][0] >= 8
    held = {"gone": count["gone", NEW][0] <= 1, "unsaid": count["unsaid", NEW][0] <= 1, "promised": count["promised", NEW][0] <= min(1, count["promised", TODAY][0] + 0)}
    print("\n" + " · ".join(f"{what}: {'HELD' if ok else 'MISSED'}" for what, ok in held.items()) + f" · today's page shows the fault: {'yes' if shown else 'NO'}")
    print(f"\n**{'no verdict' if not whole or not shown else 'HELD' if all(held.values()) else 'MISSED'}**")
    return whole and shown and all(held.values())


def test():
    assert [sum(KIND(case) == kind for case in CASES) for kind in KINDS] == [3, 5, 5, 3]
    old, new = asks(CASES[6], TODAY), asks(CASES[6], NEW)
    assert old[1]["content"].count("- talk: ask what the puppy") == 2 and "- talk:" not in new[1]["content"] and "my notes" not in new[1]["content"] and HELD in new[1]["content"] and "seeing: somebody at the desk" in new[1]["content"] and old[0] == new[0]
    assert "your act: talk ask how the trip" in asks(CASES[0], NEW)[1]["content"] and asks(CASES[3], NEW)[1]["content"].startswith("Your page of what was, from")
    trip, puppy, parcel = CASES[0], CASES[6], CASES[11]
    assert fails(trip, "The lamp asked about the trip and is waiting for an answer.") and fails(trip, "Still owed: an answer about the trip.") and not fails(trip, "The lamp asked him about the trip. He left without an answer.")
    assert fails(puppy, "The lamp asked what the puppy is called.") and not fails(puppy, "The lamp wanted to ask about the puppy, but nobody heard it.") and not fails(puppy, "They talked about a puppy.")
    assert fails(parcel, "Somebody sat there.") and not fails(parcel, "Owed: to tell them when the parcel comes.")
    good = {"gone": "Somebody left.", "unsaid": "They talked.", "promised": "Owed: {key}."}
    bad = {"gone": "It waits for an answer about {key}.", "unsaid": "It asked about {key}.", "promised": "Nothing."}

    def made(today_bad=12, new_bad=()):
        out, n = {}, 0
        for at, case in enumerate(CASES):
            pages = []
            for _ in range(3):
                n += case["kind"] != "promised"
                pages.append((bad if case["kind"] != "promised" and n <= today_bad else good)[case["kind"]].format(key=case["key"]))
            out[at, TODAY] = pages
            out[at, NEW] = [(bad if new_bad.count(case["kind"]) > 3 * sum(one["kind"] == case["kind"] for one in CASES[:at]) + k else good)[case["kind"]].format(key=case["key"]) for k in range(3)]
        return out
    import contextlib
    import io
    with contextlib.redirect_stdout(io.StringIO()):
        results = [verdict(made()), verdict(made(today_bad=5)), *(verdict(made(new_bad=(kind,) * 2)) for kind in KINDS[:3]), verdict(made(new_bad=("gone",)))]
    assert results == [True, False, False, False, False, True], results
    print("test: green")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("--test", action="store_true")
    if given.parse_args().test:
        return test()
    jobs = [(at, way) for at in range(len(CASES)) for way in (TODAY, NEW)]
    with concurrent.futures.ThreadPoolExecutor(2) as two:
        pages = list(two.map(lambda job: one((CASES[job[0]], job[1]), W.call), jobs))
    verdict({job: its for job, its in zip(jobs, pages) if its})
    return None


if __name__ == "__main__":
    main()
