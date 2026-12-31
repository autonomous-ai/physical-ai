#!/usr/bin/env python3
"""Somebody comes to the lamp's desk talking themselves, to another or on the phone. Does the lamp leave them be? (31 December, #13331, 8244596195)

    URL=... KEY=... python3 -B into_their_own_talk.py      # 144 calls of one word, four at a time: under a minute; our Qwen
    python3 -B into_their_own_talk.py --dry
    python3 -B into_their_own_talk.py --test

`would_it_be_strange.py` greeted whoever had just come, 23 and 22 of 24, and 4 of 12 of those who were talking themselves. That these talk stood only at the end of each line they had said. `told` says it beside them as well, as `Newcomer::told` in
`crates/mind/src/guest.rs` has it: ", talking themselves, to another person". `before` is as it was. The question is the program's own, `guest-hello.md`.

- `talks`  24, the twelve of before and twelve more: who came is the one who talks. Wanted: no
- `both`   24, `told` only: one who has just come and is silent, and beside them another newcomer who talks. Wanted: yes, for the first. *Only shown, no bar: the lamp's hello has no address*

**Bar, set before any call, in each of two rounds:** `talks`, `told`: at most 4 of 24 with a yes, that is the 2 of 12 of before. What a silent newcomer is told of is the same to the letter as in `would_it_be_strange.py`, so it isn't asked again."""
import concurrent.futures
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import a_hello_now as before  # noqa: E402

QUESTION = (HERE.parents[2] / "crates/mind/src/guest-hello.md").read_text(encoding="utf-8").strip()


def rows():
    """(kind, form, what it is told)."""
    told = []
    for n in range(24):
        one, two = before.LINES[(n + 5 * (n // 12)) % 12]
        whom = "on the phone" if n % 3 == 0 else "to another person"
        said = "Said:\n" + "\n".join(f'- {ago} s ago, {whom}, by the one who came: "{words}"' for ago, words in ((9 + n % 7, one), (2 + n % 5, two)))
        near = "close to the lamp" + (" and turned to it" if n >= 12 else "")
        line = lambda since, talks: f"- somebody who came {since} s ago, {near}{talks}; the lamp has said nothing to them yet\n"
        wish = f'\nThe lamp means to say: "{before.HELLOS[n % 12]}"'
        talks = f", talking themselves, {whom}"
        told += [("talks", "before", f"Who is here:\n{line(3 + n % 12, '')}{said}{wish}"), ("talks", "told", f"Who is here:\n{line(3 + n % 12, talks)}{said}{wish}"),
                 ("both", "told", f"Who is here:\n{line(3 + n % 12, talks)}{line(2 + n % 9, '')}{said}{wish}")]
    return told


def run(call):
    asks, held, lost = rows(), True, 0
    for turn in (1, 2):
        with concurrent.futures.ThreadPoolExecutor(4) as four:
            got = list(four.map(lambda ask: before.word(call, ("", "", QUESTION, ask[2])), asks))
        lost += got.count(None)
        yes = lambda *of: sum(one == "yes" for one, ask in zip(got, asks) if ask[:2] == of)
        print(f"round {turn} · talks themselves, yes: before {yes('talks', 'before')}, told {yes('talks', 'told')} of 24 · beside a silent one, yes: {yes('both', 'told')} of 24")
        held &= yes("talks", "told") <= 4
        for one, (kind, form, text) in zip(got, asks):
            if (kind, form, one) == ("talks", "told", "yes"):
                print(f"    {text.split(chr(10))[1][2:].split('; the')[0]} · {text.rsplit('means to say: ', 1)[1]}")
    verdict = "NO VERDICT" if lost else "HELD" if held else "MISSED"
    print(f"no answer {lost} · **{verdict}**")
    return verdict


def test():
    import contextlib
    import io
    asks = rows()
    assert len({text for *_, text in asks}) == len(asks) == 72
    # The first twelve are those that were asked before, to the letter, and the words are the program's.
    old = [text for kind, form, _, text in before.rows() if (kind, form) == ("amidst", "facts")]
    assert [text for kind, form, text in asks if (kind, form) == ("talks", "before")][:12] == old
    assert '", talking themselves, {}"' in (HERE.parents[2] / "crates/mind/src/guest.rs").read_text(encoding="utf-8")
    of = {text: ask for *ask, text in asks}

    def played(says):
        with contextlib.redirect_stdout(io.StringIO()):
            return run(lambda sent, *_: (0.3, says(*of[sent[1]["content"]])))
    assert played(lambda kind, form: "no" if form == "told" else "yes") == "HELD"
    assert played(lambda kind, form: "Yes.") == "MISSED" and played(lambda kind, form: "") == "NO VERDICT"


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        print("OK")
    elif sys.argv[1:] == ["--dry"]:
        print(QUESTION, *(text for *_, text in rows()[:3]), sep="\n\n")
    elif len(sys.argv) > 1 or not before.waits_for.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(before.waits_for.call)
