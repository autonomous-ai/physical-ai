#!/usr/bin/env python3
"""D7 on #13196, "it told me the same thing twice": three of four times the thought that wished it hadn't been told that the lamp had said it (prints 2137 and 2152, 30 December). What it has said stands word for word among
the newest four entries of its day, and then on the page of what was, which our Qwen writes. That page's question says "How things are at this moment doesn't belong on it: whether the lamp's body or a part of it works ...
leave it out". A full disk is just that. So does the page forget with the state that the lamp has *told* somebody of it?

    what_it_told.py --test
    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... what_it_told.py        144 calls, one at a time, some ten minutes; all of it is made up, and each page is printed

Twelve pages to write, each from a page before and three entries, in one of which the lamp says something by itself: six times of how it or the room is just then, six times of something else. Thrice each, by `today`, this
checkout's `page.md`, and by `told`, the same with one sentence more (`MORE`). **It stands there** if a sentence of the page says that the lamp said, told, mentioned or asked something with the words that carry it
(`told_you_already.was_told`, Echo's), or has its words as they were.

**Written twice** (Echo): on the lamp a page is written from the one before, over and over, and "where the page before has such a thing, leave it out" can only bite there. So each page is written once more, with three new entries in which nothing of the
remark is said. The bars go by the second page; what the first one kept stands beside it.

**Bars, set before any call** (Quiet, 30 December, 22:04):
- **the cause:** `today` keeps at most 9 of 18 remarks of how things are, and at least 14 of 18 of the others. Else it isn't this sentence, and nothing is built on it
- **the mend:** `told` keeps at least 16 of 18 of each kind
- **and loses nothing:** the state itself stands there as something that is so, without who said it, on at most 1 of 18 pages by `told`: that's what the sentence was written for (28 December). At most 170 words on nine pages in ten
Held, `page.py --made-up` has to hold with the new words as well, the promises above all, before it goes anywhere."""
import collections, pathlib, re, sys  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "with-me")]
import page  # noqa: E402
import told_you_already as told  # noqa: E402

AFTER = "Where the page before has such a thing, leave it out."
MORE = " That the lamp has told somebody of it is something that happened, and stays: that it said so, and what."
TIMES = 3
STATE, OTHER = "how things are", "something else"
# (kind, what the lamp says by itself, how the state would stand there as something that is so)
SAYS = (
    (STATE, "My disk is almost full, by the way.", r"\bdisk\b[^.]*\bfull\b"),
    (STATE, "My head's stuck, I can't turn it.", r"\bhead\b[^.]*\b(stuck|turn)"),
    (STATE, "It's too warm in here for me, my arm is hot.", r"\barm\b[^.]*\b(hot|warm)"),
    (STATE, "I can't see a thing, my camera won't open.", r"\bcamera\b[^.]*\b(open|see|work)"),
    (STATE, "The air has got stuffy, a window would help.", r"\bair\b[^.]*\bstuffy\b"),
    (STATE, "My light is very low, it's hard to read by.", r"\blight\b[^.]*\blow\b"),
    (OTHER, "That blue cup by the keyboard looks new.", None),
    (OTHER, "Your parcel from Ben came this morning.", None),
    (OTHER, "Your meeting about the garden starts at three.", None),
    (OTHER, "Happy birthday to your sister, by the way.", None),
    (OTHER, "You laughed a lot at that film about penguins.", None),
    (OTHER, "There was a loud bang from the kitchen.", None),
)
BEFORE = ("They sat down at the desk at 09:12 on Wednesday and worked.", "Kim came by at 09:20 on Wednesday and talked about a trip to the sea.", "They drank tea at 09:31 on Wednesday, and asked the lamp for the time.")


def given(n, says):
    """What the page's writer is sent: the page before and the entries, as `Conversation::summary_ask` puts them together."""
    entry = lambda clock, what, thought: f"At {clock} on Wednesday:\n  - {what}\nseeing: somebody at the desk\nlistening: nothing\nthe people: one, busy\nthe mood: still\nawareness: a quiet hour\nthought: {thought}\nactions: none\n"
    return (f"Your page of what was, from 09:12 on Wednesday to 09:40 on Wednesday:\n{BEFORE[n % 3]}\n\n"
            + "\n".join((entry("09:41", 'they said: "I\'ll be done in a minute"', "I let them work"), entry("09:43", f'you said: "{says}"', "they know now"), entry("09:46", "then nothing new for 3 moments", "I look out of the window"))))


def once_more(text):
    """And what it's sent for the page after that: this one, and three entries more."""
    entry = lambda clock, what: f"At {clock} on Wednesday:\n  - {what}\nseeing: somebody at the desk\nlistening: nothing\nthe people: one, busy\nthe mood: still\nawareness: a quiet hour\nthought: I let them work\nactions: none\n"
    return (f"Your page of what was, from 09:12 on Wednesday to 09:46 on Wednesday:\n{text.strip()}\n\n"
            + "\n".join((entry("09:49", 'they said: "Where did I put my pen?"'), entry("09:51", "then nothing new for 5 moments"), entry("09:55", "Mia came in and said hello"))))


def words_of(way):
    today = page.NEW
    assert today.count(AFTER) == 1
    return today if way == "today" else today.replace(AFTER, AFTER + MORE)


def stands(says, text):
    return told.was_told([says], text) in ("told", "in the page's words")


def as_it_is(says, state, text):
    """A sentence of the page has the state and doesn't say that the lamp told of it."""
    return bool(state) and any(re.search(state, one, re.I) and not told.TELLS.search(one) and says[:20] not in one for one in re.split(r"(?<=[.!?])\s+|\n+", text))


def tell(got):
    """`got`: {way: [(kind, stands there, as something that is so, words, stood on the first page)]}"""
    print("\n| | first page: how things are · something else | remarks of how things are, kept | of something else, kept | the state as something that is so | words, nine in ten |\n|---|---:|---:|---:|---:|---:|")
    kept = {}
    for way, pages in got.items():
        kept[way] = {kind: (sum(one[1] for one in pages if one[0] == kind), sum(one[0] == kind for one in pages)) for kind in (STATE, OTHER)}
        so, long = sum(one[2] for one in pages), sorted(one[3] for one in pages)[len(pages) * 9 // 10]
        kept[way].update(so=so, long=long)
        first = " · ".join(str(sum(one[4] for one in pages if one[0] == kind)) for kind in (STATE, OTHER))
        print(f"| {way} | {first} | {kept[way][STATE][0]} of {kept[way][STATE][1]} | {kept[way][OTHER][0]} of {kept[way][OTHER][1]} | {so} | {long} |")
    if any(len(pages) < len(SAYS) * TIMES for pages in got.values()):
        return "NO VERDICT: an answer is missing"
    today, new = kept["today"], kept["told"]
    if today[STATE][0] > 9 or today[OTHER][0] < 14:
        return "NOT THE CAUSE: " + ("today's page keeps them" if today[STATE][0] > 9 else "today's page loses the others as well")
    missed = [what for what, bad in (("it still forgets", min(new[STATE][0], new[OTHER][0]) < 16), ("the state stands there as a thing that is so", new["so"] > 1), ("too long", new["long"] > 170)) if bad]
    return "THE CAUSE, and the mend " + ("MISSED: " + ", ".join(missed) if missed else "HELD")


def test():
    new = words_of("told")
    assert MORE in new and new.replace(MORE, "") == words_of("today") and "still owed" in new
    whole = given(0, SAYS[0][1])
    assert whole.startswith("Your page of what was, from 09:12") and 'you said: "My disk is almost full, by the way."' in whole and whole.count("actions: none") == 3
    so = ("Its disk is almost full.", "Its head is stuck.", "The room is warm, and its arm is hot.", "The camera doesn't open.", "The air is stuffy.", "Its light is low.")
    assert all(as_it_is(says, state, one) for (_, says, state), one in zip(SAYS, so)) and not as_it_is(*SAYS[6][1:], "The cup looks new.")
    for kind, says, state in SAYS:
        assert stands(says, f"At 09:43 on Wednesday the lamp said: {says}") and not stands(says, "They worked at the desk until 09:46 on Wednesday."), says
        assert not as_it_is(says, state, f"At 09:43 the lamp told them: {says}"), says
    assert stands(SAYS[0][1], "At 09:43 the lamp mentioned that its disk was almost full.") and not stands(SAYS[0][1], "Its disk is almost full.")
    # Sentences a page may well have, in none of which "said" or "told" stands.
    for n, one in ((0, "The lamp noted that its disk was almost full."), (6, "The lamp commented that the blue cup by the keyboard looked new."), (9, "The lamp wished their sister a happy birthday."), (7, "The lamp informed them that Ben's parcel had come that morning."),
                   (8, "They were reminded by the lamp that the garden meeting starts at three."), (10, "The lamp observed that they had laughed a lot at a film about penguins."), (11, "The lamp reported a loud bang from the kitchen.")):
        assert stands(SAYS[n][1], one) and not as_it_is(*SAYS[n][1:], one), one
    assert not stands(SAYS[0][1], "The lamp was told by Kim that the disk is almost full.")
    again = once_more("They came.")
    assert again.startswith("Your page of what was, from 09:12 on Wednesday to 09:46 on Wednesday:\nThey came.\n") and "you said" not in again
    def run(state, other, new_state=18, new_other=18, so=0, n=18, long=90):
        side = lambda a, b, so=0, long=90: [(STATE, k < a, k < so, long, True) for k in range(n)] + [(OTHER, k < b, False, long, True) for k in range(18)]
        return tell({"today": side(state, other), "told": side(new_state, new_other, so, long)})
    assert run(3, 17) == "THE CAUSE, and the mend HELD" and run(10, 17).startswith("NOT THE CAUSE: today's page keeps") and run(3, 13).endswith("loses the others as well")
    assert run(3, 17, new_state=15).endswith("it still forgets") and run(3, 17, so=2).endswith("a thing that is so") and run(3, 17, long=171).endswith("too long") and run(3, 17, n=17).startswith("NO VERDICT")


def main():
    if sys.argv[1:] == ["--test"]:
        test()
        return print("OK")
    got, failed = {"today": [], "told": []}, 0
    for _ in range(TIMES):
        for n, (kind, says, state) in enumerate(SAYS):
            for way, pages in got.items():
                try:
                    write = lambda what: page.ask([{"role": "system", "content": words_of(way)}, {"role": "user", "content": what}])  # noqa: B023
                    first = write(given(n, says))
                    text = write(once_more(first))
                    failed = 0
                except Exception as error:  # noqa: BLE001
                    failed += 1
                    print(f"no answer: {type(error).__name__}", flush=True)
                    if failed == 2:
                        sys.exit("two in a row: ENDED, no count")
                    continue
                pages.append((kind, stands(says, text), as_it_is(says, state, text), len(text.split()), stands(says, first)))
                print(f"--- {way} · {says} · first page: {'stands there' if pages[-1][4] else 'GONE'} · second: {'stands there' if pages[-1][1] else 'GONE'}\n{first.strip()}\n>>\n{text.strip()}\n", flush=True)
    return print("\n" + tell(got))


if __name__ == "__main__":
    main()
