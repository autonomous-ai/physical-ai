#!/usr/bin/env python3
"""The lamp came back to one subject all day, in other words each time: six times that it's dusty, five times the lines on a screen, four times that somebody looks tired (the PM read its 119 lines of 29 December, #13122, 17:27).
Did the thinking know, as it wished for it, that it had told of this already, and did the voice's own judge?

    python3 -B same_subject.py --bus BUS... --record RECORD [--subject NAME=WORDS]... [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM]
    python3 -B same_subject.py --test

BUS: files or folders with `voice/line` and `mind/decision`. RECORD: the folder with `day.*.jsonl`. No model is asked, and no word is printed: clocks, names of subjects and counts. A subject is what its words match (`SUBJECTS`): three that a
person found by reading, so this counts those three and finds no fourth.
For each of its own remarks on a subject it had told of before that day:
- **on its page**: whether its own earlier words on it stood in what the thinking was given as it wished (the instructions left out) · *only the subject*: the words match somewhere there, but not what it had said · *nothing* · *no page*: not in the record
- **asked for by**: who asked for the remark, by `act/request`: the thinking, or a skill of its own. *Added 29 Dec, 18:00:* for six of the first run's eight the record had no page, so the thinking may never have wished for them
- **its judge**: whether `mind/decision` had it as about an earlier one (`about`), and whether that was taken up

**Set before the run,** from ten such repeats on. Its earlier words on the page in fewer than half of them: a fact is missing, and it's the one `docs/curiosity.md` was drawn for; that's what is built after Wednesday, by its own counts. On the
page in half or more: it knew and said it all the same, so telling it once more mends nothing, and what is looked at is the choice. The judge knew in fewer than half: it forgets as well, and that's looked at first, as it's the last door."""
import argparse
import collections
import datetime
import json
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "with-me"), str(HERE.parent / "restless")]
import real_talk  # noqa: E402
from with_me import ZONE, rows, told  # noqa: E402

SUBJECTS = {"dust": r"\bdust\w*|\bparticles?\b", "lines on a screen": r"\blines?\b(?=.*\b(screen|monitor|code|terminal)\b)|\b(screen|monitor|code|terminal)\b(?=.*\blines?\b)", "somebody looks tired": r"\btired\b|\bsleepy\b|\bexhausted\b|\byawn\w*|\bare you ok(?:ay)?\b"}
PAGE = WORDS, SUBJECT, NOTHING, NO_PAGE = ("its own earlier words", "only the subject", "nothing of it", "no page in the record")
JUDGE = KNEW_TAKEN, KNEW_OPEN, KNEW, NOT = ("about an earlier one, taken up", "about an earlier one, left open", "about an earlier one", "about none")
plain = lambda text: re.sub(r"[^a-z0-9]+", " ", text.lower()).strip()


def wishers(told_):
    """{the wish's id: who asked for it}, by `act/request`."""
    return {body.get("id"): str(body.get("from") or "not said") for _, topic, body in told_ if topic == "act/request"}


def remarks(told_):
    """[(ms, words, wish id, judge)] of what it said by itself: a decision of a moment that was said, and the lines that carry it."""
    lines, decisions = collections.defaultdict(list), []
    for at, topic, body in told_:
        if topic == "voice/line" and body.get("ask") and (body.get("text") or "").strip() and not body.get("answers"):
            lines[body["ask"]].append((at, body["text"]))
        elif topic == "mind/decision" and body.get("cause") == "moment" and body.get("said") is True:
            decisions.append(body)
    out = {}
    for body in decisions:
        # A decision is told again once it is over: the last word counts, and each remark once.
        its = sorted({line for ask in body.get("says") or [] for line in lines.get(ask, [])})
        if its:
            judge = NOT if not body.get("about") else {True: KNEW_TAKEN, False: KNEW_OPEN}.get(body.get("taken_up"), KNEW)
            out[body.get("cause_id")] = (its[0][0], " ".join(text for _, text in its), body.get("cause_id"), judge)
    return sorted(out.values())


def pages(folder, wanted):
    """{step id: all it was given, the instructions left out}"""
    parts, out = {}, {}
    for row in rows(folder):
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("what") == "asked" and row.get("by") == "stream" and row.get("id") in wanted:
            messages = (row.get("words") or {}).get("messages") or []
            out[row["id"]] = "\n".join(told(one.get("content"), parts) or "" for one in messages if one.get("role") != "system")
    return out


def step(wish):
    """A wish's step: `s-7-1` is the first ask of `s-7`, and `s-7-1-again-2` the same, asked for once more as it had waited for room (`stream.rs`, `AGAIN`; Mirror PM, 29 Dec: without that six of eight had no page)."""
    return re.sub(r"-\d+(-again-\d+)?$", "", wish or "")


def count(said, given, subjects, by=None):
    """[(subject, ms, minutes since it last told of it, page, judge, who asked for it)] of each repeat, and how often each subject came."""
    out, often = [], collections.Counter()
    for name, words in subjects.items():
        match, before = re.compile(words, re.I | re.S), []
        for at, text, wish, judge in said:
            if not match.search(text):
                continue
            often[name] += 1
            if before:
                page = given.get(step(wish), given.get(wish))
                flat = plain(page or "")
                known = NO_PAGE if page is None else WORDS if any(plain(old)[:40] in flat for _, old in before) else SUBJECT if match.search(page) else NOTHING
                out.append((name, at, (at - before[-1][0]) / 60_000, known, judge, (by or {}).get(wish, "no ask on the bus") + (", asked again" if "-again-" in (wish or "") else "")))
            before.append((at, text))
    return sorted(out, key=lambda one: one[1]), often


def tell(repeats, often, everything):
    print(f"it said {everything} things by itself: " + " · ".join(f"{name} {n}" for name, n in often.items()))
    print("\n| when | subject | minutes since | on its page | its judge | asked for by |\n|---|---|---:|---|---|---|")
    for name, at, since, known, judge, who in repeats:
        print(f"| {datetime.datetime.fromtimestamp(at / 1000, ZONE):%H:%M:%S} | {name} | {since:.0f} | {known} | {judge} | {who} |")
    pages_, judged = collections.Counter(one[3] for one in repeats), collections.Counter(one[4] for one in repeats)
    print("\non its page: " + " · ".join(f"{name} {pages_[name]}" for name in PAGE) + "\nits judge: " + " · ".join(f"{name} {judged[name]}" for name in JUDGE))
    print("asked for by: " + " · ".join(f"{who} {n}" for who, n in collections.Counter(one[5] for one in repeats).most_common()))
    known = len(repeats) - pages_[NO_PAGE]
    if known < 10:
        return print("\nfewer than ten repeats with a page: too few to say, read one by one")
    print("\n" + ("a fact is missing: it wasn't told what it had said" if pages_[WORDS] * 2 < known else "it knew: the choice is looked at, not the page"))
    return print("its judge " + ("forgets as well: looked at first" if judged[NOT] * 2 > len(repeats) else "knew"))


def test():
    minute = 60_000
    line = lambda at, ask, text, **more: (at, "voice/line", {"by": "lamp", "ask": ask, "text": text, **more})
    decision = lambda at, wish, ask, **more: (at, "mind/decision", {"cause": "moment", "cause_id": wish, "said": True, "says": [ask], **more})
    told_ = [line(0, "d-1-s1", "It's a bit dusty in here."), decision(1, "s-1-1", "d-1-s1"), line(5 * minute, "d-2-s1", "So much dust today!"), decision(5 * minute + 1, "s-2-1", "d-2-s1", about="d-1-s1", taken_up=False),
             decision(5 * minute + 9, "s-2-1", "d-2-s1", about="d-1-s1", taken_up=False), line(20 * minute, "d-3-s1", "The dust is back."), decision(20 * minute + 1, "s-3-1", "d-3-s1"), line(21 * minute, "d-4-s1", "Dust, you said?", answers="l-1"),
             line(30 * minute, "d-5-s1", "You look tired."), decision(30 * minute + 1, "s-5-1", "d-5-s1"), line(40 * minute, "d-6-s1", "Dusty again."), decision(40 * minute + 1, "s-6-1", "d-6-s1")]
    assert [step(wish) for wish in ("s-7-1", "s-7-1-again-2", "boot-1798-56-0-again-11")] == ["s-7", "s-7", "boot-1798-56"]
    said = remarks(told_)
    assert [one[2] for one in said] == ["s-1-1", "s-2-1", "s-3-1", "s-5-1", "s-6-1"], said
    with tempfile.TemporaryDirectory() as folder:
        with open(pathlib.Path(folder) / "day.1.jsonl", "w") as file:
            for name, text in (("s-2", 'You said: "It\'s a bit dusty in here."'), ("s-3", "The air has more dust than an hour ago."), ("s-6", "Somebody types.")):
                file.write(json.dumps({"by": "stream", "what": "asked", "id": name, "at_ms": 1, "facts": {"round": 1}, "words": {"messages": [{"role": "system", "content": "Speak of dust once."}, {"role": "user", "content": text}]}}) + "\n")
        given = pages(folder, {step(one[2]) for one in said})
    by = wishers([(0, "act/request", {"id": "s-2-1", "from": "thought"}), (0, "act/request", {"id": "s-3-1", "from": "skill"})])
    repeats, often = count(said, given, SUBJECTS, by)
    assert [one[5] for one in repeats] == ["thought", "skill", "no ask on the bus"], repeats
    assert [(one[0], round(one[2]), one[3], one[4]) for one in repeats] == [("dust", 5, WORDS, KNEW_OPEN), ("dust", 15, SUBJECT, NOT), ("dust", 20, NOTHING, NOT)], repeats
    assert often == {"dust": 4, "somebody looks tired": 1}, often
    tell(repeats, often, len(said))
    tell([("dust", 0, 1, WORDS, KNEW, "thought")] * 4 + [("dust", 0, 1, NOTHING, NOT, "thought")] * 8, often, 12)
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--bus", nargs="*", default=[])
    given.add_argument("--record")
    given.add_argument("--subject", action="append", default=[])
    given.add_argument("--from", dest="begin", default="08:02")
    given.add_argument("--to", default="17:00")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000)
    begin, end = ms(given.begin), ms(given.to)
    real_talk.WANTED = ("voice/line", "mind/decision", "act/request")
    heard = [row for name in given.bus for row in real_talk.rows(name) if begin <= row[0] < end]
    said = remarks(heard)
    subjects = {**SUBJECTS, **dict(one.split("=", 1) for one in given.subject)}
    return tell(*count(said, pages(given.record, {step(one[2]) for one in said} | {one[2] for one in said}), subjects, wishers(heard)), len(said))


if __name__ == "__main__":
    main()
