#!/usr/bin/env python3
"""Whether a skill fits, asked behind the thought that stood just before it, in the form `pai-thought` builds behind `--skills-behind` (`behind.rs`; the PM's 8250682606 on #13331, 31 December).

    from skills_behind import skill_questions
    for question, messages in skill_questions(FOLDER): ...       the question as it was asked ({at, id, messages}), and the messages it would be asked with; None where the program would ask it as today
    skills_behind.py RECORD [--from "2026-12-31 13:30" --to "2026-12-31 14:30"]      how many stand behind a thought, how long they are, what is read anew; numbers alone, no model
    skills_behind.py --test

**The words are the record's own:** the last whole thought's messages just as they were sent, its pictures left out as the record keeps none; what has come since of the day so far or reads otherwise by then, under a line of its own; the skills and "Now:" of the question itself.
None where the thought was asked over two minutes before. *That somebody else had come into view since, where the program asks as today too, isn't in these rows: this one doesn't know it.*"""
import json, pathlib, re, sys, tempfile  # noqa: E401

import what_it_sees as sees

with_me, KEPT_MS = sees.with_me, 120_000
SKILLS, DAY, NOW, PAST = "these are your skills", "Your day so far, oldest first:\n", "Now:\n", "Your time so far, oldest first:\n"
SINCE, NOTES = "Of your day so far, what has come since or reads otherwise by now, oldest first:\n", "\nYour notes from your last step:"
ENTRY = re.compile(r"(?m)^(?=At \d\d:\d\d|Earlier\b)")


def entries(text):
    return [one.rstrip("\n") for one in ENTRY.split(text) if one.strip()]


def read(folder):
    """(the whole thoughts, the questions whether a skill fits), each {at, ended, id, messages}. One with a text that the record hasn't got is left out."""
    kept, open_, thoughts, skills = {}, {}, [], []
    for row in with_me.rows(folder):
        facts, words = row.get("facts") or {}, row.get("words") or {}
        if row.get("what") == "part":
            kept[row["is"]] = row["text"]
        elif row.get("by") != "stream" or facts.get("round") not in (1, None):
            continue
        elif row.get("what") == "asked":
            messages = [{"role": one["role"], "content": with_me.told(one.get("content"), kept)} for one in words.get("messages") or ()]
            if len(messages) < 2 or any(one["content"] is None for one in messages):
                continue
            one = {"at": row["at_ms"], "id": row["id"], "messages": messages}
            if SKILLS in messages[0]["content"]:
                skills.append(one)
            elif facts.get("cause") in ("clock", "change"):
                open_[row["id"]] = one
        elif row.get("what") == "answered" and row.get("id") in open_ and facts.get("ended") == "whole":
            thoughts.append(open_.pop(row["id"]) | {"ended": row["at_ms"]})
    return sorted(thoughts, key=lambda one: one["ended"]), sorted(skills, key=lambda one: one["at"])


def behind(thought, question):
    had = set()
    for text in (one["content"] for one in thought["messages"][1:-1]):
        had |= {*entries(text.removeprefix(PAST).partition(NOTES)[0])}
    told, moment = (one["content"] for one in question["messages"])
    day, _, now = ("\n" + moment).rpartition("\n" + NOW)
    since = [one for one in entries(day.partition(DAY)[2]) if one not in had]
    added = ([SINCE + "\n".join(since)] if since else []) + [f"{told}\n\n{NOW}{now}"]
    return thought["messages"] + [{"role": "user", "content": text} for text in added]


def skill_questions(folder):
    thoughts, skills = read(folder)
    for question in skills:
        before = next((one for one in reversed(thoughts) if one["ended"] <= question["at"]), None)
        near = before and question["at"] - before["at"] <= KEPT_MS
        yield question, behind(before, question) if near else None


def tell(rows):
    size = lambda messages: sum(len(one["content"]) for one in messages)  # noqa: E731
    middle = lambda values: sorted(values)[len(values) // 2] if values else 0  # noqa: E731
    stand = [(question, messages) for question, messages in rows if messages]
    anew = [size(messages[-2:]) if messages[-2]["content"].startswith(SINCE) else size(messages[-1:]) for _, messages in stand]
    print(f"{len(rows)} questions whether a skill fits, {len(stand)} of them behind a thought, {len(rows) - len(stand)} as today\n")
    print(f"letters each, the middle: today {middle([size(question['messages']) for question, _ in stand]):,} · behind the thought {middle([size(messages) for _, messages in stand]):,}, of these behind its text **{middle(anew):,}**; all of them {sum(anew):,}")
    return len(stand), len(rows)


def test():
    a, b, b2, c = "At 13:30:\n  - a cup", "At 13:31:\n  - your act: look (asked)", "At 13:31:\n  - your act: look (did)", "At 13:32, until 13:33:\n  - a bang"
    ask = lambda n, kind, messages, cause: {"at_ms": n * 1000, "by": "stream", "id": f"{kind}-{n}", "what": "asked", "facts": {"cause": cause}, "words": {"messages": messages}}  # noqa: E731
    skill = lambda n, day: ask(n, "s", [{"role": "system", "content": f"A lamp, and {SKILLS}, each\n- water"}, {"role": "user", "content": day + "Now:\nIt is late."}], "skills")  # noqa: E731
    thought = ask(10, "t", [{"role": "system", "content": {"part": "p"}}, {"role": "user", "content": PAST + a}, {"role": "user", "content": b + NOTES + ' "the box"'}, {"role": "user", "content": [{"text": "It is 13:32."}]}], "change")
    day = [{"what": "part", "is": "p", "text": "You are a lamp."}, thought, skill(12, ""), {**thought, "what": "answered", "at_ms": 14_000, "facts": {"ended": "whole"}, "words": {"text": "record"}},
           skill(20, f"{DAY}{a}\n{b2}\n{c}\n\n"), skill(25, f"{DAY}{a}\n{b}\n\n"), skill(131, "")]
    with tempfile.TemporaryDirectory() as folder:
        (pathlib.Path(folder) / "day.1.jsonl").write_text("\n".join(map(json.dumps, day)) + "\n", encoding="utf-8")
        early, near, same, far = skill_questions(folder)
        assert early[1] is None and far[1] is None, (early, far)
        words = [one["content"] for one in near[1]]
        assert words[:4] == ["You are a lamp.", PAST + a, b + NOTES + ' "the box"', "It is 13:32."]
        assert words[4:] == [f"{SINCE}{b2}\n{c}", f"A lamp, and {SKILLS}, each\n- water\n\nNow:\nIt is late."], words[4:]
        assert len(same[1]) == 5 and not any("record" in one["content"] for one in near[1])
        assert tell([early, near, same, far]) == (2, 4)
    print("test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if len(sys.argv) < 2 or sys.argv[1].startswith("-"):
        raise SystemExit(__doc__)
    since, until = (sees.clock(name, None) if name in sys.argv else None for name in ("--from", "--to"))
    rows = [one for one in skill_questions(sys.argv[1]) if (since is None or since <= one[0]["at"]) and (until is None or one[0]["at"] < until)]
    if not rows:
        raise SystemExit("NO RESULT: no question whether a skill fits in that record")
    tell(rows)


if __name__ == "__main__":
    main()
