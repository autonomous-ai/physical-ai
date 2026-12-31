#!/usr/bin/env python3
"""The thoughts of a recorded hour as one running conversation, in the form `pai-thought` builds behind `--one-conversation` (`goes_on.rs`; #13331, 31 December): for a count of whether the lamp thinks as well by it, and of what a server reads anew.

    from goes_on import conversation, thoughts        for thought, messages, into in conversation(thoughts(FOLDER)): ...      `into` is how many thoughts stand before it in the text
    from goes_on import skill_questions                                       for question, messages, into in skill_questions(FOLDER): ...      whether a skill fits, behind the newest thought
    goes_on.py RECORD [--from "2026-12-31 13:30" --to "2026-12-31 14:30"]      how long the texts get, and how many letters stand there as they did; numbers alone, no model
    goes_on.py --test

**The words are the record's own.** The first text is the request as it was sent. Behind it comes, for each thought that ended whole: earlier entries of "Your time so far" that read otherwise by then, the newest entry with the notes, the moment. No answer of the lamp's stands in it, and no picture: the record keeps none.
`answers=True` puts each whole answer behind its moment, as the PM's print 4691 has it: the way to hold the other against. It begins anew past 80,000 bytes, after two minutes, and where the opening is another. *A forget isn't in the record as such: where the history had lost entries by it the program begins anew, and this one doesn't.*"""
import datetime, json, pathlib, re, sys, tempfile  # noqa: E401

import what_it_sees as sees

with_me, MOST_BYTES, KEPT_MS, PAST, PAGE = sees.with_me, 80_000, 120_000, "Your time so far, oldest first:\n", "\n\nYour page of what was"
ENTRY = re.compile(r"(?m)^(?=At \d\d:\d\d|Earlier\b)")


def thoughts(folder):
    """[{at, id, messages, answer}] of the whole thoughts of a record. A text that the record keeps once, as a part, is put back; a thought with one missing is left out."""
    asked, out, kept = {}, [], {}
    for row in with_me.rows(folder):
        if row.get("what") == "part":
            kept[row["is"]] = row["text"]
            continue
        facts, said = row.get("facts") or {}, row.get("words") or {}
        if row.get("by") != "stream" or facts.get("round") not in (1, None):
            continue
        if row.get("what") == "asked" and facts.get("cause") in ("clock", "change"):
            messages = [{"role": one["role"], "content": with_me.told(one.get("content"), kept)} for one in said.get("messages") or ()]
            if all(one["content"] is not None for one in messages):
                asked[row["id"]] = {"at": row["at_ms"], "id": row["id"], "messages": messages}
        elif row.get("what") == "answered" and row.get("id") in asked and facts.get("ended") == "whole":
            out.append(asked.pop(row["id"]) | {"answer": said.get("text") or "", "ended": row["at_ms"]})
    return sorted((one for one in out if len(one["messages"]) > 1), key=lambda one: one["at"])


def parts(messages):
    """(the opening without the page of the day, the earlier entries, the newest with the notes, the moment)"""
    opening, middle, moment = messages[0]["content"].split(PAGE)[0], [m["content"] for m in messages[1:-1]], messages[-1]["content"]
    earlier = [one.rstrip("\n") for text in middle if text.startswith(PAST) for one in ENTRY.split(text[len(PAST):]) if one.strip()]
    newest = "\n".join(text for text in middle if not text.startswith(PAST))
    return opening, earlier, newest, moment


def conversation(those, answers=False):
    """(thought, the messages it would be asked with, how many stand before it in the text)"""
    before = None
    for one in those:
        opening, earlier, newest, moment = parts(one["messages"])
        entry, _, notes = newest.partition("\nYour notes from your last step:")
        messages, into = list(one["messages"]), 0
        if before and before["opening"] == opening and one["at"] - before["at"] <= KEPT_MS:
            added = [{"role": "assistant", "content": before["answer"]}] if answers else []
            otherwise = [text for text in earlier if text not in before["told"]]
            if otherwise:
                added.append({"role": "user", "content": "Of your time so far, this is how it reads by now:\n" + "\n".join(otherwise)})
            last = "\n".join(([entry] if entry and entry not in before["told"] else []) + ([f"Your notes from your last step:{notes}"] if notes else []))
            added += [{"role": "user", "content": text} for text in (last, moment) if text]
            if sum(len(m["content"].encode()) for m in before["messages"] + added) <= MOST_BYTES:
                messages, into = before["messages"] + added, before["into"] + 1
        before = {"opening": opening, "at": one["at"], "told": {*earlier, entry}, "messages": messages, "answer": one["answer"], "into": into}
        yield one, messages, into


SKILLS, DAY, NOW = "these are your skills", "Your day so far, oldest first:\n", "Now:\n"


def skill_questions(folder):
    """(the question as it was asked, the messages it would be asked with behind the newest whole thought before it, how many thoughts stand there; None and the question's own messages where there is none to go on from)"""
    kept, asked = {}, []
    for row in with_me.rows(folder):
        if row.get("what") == "part":
            kept[row["is"]] = row["text"]
        elif row.get("what") == "asked" and row.get("by") == "stream" and len((row.get("words") or {}).get("messages") or ()) == 2:
            messages = [{"role": one["role"], "content": with_me.told(one.get("content"), kept)} for one in row["words"]["messages"]]
            if all(one["content"] is not None for one in messages) and SKILLS in messages[0]["content"]:
                asked.append({"at": row["at_ms"], "id": row["id"], "messages": messages})
    ended = [(one["ended"], one, messages, into) for one, messages, into in conversation(thoughts(folder))]
    for question in sorted(asked, key=lambda one: one["at"]):
        before = [one for one in ended if one[0] <= question["at"]]
        told, moment = (one["content"] for one in question["messages"])
        day, _, now = moment.rpartition("\n" + NOW) if "\n" + NOW in moment else ("", "", moment.removeprefix(NOW))
        if before and question["at"] - before[-1][1]["at"] <= KEPT_MS:
            _, thought, messages, into = before[-1]
            _, earlier, newest, _ = parts(thought["messages"])
            had = {*earlier, newest.partition("\nYour notes from your last step:")[0]}
            entries = [one.rstrip("\n") for one in ENTRY.split(day.partition(DAY)[2]) if one.strip()]
            otherwise, last = [one for one in entries[:-1] if one not in had], [one for one in entries[-1:] if one not in had]
            added = ["Of your time so far, this is how it reads by now:\n" + "\n".join(otherwise)] if otherwise else []
            added = [{"role": "user", "content": text} for text in (*added, *last, told + "\n\n" + NOW + now)]
            if sum(len(m["content"].encode()) for m in messages + added) <= MOST_BYTES:
                yield question, messages + added, into + 1
                continue
        yield question, question["messages"], None


def tell(those, inside):
    letters = lambda messages: sum(len(m["content"]) for m in messages)  # noqa: E731
    print("| | thoughts | letters each, the middle | the most | read anew, all | anew each, the middle | begun anew |\n|---|---:|---:|---:|---:|---:|---:|")
    out = {}
    for name in ("today", "running", "running, with its answers"):
        rows, last = [], []
        for one, messages, into in ((one, one["messages"], None) for one in those) if name == "today" else conversation(those, name != "running"):
            n = next((n for n, (a, b) in enumerate(zip(last, messages)) if a != b), min(len(last), len(messages)))
            if inside(one["at"]):
                rows.append((letters(messages), letters(messages[n:]), into == 0))
            last = messages
        if rows:
            all_, anew = sorted(row[0] for row in rows), sorted(row[1] for row in rows)
            out[name] = sum(anew)
            print(f"| {name} | {len(rows)} | {all_[len(rows) // 2]:,} | {all_[-1]:,} | {sum(anew):,} | {anew[len(rows) // 2]:,} | {'–' if name == 'today' else sum(row[2] for row in rows)} |")
    print("\n*Read anew: all behind the last message that is the same as in the thought before. Thoughts alone: no look, no skill question.*")
    return out


def test():
    at = datetime.datetime(2026, 12, 31, 13, 30, tzinfo=with_me.ZONE).timestamp() * 1000
    system = "You are a lamp." + " x" * 2_000
    def one(n, past, newest, page="", opening=system, after=0):  # noqa: E306
        middle = ([{"role": "user", "content": PAST + "\n".join(past)}] if past else []) + ([{"role": "user", "content": newest + '\nYour notes from your last step: "the box"'}] if newest else [])
        return {"at": at + n * 20_000 + after, "id": f"t-{n}", "messages": [{"role": "system", "content": opening + page}, *middle, {"role": "user", "content": f"It is 13:3{n}."}], "answer": f"record {n}"}
    a, b, b2, c = "At 13:30:\n  - a cup", "At 13:31:\n  - your act: look (asked)", "At 13:31:\n  - your act: look (did)", "At 13:32, until 13:33:\n  - a bang"
    those = [one(0, [], ""), one(1, [], a), one(2, [a], b), one(3, [a, b2], c), one(4, [], c, PAGE + ", from 13:30: a cup."), one(5, [], c, after=121_000), one(6, [], c, opening="another")]
    got = list(conversation(those))
    assert [into for *_, into in got] == [0, 1, 2, 3, 4, 0, 0]
    texts = [[m["content"] for m in messages] for _, messages, _ in got]
    assert all(texts[n + 1][:len(texts[n])] == texts[n] for n in range(4))
    assert texts[2][-2:] == [b + '\nYour notes from your last step: "the box"', "It is 13:32."]
    assert texts[3][-3:] == ["Of your time so far, this is how it reads by now:\n" + b2, c + '\nYour notes from your last step: "the box"', "It is 13:33."]
    assert texts[4][-2:] == ['Your notes from your last step: "the box"', "It is 13:34."] and texts[5] == [m["content"] for m in those[5]["messages"]]
    assert not any("record" in text for text in texts[4]) and [m["role"] for m in list(conversation(those, True))[2][1]].count("assistant") == 2
    long = [one(0, [], ""), one(1, [], "At 13:31:\n  - " + "y" * MOST_BYTES)]
    assert [into for *_, into in conversation(long)] == [0, 0]
    with tempfile.TemporaryDirectory() as folder:
        rows = []
        for t in those[:3]:
            ask = {"at_ms": t["at"], "at_us": 1, "by": "stream", "id": t["id"]}
            laid = [{"role": "system", "content": {"part": "p"}}] + [m | {"content": [{"text": m["content"]}]} for m in t["messages"][1:]]
            rows += [{"what": "part", "is": "p", "text": system}, ask | {"what": "asked", "facts": {"cause": "clock"}, "words": {"messages": laid}}, ask | {"what": "answered", "at_ms": t["at"] + 1, "facts": {"ended": "whole"}, "words": {"text": t["answer"]}}]
        skill = lambda at, day: {"at_ms": at, "at_us": 1, "by": "stream", "id": f"s-{at}", "what": "asked", "facts": {"cause": "skills"}, "words": {"messages": [{"role": "system", "content": "a lamp, and these are your skills, each\n- water"}, {"role": "user", "content": day + "Now:\nIt is late."}]}}  # noqa: E731
        rows += [skill(those[2]["at"] + 5_000, f"{DAY}{a}\n{b2}\n{c}\n\n"), skill(those[2]["at"] + 200_000, "")]
        (pathlib.Path(folder) / "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)) + "\n", encoding="utf-8")
        read = thoughts(folder)
        near, far = skill_questions(folder)
        assert (near[2], far[2]) == (3, None) and far[1] == far[0]["messages"]
        assert [m["content"] for m in near[1]][-3:] == ["Of your time so far, this is how it reads by now:\n" + b2, c, "a lamp, and these are your skills, each\n- water\n\nNow:\nIt is late."], near[1][-3:]
        assert near[1][:-3] == list(conversation(read))[-1][1]
        assert [t["messages"] for t in read] == [t["messages"] for t in those[:3]] and read[2]["answer"] == "record 2"
    out = tell(those[:5], lambda _: True)
    assert out["running"] < out["running, with its answers"] < out["today"] * 2
    print("test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if len(sys.argv) < 2 or sys.argv[1].startswith("-"):
        raise SystemExit(__doc__)
    since, until = (sees.clock(name, None) if name in sys.argv else None for name in ("--from", "--to"))
    those = thoughts(sys.argv[1])
    if not those:
        raise SystemExit("NO RESULT: not one whole thought in that record")
    tell(those, lambda at: (since is None or since <= at) and (until is None or at < until))


if __name__ == "__main__":
    main()
