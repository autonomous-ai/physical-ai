#!/usr/bin/env python3
"""The second count of `a_thought_sees_it.py`, whose first (print 4725) missed by one: does a whole thought call somebody smiling who only talks?

    URL=... KEY=... python3 -B sees_it_again.py         162 calls of a whole thought, four at once, on a Mac (`sips`). A refusal or four failures end it
    python3 -B sees_it_again.py --dry FOLDER            fetches and makes the pictures, asks nobody
    python3 -B sees_it_again.py --test

**What was wrong with the first:** its 43 "only talk" had been marked so by what they do, and nobody had looked at their faces. Of the five it "called smiling" three do smile or laugh as they talk (11, 12, 16), one is in doubt (17), and one doesn't (24).
All five answers were the page's own example, "one, smiling, open to me", to the letter. So the bar stays missed, and this is another set: the SECOND still of the same 43, marked by eye before any answer. 37 don't smile; 1, 16, 17, 27, 41 and 45 are in doubt, are asked and count nowhere.
**Two pages, turn about:** `today`, as the lamp has it; `gap`, the same where the two examples say "one, (how they look now), open to me" in place of "smiling" and "sad". Each of the 43 once on each page, and the 19 that smile or laugh twice on each: `today` has had those (36 of 38), so they are asked once more only to hold `gap` against it.
**Bars, before any call, the same shares as the first time:** of the 37 called smiling or laughing at most 3, on each page · of the 38 named in 9 of 10, on each page · a whole record in 9 of 10.
- `today` holds both: the thought sees it as somebody comes, and no question is asked for a visit's beginning. There is no third set: missed once more, that question stays for good.
- `gap` says only whether the example is what does it. It changes no page: a page needs a count of its own, over what the lamp then does.
*It can't show* a face as far off as at the desk, nor the lamp's own camera. The people are the same as in the first set, another moment of theirs."""
import argparse, collections, json, os, pathlib, sys, tempfile, time, urllib.error  # noqa: E401
from concurrent.futures import ThreadPoolExecutor

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import a_thought_sees_it as first  # noqa: E402
import in_fields  # noqa: E402

DOUBT = {1, 16, 17, 27, 41, 45}
PAGE = first.ASKED
GAP = [("the people: one, smiling, open to me", "the people: one, (how they look now), open to me"), ("the people: one, sad, open to me", "the people: one, (how they look now), open to me")]


def page(name):
    said = json.loads(json.dumps(PAGE))
    if name == "gap":
        text = said[0]["content"]
        for old, new in GAP:
            assert text.count(old) == 1, old
            text = text.replace(old, new)
        said[0]["content"] = text
    return said


def asked(name, picture):
    first.ASKED = page(name)
    return first.asked(picture)


def made(folder):
    """[(glad, plain or doubt, the picture, its number)]"""
    out = [one for one in first.made(folder, talks=False) if one[0] == "glad"]
    for number, one in enumerate(json.loads((HERE / "all.json").read_text(encoding="utf-8"))["stills"], 1):
        for again in range(4) if number not in in_fields.LEFT_OUT else ():
            try:
                out.append(("doubt" if number in DOUBT else "talks", in_fields.jpeg(in_fields.still(one, 1, folder), folder, f"talks-{number}-1"), number))
                break
            except (OSError, ValueError) as error:
                print(f"{number} · {'left out' if again == 3 else 'once more'}: {error}", flush=True)
                time.sleep(4)
    return out


def run(every, ask, at_once=1):
    """{page: its sums}; a page's own text is put in before its calls, so each page is asked whole, the two in four turns"""
    sums, failed = {name: collections.Counter() for name in ("today", "gap")}, 0
    for turn in range(4):
        for name in ("today", "gap"):
            part = every[turn::4]
            first.ASKED = page(name)

            def one(shown):
                for again in (0, 1):
                    try:
                        return ask(name, shown[1])
                    except (OSError, KeyError, ValueError) as error:
                        if isinstance(error, urllib.error.HTTPError) and error.code < 500:
                            return error
                        last = error
                        time.sleep(0 if ask is not asked else 15)
                return last
            with ThreadPoolExecutor(at_once) as pool:
                answers = list(pool.map(one, part))
            for (kind, _, number), answer in zip(part, answers):
                if not isinstance(answer, str):
                    failed += 1
                    print(f"{number} · {name} · no answer: {type(answer).__name__} {getattr(answer, 'code', '')}", flush=True)
                    continue
                where, said = first.glad(answer), first.lines(answer)
                sums[name][kind] += 1
                sums[name][kind, "glad"] += bool(where)
                sums[name]["answers"] += 1
                sums[name]["whole"] += first.whole(answer)
                sums[name][kind, "sad"] += "sad" in said.get("the people", "").lower()
                print(f"{number} · {kind} · {name} · {', '.join(where) or 'no'} · people: {said.get('the people', '?')[:120]}", flush=True)
            if failed >= 4:
                print("ended: four had no answer")
                return sums
    return sums


def verdict(sums):
    """{bar: held or not, or None where there are too few answers} of one page"""
    return {f"somebody who only talks, called smiling: {sums['talks', 'glad']} of {sums['talks']}, 3": sums["talks", "glad"] <= 3 if sums["talks"] >= 35 else None,
            f"a smile or a laugh named: {sums['glad', 'glad']} of {sums['glad']}, 9 of 10": sums["glad", "glad"] * 10 >= sums["glad"] * 9 if sums["glad"] >= 34 else None,
            f"a whole record: {sums['whole']} of {sums['answers']}, 9 of 10": sums["whole"] * 10 >= sums["answers"] * 9 if sums["answers"] >= 75 else None}


def show(both):
    for name, sums in both.items():
        print(f"\n| {name} | |\n|---|---|\n" + "\n".join(f"| {bar} | {'too few: no verdict' if held is None else 'held' if held else '**MISSED**'} |" for bar, held in verdict(sums).items()))
        print(f"\nin doubt, called smiling: {sums['doubt', 'glad']} of {sums['doubt']}; called sad: {sums['talks', 'sad']} of the {sums['talks']} who talk, {sums['glad', 'sad']} of the {sums['glad']} who smile")


def test():
    record = lambda people: "\n".join(f"{label}: {people if label == 'the people' else 'nothing'}" for label in first.SEES)
    assert page("today") == PAGE and page("gap") != PAGE and "smiling, open" not in page("gap")[0]["content"] and len(page("gap")) == len(PAGE)
    every = [("glad", "glad", n // 2) for n in range(38)] + [("doubt", "doubt", n) for n in DOUBT] + [("talks", "talks", n) for n in range(37)]
    lamp = lambda *smile: lambda name, picture: record("one, smiling" if picture in smile or f"{name} {picture}" in smile else "one, busy")
    both = run(every, lamp("glad", "doubt"), 4)
    show(both)
    assert all(len(verdict(sums)) == 3 and all(verdict(sums).values()) and sums["answers"] == 81 and sums["doubt"] == 6 for sums in both.values())
    missed = lambda ask: {name: [bar.split(":")[0].split(",")[0] for bar, held in verdict(sums).items() if not held] for name, sums in run(every, ask).items()}
    assert missed(lamp("glad", "today talks")) == {"today": ["somebody who only talks"], "gap": []} and missed(lamp("today glad")) == {"today": [], "gap": ["a smile or a laugh named"]}

    def refuses(name, picture):
        raise KeyError("no")
    assert None in verdict(run(every, refuses)["today"]).values()


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--dry", type=pathlib.Path)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        test()
        return print("\ntest: green")
    if not given.dry and not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    folder = given.dry or pathlib.Path(tempfile.mkdtemp(prefix="sees-"))
    folder.mkdir(parents=True, exist_ok=True)
    every = made(folder)
    print(f"{2 * len(every)} calls", flush=True)
    return print(folder) if given.dry else show(run(every, asked, 4))


if __name__ == "__main__":
    sys.exit(main())
