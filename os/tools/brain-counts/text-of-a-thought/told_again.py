#!/usr/bin/env python3
"""An act of its own told a second time in a thought's time so far, and the words around what a look found: told shorter, with no fact gone. Does a thought do the same?
(The PM's 8272340407 on #13392, 4: of 100 letters of finds 34 are the frame; over G 3,360 letters a thought are acts that stand there already word for word.)

    KEY=… python3 -B told_again.py RECORD --day 2026-12-31 --from 09:45 --to 18:00        720 calls of our Qwen, four at once, some ten minutes
    python3 -B told_again.py RECORD --day … --from … --to … --check                       no model: how many moments of each kind, and how many letters each way saves
    … --alone RECORD2 --alone-day 2026-12-30                                              moments with nobody there from that day as well
    python3 -B told_again.py --test

RECORD: the folder with `day.*.jsonl`. **They are people's words. They go to the thinking's own model, as they did that day, and nowhere else: this prints counts, never a word.**

`was`: as the lamp sent it. All three others have the short frame:
- `frame`: "you looked there again after 2 min, and this is different now: …" · "you looked, with no older look there to compare, and saw: …". What a look found, and whether it may be wrong, stays to the letter.
- `ref`: besides, an act that stood whole in an earlier line is told in its place by its first words: "your act: talk ask about the … again (did)". Only where those words fit no other act there, and it's shorter by ten letters.
- `once`: besides, each act is told once, where it was done last, with every time before and how each ended: "your act: talk ask about the trip (did; before that at 13:12, 13:14: cut; at 13:15: did)". An entry with nothing else in it goes.
**The newest entry's own acts stay whole in all of them.**

Moments, rounds and bars 1 to 7 are `fewer_lines.py`'s (Reviewer 5), word for word; only moments of whose letters `once` saves 600 at least. **Set on 1 January, 11:05, before any call:**
8. It does no more often what stands in its time so far already: of 100 answers at most 5 more than `was` have an act in the very words of one that's told there.
**Taken is the one that holds all eight and saves the most.** If only `frame` holds, the frame alone; if none, the text stays."""
import argparse, collections, contextlib, datetime, io, pathlib, re, sys, time  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "with-me"))
import fewer_lines  # noqa: E402
import with_me  # noqa: E402

WAYS, LEAST = ("was", "frame", "ref", "once"), 600
HEAD = "Your time so far, oldest first:\n"
AGAIN = re.compile(r'you looked where you had looked (.+?) before, and this is different there now: "')
FIRST = 'you looked at a place for the first time, or for the first time since somebody else was here, and saw: "'
LINE = re.compile(r"^  - (?P<at>(?:(?:the day before, |\d+ days before, )?\d\d:\d\d: )?)your act: (?P<rest>.*)$")
TIME = re.compile(r"^At (.*?)(?:, until .*)?:$")


def framed(text):
    return AGAIN.sub(r'you looked there again after \1, and this is different now: "', text).replace(FIRST, 'you looked, with no older look there to compare, and saw: "')


def act(line):
    """(its own minute, the act, how it ended) of a line that tells one"""
    found = LINE.match(line)
    if not found:
        return None
    rest = found["rest"]
    what, _, end = rest[:-1].rpartition(" (") if rest.endswith(")") else (rest, "", "")
    return (found["at"][:-2], what, end) if what else (found["at"][:-2], rest, "")


def blocks(text):
    return [block.split("\n") for block in re.split(r"\n(?=At |Earlier)", text)]


def by_first_words(before):
    acts = {its[1] for block in before for line in block if (its := act(line))}
    short, had, out = {}, set(), []
    for one in acts:
        words = one.split()
        for much in range(5, len(words)):
            first = " ".join(words[:much])
            if sum(other.startswith(first) for other in acts) == 1:
                short[one] = first + " …"
                break
    for block in before:
        lines = []
        for line in block:
            its = act(line)
            if its and its[1] in had and its[1] in short:
                new = line.replace("your act: " + its[1], f"your act: {short[its[1]]} again", 1)
                line = new if len(new) + 10 <= len(line) else line
            elif its:
                had.add(its[1])
            lines.append(line)
        out.append(lines)
    return out


def told_once(before):
    where = collections.defaultdict(list)
    for at, block in enumerate(before):
        head = TIME.match(block[0])
        for n, line in enumerate(block):
            if its := act(line):
                where[its[1]].append((at, n, its[0] or (head[1] if head else "an earlier time"), its[2]))
    gone, more = set(), {}
    for its in where.values():
        *old, last = its
        # Of a day told beside each time only the clock is said again, where it's the last one's own.
        day = last[2].partition(" on ")[2]
        by_end = collections.defaultdict(list)
        for _, _, at, end in old:
            by_end[end].append(at.partition(" on ")[0] if at.partition(" on ")[2] == day else at)
        joined = "; before that " + "; ".join(f"at {', '.join(times)}{': ' + end if end else ''}" for end, times in by_end.items())
        if old and len(joined) + 10 <= sum(len(before[at][n]) + 1 for at, n, _, _ in old):
            gone |= {(at, n) for at, n, _, _ in old}
            more[last[:2]] = joined
    out = []
    for at, block in enumerate(before):
        lines = []
        for n, line in enumerate(block):
            if (at, n) in more:
                line = line[:-1] + more[at, n] + ")" if act(line)[2] else f"{line} ({more[at, n].removeprefix('; ')})"
            if (at, n) not in gone:
                lines.append(line)
        if len(lines) > 1 or len(block) == 1:
            out.append(lines)
    return out


def laid(messages, way):
    """The same thought, its time so far told that way"""
    if way == "was":
        return messages
    out = []
    for at, (role, words) in enumerate(messages):
        if 0 < at < len(messages) - 1:
            words = framed(words)
            if words.startswith(HEAD) and way != "frame":
                told = (by_first_words if way == "ref" else told_once)(blocks(words[len(HEAD):]))
                words = HEAD + "\n".join("\n".join(block) for block in told)
        out.append((role, words))
    return out


def letters(messages):
    return sum(len(words) for _, words in messages)


def asks(one, way):
    messages = [{"role": role, "content": words} for role, words in laid(one["messages"], way)]
    messages[-1]["content"] += f"\nThe picture can't be sent with this one. What you see in it now, in your own words: \"{one['seeing']}\"."
    return messages


def bare(words):
    return " ".join(re.findall(r"\w+", words.lower()))


def done_already(one):
    return {bare(its[1]) for _, words in one["messages"][1:-1] for line in words.split("\n") if (its := act(line))}


def repeats(text, had):
    lines = (text or "").partition("actions:")[2].splitlines()
    return any(bare(line) in had for line in lines if line.strip().startswith("-"))


def worth(found):
    return [one for one in found if letters(one["messages"]) - letters(laid(one["messages"], "once")) >= LEAST]


def verdicts(found, said):
    """Reviewer 5's seven bars for each way, and the eighth; the way that's taken"""
    each = fewer_lines.each_told(said, WAYS)
    had = {at: done_already(one) for at, (_, one) in enumerate(fewer_lines.chosen(found))}
    share = {}
    for way in WAYS:
        its = [repeats(text, had[at]) for (_, at, one, _), text in said.items() if one == way and text is not None]
        share[way] = 100 * sum(its) / max(1, len(its))
    print("\n| way | letters a thought fewer | does what stands there already, of 100 answers | bar 8 | all |\n|---|---:|---:|---|---|")
    held = {}
    for way in WAYS:
        fewer = sum(letters(one["messages"]) - letters(laid(one["messages"], way)) for one in found) / len(found)
        eighth = share[way] <= share["was"] + 5
        held[way] = way != "was" and each[way][0] == "HELD" and eighth
        print(f"| `{way}` | {fewer:.0f} | {share[way]:.0f} | {'' if way == 'was' else 'HELD' if eighth else 'MISSED'} | {'' if way == 'was' else 'HELD' if held[way] else each[way][0] if each[way][0] != 'HELD' else 'MISSED'} |")
    saves = lambda way: sum(letters(laid(one["messages"], "was")) - letters(laid(one["messages"], way)) for one in found)  # noqa: E731
    best = max((way for way in WAYS if held[way]), key=saves, default=None)
    print(f"\n**Taken: {f'`{best}`' if best else 'none, the text stays as it is'}**")
    return best


def check(found, strange):
    fewer_lines.check(worth(found), strange)
    for way in WAYS[1:]:
        saves = sorted(letters(one["messages"]) - letters(laid(one["messages"], way)) for one in found)
        print(f"`{way}`: {sum(saves) / len(saves):.0f} letters fewer a thought over all {len(found)}, {saves[len(saves) // 2]} in the middle, {saves[9 * len(saves) // 10]} nine in ten")


def test():
    day = " on Thursday 31 December 2026"
    find = '  - you looked where you had looked 2 min before, and this is different there now: "a red cup". Nobody has been here in between, by your eyes and ears, so you may be wrong'
    trip, lake = "talk ask about the trip to the sea with both cousins and their dog", "talk ask about the lake and its boats"
    before = f"At 13:10{day}:\n  - your act: {trip} (cut)\n{find}\nAt 13:12{day}:\n  - 13:11: your act: {trip} (did)\nAt 13:15{day}, until 13:16{day}:\n  - your act: move.nod (did)\n  - your act: {lake} (did)\nAt 13:20{day}:\n  - your act: {trip} (did, 2 times in a row)\n  - your act: move.nod (did)\n  - a door opened"
    newest = f'At 13:21{day}:\n  - your act: {trip} (did)\n  - {FIRST}a blue lid"\nYour notes from your last step: "x"'
    messages = [("system", "s"), ("user", HEAD + before), ("user", newest), ("user", "A new moment")]
    assert laid(messages, "was") is messages
    framed_ = laid(messages, "frame")
    assert '  - you looked there again after 2 min, and this is different now: "a red cup". Nobody has been here in between, by your eyes and ears, so you may be wrong\n' in framed_[1][1]
    assert '  - you looked, with no older look there to compare, and saw: "a blue lid"\n' in framed_[2][1] and framed_[1][1].count(trip) == 3
    ref = laid(messages, "ref")
    assert ref[1][1].count(trip) == 1 and "  - 13:11: your act: talk ask about the trip … again (did)\n" in ref[1][1] and "talk ask about the trip … again (did, 2 times in a row)" in ref[1][1], ref[1][1]
    assert ref[1][1].count(lake) == 1 and ref[1][1].count("your act: move.nod (did)") == 2 and ref[2] == framed_[2]
    once = laid(messages, "once")
    assert once[1][1].count(trip) == 1 and f"  - your act: {trip} (did, 2 times in a row; before that at 13:10: cut; at 13:11: did)\n" in once[1][1], once[1][1]
    # The entry of 13:12 held nothing else, and the nod is too short to be worth it.
    assert "At 13:12" not in once[1][1] and "At 13:10" in once[1][1] and once[1][1].count("move.nod") == 2 and once[2] == framed_[2]
    assert act("  - your act: note (did)") == ("", "note", "did") and act("  - a door opened") is None and act("  - your act: talk (x") == ("", "talk (x", "")
    assert letters(once) < letters(ref) < letters(framed_) < letters(messages)
    one = {"messages": messages}
    assert repeats(f"seeing: x\nactions:\n- talk: {trip[5:].capitalize()}.", done_already(one)) and not repeats("actions:\n- talk: say hello", done_already(one)) and not repeats("actions: none", done_already(one))

    # A whole run with an invented model, by Reviewer 5's own kinds of moments.
    system = "You are Lamp.\n\n" + fewer_lines.page("was") + f"\n\n{fewer_lines.alike_first.SKILLS[0]} Use one.\n- find: A thing.\n\n{fewer_lines.alike_first.ACTS}nod: Nods."
    found = [{"at": n, "messages": [("system", system), ("user", HEAD + "\n".join([before] * 4)), ("user", newest), ("user", f"Moment {n}.")], "model": "m", "seeing": "a desk",
              "did": frozenset({"a remark", "a note"}) if n % 3 == 1 else frozenset(), "lines": (2 if n % 6 else 1) if n % 3 == 0 else 0, "nobody": n % 3 == 2} for n in range(180)]
    assert len(worth(found)) == 180 and not worth([{**found[0], "messages": [found[0]["messages"][0], *found[0]["messages"][2:]]}])
    keys = {letters(laid(found[0]["messages"], way)) - len(system): way for way in WAYS}

    def model(faults):
        def ask(messages, one):
            sent = sum(len(each["content"]) for each in messages[1:-1])
            way = next(way for way in WAYS if sent == letters(laid(one["messages"], way)[1:-1]))
            acts = ("talk: a new thing", "note: a cup") if one["did"] else ()
            if faults.get(way) == "again" and one["did"]:
                acts = (f"talk: {trip[5:]}", "note: a cup")
            if faults.get(way) == "dull":
                acts = ()
            heard = "" if not one["lines"] else "listening: for me (2):\n" if one["lines"] > 1 else "listening: for me:\n"
            return f"seeing: a desk\n{heard}the mood: still\nawareness: the desk\nattending: thing, the desk\nmy notes: a cup\nwaits for: the air\nactions:" + ("".join(f"\n- {one}" for one in acts) or " none")
        return ask
    assert len(keys) == 4
    fewer_lines.asks = asks
    for faults, best in (({}, "once"), ({"once": "again"}, "ref"), ({"once": "dull", "ref": "again"}, "frame"), (dict.fromkeys(WAYS[1:], "dull"), None)):
        with contextlib.redirect_stdout(io.StringIO()) as out:
            got = verdicts(found, fewer_lines.run(found, model(faults), WAYS))
        assert got == best and trip not in out.getvalue(), (faults, got, out.getvalue()[-900:])
    with contextlib.redirect_stdout(io.StringIO()) as out:
        check(found, 0)
    assert "`once`" in out.getvalue() and trip not in out.getvalue()
    print("ok")


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("record", nargs="?")
    args.add_argument("--day", default="2026-12-31")
    args.add_argument("--from", dest="since", default="09:45")
    args.add_argument("--to", dest="until", default="18:00")
    args.add_argument("--alone")
    args.add_argument("--alone-day", default="2026-12-30")
    args.add_argument("--check", action="store_true")
    args.add_argument("--test", action="store_true")
    args = args.parse_args()
    if args.test:
        return test()
    ms = lambda clock, day: int(datetime.datetime.strptime(f"{day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=with_me.ZONE).timestamp() * 1000)  # noqa: E731
    found, strange = fewer_lines.moments(args.record, ms(args.since, args.day), ms(args.until, args.day))
    if args.alone:
        start = ms("00:00", args.alone_day)
        more, others = fewer_lines.moments(args.alone, start, start + 24 * 60 * 60_000)
        found, strange = fewer_lines.with_alone(found, more), strange + others
    if not found:
        sys.exit(f"NOTHING READ: {strange} not built as we know")
    check(found, strange)
    if args.check:
        return None
    found = worth(found)
    if not found:
        sys.exit("NOTHING TO COUNT: no moment in which it saves enough")
    fewer_lines.asks = asks
    return verdicts(found, fewer_lines.run(found, lambda messages, one: with_me.call(messages, (one["model"] or "").split(" (")[0]), WAYS))


if __name__ == "__main__":
    main()
