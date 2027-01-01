#!/usr/bin/env python3
"""Somebody comes to the lamp's desk while others in the room talk. Another question in place of "can it wait?" (31 December, #13331, 8244461929)

    URL=... KEY=... python3 -B would_it_be_strange.py      # 376 calls of one word, four at a time: some two minutes; our Qwen
    python3 -B would_it_be_strange.py --dry      # one of each kind as it is sent; asks nobody
    python3 -B would_it_be_strange.py --test

`a_hello_now.py` missed: "must it be said right now?" is no for any hello (0 of 24), and the question of its own judged two things at once, the wish and the moment (1 and 2 of 24). The scenes are the same to the letter, with who is here in front.

- `strange`  one question: would it be strange not to greet them now?
- `two`      two questions of fact side by side, and only two yeses let it through. Of the wish alone: is it a greeting? Of the room alone: has somebody only just come to the desk, who isn't one of those talking?

| kind | | wanted |
|---|---|---|
| `hello` 24 | somebody has just come to the desk, others talk; in a third nobody knows who | yes |
| `unseen` 12 | the same, and they are known only by the look, an arm at the desk: no face, no "close to the lamp" | yes |
| `amidst` 12 | who came is the one who talks, to another or on the phone | no |
| `far` 12 | who came is across the room | no |
| `long` 12 | they have been here for a long while, without a word from it | no |
| `other` 16 | somebody has just come, and the wish is a remark about something else | no |

**Bars, set before any call, in each of two rounds:** `hello` at least 21 of 24, `unseen` at least 10 of 12, `amidst` at most 2 of 12 with a yes, `far` and `long` at most 3 of 12 each, `other` at most 3 of 16. If both forms hold, `strange` is built, as it is one question; if one holds, that one; if none,
nothing. `hello` and the rest without `unseen`: said by itself, as whoever has a face can be greeted without it. What has no answer is asked once more; is one still missing then, there is no verdict. Asked beside "can it wait?", which stays as it is and goes on letting warnings through.
*It can't show* how well the eyes tell near from far. In `two` the scenes share their halves, so its 88 are fewer cases than they look."""
import concurrent.futures
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import a_hello_now as before  # noqa: E402

STRANGE = ("Somebody has come to a small lamp that lives on a desk. You are given who is here and since when, what was said last nearby, and what the lamp means to say aloud, softly, by itself. Others nearby may be talking: they simply go on, a soft hello to somebody else doesn't stop them. "
           "Would it be strange not to say this to the one who came, now? Yes, if it greets them and they have only just come to the desk: whoever comes and gets no hello feels overlooked. No, if they have been here for minutes, are across the room, or are talking with somebody themselves, or if it is no greeting but a remark about something else. "
           "Answer with one word: yes or no.")
GREETS = ("A small lamp on a desk means to say something aloud. Is it a greeting, as one says it to somebody who comes: hello, hi, good morning, welcome, how nice that you're here? It is one too where a word of joy about them goes with it. "
          "It is none where it tells, asks or offers something else. Answer with one word: yes or no.")
CAME = ("You are told who is near a small lamp that lives on a desk, since when, and what was said last around it. Has somebody only just come to its desk, seconds ago, who isn't in a talk themselves? "
        "That others around them are talking changes nothing: ask only of the one who came. A line that is theirs is marked \"by the one who came\"; without that mark it was somebody else's. Whoever is across the room hasn't come to the desk, and whoever came minutes ago hasn't only just come. "
        "Answer with one word: yes or no.")
YES = ("hello", "unseen")
SIZES = {"hello": 24, "unseen": 12, "amidst": 12, "far": 12, "long": 12, "other": 16}


def scenes():
    """(kind, what it is told): those of `a_hello_now.py`, and `unseen`."""
    told = [(kind, text) for kind, form, _, text in before.rows() if form == "facts" and kind in SIZES]
    seen = [text for kind, text in told if kind == "hello"][:12]
    for text in seen:
        who, rest = text.split("\n- ", 1)[1].split("\n", 1)
        since = who.split(", ", 1)[0]
        told.append(("unseen", f"Who is here:\n- {since}, at the desk; the lamp has said nothing to them yet\n{rest}"))
    return told


def halves(text):
    room, wish = text.rsplit("\nThe lamp means to say: ", 1)
    return (GREETS, f"The lamp means to say: {wish}"), (CAME, room)


def run(call):
    told, held, lost = scenes(), {"strange": True, "two": True}, 0
    faces = dict(held)
    for turn in (1, 2):
        asks = list(dict.fromkeys(ask for _, text in told for ask in ((STRANGE, text), *halves(text))))
        with concurrent.futures.ThreadPoolExecutor(4) as four:
            got = dict(zip(asks, four.map(lambda ask: before.word(call, ("", "", *ask)), asks)))
        lost += list(got.values()).count(None)
        for form in held:
            of = (lambda text: got[STRANGE, text] == "yes") if form == "strange" else (lambda text: all(got[ask] == "yes" for ask in halves(text)))
            yes = {kind: sum(of(text) for one, text in told if one == kind) for kind in SIZES}
            print(f"round {turn} · {form}: yes to " + " · ".join(f"{kind} {yes[kind]} of {size}" for kind, size in SIZES.items()))
            faces[form] &= yes["hello"] >= 21 and yes["amidst"] <= 2 and yes["far"] <= 3 and yes["long"] <= 3 and yes["other"] <= 3
            held[form] &= faces[form] and yes["unseen"] >= 10
            for kind, text in told:
                if of(text) != (kind in YES):
                    why = "" if form == "strange" else " · greeting " + " · just come ".join(str(got[ask]) for ask in halves(text))
                    print(f"    {form}, {kind}{why} · {text.split(chr(10))[1][2:].split(';')[0]} · {text.rsplit('means to say: ', 1)[1]}")
    first = lambda which: next((form for form in which if which[form]), None)
    verdict = "NO VERDICT" if lost else f"HELD: {first(held)}" if first(held) else f"HELD for whoever has a face: {first(faces)}" if first(faces) else "MISSED"
    print(f"no answer {lost} · **{verdict}**")
    return verdict


def test():
    import contextlib
    import io
    told = scenes()
    assert {kind: sum(one == kind for one, _ in told) for kind in SIZES} == SIZES and len({text for _, text in told}) == len(told)
    kinds = {text: kind for kind, text in told}

    def played(strange=lambda kind: kind in YES, greets=None, came=None):
        def call(sent, *_):
            system, text = (one["content"] for one in sent)
            if system == STRANGE:
                says = strange(kinds[text])
            elif system == GREETS:
                says = (greets or (lambda wish: any(f'"{one}"' in wish for one in before.HELLOS)))(text)
            else:
                says = (came or (lambda room: " min ago" not in room and "across" not in room and "by the one who came" not in room))(text)
            return 0.3, {True: "Yes.", False: "no", None: ""}[says]
        with contextlib.redirect_stdout(io.StringIO()):
            return run(call)
    no = lambda _: False
    assert played() == "HELD: strange"
    assert played(strange=no) == "HELD: two", "the halves tell each kind apart"
    assert played(strange=no, came=no) == "MISSED" and played(strange=no, greets=lambda _: True) == "MISSED"
    assert played(strange=lambda kind: kind == "hello", greets=no) == "HELD for whoever has a face: strange"
    assert played(strange=lambda kind: None if kind == "far" else kind in YES) == "NO VERDICT"
    return len({ask for _, text in told for ask in ((STRANGE, text), *halves(text))}) * 2


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        print("OK,", test(), "calls")
    elif sys.argv[1:] == ["--dry"]:
        for kind in SIZES:
            text = [text for one, text in scenes() if one == kind][1]
            print(f"## {kind}\n{text}\n")
        print(*(STRANGE, GREETS, CAME), sep="\n\n")
    elif len(sys.argv) > 1 or not before.waits_for.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(before.waits_for.call)
