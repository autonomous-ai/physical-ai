#!/usr/bin/env python3
"""The form of `near` that has held, on ten pictures with people further back that no wording had been seen on: chosen by print 4650's ten, it might fit just those.

    URL=… KEY=… python3 -B near_unseen.py --words desk|reach|nearest       20 calls
    URL=… KEY=… python3 -B near_unseen.py --words reach --behind            20 calls
    python3 -B near_unseen.py --test
`--place last|itself`: where the line stands, as in `near_or_not.py`.

Each alone and beside an older one, as in `near_or_not.py`. **Bar, 31 December, 12:00, before any call:** at most 2 of 10 that aren't "no", each way of asking.

**`--behind`:** ten others, of somebody close by whose own face isn't to be seen, so that the eyes wouldn't find them either: the one real miss of `reach` in print 4653 was such a one. In n01, n05 and n08 others are in the picture too. **Bar, 31 December, 12:30, before any call:** at most 2 of 10 that aren't "yes", each way of asking. *Beside an older picture they sit there already in the older one; how they came it can't show.*"""
import argparse
import json
import pathlib
import tempfile

import about_to_hurt as hurt
import near_or_not as near


SETS = {"no": "ten more further back", "yes": "close by, from behind"}


def run(shown, ask, wanted="no"):
    page, wrong = near.pages("near"), {}
    for form in near.FORMS:
        wrong[form] = 0
        for n, (darker, now) in enumerate(shown, 1):
            its = (now,) if form == "alone" else (darker, now)
            try:
                text = ask(*near.asks(page, its))
            except OSError as error:
                text = f"(no answer: {type(error).__name__})"
            says = near.is_near(text)
            wrong[form] += says != wanted
            print(f"{'unseen' if wanted == 'no' else 'behind'} · n{n:02} · {form} · {says} · {'' if says == wanted else (hurt.line_of(text, 'seen') or text)[:300]}", flush=True)
    print("\n" + " · ".join(f"{form}: {n} of {len(shown)} wrong or unread" for form, n in wrong.items()) + f"\n**`{near.WORDS[0]}`: {'held' if len(shown) == 10 and max(wrong.values()) <= 2 else 'MISSED'}**")
    return wrong


def test():
    every = json.loads((hurt.HERE / "near.json").read_text(encoding="utf-8"))
    urls = [one["url"] for name in ("pictures", *SETS.values()) for one in every[name]]
    assert all(len(every[name]) == 10 for name in SETS.values()) and len(set(urls)) == len(urls) == 61
    for words in near.LINES:
        near.WORDS[0] = words
        said = iter(["near: no, further back"] * 8 + ["near: yes"] * 2 + ["near: no"] * 7 + ["near: yes", "x", "near: no"])
        assert run([("a", "b")] * 10, lambda *_: next(said)) == {"alone": 2, "beside": 2}
        said = iter(["near: yes, in reach"] * 9 + ["near: no"] + ["near: yes"] * 7 + ["near: no", "x", "near: no, nobody"])
        assert run([("a", "b")] * 10, lambda *_: next(said), "yes") == {"alone": 1, "beside": 3}
    print("\ntest: green")


if __name__ == "__main__":
    given = argparse.ArgumentParser()
    given.add_argument("--words", choices=near.LINES)
    given.add_argument("--place", choices=near.PLACES, default="seen")
    given.add_argument("--behind", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
    elif not given.words:
        raise SystemExit(__doc__)
    else:
        near.WORDS[0], near.PLACE[0], wanted = given.words, given.place, "yes" if given.behind else "no"
        with tempfile.TemporaryDirectory() as made:
            files = [hurt.pictures.fetched(one, pathlib.Path(made)) for one in json.loads((hurt.HERE / "near.json").read_text(encoding="utf-8"))[SETS[wanted]]]
            run([(near.jpeg(file, darker=True), near.jpeg(file)) for file in files], hurt.asked, wanted)
