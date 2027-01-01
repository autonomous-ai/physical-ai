#!/usr/bin/env python3
"""Asked for 45 words at the most, the first look at a place leaves out its label `seen:` in 14 of 360 answers (prints 4698, 4707, 4708); by the page before it did so in 0 of 200. Without it `describe.rs` reads nothing, and rightly: "Okay, I've got it. The scene is the
same." was written down as something seen once. So that look is lost. Does another word in the page mend it?

    URL=… KEY=… python3 -B its_label.py            480 calls of our Qwen, four at a time; free pictures, sips on a Mac
    python3 -B its_label.py --from PRINT
    python3 -B its_label.py --test

**fits** is the page of 51cfd257f5, **label** the page of this branch: one sentence another. Forty pictures of desks and other places (`anywhere.json`, 148 things written down by eye before), six times each way.
**Bars, set on 31 December, 21:27, before any call:**
- `label` begins with its label in all 240. *`fits` has to miss it at least four times in the same run, or it says nothing.*
- Nothing is lost: no thing that `fits` names in five of six or more is named by `label` in none; and in all no fewer things than 98 of 100 of what `fits` names.
- No longer than `fits`, by the middle, by more than a tenth.
- At most five of 480 without any answer, else no verdict.
Each answer without its label is printed as it begins: the pictures are free ones with nobody we know, and what it says there decides whether it was the look after all."""
import argparse, collections, concurrent.futures, contextlib, io, pathlib, re, statistics, tempfile, time, urllib.error  # noqa: E401

import first_look as first

WAYS, ROUNDS, AT_ONCE = ("fits", "label"), 6, 4
BEFORE, NOW = "Answer in one line, with its label:", 'Answer in one line, which begins with "seen:", as the next one does:'
LINE = re.compile(r"^(\S+) · (fits|label) · (\d) · (label|none) · (.*?) · (\d+) letters · ([\d.]+) s")


def pages():
    page = (first.OS / "deploy/robots/lamp/thought/describe.md").read_text(encoding="utf-8").strip()
    assert page.count(NOW) == 1 and BEFORE not in page and first.NEW in page, "the page has changed"
    return {"fits": page.replace(NOW, BEFORE), "label": page}


def run(every, ask):
    page, ended = pages(), []
    jobs = [(one, way, n) for n in range(ROUNDS) for at, one in enumerate(every) for way in (WAYS if (n + at) % 2 else WAYS[::-1])]
    print(f"{len(jobs)} calls, {AT_ONCE} at once", flush=True)

    def one(job):
        for wait in (5, 0):
            if ended:
                return None
            began = time.monotonic()
            try:
                return ask(page[job[1]], job[0][2]), time.monotonic() - began
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None
            except (OSError, KeyError, ValueError):
                pass
            time.sleep(wait)
        return None
    lines = []
    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as many:
        for ((_, name, _, things), way, n), got in zip(jobs, many.map(one, jobs)):
            if not got:
                print(f"no answer: {name}, {way} {n}", flush=True)
                continue
            seen = first.in_fields.read(got[0]).get("seen")
            lines.append(f"{name} · {way} · {n} · {'label' if seen else 'none'} · {'; '.join(first.named(seen or '', things))} · {len(got[0])} letters · {got[1]:.1f} s")
            print(lines[-1] + ("" if seen else " · it begins: " + " / ".join(got[0].split("\n"))[:160]), flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return lines


def verdict(lines, many=480):
    names, none, letters, asked = collections.Counter(), collections.Counter(), collections.defaultdict(list), 0
    for name, way, _, has, things, long, _ in (found.groups() for found in map(LINE.match, lines) if found):
        asked += 1
        none[way] += has == "none"
        letters[way].append(int(long))
        for thing in filter(None, things.split("; ")):
            names[name, thing, way] += 1
    lost = sorted(f"{name}: {thing}" for (name, thing, way), n in names.items() if way == "fits" and n >= 5 and not names[name, thing, "label"])
    all_ = {way: sum(n for (_, _, one), n in names.items() if one == way) for way in WAYS}
    middle = {way: statistics.median(letters[way] or [0]) for way in WAYS}
    print("\n| | fits | label |\n|---|---:|---:|")
    for what, by in (("without its label, of 240", none), ("things named, of 888", all_), ("letters, middle", middle)):
        print(f"| {what} | {by['fits']:g} | {by['label']:g} |")
    print("lost: " + ("; ".join(lost) or "none"))
    if many < 480 or many - asked > 5:
        out = f"no verdict: {many - asked} of {many} without an answer"
    elif none["fits"] < 4 and not none["label"]:
        out = "no verdict: `fits` missed its label too seldom"
    else:
        misses = [what for what, missed in ((f"{none['label']} without its label", none["label"]), (f"{len(lost)} lost", lost), ("fewer things", all_["label"] < .98 * all_["fits"]), ("longer", middle["label"] > 1.1 * middle["fits"])) if missed]
        out = "MISSED: " + "; ".join(misses) if misses else "HELD"
    print(f"\n**{out}**")
    return out


def test():
    pages()
    every = [("things", f"p{n}", str(n), [["a cup", "cup|mug"], ["a plant", "plant"]]) for n in range(40)]

    def model(fault=""):
        turns = collections.Counter()

        def ask(page, picture):
            way = "label" if NOW in page else "fits"
            turns[way, picture] += 1
            text = "A cup and a plant."
            if way == "fits" and picture in ("1", "2") and turns[way, picture] < 4 and fault != "never":
                return text
            if way == "label" and picture == "3" and fault in ("label", "lost"):
                return text if fault == "label" else "seen: A cup, and by it something green."
            if way == "label" and fault == "down" and turns[way, picture] == 1:
                raise ValueError
            return "seen: " + text
        return ask
    time.sleep, was = (lambda _: None), time.sleep
    try:
        for fault, want in (("", "HELD"), ("label", "MISSED: 6 without its label; 2 lost"), ("lost", "MISSED: 1 lost"), ("never", "no verdict: `fits` missed its label too seldom")):
            with contextlib.redirect_stdout(io.StringIO()) as out:
                got = verdict(run(every, model(fault)))
            assert got == want, (fault, got, out.getvalue()[-600:])
            assert fault == "never" or "it begins: A cup and a plant." in out.getvalue()
        with contextlib.redirect_stdout(io.StringIO()):
            assert verdict([], 480).startswith("no verdict")
    finally:
        time.sleep = was
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--from", dest="printed", type=pathlib.Path)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.printed:
        return verdict(given.printed.read_text(encoding="utf-8").splitlines())
    with tempfile.TemporaryDirectory() as made:
        every = [one for one in first.shown(pathlib.Path(made)) if one[0] == "things"]
    return verdict(run(every, first.asked))


if __name__ == "__main__":
    main()
