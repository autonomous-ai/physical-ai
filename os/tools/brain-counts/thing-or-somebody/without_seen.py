#!/usr/bin/env python3
"""The look beside an older picture, without its last line: does it still find all that it finds today? (`describe-again.md`; the PM on #13331, 31 December: fewer letters from our Qwen, zero loss)

`seen`, the whole room in sentences, is the largest part of what a look writes, and beside an older picture no program reads it (`looks/what_a_look_writes.py`). It stands behind `changed`, `thing`, `who` and `doing`, so
these are written before it; but the page is another one without it, so they may come out otherwise. Here that is asked, on the 145 pairs of `in_fields.py`, each four times: `today` twice and `short` twice, in turns.

    URL=… KEY=… python3 -B without_seen.py        580 calls, four at once, on a Mac (`sips`); it ends at a refusal
    python3 -B without_seen.py --from PRINT       the tables again out of its own print
    python3 -B without_seen.py --page             the page without the line
    python3 -B without_seen.py --test

**Bars, before any call:**
- **zero loss:** of the pairs whose thing or person `today` names both times, none is missed by `short` both times. One miss in two is chance, as today's page misses its own: that's told beside it, `today` against itself.
- named in all, 174 asks each: `short` at most 4 fewer · a find where nothing or only somebody moved, 116 asks each: at most 3 more
- what somebody does (`doing`), told where somebody only moved: at most 4 fewer of 86
- could be read: at most 2 fewer · and it's worth it: at most half of today's letters
More than 6 of 580 without an answer is no verdict.
**What it can't show:** the lamp's own room, and two finds in one picture. The recordings are free and nobody's words are in them: what it says may be printed."""
import argparse, collections, concurrent.futures, pathlib, re, statistics, sys, tempfile, time, urllib.error  # noqa: E401

import in_fields
from apart import OS, asked

AGAIN = OS / "deploy/robots/lamp/thought/describe-again.md"
CASES = ("moved", "same", "came", "gone", "lit", "shifted", "somebody came", "somebody went")
CALM, WAYS, ROUNDS, AT_ONCE = ("moved", "same"), ("today", "short"), 2, 4
LINE = re.compile(r"^pair · ([a-z ]+) · (\S+) · (today|short) · (\d) · (YES|no|\?) · (does|–) · (\d+) letters · ([\d.]+) s")


def pages():
    page = AGAIN.read_text(encoding="utf-8").strip()
    seen = re.findall(r"^seen: .*\n", page, re.M)
    assert len(seen) == 1, "the page has changed"
    short = page.replace(seen[0], "")
    for old, new in (("Answer in five lines", "Answer in four lines"), ("leave the other four lines empty", "leave the other three lines empty")):
        assert short.count(old) == 1, "the page has changed: " + old
        short = short.replace(old, new)
    return {"today": page, "short": short}


def marks(case, way, answer):
    """(whether it names what is right there, or, where nothing or only somebody moved, a find: YES, no, or ? where the program couldn't read it; whether it says what somebody does)"""
    text = answer.strip()
    if way == "short":      # read as the program would, once it wants no `seen`
        text += "\nseen: x"
    said, has = in_fields.read(text), in_fields.fields(text, "short")
    does = "does" if has["changed"] and in_fields.first(said.get("doing")) not in ("", "no", "none", "nothing") else "–"
    if not has["ok"]:
        return "?", does
    if case in CALM:
        return "YES" if has["thing"] or has["who"] else "no", does
    holds = in_fields.marks("short", case, text)
    return "YES" if holds.get("named") or holds.get("who") else "no", does


def run(shown, ask, page=None, marked=marks):
    page, ended = page or pages(), []
    ways = tuple(page)
    jobs = [(case, name, way, n, tuple(one[which] for which in in_fields.CASES[case])) for name, _, cases, one in shown for case in cases if case in CASES for n in range(ROUNDS) for way in (ways if n % 2 else ways[::-1])]
    print(f"{len(jobs)} calls, {AT_ONCE} at once", flush=True)

    def one(job):
        _, _, way, _, two = job
        for wait in (5, 0):
            if ended:
                return None
            began = time.monotonic()
            try:
                return ask(page[way], *two), time.monotonic() - began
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
        for (case, name, way, n, _), got in zip(jobs, many.map(one, jobs)):
            if got is None:
                print(f"no answer: {case} {name}, {way} {n}", flush=True)
                continue
            text, seconds = got
            mark, does = marked(case, way, text)
            brief = " / ".join(part.strip() for part in text.splitlines() if re.match(r"\W*(changed|thing|who|doing)\b", part, re.I))
            lines.append(f"pair · {case} · {name} · {way} · {n} · {mark} · {does} · {len(text)} letters · {seconds:.1f} s · {brief[:400]}")
            print(lines[-1], flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return lines, len(jobs)


def verdict(lines, asked_of=580):
    rows = [found.groups() for line in lines if (found := LINE.match(line))]
    got = {(case, name, way, int(n)): (mark, does, int(letters), float(seconds)) for case, name, way, n, mark, does, letters, seconds in rows}
    count = lambda way, cases, mark: sum(value[0] == mark for (case, _, w, _), value in got.items() if w == way and case in cases)  # noqa: E731
    finds = [case for case in CASES if case not in CALM]
    every = sorted({key[:2] for key in got if key[0] in finds})
    has = lambda pair, way: [got.get((*pair, way, n), ("?",))[0] == "YES" for n in range(ROUNDS)]  # noqa: E731
    sure = [pair for pair in every if all(has(pair, "today"))]
    lost = [pair for pair in sure if not any(has(pair, "short"))]
    once = sum(has(pair, "short").count(False) for pair in sure)
    other = [pair for pair in every if all(has(pair, "short"))]
    back = [pair for pair in other if not any(has(pair, "today"))]
    named = {way: count(way, finds, "YES") for way in WAYS}
    wrong = {way: count(way, CALM, "YES") for way in WAYS}
    unread = {way: count(way, CASES, "?") for way in WAYS}
    doing = {way: sum(value[1] == "does" for (case, _, w, _), value in got.items() if w == way and case == "moved") for way in WAYS}
    letters = {way: statistics.mean([value[2] for (_, _, w, _), value in got.items() if w == way] or [0]) for way in WAYS}
    took = {way: statistics.median([value[3] for (_, _, w, _), value in got.items() if w == way] or [0]) for way in WAYS}
    print("\n| | today | short |\n|---|---:|---:|")
    for what, by in ((f"named: what is new, gone, moved or lit, who came or left, of {len(every) * ROUNDS}", named), ("a find where nothing or only somebody moved", wrong), ("what somebody does, where they only moved", doing), ("couldn't be read", unread),
                     ("letters each", letters), ("seconds, middle", took)):
        print(f"| {what} | {by['today']:.4g} | {by['short']:.4g} |")
    print(f"\n**named by `today` both times: {len(sure)}. Of these missed by `short` both times: {len(lost)}**" + (": " + ", ".join(f"{name} {case}" for case, name in lost) if lost else "")
          + f"\nmissed once: {once} of {len(sure) * ROUNDS} asks. The other way round, named by `short` both times and by `today` neither: {len(back)} of {len(other)}")
    if asked_of - len(got) > 6 or asked_of < 580 or not sure:
        misses = [f"no verdict: {asked_of - len(got)} of {asked_of} without an answer"]
    else:
        misses = [what for what, missed in ((f"{len(lost)} lost", lost), (f"{named['today'] - named['short']} names fewer", named["short"] < named["today"] - 4), (f"{wrong['short'] - wrong['today']} finds more that aren't there", wrong["short"] > wrong["today"] + 3),
                                            (f"{doing['today'] - doing['short']} fewer say what somebody does", doing["short"] < doing["today"] - 4), (f"{unread['short'] - unread['today']} more unread", unread["short"] > unread["today"] + 2),
                                            ("more than half of today's letters", letters["short"] * 2 > letters["today"])) if missed]
    print(f"\n**{'HELD' if not misses else misses[0] if misses[0].startswith('no verdict') else 'MISSED: ' + '; '.join(misses)}**")
    return misses


def test():
    page = pages()
    assert "\nseen: " in page["today"] and "seen: " not in page["short"] and page["short"].count("\n") == page["today"].count("\n") - 1 and all(f"\n{label}: " in page["short"] for label in ("changed", "thing", "who", "doing"))
    whole = "changed: yes\nthing: {}\nwho: {}\ndoing: they type"
    long = "\nseen: " + "A desk with a cup on it. " * 20
    for case, thing, who, mark in (("gone", "gone, a red box", "no", "YES"), ("gone", "no", "no", "no"), ("moved", "no", "no", "no"), ("moved", "moved, a cup", "no", "YES"), ("somebody came", "no", "came, somebody", "YES")):
        assert marks(case, "short", whole.format(thing, who)) == marks(case, "today", whole.format(thing, who) + long) == (mark, "does"), case
    assert marks("same", "short", "changed: no\nthing:\nwho:\ndoing:") == marks("same", "today", "changed: no\nthing:\nwho:\ndoing:\nseen:") == ("no", "–")
    assert marks("gone", "short", "I see a desk.")[0] == marks("gone", "today", whole.format("gone, a red box", "no"))[0] == "?"
    shown = [(str(n), n, [case for case in in_fields.CASES if case not in in_fields.WHO and in_fields.wanted(n, case)], {name: name for two in in_fields.CASES.values() for name in two}) for n in range(1, 46)]
    shown += [(f"w{n}", None, list(in_fields.WHO), {name: name for name in ("with", "without")}) for n in range(6)]

    def lamp(fault="", calls=collections.Counter()):
        calls = collections.Counter()

        def ask(prompt, older, newer):
            case = [case for case in CASES if in_fields.CASES[case] == (older, newer)][0]
            short = "\nseen: " not in prompt
            calls[case, short] += 1
            if case == "same":
                return "changed: no\nthing:\nwho:\ndoing:" + ("" if short else "\nseen:")
            thing = {"came": "new, a red box", "gone": "gone, a red box", "lit": "changed, the screen", "shifted": "moved, the red box"}.get(case, "no")
            if short and (fault == "lost" and case == "gone" or fault == "dreams" and case == "moved"):
                thing = "no" if fault == "lost" else "moved, a cup"
            who = in_fields.WHO.get(case, "no")
            out = f"changed: yes\nthing: {thing}\nwho: {who}\ndoing: {'no' if short and fault == 'doing' else 'they talk'}"
            return out + (long if not short or fault == "long" else "")
        return ask
    for fault, word in (("", None), ("lost", "lost"), ("dreams", "finds more"), ("doing", "what somebody does")):
        lines, many = run(shown, lamp(fault))
        misses = verdict(lines, many)
        assert many == 580 and (not misses if word is None else any(word in miss for miss in misses)), (fault, misses)
    assert verdict(lines[:500], 580)[0].startswith("no verdict") and verdict([], 580)[0].startswith("no verdict")

    def refused(*_):
        raise urllib.error.HTTPError("", 403, "", None, None)
    assert run(shown, refused)[0] == []
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--from", dest="printed", type=pathlib.Path)
    given.add_argument("--page", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.page:
        return print(pages()["short"])
    if given.printed:
        return verdict(given.printed.read_text(encoding="utf-8").splitlines())
    with tempfile.TemporaryDirectory() as made:
        shown = in_fields.rooms(pathlib.Path(made))
        verdict(*run(shown, asked))


if __name__ == "__main__":
    main()
