#!/usr/bin/env python3
"""The first look in at most 45 words: does the thinking still hear what somebody does, and how they seem? (`first_look.py`, print 4698, HELD for the things; Reviewer 6 on #13331, 31 December, 20:59)

    URL=… KEY=… python3 -B first_look_doing.py     160 calls, four at once, on a Mac (`sips`); it ends at a refusal
    python3 -B first_look_doing.py --from PRINT
    python3 -B first_look_doing.py --test

Twenty stills of `all.json`, in each of which somebody sits and talks, four times by each page, in turns. What counts is what the thinking is told, the first 300 letters. Two words are looked for there: what they do or how they sit
(`DOES`), and their face or how they seem (`SEEMS`). The answers stand in the print whole: the pictures are free, and whoever doubts the lists of words reads them.

**Bars, before any call:** `DOES` in `fits` at most 3 fewer of 80 than in `today`, `SEEMS` the same; and no still where `today` says it all four times and `fits` never. More than 2 of 160 without an answer: no verdict.
**Missed:** the page for a home asks for the doing before the clothes, and is counted again; the page for the test lamp stays till then."""
import argparse, collections, concurrent.futures, os, pathlib, re, sys, tempfile, time, urllib.error  # noqa: E401

import first_look
import in_fields
from first_look import TOLD, WAYS, pages

ROUNDS, AT_ONCE = 4, 4
DOES = re.compile(r"(?i)\b(sit|sits|sitting|seated|stand|stands|standing|talk\w*|speak\w*|look(?:s|ing)? (?:at|to|down|up|away|into|toward\w*|straight|forward|directly|off|ahead)|gaz\w+|fac(?:es|ing)|hold\w*|typ(?:es|ing)|read(?:s|ing)|writ(?:es|ing)|lean\w*|gestur\w+|rais\w+|clasp\w*|rest(?:s|ing)|work(?:s|ing)|listen\w*|wav(?:es|ing))\b")
SEEMS = re.compile(r"(?i)\b(smil\w+|calm\w*|neutral|serious\w*|happ\w+|cheerful\w*|friendly|focus\w*|attentive\w*|engaged|relaxed|thoughtful\w*|content\w*|sad\w*|tired|surprised|concentrat\w+|expression|seems?|seeming|appears?|mood|animated|pleas\w+|curious|frown\w*|mouth)\b")
LINE = re.compile(r"^still · (\d+) · (today|fits) · (\d) · (does|–) · (seems|–) · (\d+) letters · ")


def run(stills, ask):
    page, ended = pages(), []
    jobs = [(n, picture, way, turn) for turn in range(ROUNDS) for n, picture in stills for way in (WAYS if (turn + n) % 2 else WAYS[::-1])]
    print(f"{len(jobs)} calls, {AT_ONCE} at once", flush=True)

    def one(job):
        for wait in (5, 0):
            if ended:
                return None
            try:
                return ask(page[job[2]], job[1])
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
        for (n, _, way, turn), answer in zip(jobs, many.map(one, jobs)):
            seen = in_fields.read(answer or "").get("seen")
            if not seen:
                print(f"{'unread' if answer else 'no answer'}: {n}, {way} {turn}", flush=True)
                continue
            told = seen[:TOLD]
            lines.append(f"still · {n} · {way} · {turn} · {'does' if DOES.search(told) else '–'} · {'seems' if SEEMS.search(told) else '–'} · {len(seen)} letters · {told}|{seen[TOLD:]}")
            print(lines[-1], flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return lines, len(jobs)


def verdict(lines, many=160):
    has, letters = {"does": collections.Counter(), "seems": collections.Counter()}, collections.defaultdict(list)
    for found in filter(None, map(LINE.match, lines)):
        n, way = int(found[1]), found[2]
        letters[way].append(int(found[6]))
        has["does"][n, way] += found[4] == "does"
        has["seems"][n, way] += found[5] == "seems"
    all_ = lambda what, way: sum(count for (_, w), count in has[what].items() if w == way)  # noqa: E731
    lost = {what: [n for (n, way), count in sorted(counts.items()) if way == "today" and count == ROUNDS and not counts[n, "fits"]] for what, counts in has.items()}
    print(f"\n| told, of {many // 2} | today | fits | never any more |\n|---|---:|---:|---|")
    for what, name in (("does", "what somebody does"), ("seems", "their face, how they seem")):
        print(f"| {name} | {all_(what, 'today')} | {all_(what, 'fits')} | {', '.join(map(str, lost[what])) or 'none'} |")
    print("| letters | " + " | ".join(f"{sum(letters[way]) / max(1, len(letters[way])):.0f}" for way in WAYS) + " | |")
    got = sum(map(len, letters.values()))
    if many < 160 or many - got > 2:
        misses = [f"no verdict: {many - got} of {many} without an answer or unread"]
    else:
        misses = [f"{what}: {all_(what, 'today') - all_(what, 'fits')} fewer, {len(lost[what])} never any more" for what in has if all_(what, "fits") < all_(what, "today") - 3 or lost[what]]
    print(f"\n**{'HELD' if not misses else misses[0] if misses[0].startswith('no verdict') else 'MISSED: ' + '; '.join(misses)}**")
    return misses


def test():
    assert DOES.search("Somebody sits at a desk.") and DOES.search("They look into the camera.") and not DOES.search("They look happy.") and not DOES.search("A desk with a sitar, a standard lamp and a holder.".replace("holder", "cup"))
    assert SEEMS.search("Their face looks calm.") and not SEEMS.search("A desk and a chair.")

    def lamp(fault=""):
        def ask(prompt, picture):
            fits = "at most 45" in prompt
            does = "" if fits and (fault == "all" or fault == "one" and picture == 3) else " They talk."
            return "seen: Somebody in blue." + does + ("" if fits and fault == "face" else " They smile.") + ("" if fits else " The wall is white." * 20)
        return ask
    stills = [(n, n) for n in range(1, 21)]
    for fault, word in (("", None), ("all", "does: 80 fewer"), ("one", "1 never"), ("face", "seems: 80 fewer")):
        lines, many = run(stills, lamp(fault))
        misses = verdict(lines, many)
        assert many == 160 and (not misses if word is None else len(misses) == 1 and word in misses[0]), (fault, misses)
    assert verdict(lines[:150])[0].startswith("no verdict")
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--from", dest="printed", type=pathlib.Path)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.printed:
        return verdict(given.printed.read_text(encoding="utf-8").splitlines())
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    with tempfile.TemporaryDirectory() as made:
        folder = pathlib.Path(made)
        stills = [(int(name), picture) for kind, name, picture, _ in first_look.shown(folder) if kind == "somebody"]
        verdict(*run(stills, first_look.asked))


if __name__ == "__main__":
    main()
