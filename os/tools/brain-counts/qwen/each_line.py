#!/usr/bin/env python3
"""A thought that is told of several lines at once names about one of them, however many there are (tests-9674 on #13392, 1 January: one line 76 of 100, four and more 30 for any of them). Begun by a glance no more, thoughts are
fewer and each has more lines. Does it name more of them if its page asks for a few words of each?

    URL=... KEY=... python3 -B each_line.py RECORD [RECORD ...] --part "2026-12-31 13:30" "2026-12-31 14:30" [--part ...]      # up to forty moments, 160 calls, two at a time, some five minutes
    python3 -B each_line.py RECORD --part ... --check     # which moments, asks nobody
    python3 -B each_line.py --test

RECORD is that lamp's own day record, several where one has too few such moments (each part is looked for in each); it goes to that lamp's own model and nowhere else. **It prints no word of a line and none of an answer.** Taken are whole thoughts told of two lines and more, evenly, each of which has a word of its own: five letters
or more, no everyday word, and in nothing else it was told. Asked four times with the text the lamp was given, without its picture:
- `asked`, as it was · `again`, the same once more, its own noise
- `each`, with one word more in the line `listening` of its page, and the twelve words that hold every line don't hold for that one: EACH and ROOM below
- `each again`, so that the new way has its own noise too

**A line is named** if a word of its own stands in the answer. *By the word, so a paraphrase is missed, in all ways alike.* By chance: the lines of another moment held against the same answer.

**Bars, set on 1 January, 15:30, before any run.** The mean of `each` and `each again` against the mean of `asked` and `again`:
| | |
|---|---|
| lines named, of all it was told | at least half as many again, and 10 of 100 more, chance taken off |
| letters written | at most a third more |
| it does something | within 4 of 40 moments, either side |
| for me, or not for me: the same word as `asked` | in at most 2 fewer moments than `again` has it |
| its actions can be read | in at most 2 fewer |
*Beside it, no bar:* the lines named outside `listening`. If more stand there and fewer in the rest, it writes down what was said and thinks no further about it (Quiet, 8277101357).
Fewer than 24 moments: no verdict. *It can't show* whether what it names was worth naming, nor what a thought without the line would have done later."""
import argparse
import concurrent.futures
import datetime
import re

import waits_for as W

M = W.with_me
MOST, FEW = 40, 24
WAS = "then what you heard)"
EACH = "then what you heard: a few words of each line that is new, also of those that weren't for you)"
# The page holds every line to twelve words, three of which are "not for me": in those a few words of each of nine lines have no room, and it would be told two things at once.
SHORT = "Keep every line under twelve words, not counting its label; my notes too."
ROOM = "Keep every line under twelve words, not counting its label, my notes too; only listening is longer when several things were said."
WAYS = ("asked", "again", "each", "each again")
HEARD = re.compile(r"^Heard since the last moment:\n((?:  .*\n?)*)", re.M)
LINE = re.compile(r'"(?:words|text)":"((?:[^"\\]|\\.)*)"')
EVERYDAY = set("about after again always around because before being could didnt doesnt doing every first going gonna hello little maybe might never other people please really right should since something still thank thanks their there these thing things think those today tomorrow under until wanna where which while would yesterday youre yeah person speaks talking lines heard nothing somebody".split())


def words(text):
    return {word for word in re.findall(r"[^\W\d_]{5,}", text.lower().replace("'", "").replace("\u2019", "")) if word not in EVERYDAY}


def own_words(newest):
    """Of each line that the moment tells as new, the words that stand in nothing else of it."""
    part = HEARD.search(newest)
    if not part:
        return []
    lines = [words(line) for line in LINE.findall(part[1])]
    besides = words(newest.replace(part[0], ""))
    return [line - besides - set().union(*(other for m, other in enumerate(lines) if m != n)) for n, line in enumerate(lines)]


def moments(folder, parts):
    """(the messages, the words of each line) of each whole thought in one of `parts` that was told of two lines and more, each with a word of its own."""
    texts, asked = {}, {}
    for row in M.rows(folder):
        what, name = row.get("what"), row.get("id")
        if what == "part":
            texts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif what == "asked" and row["facts"].get("round") == 1 and any(since <= row["at_ms"] < until for since, until in parts):
            asked[name] = [{"role": one.get("role"), "content": M.told(one.get("content"), texts)} for one in M.of(row, "words", "messages") or []]
        elif what == "answered" and name in asked and (row.get("facts") or {}).get("ended") == "whole":
            messages = asked.pop(name)
            if not messages or any(not isinstance(one["content"], str) for one in messages) or any(sum(one["content"].count(was) for one in messages) != 1 for was in (WAS, SHORT)):
                continue
            lines = own_words(messages[-1]["content"])
            if len(lines) >= 2 and all(lines):
                yield messages, lines


def with_each(messages):
    return [{**one, "content": one["content"].replace(WAS, EACH).replace(SHORT, ROOM)} for one in messages]


def evenly(found):
    return found if len(found) <= MOST else [found[(2 * n + 1) * len(found) // (2 * MOST)] for n in range(MOST)]


def for_me(text):
    """True, False, or None where it says neither."""
    heard = (W.field(text, "listening") or "").lstrip(" \"'`").lower()
    return False if heard.startswith("not for me") else True if heard.startswith("for me") else None


def one(given, ask):
    (messages, lines), others = given
    try:
        texts = {way: ask(with_each(messages) if way.startswith("each") else messages, 0.3, 1_200)[1] for way in WAYS}
    except W.FAULTS as why:
        print(f"a moment left out: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
        return None
    newest = words(messages[-1]["content"])

    def read(text):
        said = words(text)
        strange = [line - newest for line in others]
        return sum(bool(line & said) for line in lines), sum(bool(line & said) for line in strange) * len(lines) / max(1, len(strange)), len(text), bool(M.wishes(text)), for_me(text) == for_me(texts["asked"]), M.wishes(text) is not None, sum(bool(line & words(re.sub(r"(?m)^listening:.*$", "", text))) for line in lines)
    return len(lines), {way: read(text) for way, text in texts.items()}


def verdict(rows):
    rows = [row for row in rows if row]
    n, told = len(rows), sum(row[0] for row in rows)
    count = {way: [sum(row[1][way][at] for row in rows) for at in range(7)] for way in WAYS}
    print(f"{n} moments, {told} lines in them.\n\n| | lines named | … outside `listening` | by chance | letters, a thought | does something | for me or not, as `asked` | its actions can be read |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    for way in WAYS:
        named, chance, letters, does, same, can, outside = count[way]
        print(f"| {way} | {named} of {told} | {outside} | {chance:.0f} | {letters / max(1, n):.0f} | {does} of {n} | {same} of {n} | {can} of {n} |")
    mean = lambda ways, at: sum(count[way][at] for way in ways) / 2  # noqa: E731
    old, new = WAYS[:2], WAYS[2:]
    was, now = (100 * (mean(ways, 0) - mean(ways, 1)) / max(1, told) for ways in (old, new))
    held = (now >= 1.5 * was and now >= was + 10, 3 * mean(new, 2) <= 4 * mean(old, 2), 10 * abs(mean(new, 3) - mean(old, 3)) <= n, mean(new, 4) >= count["again"][4] - 2, mean(new, 5) >= mean(old, 5) - 2)
    print(f"\nOf 100 lines it names {was:.0f} as it is and {now:.0f} with the new words, chance taken off.\n" + " · ".join(f"{what}: {'HELD' if ok else 'MISSED'}" for what, ok in zip(("lines", "letters", "what it does", "for me or not", "can be read"), held)))
    print(f"\n**{'no verdict, too few' if n < FEW else 'HELD' if all(held) else 'MISSED'}**")
    return all(held) and n >= FEW


def test():
    page = (M.LAMP / "thought/record.md").read_text(encoding="utf-8")
    assert page.count(WAS) == 1, "the page's own words"
    line = lambda text: f'  - {{"ago":"3 s ago","words":"{text}"}}\n'  # noqa: E731
    moment = "A new moment (change).\nA lemon lies there.\nHeard since the last moment:\n" + line("they loved Casablanca") + line("the \\\"parcel\\\" and the lemon") + "Your picture is attached.\n"
    assert own_words(moment) == [{"loved", "casablanca"}, {"parcel"}], own_words(moment)
    assert own_words("nothing new") == [] and with_each([{"role": "system", "content": page}])[0]["content"].count(EACH) == 1
    roomy = with_each([{"role": "system", "content": page}])[0]["content"]
    assert page.count(SHORT) == 1 and roomy.count(ROOM) == 1 and SHORT not in roomy and roomy.replace(EACH, WAS).replace(ROOM, SHORT) == page
    assert for_me("listening: not for me: a film") is False and for_me('listening: "for me: hello') is True and for_me("listening: nothing") is None
    names = ["parcel", "violin", "window", "garden", "bridge", "castle", "pocket", "helmet"]
    some = []
    for n in range(40):
        its = [names[(n + at) % 8] for at in range(4)]
        text = f"A new moment ({n}).\nHeard since the last moment:\n" + "".join(line(word) for word in its)
        some.append(([{"role": "system", "content": page}, {"role": "user", "content": text}], own_words(text)))
    given = [(row, some[(n + 4) % 40][1]) for n, row in enumerate(some)]

    def lamp(was, new, longer=0, does=None, flips=0, broken=0):
        def ask(messages, heat, most):
            text, is_new = messages[-1]["content"], EACH in messages[0]["content"]
            n, its = int(re.search(r"\((\d+)\)", text)[1]), LINE.findall(text)
            label = "for me" if is_new and n < flips else "not for me"
            record = "".join(f"{one}: x\n" for one in W.LABELS if one != "listening") + "." * 200
            acts = "- act: nod" if (does is not None and is_new and n < does) or n % 4 == 0 else "none"
            return 1.0, f"listening: {label}: {' '.join(its[:new if is_new else was])}\n{record}{'.' * longer if is_new else ''}\n" + ("" if is_new and n < broken else f"actions:\n{acts}")
        return ask
    run = lambda ask, rows=given: verdict([one(row, ask) for row in rows])  # noqa: E731
    (_, both) = one(given[0], lamp(1, 3))
    assert both["each"][0] == 3 and both["each"][6] == 0, "all of it stands behind `listening`"
    assert run(lamp(1, 3)) and not run(lamp(1, 1)) and not run(lamp(3, 4)), "the lines"
    assert not run(lamp(1, 3, longer=400)) and not run(lamp(1, 3, does=30)) and not run(lamp(1, 3, flips=5)) and not run(lamp(1, 3, broken=5))
    assert not run(lamp(1, 3), given[:20]), "too few"
    print("test: green")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("record", nargs="*")
    given.add_argument("--part", nargs=2, action="append", default=[])
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda text: datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=M.ZONE).timestamp() * 1_000  # noqa: E731
    parts = [(ms(since), ms(until)) for since, until in given.part]
    found = [one for record in given.record for one in moments(record, parts)]
    some = evenly(found)
    print(f"{len(found)} whole thoughts told of two lines and more, each with a word of its own; taken: {len(some)}, with {sum(len(lines) for _, lines in some)} lines.\n")
    if not given.check and some:
        # By chance: the lines of the moment half the way round.
        rows = [(row, some[(n + len(some) // 2) % len(some)][1]) for n, row in enumerate(some)]
        with concurrent.futures.ThreadPoolExecutor(2) as two:
            verdict(list(two.map(lambda row: one(row, W.call), rows)))


if __name__ == "__main__":
    main()
