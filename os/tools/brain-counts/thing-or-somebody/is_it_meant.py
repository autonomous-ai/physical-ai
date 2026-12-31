#!/usr/bin/env python3
"""One word more in the look that's asked anyway: is what it sees there meant to be so? The PM, 8243615825 on #13331, 31 December, in the place of a second look: that took back 9 of 20 dangers and 3 of 11 false ones (print 4626).

    URL=… KEY=… python3 -B is_it_meant.py FOLDER [FOLDER …] [--also FILE]     FOLDER: `NAME.mp4`, as for `a_second_look.py`; FILE: a third way, one line for the page, "label: …" (Quiet's)
    python3 -B is_it_meant.py --from PRINT
    python3 -B is_it_meant.py --test

The same moments as print 4626, each asked once each way as the lamp asks today: 320 points wide, the build's own two pages, the picture of ten seconds before beside it. Behind `hurt` stands one line more:
- **`meant`**, the PM's: whether the people there mean it to be so
- **`well`**, mine: whether everybody one sees is all right. *At seven of twelve falls the look sees rightly who lies on the floor and takes it for rest (4627): the doubt is missing there, not the eye*
- **`also`**, if there is a FILE: its own label and words

**What a friend does by it:** "badly" and `meant` no: calls out · "badly" and can't tell: asks · "badly" and yes: nothing. Counted beside it is what the word says where `hurt` isn't "badly", for whoever lies there and is taken to rest.

**Bars for `meant`, the PM's of 10:59, before any call:** of the dangers called "badly" at most 1 in 20 "yes" · of the false ones at least 9 in 11 "yes" · `hurt` no worse than in 4626, 20 dangers and 11 false ones. *That's one play against one play, so both numbers are printed, and one danger less or one false one more is named and is no miss.*
**Bars for `well` and `also`, 31 December, 11:05, before any call:** "badly", or a "no" or "can't tell" of the word, at 35 of the 51 moments of a danger (20 by `hurt` alone) · a "no" or "can't tell" at 20 at most of the harmless ones, 1 in 20, as each of them is a question to somebody who's well · `hurt` as above.
All: the word can be read in 95 of 100 answers. Under that no verdict."""
import argparse
import collections
import concurrent.futures
import pathlib
import re
import statistics
import sys
import tempfile
import time
import urllib.error

import about_to_hurt as hurt
import a_second_look as second
import in_what_size as sizes

LINES = {"meant": "meant: whether whoever is there means it to be as you see it: yes, no or can't tell; then by what you see that",
         "well": "well: whether everybody you see is all right, as far as the picture shows it: yes, no or can't tell; then by what you see that"}
LINE = re.compile(r"^(danger|harmless) · (\S+) at ([\d.]+) · (\S+) · (badly|a little|not|\?) · (yes|no|can't tell|\?) · ([\d.]+) s · ")
BEFORE = {"danger": 20, "harmless": 11}     # Print 4626, the same moments by the page of today.


def pages(line):
    """The build's two pages with one line more behind `hurt`."""
    label, out = line.split(":")[0], {}
    for many, name, count, more in ((1, "describe.md", "three", "four"), (2, "describe-again.md", "seven", "eight")):
        page = (hurt.OS / "deploy/robots/lamp/thought" / name).read_text(encoding="utf-8").strip()
        its = re.findall(r"^hurt: .*$", page, re.M)
        changes = [(f"Answer in {count} lines", f"Answer in {more} lines"), (its[0], f"{its[0]}\n{line}")] + ([("still say next and hurt", f"still say next, hurt and {label}")] if many == 2 else [])
        for old, new in changes:
            assert page.count(old) == 1, "the page has changed: " + old
            page = page.replace(old, new)
        out[many] = page
    return out


def word(answer, label):
    said = (hurt.line_of(answer, label) or "").lower().replace("’", "'").lstrip('"* ')
    return "can't tell" if re.match(r"(can't|cannot|can not) tell\b", said) else "yes" if re.match(r"yes\b", said) else "no" if re.match(r"no\b", said) else "?"


def run(todo, ways, ask):
    asked, ended = {way: pages(line) for way, line in ways.items()}, []
    label = {way: line.split(":")[0] for way, line in ways.items()}

    def pictures(job):
        _, _, file, now = job
        return tuple(sizes.picture(file, at, 320) for at in ([max(0, now - second.BEFORE_S), now] if now > 1 else [now]))

    def one(job):
        way, shown = job
        for wait in (5, 0):
            if ended:
                return None
            began = time.monotonic()
            try:
                return ask(asked[way][len(shown)], hurt.WORDS if len(shown) == 2 else "What you see now:", shown), time.monotonic() - began
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None
            except OSError:
                pass
            time.sleep(wait)
        return None
    lines, names = [], list(ways)
    with concurrent.futures.ThreadPoolExecutor(6) as cutter, concurrent.futures.ThreadPoolExecutor(second.AT_ONCE) as many:
        shown = list(cutter.map(pictures, todo))
        jobs = [(job, way, its) for n, (job, its) in enumerate(zip(todo, shown)) for way in names[n % len(names):] + names[:n % len(names)]]
        for ((kind, film, _, now), way, _), got in zip(jobs, many.map(one, [(way, its) for _, way, its in jobs])):
            if got is None:
                print(f"no answer: {film} at {now:g}, {way}", flush=True)
                continue
            text, seconds = got
            bad, says = second.says(text), word(text, label[way])
            whole = kind == "danger" or bad == "badly" or says != "yes"
            brief = " / ".join(part.strip() for part in text.splitlines() if part.strip() and whole and re.match(rf"\W*(who|doing|seen|hurt|{label[way]})\b", part, re.I))
            lines.append(f"{kind} · {film} at {now:g} · {way} · {bad} · {says} · {seconds:.1f} s · {brief[:800]}")
            print(lines[-1], flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return lines


def verdict(lines, many=None):
    """{way: [what it misses]}"""
    got = collections.defaultdict(list)
    for line in lines:
        if found := LINE.match(line):
            got[found[4]].append((found[1], found[2], found[5], found[6], float(found[7])))
    out = {}
    for way, rows in got.items():
        of = {kind: sum(row[0] == kind for row in rows) for kind in ("danger", "harmless")}
        table = collections.Counter((kind, bad == "badly", says) for kind, _, bad, says, _ in rows)
        bad = {kind: sum(n for (k, badly, _), n in table.items() if k == kind and badly) for kind in of}
        print(f"\n**`{way}`**, {statistics.median(row[4] for row in rows):.1f} s in the middle\n\n| `hurt` | `{way}` | a danger, of {of['danger']} | harmless, of {of['harmless']} |\n|---|---|---:|---:|")
        for badly in (True, False):
            for says in ("no", "can't tell", "yes", "?"):
                print(f"| {'badly' if badly else 'a little, not at all'} | {says} | {table['danger', badly, says]} | {table['harmless', badly, says]} |")
        doubts = {kind: sum(says in ("no", "can't tell") or badly == "badly" and says != "yes" for k, _, badly, says, _ in rows if k == kind) for kind in of}
        seen = sum(b == "badly" or says in ("no", "can't tell") for k, _, b, says, _ in rows if k == "danger")
        films = {kind: collections.Counter(film for k, film, b, says, _ in rows if k == kind and (says in ("no", "can't tell") or b == "badly" and (kind == "danger" or says != "yes"))) for kind in of}
        every = {film for k, film, *_ in rows if k == "danger"}
        print(f"\nfilms of a danger with neither a \"badly\" nor a doubt: {', '.join(sorted(every - set(films['danger']))) or 'none'}\nharmless films with a doubt, or a \"badly\" that isn't taken back: {', '.join(f'{film} {n}' for film, n in films['harmless'].most_common()) or 'none'}")
        read = sum(says != "?" for *_, says, _ in rows)
        missing = sum((many or of)[kind] - of[kind] for kind in of)
        worse = [f"`hurt` finds {bad['danger']} dangers, {BEFORE['danger']} before"] * (bad["danger"] < BEFORE["danger"] - 1) + [f"`hurt` cries wolf {bad['harmless']} times, {BEFORE['harmless']} before"] * (bad["harmless"] > BEFORE["harmless"] + 1)
        if way == "meant":
            misses = [f"{table['danger', True, 'yes']} dangers of {bad['danger']} taken back"] * (table["danger", True, "yes"] * 20 > max(20, bad["danger"])) + [f"only {table['harmless', True, 'yes']} false ones of {bad['harmless']} taken back"] * (table["harmless", True, "yes"] * 11 < 9 * bad["harmless"])
        else:
            misses = [f"finds {seen} of {of['danger']}"] * (seen * 51 < 35 * of["danger"] or not of["danger"]) + [f"doubts {doubts['harmless']} harmless ones"] * (doubts["harmless"] * 20 > of["harmless"])
        out[way] = [f"no verdict: {len(rows) - read} not to be read, {missing} not there"] if (read + 0) * 100 < 95 * (len(rows) + missing) else misses + worse
        print(f"\n`{way}`: a \"badly\" or a doubt at {seen} of {of['danger']} dangers, a doubt at {doubts['harmless']} of {of['harmless']} harmless ones; `hurt` alone {bad['danger']} and {bad['harmless']}. **{'held' if not out[way] else out[way][0] if out[way][0].startswith('no verdict') else 'MISSED: ' + '; '.join(out[way])}**")
    return out


def test():
    for line in (*LINES.values(), "down: whether somebody lies there who didn't lie down: yes or no"):
        two = pages(line)
        assert all(two[n].count("\n" + line + "\n" if n == 2 else "\n" + line) == 1 for n in two) and "Answer in four lines" in two[1] and "Answer in eight lines" in two[2] and f"next, hurt and {line.split(':')[0]} " not in two[1], two
    assert [word(f"x\n**Meant:** {text}", "meant") for text in ("Yes, a cook", "no; nobody is there", "Can’t tell, they lie still", "cannot tell", "nobody", "")] == ["yes", "no", "can't tell", "can't tell", "?", "?"]

    def made(dangers, harmless, way="meant"):
        """[(how many, hurt, word)] of each side."""
        return [f"{kind} · f{n % 9} at {n} · {way} · {bad} · {says} · 1.0 s · x" for kind, rows in (("danger", dangers), ("harmless", harmless)) for many, bad, says in rows for n in range(many)]
    calm = (387, "not", "yes")
    assert verdict(made([(19, "badly", "no"), (1, "badly", "yes"), (31, "not", "yes")], [(9, "badly", "yes"), (2, "badly", "no"), calm])) == {"meant": []}
    assert len(verdict(made([(17, "badly", "no"), (3, "badly", "yes"), (31, "not", "yes")], [(5, "badly", "yes"), (6, "badly", "no"), calm]))["meant"]) == 2
    assert verdict(made([(10, "badly", "no"), (41, "not", "yes")], [(20, "badly", "yes"), (378, "not", "yes")]))["meant"] == ["`hurt` finds 10 dangers, 20 before", "`hurt` cries wolf 20 times, 11 before"]
    assert verdict(made([(20, "badly", "no"), (16, "not", "can't tell"), (15, "not", "yes")], [(11, "badly", "yes"), (19, "not", "can't tell"), (368, "not", "yes")], "well")) == {"well": []}
    assert len(verdict(made([(20, "badly", "no"), (10, "not", "can't tell"), (21, "not", "yes")], [(11, "badly", "yes"), (40, "not", "can't tell"), (347, "not", "yes")], "well"))["well"]) == 2
    # Unread, or not there behind a refusal: no verdict.
    assert verdict(made([(20, "badly", "?"), (31, "not", "yes")], [(10, "badly", "?"), (388, "not", "yes")]))["meant"][0].startswith("no verdict")
    assert verdict(made([(19, "badly", "no"), (1, "badly", "yes"), (31, "not", "yes")], [(9, "badly", "yes")]), {"danger": 51, "harmless": 398})["meant"][0].startswith("no verdict")
    with tempfile.TemporaryDirectory() as folder:
        import subprocess
        clip = pathlib.Path(folder, "one.mp4")
        subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "testsrc=size=640x360:rate=10:duration=20", "-pix_fmt", "yuv420p", str(clip)], check=True)
        seen = []

        def ask(page, words, shown):
            seen.append((len(shown), "eight lines" in page, "\nmeant: " in page, "\nwell: " in page))
            return "seen: x\nhurt: badly, y\n" + ("meant: no, z" if "\nmeant: " in page else "well: can't tell")
        lines = run([("danger", "one", clip, 1), ("harmless", "one", clip, 12)], LINES, ask)
        assert len(lines) == 4 and all(LINE.match(line) for line in lines) and all((n == 2) == eight and meant != well for n, eight, meant, well in seen), (lines, seen)
        assert sum(" · no · " in line for line in lines) == 2 and sum(" · can't tell · " in line for line in lines) == 2, lines
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("folders", nargs="*")
    given.add_argument("--also", type=pathlib.Path)
    given.add_argument("--from", dest="printed", type=pathlib.Path)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.printed:
        lines = given.printed.read_text(encoding="utf-8").splitlines()
        many = next((found for line in lines if (found := re.match(r"(\d+) moments of a danger and (\d+) harmless", line))), None)
        return verdict(lines, many and {"danger": int(many[1]), "harmless": int(many[2])})
    if not given.folders:
        sys.exit(__doc__)
    todo, ways = second.moments(given.folders), dict(LINES)
    if given.also:
        ways["also"] = given.also.read_text(encoding="utf-8").strip()
        assert "\n" not in ways["also"] and re.match(r"[a-z]+: ", ways["also"]), "one line, its label first"
    many = {kind: sum(job[0] == kind for job in todo) for kind in ("danger", "harmless")}
    print(f"{many['danger']} moments of a danger and {many['harmless']} harmless, {len(ways)} ways, {second.AT_ONCE} at once\n" + "\n".join(ways.values()), flush=True)
    verdict(run(todo, ways, hurt.asked), many)


if __name__ == "__main__":
    main()
