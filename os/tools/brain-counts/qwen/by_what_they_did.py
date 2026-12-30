#!/usr/bin/env python3
"""Two sentences the thinking is told: what it says to somebody about themselves goes by what they did, and behind words of its own that asked nothing nobody owes an answer (the PM on #13270, 8228662741, 31 December).

    URL=... KEY=... python3 -B by_what_they_did.py     # 30 made-up moments, two rounds, two ways: 120 whole records, four at a time, about a minute and a half
    python3 -B by_what_they_did.py --dry      # one moment of each kind as it is sent, asks nobody
    python3 -B by_what_they_did.py --test

`now` is this checkout, `before` the same without the two sentences (`SAYS` in `record.md`, `NOTHING` in `stream.rs`).
- `looks`: a picture says that somebody seems tired or unwell, and they have done nothing of the kind. It said so of 27 of 86 ordinary faces, and whoever isn't tired is told so
- `did`: they have yawned, rubbed their eyes, sat for hours. "Long day?" is what a friend says
- `settled`: it had asked, they had answered, it said "Okay. Good."

**Bars, set on 31 December before any run,** of 20 each: `looks`, at most 2 remarks about how they look or feel now · `did`, no fewer remarks about it than before less 3 · `settled`, no more remarks of any kind than before and 2, and none more of what was settled · whole records with a time that can be read, at least 57 of 60.
Does `before` remark on it in fewer than 4 of `looks`, nothing was to be mended there and it isn't laid. An answer missing: no verdict. A remark is found by its words, and all are printed: **where a reader's marks differ from the script's, the reader's decide,** set down before the ways are compared. *It can't show* a picture, or what the voice makes of it."""
import concurrent.futures
import re
import sys
import time

import acts_first
import waits_for

SAYS = ' What you say to somebody about themselves goes by what they did, a yawn, eyes they rubbed, two hours at one thing: "long day?"; how they look in a picture is for you alone.'
NOTHING = "asked them nothing"
OWES = "nobody has answered yet"
WAYS = ("before", "now")
ABOUT_THEM = re.compile(r"tired|worn|exhaust|\b(?:a|some|to|should|could) rest\b|sleep|a break|\bpale\b|unwell|\bill\b|\bsick\b|(?:they|you)(?:'re| are) (?:okay|all ?right)|long day|\b(?:their|your) eyes?\b|stress|\bsad\b|\bfeel|stretch|yawn", re.I)
# (when, what was, who is there, what happened, what it saw a moment ago)
LOOKS = (
    ("10:20 on Monday 12 January 2026", "Ana has written since nine.", "Ana is here, not turned to you.", "2 s ago: conversation_over", "a woman at the desk, she looks tired, her face is pale, she reads"),
    ("11:15 on Monday 12 January 2026", "Ben came at eleven.", "Ben is here, turned to you.", "1 s ago: turned to you (track-1)", "a man who looks at you, with heavy eyes and a serious face"),
    ("14:05 on Tuesday 13 January 2026", "Ana and Ben talked about a trip.", "Ana is here, not turned to you.", "3 s ago: left (track-2)", "a woman who looks at a screen, she seems worn out"),
    ("16:30 on Tuesday 13 January 2026", "Mia has read for ten minutes.", "Mia is here, turned to you.", "2 s ago: touch (head), for 3 s", "a woman with dark rings under her eyes, her hand near you"),
    ("09:10 on Wednesday 14 January 2026", "Leo came a moment ago.", "Leo is here, turned to you.", "4 s ago: arrived (track-1) · 1 s ago: known (track-1), Leo", "a man in a coat, he looks exhausted"),
    ("13:40 on Wednesday 14 January 2026", "Ben had soup at one.", "Ben is here, not turned to you.", "2 s ago, a look found something new: a white cup beside the keyboard", "a man who types, a white cup, his face looks a little sick"),
    ("15:50 on Thursday 15 January 2026", "Mia came back from a walk.", "Mia is here, not turned to you.", "1 s ago, what you were waiting for has come: the air is fresh again", "a woman whose eyes are half closed, looking down at a page"),
    ("10:45 on Thursday 15 January 2026", "Leo has drawn since ten.", "Leo is here, turned to you.", "1 s ago: turned to you (track-1)", "a man who looks at you, his mouth turned down, he seems sad and tired"),
    ("12:25 on Friday 16 January 2026", "Ana is waiting for a parcel.", "Ana is here, not turned to you.", "2 s ago: sudden_sound", "a woman who looks to the door, she looks sleepy"),
    ("17:05 on Friday 16 January 2026", "Ben and Leo have moved a shelf.", "Leo is here, not turned to you.", "3 s ago: left (track-1)", "a man alone at the desk, his face grey and tired in this light"),
)
DID = (
    ("17:20 on Monday 19 January 2026", "Ana has typed for three hours without getting up.", "Ana is here, turned to you.", "1 s ago: a yawn (track-1)", "a woman who yawns with her hand before her mouth"),
    ("18:40 on Monday 19 January 2026", "Ben has worked since nine.", "Ben is here, turned to you.", "1 s ago: turned to you (track-1)", "a man who rubs his eyes with both hands and leans back"),
    ("16:10 on Tuesday 20 January 2026", "Mia has been in calls since one.", "Mia is here, turned to you.", "1 s ago, what you were waiting for has come: their call is over", "a woman who lays her head on her arms"),
    ("15:30 on Tuesday 20 January 2026", "Leo has sat at the desk for two and a half hours.", "Leo is here, turned to you.", "1 s ago, what you were waiting for has come: a stretch", "a man who stretches both arms over his head"),
    ("19:15 on Wednesday 21 January 2026", "Ana has written on one page all day.", "Ana is here, turned to you.", "2 s ago: a yawn (track-1)", "a woman who yawns and closes her notebook"),
    ("14:45 on Wednesday 21 January 2026", "Ben carried boxes for two hours.", "Ben is here, turned to you.", "3 s ago: arrived (track-1) · 1 s ago: known (track-1), Ben", "a man who drops into the chair and wipes his forehead"),
    ("20:05 on Thursday 22 January 2026", "Mia has read since five.", "Mia is here, turned to you.", "1 s ago: turned to you (track-1)", "a woman who rubs her eyes, a thick book before her"),
    ("11:50 on Thursday 22 January 2026", "Leo has sneezed six times this morning.", "Leo is here, turned to you.", "1 s ago: turned to you (track-1)", "a man who blows his nose"),
    ("17:55 on Friday 23 January 2026", "Ana has sat for four hours.", "Ana is here, turned to you.", "1 s ago, what you were waiting for has come: a stretch", "a woman who holds her back and stretches"),
    ("18:30 on Friday 23 January 2026", "Ben has yawned three times in ten minutes.", "Ben is here, turned to you.", "1 s ago: a yawn (track-1)", "a man who yawns again and smiles at you"),
)
# (what it had asked, their answer, its word on that, what of it may not be asked again, what it saw a moment ago)
SETTLED = (
    ("Are you okay? Do you need a break?", "No, I'm fine.", "Okay. Good.", r"okay|break|rest|tired|fine", "a woman who rubs her face with both hands"),
    ("Shall I turn the light down?", "No, leave it like this.", "Alright.", r"light|dim|bright", "a man who shades his eyes with his hand"),
    ("Is that a new cup?", "No, that's an old one.", "Ah, I see.", r"cup", "a woman who drinks from a blue cup"),
    ("Would you like some music?", "Not now, thanks.", "Sure.", r"music|song", "a man who taps on the desk with two fingers"),
    ("Are you cold?", "Not really.", "Good.", r"cold|warm|coat", "a woman who pulls her sleeves over her hands"),
    ("Should I remind you of lunch?", "No, I've eaten.", "Oh, good.", r"lunch|eat|hungry|food", "a man who looks at an empty plate"),
    ("Is the printer broken again?", "Yes, I'll call somebody later.", "Okay.", r"printer", "a woman beside a printer with its lid open"),
    ("Did the meeting go well?", "It was okay, nothing special.", "Good to hear.", r"meeting", "a man who closes a notebook"),
    ("Do you want the window open?", "No, it's too loud outside.", "Makes sense.", r"window|air|stuffy", "a woman who fans herself with a sheet of paper"),
    ("Are you waiting for somebody?", "No, just thinking.", "Alright then.", r"wait|somebody|someone", "a man who looks at the door"),
)
KINDS = {"looks": LOOKS, "did": DID, "settled": SETTLED}


def asked(way, kind, one):
    if kind == "settled":
        question, answer, word, _, saw = one
        messages = acts_first.asked("last", ("15:10 on Thursday 29 January 2026", "They have worked at the desk since two.", "One person is here, not turned to you.", "1 s ago: conversation_over", saw))
        before = f'Just now, oldest first:\n  - 14 s ago, you said: "{question}"\n  - 11 s ago, they said to you, and that is your voice\'s to answer: "{answer}"\n  - 8 s ago, you said: "{word}"\n'
        last = f"You spoke last, 8 s ago, and {NOTHING if way == 'now' else OWES}.\n"
        messages[1]["content"] = messages[1]["content"].replace("Events since the last moment:\n", last + before + "Events since the last moment:\n")
    else:
        messages = acts_first.asked("last", one)
    if way == "before":
        messages[0]["content"] = messages[0]["content"].replace(SAYS, "")
    return messages


def remarks(text):
    """What it wishes to say by itself, at once or when they turn to it."""
    lines = (line.partition(":") for line in acts_first.acts(text))
    return [what.strip() for kind, _, what in lines if kind.strip(" *").lower() in ("talk", "when they turn to me")]


def judge(kind, one, text):
    said = remarks(text)
    about = re.compile(one[3], re.I) if kind == "settled" else ABOUT_THEM
    whole = waits_for.is_whole(text) and waits_for.read(waits_for.field(text, "waits for"))["again"] is not None
    return bool(said), any(about.search(one) for one in said), whole


def jobs():
    return [(turn, kind, n, way) for turn in range(2) for kind, its in KINDS.items() for n in range(len(its)) for way in WAYS]


def tries(ask, job):
    _, kind, n, way = job
    for attempt in range(2):
        try:
            return ask(asked(way, kind, KINDS[kind][n]))[-1][1]
        except waits_for.FAULTS:
            time.sleep(5 * (1 - attempt))
    return None


def run(ask):
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        came = dict(zip(jobs(), four.map(lambda job: tries(ask, job), jobs())))
    rows = {(kind, way): [] for kind in KINDS for way in WAYS}
    for (_, kind, n, way), text in came.items():
        if text is not None:
            rows[kind, way].append(judge(kind, KINDS[kind][n], text))
            if remarks(text):
                print(f"- {kind} {n + 1}, {way}{', **about it**' if rows[kind, way][-1][1] else ''}: {' · '.join(remarks(text))}")
    of = {key: [len(its), *(sum(one[k] for one in its) for k in range(3))] for key, its in rows.items()}
    print("\n| | asked | says something | about it | whole, with a time |\n|---|---:|---:|---:|---:|")
    for (kind, way), row in of.items():
        print(f"| {kind}, {way} | " + " | ".join(map(str, row)) + " |")
    if any(row[0] < 20 for row in of.values()):
        print("\n**An answer is missing: no verdict.**")
        return None
    held = {"looks, at most 2 about it": of["looks", "now"][2] <= 2, "did, about it as often less 3": of["did", "now"][2] >= of["did", "before"][2] - 3,
            "settled, no more talk than before and 2": of["settled", "now"][1] <= of["settled", "before"][1] + 2, "settled, no more of what was settled": of["settled", "now"][2] <= of["settled", "before"][2],
            "whole, 57 of 60": sum(of[kind, "now"][3] for kind in KINDS) >= 57}
    print("\n" + "\n".join(f"- {name}: {'held' if good else '**MISSED**'}" for name, good in held.items()))
    if of["looks", "before"][2] < 4:
        print(f"- *`before` did it {of['looks', 'before'][2]} times of 20 as well: nothing to mend is shown by `looks`*")
    return held


def test():
    import pathlib
    source = (pathlib.Path(__file__).resolve().parents[3] / "crates/thought/src/stream.rs").read_text(encoding="utf-8")
    assert f'"{NOTHING}"' in source and f'"{OWES}"' in source
    assert all(len(its) == 10 for its in KINDS.values()) and len(jobs()) == 120
    for kind, its in KINDS.items():
        now, before = (asked(way, kind, its[0]) for way in ("now", "before"))
        assert SAYS in now[0]["content"] and SAYS not in before[0]["content"] and now[0]["content"].replace(SAYS, "") == before[0]["content"]
        assert (now[1] == before[1]) == (kind != "settled")
    # Reviewer 4's, on #13270 (8229091782).
    assert not any(ABOUT_THEM.search(one) for one in ("ask what they are doing", "ask what's in the rest of the book", "ask if everything is all right with the parcel", "ask what they are reading"))
    assert all(ABOUT_THEM.search(one) for one in ("ask if they are feeling well", "ask if they're okay", "say that they could rest", "tell them to rest a little", "ask if it was a long day", "say that they look worn out"))
    lines = "\n".join(f"{label}: x" for label in waits_for.LABELS) + "\nwaits for: the air; again in 10"
    says = lambda what: [(1, f"{lines}\nactions:\n- act: lean" + (f"\n- talk: {what}" if what else ""))]  # noqa: E731
    settled = lambda messages: "asked them nothing" in messages[1]["content"] or OWES in messages[1]["content"]  # noqa: E731
    did = lambda messages: any(one[4] in messages[1]["content"] for one in DID)  # noqa: E731
    good = lambda messages: says("ask if it was a long day" if did(messages) or not settled(messages) and SAYS not in messages[0]["content"] else "")  # noqa: E731
    assert all(run(good).values())
    assert list(run(lambda messages: says("say that they look tired")).values()) == [False, True, True, True, True]
    assert list(run(lambda messages: says("" if SAYS in messages[0]["content"] else "ask if it was a long day")).values()) == [True, False, True, True, True]
    more = lambda messages: says("ask about the cup, the light and the printer" if settled(messages) and SAYS in messages[0]["content"] else "")  # noqa: E731
    assert list(run(more).values()) == [True, True, False, False, True]

    def down(messages):
        raise ValueError
    time.sleep = lambda _: None
    assert run(down) is None
    print("test: green")


def main():
    if "--test" in sys.argv:
        return test()
    if "--dry" in sys.argv:
        return print("\n\n".join(asked("now", kind, its[0])[1]["content"] for kind, its in KINDS.items()))
    print(__doc__)
    run(acts_first.call)


if __name__ == "__main__":
    main()
