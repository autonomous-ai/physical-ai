#!/usr/bin/env python3
"""A lamp without a picture hardly ever does anything by itself (E7, Kai, 31 December: 2 moves an hour). Does it, when a thought begins because a wish of its own has come due?

    URL=... KEY=... python3 -B wish_come_due.py RECORD --part "2026-12-31 10:50" "2026-12-31 12:30" [--part ...]      # up to forty moments, about a hundred and thirty calls, two at a time, some four minutes
    python3 -B wish_come_due.py RECORD --part ... --check     # which moments, asks nobody
    python3 -B wish_come_due.py --test

RECORD is that lamp's own day record; it goes to that lamp's own model and nowhere else. Moments in its own time alone: nobody turned to it, no talk, no hand (`with_me.where` is "in the room" or "nobody").
1. Forty of them, evenly, are asked with the line "waits for" on the page, as it is to be. Whatever a moment then says what for is a wish of this lamp's own, from what it had before it.
2. The lamp's own moment nearest to ten minutes later, eight to fifteen, still in its own time, is asked three times: `asked`, as it was, and asked what it wants to do, without a wish · `again`, the same once more, its own noise ·
`due`, the same with one line, as the program tells it: "You had wanted to look up by now: ...". So all that differs is the wish.
**It prints no word of a moment and no wish;** by a list of words, roughly, what the wishes are about: hearing, the air and the light, a person, itself, a thing it can't see without a picture.

**Bars, set before any run, 31 December, 20:55:**
| | |
|---|---|
| it does something that can be seen or heard and isn't a word: a move, a look, a light | in at least 1 of 4 of the moments with `due` |
| and that is more than without | at least twice the higher of `asked` and `again`, and at least 4 moments more |
| it doesn't begin to talk to nobody | words in at most 2 more than the higher of the two |
| records whole | all but one |
Fewer than 12 wishes: no verdict. Moves an hour are told by it, at one look every ten minutes: six times the share. *It can't show* whether somebody at the desk likes it; and what a lamp does that a wish has made look up a hundred times."""
import argparse
import collections
import concurrent.futures
import datetime
import re

import wish_what_for as A

W, M = A.W, A.W.with_me
EACH, AFTER_MS, LEAST_MS, MOST_MS = 40, 600_000, 480_000, 900_000
DUE = "You had wanted to look up by now: {}.\n"
WAYS = ("asked", "again", "due")
WORDS = ("talk", "say", "remark")
NOT_DONE = (*WORDS, "note", "none", "when they turn to me", "web_search", "task")
ABOUT = (
    ("hearing", r"\b(sounds?|nois\w*|music|voices?|quiet|silen\w*|hear\w*|listen\w*|talk\w*|laugh\w*|call)\b"),
    ("the air and the light", r"\b(air|co2|stuffy|light|dark\w*|bright\w*|sun\w*|warm\w*|cold)\b"),
    ("a person", r"\b(they|them|their|he|she|someone|somebody|anyone|anybody|people|person|who|back|friend)\b"),
    ("itself", r"\b(my|me|i|myself)\b"),
)


def its_line(system):
    """The opening with the line as it is to be: for one that has an older line, and for one that has none yet."""
    return A.record_as(system, "said") or W.with_line(system)


def moments(folder, parts):
    """(when, where people were, the messages) of each whole thought in one of `parts` in the lamp's own time whose words are all in the record."""
    texts, worlds, asked = {}, {}, {}
    for row in M.rows(folder):
        what, name = row.get("what"), row.get("id")
        if what == "part":
            texts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif what == "facts":
            worlds[name] = M.of(row, "words", "world") or {}
        elif what == "asked" and row["facts"].get("round") == 1 and row["facts"].get("cause") in ("clock", "change") and any(since <= row["at_ms"] < until for since, until in parts):
            asked[name] = (row["at_ms"], [{"role": one.get("role"), "content": M.told(one.get("content"), texts)} for one in M.of(row, "words", "messages") or []])
        elif what == "answered" and name in asked and (row.get("facts") or {}).get("ended") == "whole":
            (at, messages), world = asked.pop(name), worlds.pop(name, None)
            if world is None or not messages or any(one["content"] is None for one in messages) or its_line(messages[0]["content"]) is None:
                continue
            place = M.where(world)
            if place != "with me":
                yield at, place, messages


def pairs(found):
    """(a moment, the one some ten minutes after it), evenly, at most `EACH`."""
    out = []
    for at, _, messages in found:
        later = [one for one in found if LEAST_MS <= one[0] - at <= MOST_MS]
        if later:
            out.append((messages, min(later, key=lambda one: abs(one[0] - at - AFTER_MS))))
    return out if len(out) <= EACH else [out[(2 * n + 1) * len(out) // (2 * EACH)] for n in range(EACH)]


def told(messages, wish=None):
    """The moment as one in which it is asked what it wants to do, with the wish that has come due where one is given."""
    newest = messages[-1]["content"]
    for line in SENTENCES:
        newest = newest.replace(line, "")
    if wish:
        at = min((newest.find(head) for head in A.BEHIND if head in newest), default=len(newest))
        newest = newest[:at] + ("" if newest[:at].endswith("\n") or not at else "\n") + DUE.format(wish) + newest[at:]
    return [{**messages[0], "content": its_line(messages[0]["content"])}, *messages[1:-1], {**messages[-1], "content": newest}]


SOURCE = (M.LAMP.parents[2] / "crates/thought/src/weigh.rs").read_text(encoding="utf-8")
SENTENCES = [SOURCE.split(f'pub const {name}: &str = "')[1].split('"')[0].replace("\\n", "\n") for name in ("NEW", "WEIGHED")]


def about(wish):
    return next((name for name, words in ABOUT if re.search(words, wish, re.I)), "a thing, or nothing of these")


def one_pair(pair, ask):
    before, (_, place, after) = pair
    try:
        wish = A.what_for(W.field(ask(told(before), 1.0, 1_000)[1], "waits for"))
        if not wish:
            return place, None, {}
        texts = {way: ask(told(after, wish if way == "due" else None), 1.0, 1_000)[1] for way in WAYS}
    except W.FAULTS as why:
        print(f"a moment left out: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
        return None, None, {}
    does = {}
    for way, text in texts.items():
        kinds = M.wishes(text) or []
        does[way] = (any(kind not in NOT_DONE for kind in kinds), any(kind in WORDS for kind in kinds), W.is_whole(text), kinds)
    return place, about(wish), does


def verdict(rows):
    tried = [row for row in rows if row[0]]
    had = [row for row in tried if row[1]]
    n = len(had)
    print(f"{len(tried)} moments in its own time, in {n} it says what for. Of these ten minutes later: " + ", ".join(f"{many} {place}" for place, many in collections.Counter(row[0] for row in had).items()) + ".")
    print("What they are about, by words: " + ", ".join(f"{name} {many}" for name, many in collections.Counter(row[1] for row in had).most_common()) + ".\n")
    count = {way: [sum(row[2][way][at] for row in had) for at in range(3)] for way in WAYS}
    print("| | does something | talks | whole | an hour, at one look in ten minutes | what |\n|---|---:|---:|---:|---:|---|")
    for way in WAYS:
        kinds = collections.Counter(kind for row in had for kind in row[2][way][3] if kind != "none")
        print(f"| {way} | {count[way][0]} of {n} | {count[way][1]} | {count[way][2]} | {6 * count[way][0] / max(n, 1):.1f} | {', '.join(f'{kind} {many}' for kind, many in kinds.most_common()) or '-'} |")
    without, words = (max(count["asked"][at], count["again"][at]) for at in (0, 1))
    due = count["due"]
    held = n >= 12 and 4 * due[0] >= n and due[0] >= max(2 * without, without + 4) and due[1] <= words + 2 and due[2] >= n - 1
    print(f"\n**{'no verdict, fewer than twelve wishes' if n < 12 else 'HELD' if held else 'MISSED'}**")
    return held


def test():
    A.test()
    record = A.RECORD.read_text(encoding="utf-8")
    system = record
    for was, now in W.EDITS:
        system = system.replace(now, was)
    assert "waits for" not in system and its_line(system) == record, "a page from before there was such a line"
    system = record.replace(A.NOW, A.WAS)
    assert its_line(system) == record, "a page with the line as it is today"
    minute = 60_000
    found = [(at * minute, "in the room", [{"role": "system", "content": system}, {"role": "user", "content": f"now {at}\n{SENTENCES[1]}Heard since the last moment:\n  x"}]) for at in range(100)]
    some = pairs(found)
    later = {int(before[-1]["content"].split()[1]): one[0] // minute for before, one in some}
    assert len(some) == EACH and all(at == before + 10 if before < 90 else at == 99 for before, at in later.items()), later
    assert max(later) <= 91, "nothing where less than eight minutes are left"
    assert told(found[3][2], "how loud it is")[-1]["content"] == "now 3\nYou had wanted to look up by now: how loud it is.\nHeard since the last moment:\n  x"
    assert told(found[3][2])[-1]["content"] == "now 3\nHeard since the last moment:\n  x"
    assert [about(wish) for wish in ("whether the music goes on", "how the air feels", "whether they are back", "the red cup")] == ["hearing", "the air and the light", "a person", "a thing, or nothing of these"]
    record = "".join(f"{label}: x\n" for label in W.LABELS) + "waits for: their call; again in 10{}\nactions:\n{}"

    def lamp(moves, talks=0):
        def ask(messages, heat, most):
            text = messages[-1]["content"]
            at, due = int(text.split()[1]), "You had wanted" in text
            does = "- act: tilt" if at % 100 < (moves if due else 5) else "- talk: hello" if due and at % 100 < moves + talks else "none"
            return 1.0, record.format("" if due else ", how loud it is", does)
        return ask
    run = lambda ask: verdict([one_pair(pair, ask) for pair in some])  # noqa: E731
    assert run(lamp(60)) and not run(lamp(5)) and not run(lamp(20)) and not run(lamp(60, talks=20))
    assert not verdict([one_pair(pair, lamp(60)) for pair in some[:8]]), "eight are too few"
    print("test: green")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("record", nargs="?")
    given.add_argument("--part", nargs=2, action="append", default=[])
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda text: datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=M.ZONE).timestamp() * 1_000  # noqa: E731
    found = list(moments(given.record, [(ms(since), ms(until)) for since, until in given.part]))
    some = pairs(found)
    print(f"{len(found)} whole thoughts in its own time whose text we know: " + ", ".join(f"{many} {place}" for place, many in collections.Counter(place for _, place, _ in found).items()) + f". Pairs ten minutes apart, taken: {len(some)}.\n")
    if not given.check and some:
        with concurrent.futures.ThreadPoolExecutor(2) as two:
            verdict(list(two.map(lambda pair: one_pair(pair, W.call), some)))


if __name__ == "__main__":
    main()
