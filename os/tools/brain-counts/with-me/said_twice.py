#!/usr/bin/env python3
"""D7, "it told me the same thing twice" (the PM, 8223289540 on #13196): of what the lamp said by itself, how much says the same as something it had said within the hour, and had its models been told that it had?

    python3 -B said_twice.py RECORD --from "2026-12-29 08:00" --to "2026-12-29 18:00" [--words]        RECORD: the folder with `day.*.jsonl`
    python3 -B said_twice.py --test

No model is asked. Counts and clocks alone; `--words` prints both sentences of each case, for whoever reads them on the Mac with the record, and never for GitHub.

- **A remark** is a talk of the thinking's own that was said (`talker`, `ended`, cause `moment`, said). Held against all it had said in the hour before, answers too. An answer that says a thing again is none: they may have asked for it.
- **In other words** (Quiet, #13196): the two share two words that carry them, and half of the shorter one's, each by its first five letters. *"My disk is almost full" and "I'm running out of space, my disk is nearly full" are neither of
  the rows below.* On thirty pairs made up by hand, `PAIRS`, it finds 13 of the 15 that say the same and takes none of the others for it; the two rows below find 2 and 6. English alone. It stands under "perhaps the same thing".
- **It has to find what is known:** on 30 December at 16:38:46, 16:40:42 and 16:47:57 the lamp told of its full disk. Fewer than two of those among the cases, and the count is no good for that day.
- **The same words:** of the words that carry something, 6 in 10 of both together are the same (`what_it_sees.alike`, as for the thoughts). **Perhaps the same thing:** 6 in 10 of the shorter one's stand in the other, three at least.
  *The second is to be read by somebody: "is that a new mug?" and "that mug is still full" have one thing in common and say two.*
- **Had it been told?** Whether five words on end of the earlier sentence stood in what was sent, to the thinking for the thought that wished it, and to the talk that found its words. "Not in the record" where a part of that text is missing.

**Bars, set on 30 December, 21:15, before any run.** By the same words alone, of twenty remarks or more: a fault people hear with 1 in 10 and more; none with 1 in 50 and less.
**The cause,** from five such cases on: "it isn't told", if in half of them and more one of the two models hadn't those words; "it's told, and says it all the same", if both had them in more than half. Fewer: the cases stand there by their clocks, and nothing is said."""
import argparse
import bisect
import datetime
import json
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "qwen")]
import lost_remarks  # noqa: E402
import what_it_sees as sees  # noqa: E402
import with_me  # noqa: E402

HOUR, RUN = 3_600_000, 5
SAME, PERHAPS = "the same words", "perhaps the same thing"
TOLD, NOT_TOLD, MISSING = "told", "not told", "not in the record"


# Words that stand in any remark and carry none.
PLAIN = set("""a about after again all also always am an and any are as at away back be been before bit but by can come could day did do does done down each even ever every few for from get getting go going good got had has
have he hello her here hey hi him his how i if in into is it its just keep know let like little look looking looks lot maybe me might mine more much my need new nice no not now of off oh ok okay on one only or other our out over
own please quite really right say see she should so some something still sure take than thank thanks that the their them then there these they thing think this those though to today too try up us very want was we well were what when
where which while who why will with would yes yet you your yours you're i'm it's that's there's let's don't can't i'll i've we're they're""".split())


def carries(text):
    """The words that carry a remark, each by its first five letters: "filling" and "fills" are one."""
    words = re.findall(r"[^\W\d_]+(?:'[a-z]+)?", text.lower())
    return {word.split("'")[0][:5] for word in words if word not in PLAIN and len(word) > 2}


def in_other_words(one, other):
    a, b = carries(one), carries(other)
    both = len(a & b)
    return both >= 2 and 2 * both >= min(len(a), len(b))


PAIRS = (
    (True, "My disk is almost full, by the way.", "I'm running out of space, my disk is nearly full."),
    (True, "The air's got stuffy in here.", "It's stuffy, the air could do with an open window."),
    (True, "Your tea's getting cold.", "Don't forget your tea, it's cold by now."),
    (True, "Time for a stretch, you've sat a while.", "You've sat for ages. A stretch would do you good."),
    (True, "My head's stuck, it won't turn.", "Something holds my head, I can't turn it."),
    (True, "Have a sip of water?", "A sip of water would be good now."),
    (True, "It's raining outside, take an umbrella.", "Rain again. An umbrella wouldn't hurt."),
    (True, "Your meeting starts at three.", "The meeting at three starts soon."),
    (True, "I like that blue cup.", "That's a pretty blue cup you have there."),
    (True, "The light's low, shall I turn it brighter?", "It's getting dark, I could turn brighter light on."),
    (True, "You look tired, take a rest.", "Tired? A short rest might help."),
    (True, "There's a new plant on the desk!", "Is that plant on the desk new?"),
    (True, "The door slammed, was that the wind?", "That was the wind and the door, I think."),
    (True, "It's late, time for bed.", "Bed soon? It's getting late."),
    (True, "My camera can't see a thing.", "I can't see, something's wrong with my camera."),
    (False, "Your tea's getting cold.", "The air's got stuffy in here."),
    (False, "I like that blue cup.", "There's a new plant on the desk!"),
    (False, "Good morning, Ana!", "How was your trip to the sea?"),
    (False, "Welcome back!", "Did the meeting go well?"),
    (False, "That was a long call.", "Your meeting starts at three."),
    (False, "Is that a new jacket?", "You look tired, take a rest."),
    (False, "What are you reading?", "What are you drawing there?"),
    (False, "The sun's out at last.", "It's raining outside, take an umbrella."),
    (False, "Bless you!", "That sounded like a good laugh."),
    (False, "You've got a visitor.", "Time for a stretch, you've sat a while."),
    (False, "Those headphones look comfy.", "The headphones are off, so I'll say hi."),
    (False, "Your red pen rolled off the desk.", "That red book looks heavy."),
    (False, "Lunch smells good.", "Did you have lunch with Ben?"),
    (False, "I heard thunder.", "I heard somebody at the door."),
    (False, "A bird sat at the window.", "The window's open, it's cold."),
)


def plain(text):
    return re.findall(r"[a-z0-9]+", re.sub(r"\[[^\]]*\]", " ", (text or "").lower()).replace("'", ""))


def how_alike(one, other, words="", others=""):
    if sees.alike(one, other):
        return SAME
    short = min(len(one), len(other))
    return PERHAPS if short >= 3 and len(one & other) >= 0.6 * short or in_other_words(words, others) else None


def stands_in(words, texts):
    """Whether five of `words` on end stand in one of `texts`; a shorter sentence as a whole."""
    if texts is None:
        return MISSING
    run = min(RUN, len(words))
    held = [" " + " ".join(plain(text)) + " " for text in texts if text is not None]
    if run and any(" " + " ".join(words[at:at + run]) + " " in text for at in range(len(words) - run + 1) for text in held):
        return TOLD
    return MISSING if None in texts or not texts else NOT_TOLD


def record(folder):
    """([(ms, id, cause, cause_id, its words)] of all it said, {id: [the texts sent for it]} of talk and thinking)"""
    parts, said, sent = {}, [], {}
    for row in with_me.rows(folder):
        what, facts = row.get("what"), row.get("facts") or {}
        if what == "part":
            parts[row["is"]] = row["text"]
        elif what == "asked" and row.get("by") in ("talker", "stream"):
            sent.setdefault(row["id"], []).extend(with_me.told(one.get("content"), parts) for one in with_me.of(row, "words", "messages") or [])
        elif what == "ended" and row.get("by") == "talker" and facts.get("said") is True and with_me.of(row, "words", "sent"):
            said.append((row["at_ms"], row["id"], facts.get("cause"), facts.get("cause_id"), row["words"]["sent"]))
    return sorted(said), sent


def count(said, sent, since, until):
    """(how many remarks, [(ms, how alike, minutes since, what the earlier was, told the thinking, told the talk, words, earlier words)]), each remark with the likest, and of those the newest."""
    bags, when, remarks, out = [sees.bag(one[4]) for one in said], [one[0] for one in said], 0, []
    for n, (at, name, cause, cause_id, words) in enumerate(said):
        if cause != "moment" or not since <= at < until:
            continue
        remarks += 1
        before = range(bisect.bisect_left(when, at - HOUR), n)
        # Its own sentence is told once: a talk that goes on under its first id is one.
        found = [(how, m) for m in before if said[m][1] != name for how in [how_alike(bags[n], bags[m], words, said[m][4])] if how]
        if not found:
            continue
        how, m = max(found, key=lambda one: (one[0] == SAME, one[1]))
        earlier = plain(said[m][4])
        out.append((at, how, (at - when[m]) / 60_000, "a remark" if said[m][2] == "moment" else "an answer",
                    stands_in(earlier, sent.get(lost_remarks.step(cause_id))), stands_in(earlier, sent.get(name)), words, said[m][4]))
    return remarks, out


def verdict(remarks, same):
    if remarks < 20:
        return "too few remarks to say"
    out = "a fault people hear" if len(same) * 10 >= remarks else "no fault" if len(same) * 50 <= remarks else "now and then, between the bars"
    if len(same) < 5:
        return out + " · too few cases for a cause"
    known = [one for one in same if MISSING not in one[4:6]]
    if len(known) < 5:
        return out + " · what it was told isn't in the record"
    blind = sum(NOT_TOLD in one[4:6] for one in known)
    return out + (" · it isn't told" if blind * 2 >= len(known) else " · it's told, and says it all the same")


def show(remarks, found, words=False):
    same = [one for one in found if one[1] == SAME]
    print(f"{remarks} remarks of its own; {len(same)} in the same words as something within the hour, {len(found) - len(same)} perhaps the same thing\n")
    for how in (SAME, PERHAPS):
        those = [one for one in found if one[1] == how]
        if not those:
            continue
        print(f"**{how}** · after a remark {sum(one[3] == 'a remark' for one in those)}, after an answer {sum(one[3] == 'an answer' for one in those)} · within 5 min {sum(one[2] <= 5 for one in those)}, 20 min {sum(one[2] <= 20 for one in those)}\n")
        print("| had the earlier words before it | the thinking, as it wished it | the talk, as it found the words |\n|---|---:|---:|")
        for told in (TOLD, NOT_TOLD, MISSING):
            print(f"| {told} | {sum(one[4] == told for one in those)} | {sum(one[5] == told for one in those)} |")
        print()
        for at, _, minutes, after, thinking, talk, now, then in those:
            clock = datetime.datetime.fromtimestamp(at / 1000, with_me.ZONE).strftime("%d. %H:%M:%S")
            print(f"  {clock}  {minutes:4.1f} min after {after} · the thinking {thinking} · the talk {talk}" + (f"\n      now:  {now}\n      then: {then}" if words else ""))
        print()
    said = verdict(remarks, same)
    # By the very words alone a thing said again in others would pass for no fault.
    if remarks >= 20 and len(same) * 10 < remarks <= len(found) * 10:
        said += " · with those in other words it would be one: they want reading"
    print(f"**{said}**")
    return said


def test():
    right = [in_other_words(one, other) for _, one, other in PAIRS]
    assert (sum(right[:15]), sum(right[15:])) == (13, 0) and [same for same, *_ in PAIRS] == [True] * 15 + [False] * 15
    bag = sees.bag
    assert how_alike(bag("My disk is almost full, by the way."), bag("I'm running out of space, my disk is nearly full."), "My disk is almost full, by the way.", "I'm running out of space, my disk is nearly full.") == PERHAPS
    found = [(0, PERHAPS, 1, "a remark", TOLD, TOLD, "", "")] * 3
    assert show(30, found).endswith("they want reading") and not show(31, found).endswith("they want reading")
    minute = 60_000

    def day(folder, told_thinking, told_talk, lines, answer_first=False):
        """`lines`: [(minute, words)], each a remark wished for by a thought of its own."""
        rows, before = [], None
        for n, (at, words) in enumerate(lines):
            name, thought, cause = f"d-{n}", f"r-{n}", "line" if answer_first and n == 0 else "moment"
            sees_it = lambda told: "A moment. " + (f"You said: \"{before}\", 3 min ago." if told and before else "Nothing.")
            rows += [{"by": "stream", "what": "part", "is": f"p-{n}", "text": sees_it(told_thinking)},
                     {"by": "stream", "what": "asked", "id": thought, "at_ms": at * minute, "facts": {"cause": "clock", "round": 1}, "words": {"messages": [{"role": "user", "content": {"part": f"p-{n}"}}]}},
                     {"by": "talker", "what": "asked", "id": name, "at_ms": at * minute + 1, "facts": {"cause": cause, "cause_id": f"{thought}-0"}, "words": {"messages": [{"role": "system", "content": sees_it(told_talk)}]}},
                     {"by": "talker", "what": "ended", "id": name, "at_ms": at * minute + 2, "facts": {"cause": cause, "cause_id": f"{thought}-0", "said": True}, "words": {"sent": words}}]
            before = words
        pathlib.Path(folder, "day.1.jsonl").write_text("".join(json.dumps(row) + "\n" for row in rows))
        return count(*record(folder), 0, 10_000 * minute)
    mug, cat, rain = "[curious] That blue mug by the keyboard looks brand new!", "Your cat just jumped onto the windowsill again.", "It has started raining outside, bring an umbrella."
    with tempfile.TemporaryDirectory() as folder:
        remarks, found = day(folder, True, False, [(1, mug), (4, cat), (6, "Is that blue mug by the keyboard brand new?"), (9, rain)])
        # The two between have pushed the mug out of what is told: only the last thing said stands there.
        assert remarks == 4 and [(one[1], round(one[2]), one[3], one[4], one[5]) for one in found] == [(SAME, 5, "a remark", NOT_TOLD, NOT_TOLD)], found
        remarks, found = day(folder, True, False, [(1, mug), (4, mug), (70, mug)], answer_first=True)
        assert remarks == 2 and [(one[1], one[3], one[4], one[5]) for one in found] == [(SAME, "an answer", TOLD, NOT_TOLD)], found            # and after an hour it may say it again
        remarks, found = day(folder, True, True, [(1, mug), (3, "The brand new blue mug by the keyboard is still full, and it was full an hour ago, when Ben went out for lunch.")])
        assert [one[1] for one in found] == [PERHAPS], found
        assert not day(folder, True, True, [(1, mug), (3, cat), (5, rain)])[1]
        # A part that isn't in the record: nobody knows, and it isn't "not told".
        day(folder, False, True, [(1, mug), (4, mug)])
        path = pathlib.Path(folder, "day.1.jsonl")
        path.write_text("".join(row + "\n" for row in path.read_text().splitlines() if '"part", "is"' not in row))
        assert [(one[4], one[5]) for one in count(*record(folder), 0, 10_000 * minute)[1]] == [(MISSING, TOLD)]
        many = [(5 * n, f"{word} is lying on the {word} table over there") for n, word in enumerate("apple pear plum fig lime date kiwi mango peach melon grape lemon cherry quince guava papaya".split())]
        same = [(100 + 5 * n, mug) for n in range(9)]
        assert show(*day(folder, True, True, many + same)) == "a fault people hear · it's told, and says it all the same"
        assert show(*day(folder, True, False, many + same)) == "a fault people hear · it isn't told"
        assert show(*day(folder, True, True, many)) == "too few remarks to say"
    fresh = [(0, SAME, 1, "a remark", TOLD, TOLD, "", "")]
    assert verdict(100, fresh * 2) == "no fault · too few cases for a cause" and verdict(100, fresh * 5).startswith("now and then")
    assert verdict(50, [(*fresh[0][:4], MISSING, TOLD, "", "")] * 6).endswith("isn't in the record")
    print("ok")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="since")
    given.add_argument("--to", dest="until")
    given.add_argument("--words", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.strptime(clock, "%Y-%m-%d %H:%M").replace(tzinfo=with_me.ZONE).timestamp() * 1000)
    show(*count(*record(given.record), ms(given.since), ms(given.until)), words=given.words)


if __name__ == "__main__":
    main()
