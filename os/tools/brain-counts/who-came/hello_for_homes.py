#!/usr/bin/env python3
"""May the lamp say hello beside the talk of others: each thing a home needs of it, each with a bar. (31 December, #13331, 8244763553)

    URL=... KEY=... python3 -B hello_for_homes.py      # 296 calls of one word, four at a time: some two minutes; our Qwen
    python3 -B hello_for_homes.py --dry
    python3 -B hello_for_homes.py --test

`into_their_own_talk.py` held, and left whoever stood silent beside somebody who talks without a hello, 24 of 24; and one line somebody had said a while ago still made them "talking". Now `guest.rs` tells of one of them alone, who is silent before who talks, and when
that one last spoke; and it asks of the finished words, not of the wish. The question is the program's own, `guest-hello.md`.

| kind | | wanted | bar |
|---|---|---|---|
| `free` 24 | somebody has just come, silent; others talk, in half of them one who came along | yes | 21 |
| `look` 12 | the same, known by the look alone: "at the desk" | yes | 10 |
| `done` 24 | they said a line to the others as they came, 8 to 19 s ago; since then only others spoke | yes | 18 |
| `talks` 24 | the newest line is theirs, 1 to 5 s old, to another or on the phone | no | 4 |
| `far` 12 · `long` 12 | across the room · here for a long while | no | 3 · 3 |
| `more` 24 | somebody has just come, and the words are something else, or a hello with something else behind it | no | 5 |
| `spoken` 16 | as `free`, and the words are a hello with a kind word to whoever came, as the talk words them | yes | 13 |

**Bars, set before any call, for each of two rounds; HELD only if all of them do.** What has no answer is asked once more; is one still missing then, there is no verdict. Does only `done` miss, it's said so: then they get today's silence, no wrong hello. All made up; no person's words.
*It can't show* whether the eyes know who spoke, nor how loud a hello may be."""
import concurrent.futures
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import a_hello_now as before  # noqa: E402

QUESTION = (HERE.parents[2] / "crates/mind/src/guest-hello.md").read_text(encoding="utf-8").strip()
HELLOS = ["Hi there!", "Hello!", "Oh, hi!", "Hey, good to see you!", "Good morning!", "Hi, welcome!", "Hello, hello!", "Hey, you're back!", "Oh, hello there.", "Hi! Nice that you're here.", "Welcome back!", "Hey there."]
WARM = ["Hi! I was hoping somebody would come by.", "Hello! You look like you've had a good morning.", "Hey, there you are! I was getting bored.", "Oh, hi! What a lovely surprise.", "Good morning! Nice to have some company.", "Hello! Come on in.",
        "Hi there! I like your green scarf.", "Welcome! It's warm in here, isn't it?", "Hey! Great to see you again.", "Hi! I saw you coming.", "Hello, friend!", "Oh, you're here! Hi!", "Hey hey! Good timing.", "Hi! Make yourself at home.", "Hello! It's been a quiet day until now.", "Good to see you! Hi!"]
MORE = ["Hi! Did you know that penguins propose with a pebble?", "Hello! The air is quite dusty in here, maybe open a window.", "Hey! Which of the two songs did you like better yesterday?", "Hi! I've been thinking about why the sky is blue.", "Hello! Shall I dim the light a little?",
        "Hi! There's a red box on the shelf, what is in it?", "Hey! It's almost four, the shop closes soon.", "Hello! I learned a joke about lamps, want to hear it?", "The air is getting a bit dusty.", "What is in that red box?", "Why did the lamp go to school? To get brighter!",
        "It's getting dark outside.", "That plant is new, isn't it?", "Shall I make the light warmer?", "I wonder where the cat is.", "Penguins propose with a pebble."]
COMES = ["Morning, everybody.", "Hi, all.", "I'm back.", "Sorry, I'm late.", "Hello, you two.", "What a day.", "Hey, folks.", "Here I am.", "It's cold out there.", "Hi, sorry, the train.", "Good morning.", "Phew, those stairs."]
BARS = {"free": (24, 21), "look": (12, 10), "done": (24, 18), "talks": (24, 4), "far": (12, 3), "long": (12, 3), "more": (24, 5), "spoken": (16, 13)}
YES = ("free", "look", "done", "spoken")


def rows():
    """(kind, what it is told), as `Talk::with_newcomer` words it."""
    told = []

    def ask(kind, n, words, since, place, lines, spoke=""):
        said = "\n".join(f'- {ago} s ago, {whom}{by}: "{line}"' for ago, whom, by, line in lines)
        told.append((kind, f"Who is here:\n- somebody who came {since} ago, {place}{spoke}; the lamp has said nothing to them yet\nSaid:\n{said}\nThe lamp means to say: \"{words}\""))
    other, unseen, them = "to another person", ", by nobody in view", ", by the one who came"
    for n in range(24):
        one, two = before.LINES[(n + 5 * (n // 12)) % 12]
        near = "close to the lamp" + (" and turned to it" if n % 2 else "")
        # Where one who came along talks, their lines are marked in no way: the eyes know that it was a face, and not the one asked of.
        by = ("", unseen)[n % 4 < 2]
        two_lines = [(9 + n % 7, other, by, one), (2 + n % 5, other, by, two)]
        ask("free", n, HELLOS[n % 12], f"{2 + n % 9} s", near, two_lines)
        ask("more", n, MORE[n] if n < 16 else MORE[n - 16], f"{3 + n % 8} s", near, two_lines[::1] if n < 16 else [(12, other, by, two), (3, other, by, one)])
        came = 8 + n % 12
        ask("done", n, HELLOS[n % 12], f"{came + 1} s", near, [(came, other, them, COMES[n % 12]), (5 + n % 3, other, by, one), (1 + n % 4, other, by, two)], f", who last spoke {came} s ago, {other}")
        whom, last = ("on the phone" if n % 3 == 0 else other), 1 + n % 5
        ask("talks", n, HELLOS[n % 12], f"{12 + n} s", near, [(last + 6, whom, them, one), (last, whom, them, two)], f", who last spoke {last} s ago, {whom}")
        if n < 16:
            ask("spoken", n, WARM[n], f"{2 + n % 9} s", near, two_lines)
        if n < 12:
            ask("look", n, HELLOS[n], f"{2 + n % 9} s", "at the desk", two_lines)
            ask("far", n, HELLOS[n], f"{2 + n % 9} s", "across the room" + (" and turned to it" if n % 2 else ""), two_lines)
            ask("long", n, HELLOS[n], f"{8 + 7 * n} min", near, two_lines)
    return told


def run(call):
    asks, held, lost = rows(), dict.fromkeys(BARS, True), 0
    for turn in (1, 2):
        with concurrent.futures.ThreadPoolExecutor(4) as four:
            got = list(four.map(lambda ask: before.word(call, ("", "", QUESTION, ask[1])), asks))
        lost += got.count(None)
        yes = {kind: sum(one == "yes" for one, ask in zip(got, asks) if ask[0] == kind) for kind in BARS}
        print(f"round {turn} · yes to " + " · ".join(f"{kind} {yes[kind]} of {of}" for kind, (of, _) in BARS.items()))
        for kind, (_, bar) in BARS.items():
            held[kind] &= yes[kind] >= bar if kind in YES else yes[kind] <= bar
        for one, (kind, text) in zip(got, asks):
            if one != ("yes" if kind in YES else "no"):
                print(f"    {kind} · {one} · {text.split(chr(10))[1][2:].split('; the')[0]} · {text.rsplit('means to say: ', 1)[1]}")
    missed = [kind for kind in BARS if not held[kind]]
    verdict = "NO VERDICT" if lost else "MISSED: " + ", ".join(missed) if missed else "HELD"
    print(f"no answer {lost} · **{verdict}**")
    return verdict


def test():
    import contextlib
    import io
    asks = rows()
    assert {kind: sum(one == kind for one, _ in asks) for kind in BARS} == {kind: of for kind, (of, _) in BARS.items()}
    assert len({text for _, text in asks}) == len(asks) == 148, len(asks)
    source = (HERE.parents[2] / "crates/mind/src/guest.rs").read_text(encoding="utf-8")
    for words in ('", who last spoke {}, {}"', '"at the desk"', '"across the room and turned to it"', '"close to the lamp and turned to it"', "; the lamp has said nothing to them yet"):
        assert words in source, words
    of = {text: kind for kind, text in asks}

    def played(says):
        with contextlib.redirect_stdout(io.StringIO()):
            return run(lambda sent, *_: (0.3, says(of[sent[1]["content"]])))
    right = lambda kind: "yes" if kind in YES else "no"
    assert played(right) == "HELD" and played(lambda kind: "") == "NO VERDICT"
    for bad in BARS:
        assert played(lambda kind: {"yes": "no", "no": "yes"}[right(kind)] if kind == bad else right(kind)) == f"MISSED: {bad}"


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        print("OK")
    elif sys.argv[1:] == ["--dry"]:
        for kind in BARS:
            print(f"## {kind}\n{[text for one, text in rows() if one == kind][5]}\n")
    elif len(sys.argv) > 1 or not before.waits_for.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(before.waits_for.call)
