#!/usr/bin/env python3
"""The form of `near` that has held, on ten pictures with people further back that no wording had been seen on: chosen by print 4650's ten, it might fit just those.

    URL=… KEY=… python3 -B near_unseen.py --words desk|reach|nearest       20 calls
    python3 -B near_unseen.py --test

Each alone and beside an older one, as in `near_or_not.py`. **Bar, 31 December, 12:00, before any call:** at most 2 of 10 that aren't "no", each way of asking."""
import argparse
import json
import pathlib
import tempfile

import about_to_hurt as hurt
import near_or_not as near


def run(shown, ask):
    page, wrong = near.pages("near"), {}
    for form in near.FORMS:
        wrong[form] = 0
        for n, (darker, now) in enumerate(shown, 1):
            its = (now,) if form == "alone" else (darker, now)
            try:
                text = ask(page[len(its)], hurt.WORDS if len(its) == 2 else "What you see now:", its)
            except OSError as error:
                text = f"(no answer: {type(error).__name__})"
            says = near.is_near(text)
            wrong[form] += says != "no"
            print(f"unseen · n{n:02} · {form} · {says} · {'' if says == 'no' else (hurt.line_of(text, 'seen') or text)[:300]}", flush=True)
    print("\n" + " · ".join(f"{form}: {n} of {len(shown)} wrong or unread" for form, n in wrong.items()) + f"\n**`{near.WORDS[0]}`: {'held' if len(shown) == 10 and max(wrong.values()) <= 2 else 'MISSED'}**")
    return wrong


def test():
    assert len(json.loads((hurt.HERE / "near.json").read_text(encoding="utf-8"))["ten more further back"]) == 10
    for words in near.LINES:
        near.WORDS[0] = words
        said = iter(["near: no, further back"] * 8 + ["near: yes"] * 2 + ["near: no"] * 7 + ["near: yes", "x", "near: no"])
        assert run([("a", "b")] * 10, lambda *_: next(said)) == {"alone": 2, "beside": 2}
    print("\ntest: green")


if __name__ == "__main__":
    given = argparse.ArgumentParser()
    given.add_argument("--words", choices=near.LINES)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
    elif not given.words:
        raise SystemExit(__doc__)
    else:
        near.WORDS[0] = given.words
        with tempfile.TemporaryDirectory() as made:
            files = [hurt.pictures.fetched(one, pathlib.Path(made)) for one in json.loads((hurt.HERE / "near.json").read_text(encoding="utf-8"))["ten more further back"]]
            run([(near.jpeg(file, darker=True), near.jpeg(file)) for file in files], hurt.asked)
