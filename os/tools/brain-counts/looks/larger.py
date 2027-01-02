#!/usr/bin/env python3
"""The looks are made of pictures 320 wide (`glimpse.rs`, LONGEST). Asked about one picture, our Qwen was right 47 times of 80 at that size and found things that weren't there 10 times of 40; at 640 wide 73 and 1 (prints 4812 and 4813 on #13470, 2 January). Does a look beside an older picture name more of what came or moved, and less that isn't so, when its pictures are larger?

    python3 -B larger.py --test
    uv run --no-project --with opencv-python-headless python -B larger.py FILMS --dry FOLDER        every picture, asks nobody
    URL=… KEY=… uv run --no-project --with opencv-python-headless python -B larger.py FILMS > PRINT        330 calls, four at once, some four minutes
    uv run --no-project --with opencv-python-headless python -B larger.py FILMS --from PRINT --sheet FOLDER        what two readers get: sheet.csv and pairs/; key.csv is for nobody who reads
    python3 -B larger.py --read key.csv FIRST.csv SECOND.csv

FILMS is the folder with the free films (`films/moves/films.py` on `look-up/gathered-looks`), here only those 640 wide (Perception Test, CC BY 4.0). `larger.tsv` has the pairs: 63 in which a thing is put down or moved, by the source's own notes, and 47 in which nothing happens but for a hand.
**Three ways, the page word for word S+B's:** `small`, both 320 wide, as the lamp does it · `newer`, the newer one 640 wide · `both`, both 640 wide.

**Counted by the lines themselves:** what happened named in `thing:` by any of its words · a thing named where nothing happened.
**By two readers,** who see the two pictures and a line and not its way, 40 of the 63 pairs drawn by lot, each in all three ways: does it name what came or moved, yes, half or no · how many things in it aren't so. A line is good with yes and 0.
**Bar, set before any call (8302889316):** of the lines that aren't good by both readers together at least a quarter fewer than with `small`, and no more things found where nothing happened. `newer` is taken where it holds, as it's the cheaper one. More than 2 in 100 without an answer: no verdict.
**What it can't show:** people, whom these films hardly have; the lamp's own lens and its evening light; and whether the lamp's two pictures, cut onto each other, stay as sharp."""
import argparse, base64, collections, concurrent.futures, csv, json, os, pathlib, random, re, sys, time, urllib.error, urllib.request  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
OS = HERE.parents[2]
PAGE = OS / "deploy/robots/lamp/thought/describe-again.md"
WAYS = {"small": (320, 320), "newer": (320, 640), "both": (640, 640)}
AT_ONCE, DRAWN = 4, 40


def pairs():
    """[(film, older, newer, what happens, words, told by)]"""
    rows = [line.split("\t") for line in (HERE / "larger.tsv").read_text(encoding="utf-8").splitlines() if line.strip() and not line.startswith("#")]
    return [(film, float(was), float(now), kind, words, what) for film, was, now, kind, words, what in rows]


def lines_of(answer):
    return {found[1].lower(): found[2].strip() for found in re.finditer(r"^\W*(changed|thing|who|doing|seen)\W*?:[ *]*(.*)$", answer, re.I | re.M)}


def is_no(text):
    return not text or bool(re.match(r"\W*no(ne|thing)?\b\W*$", text, re.I))


def told(answer):
    """What the next thought is told of it, `thing; who; doing`; None where nothing can be read."""
    lines = lines_of(answer)
    if not lines:
        return None
    if re.match(r"\W*no\b", lines.get("changed", ""), re.I):
        return ""
    return "; ".join(lines[one] for one in ("thing", "who", "doing") if not is_no(lines.get(one, "")))


def thing(answer):
    lines = lines_of(answer)
    return "" if re.match(r"\W*no\b", lines.get("changed", ""), re.I) or is_no(lines.get("thing", "")) else lines["thing"]


def picture(films, film, at, wide):
    import cv2
    taken = cv2.VideoCapture(str(films / f"{film}.mp4"))
    taken.set(0, at * 1000)
    there, shown = taken.read()
    if not there:
        sys.exit(f"no picture at {at} s of {film}")
    return shown if shown.shape[1] == wide else cv2.resize(shown, (wide, round(shown.shape[0] * wide / shown.shape[1])), interpolation=cv2.INTER_AREA)


def pictures(films):
    import cv2
    return {(film, at, wide): base64.b64encode(cv2.imencode(".jpg", picture(films, film, at, wide), [cv2.IMWRITE_JPEG_QUALITY, 80])[1].tobytes()).decode()
            for film, at in sorted({(row[0], at) for row in pairs() for at in row[1:3]}) for wide in (320, 640)}


def ask(page, apart, was, now):
    model, base = next(line.split() for line in (OS / "deploy/robots/lamp/models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))[1:3]
    base = (os.environ.get("URL") or base).rstrip("/").removesuffix("/chat/completions")
    words = f"Two pictures of the same place, the older one first. The one you last wrote down was taken {apart} s ago, the one you see now just now."
    shown = [{"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + one}} for one in (was, now)]
    body = {"model": os.environ.get("MODEL") or model, "stream": False, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 900,
            "messages": [{"role": "system", "content": page}, {"role": "user", "content": [{"type": "text", "text": words + "\n/no_think"}, *shown]}]}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=90) as answer:
        got = json.load(answer)
    used = got.get("usage") or {}
    return got["choices"][0]["message"].get("content") or "", [used.get("prompt_tokens"), used.get("completion_tokens")]


def run(shots, asks):
    page, rows, ended, lines = PAGE.read_text(encoding="utf-8").strip(), pairs(), [], []
    jobs = [(n, way) for n in range(len(rows)) for way in WAYS]

    def one(job):
        film, was, now = rows[job[0]][:3]
        for wait in (5, 0):
            if ended:
                return None
            try:
                return asks(page, max(round(now - was), 1), *(shots[film, at, wide] for at, wide in zip((was, now), WAYS[job[1]])))
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None
            except (OSError, KeyError, ValueError):
                pass
            time.sleep(wait)
        return None
    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as many:
        for (n, way), answer in zip(jobs, many.map(one, jobs)):
            text, used = answer or ("", [None, None])
            lines.append({"pair": n, "way": way, "text": text, "tokens": used})
            print(json.dumps(lines[-1], ensure_ascii=False), flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return lines


def verdict(lines):
    rows, c, lost, shown = pairs(), collections.Counter(), 0, []
    for one in lines:
        film, was, now, kind, words, what = rows[one["pair"]]
        way, said = one["way"], told(one["text"])
        happens = kind != "nothing"
        c["pairs" if happens else "still", way] += 1
        lost += said is None
        found = thing(one["text"]) if said is not None else ""
        if happens:
            named = bool(re.search(rf"\b({words})", found, re.I))
            c["named", way] += named
            if not named:
                shown.append(f"- {way}: {film} {was:g} to {now:g} s, {what}: {(said or 'no answer')[:200] or 'nothing changed'}")
        elif found:
            c["found", way] += 1
            shown.append(f"- {way}: {film} {was:g} to {now:g} s, **nothing happens:** {found[:160]}")
        c["letters", way] += len(said or "")
        for name, used in zip(("read", "written"), one.get("tokens") or (None, None)):
            c[name, way] += used or 0
    print("\n" + "\n".join(shown) + "\n\n| | small | newer | both |\n|---|---:|---:|---:|")
    each = {way: max(c["pairs", way] + c["still", way], 1) for way in WAYS}
    for name, key in ((f"what came or moved is named in `thing:`, of {c['pairs', 'small']}", "named"), (f"a thing found where nothing happens, of {c['still', 'small']}", "found"), ("letters told to a thought", "letters")):
        print(f"| {name} | " + " | ".join(str(c[key, way]) for way in WAYS) + " |")
    print("| tokens read · written, a look | " + " | ".join(f"{c['read', way] / each[way]:.0f} · {c['written', way] / each[way]:.0f}" for way in WAYS) + " |")
    print(f"| no answer, of {len(lines)} | {lost} | | |")
    whole = len(rows) * len(WAYS)
    out = f"no verdict: {len(lines)} of {whole} asked, {lost} unread" if len(lines) != whole or lost > .02 * whole else "whole: now the readers"
    print(f"\n**{out}**")
    return out


def drawn():
    """The pairs that are read, by lot and always the same."""
    return sorted(random.Random(2027).sample([n for n, row in enumerate(pairs()) if row[3] != "nothing"], DRAWN))


def sheet(films, lines, folder):
    import cv2
    import numpy
    (folder / "pairs").mkdir(parents=True, exist_ok=True)
    rows, want = pairs(), set(drawn())
    for n in want:
        film, was, now = rows[n][:3]
        two = [picture(films, film, at, 640) for at in (was, now)]
        cv2.imwrite(str(folder / "pairs" / f"{n:03d}.jpg"), numpy.hstack([two[0], numpy.full((two[0].shape[0], 12, 3), 255, numpy.uint8), two[1]]))
    told_rows = [one for one in lines if one["pair"] in want]
    random.Random(7).shuffle(told_rows)
    with open(folder / "sheet.csv", "w", newline="", encoding="utf-8") as out, open(folder / "key.csv", "w", newline="", encoding="utf-8") as key:
        out, key = csv.writer(out), csv.writer(key)
        out.writerow(["row", "pair", "the line", "names what came or moved: yes, half, no", "how many things in it are not so"])
        key.writerow(["row", "pair", "way"])
        for row, one in enumerate(told_rows, 1):
            out.writerow([row, f"{one['pair']:03d}", told(one["text"]) or "(nothing has changed)", "", ""])
            key.writerow([row, f"{one['pair']:03d}", one["way"]])
    (folder / "READ-ME.md").write_text("""Each row of `sheet.csv` is a line that somebody wrote about two pictures: `pairs/NNN.jpg`, the older one on the left, the newer one on the right, some seconds apart. Look at the pair first, and only then read its line.

- **names what came or moved:** `yes` if the line says which thing is new or stands elsewhere in the newer picture, so that you'd know it again; `half` if it has the kind of thing and a wrong colour, material or place; `no` if it doesn't say it or says another thing.
- **how many things in it are not so:** count each statement that the two pictures contradict, or that can't be seen in them. Taste ("seems calm") counts only if the picture says otherwise. What is left out is no mistake.

Row by row, each by itself. Fill in both columns in every row, and change nothing else.
""", encoding="utf-8")
    print(f"{len(told_rows)} rows, {len(want)} pairs: {folder}")


def read(key, sheets):
    ways = {row["row"]: row["way"] for row in csv.DictReader(key.open(encoding="utf-8"))}
    c, same = collections.Counter(), collections.defaultdict(list)
    for who, path in enumerate(sheets):
        for row in csv.reader(path.open(encoding="utf-8")):
            if row[0] not in ways:
                continue
            names, wrong = row[3].strip().lower(), int(row[4])
            assert names in ("yes", "half", "no"), row
            way, good = ways[row[0]], names == "yes" and wrong == 0
            c[way, who, "rows"] += 1
            c[way, who, names] += 1
            c[way, who, "wrong"] += wrong
            c[way, who, "bad"] += not good
            same[row[0]].append(good)
    print("| | " + " | ".join(WAYS) + " |\n|---|" + "---:|" * len(WAYS))
    for name, key_ in (("lines read", "rows"), ("names it", "yes"), ("half", "half"), ("no", "no"), ("things in them that aren't so", "wrong"), ("**lines that aren't good**", "bad")):
        print(f"| {name}, first · second reader | " + " | ".join(" · ".join(str(c[way, who, key_]) for who in range(len(sheets))) for way in WAYS) + " |")
    bad = {way: sum(c[way, who, "bad"] for who in range(len(sheets))) for way in WAYS}
    print(f"\nthe same mark in {sum(len(set(marks)) == 1 for marks in same.values())} of {len(same)} rows")
    out = "; ".join(f"{way}: {'HELD' if bad[way] <= .75 * bad['small'] else 'MISSED'}, {bad[way]} for {bad['small']}" for way in ("newer", "both"))
    print(f"\n**{out}** *(and no more found where nothing happens, by the print)*")
    return out


def test():
    import tempfile
    rows = pairs()
    assert (len(rows), sum(row[3] == "nothing" for row in rows)) == (110, 47) and len(set(rows)) == 110
    assert all(row[1] < row[2] and bool(row[4]) == (row[3] != "nothing") for row in rows)
    assert PAGE.read_text(encoding="utf-8").count("\nseen: ") == 1 and len(drawn()) == DRAWN == len(set(drawn()))
    answer = "changed: yes\nthing: new, a cup, beside the bowl\nwho: no\ndoing: a hand lets go of it\nseen: a table"
    assert told(answer) == "new, a cup, beside the bowl; a hand lets go of it" and thing(answer).startswith("new, a cup")
    assert told("changed: no\nthing:\nwho:\ndoing:\nseen:") == "" == thing("changed: no\nthing: a cup") and told("hm") is None and thing("changed: yes\nthing: no\ndoing: no") == ""

    class Named(dict):
        def __missing__(self, key):
            return key

    def lamp(blind, mute=0):
        seen = collections.Counter()

        def says(_, __, was, now):
            seen["all"] += 1
            if seen["all"] <= mute:
                return "", [0, 0]
            way = next(way for way, wide in WAYS.items() if wide == (was[2], now[2]))
            row = next(row for row in rows if row[:3] == (was[0], was[1], now[1]))
            seen[way] += 1
            if row[3] == "nothing":
                return "changed: no\nthing:\nwho:\ndoing:\nseen:", [700, 20]
            return f"changed: yes\nthing: new, a {'moon' if seen[way] <= blind[way] else row[4].split('|')[0]}\nwho: no\ndoing: no\nseen: a table", [700, 60]
        return says
    global AT_ONCE
    was, AT_ONCE = AT_ONCE, 1
    lines = run(Named(), lamp({"small": 20, "newer": 10, "both": 0}))
    assert verdict(lines) == "whole: now the readers" and verdict(run(Named(), lamp({"small": 0, "newer": 0, "both": 0}, 7))).startswith("no verdict")
    AT_ONCE = was
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder)
        for bad, word in (({"small": 20, "newer": 15, "both": 16}, "newer: HELD, 30 for 40; both: MISSED, 32 for 40"), ({"small": 4, "newer": 4, "both": 0}, "newer: MISSED, 8 for 8; both: HELD, 0 for 8")):
            seen = collections.Counter()
            with open(folder / "key.csv", "w") as key, open(folder / "one.csv", "w") as one:
                key.write("row,pair,way\n")
                one.write("row,pair,line,names,wrong\n")
                for row in range(120):
                    way = list(WAYS)[row % 3]
                    seen[way] += 1
                    key.write(f"{row + 1},000,{way}\n")
                    one.write(f"{row + 1},000,x,{'half' if seen[way] <= bad[way] else 'yes'},0\n")
            assert read(folder / "key.csv", [folder / "one.csv"] * 2) == word
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("films", nargs="?", type=pathlib.Path)
    given.add_argument("--dry", type=pathlib.Path)
    given.add_argument("--from", dest="printed", type=pathlib.Path)
    given.add_argument("--sheet", type=pathlib.Path)
    given.add_argument("--read", nargs=3, type=pathlib.Path)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.read:
        return read(given.read[0], given.read[1:])
    if given.printed:
        lines = [json.loads(line) for line in given.printed.read_text(encoding="utf-8").splitlines() if line.startswith("{")]
        return sheet(given.films, lines, given.sheet) if given.sheet else verdict(lines)
    if not given.films:
        sys.exit("wanted: the folder with the free films")
    if not given.dry and not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    shots = pictures(given.films)
    if given.dry:
        given.dry.mkdir(parents=True, exist_ok=True)
        for (film, at, wide), one in shots.items():
            (given.dry / f"{film}-{at:04.1f}-{wide}.jpg").write_bytes(base64.b64decode(one))
        return print(f"{len(pairs())} pairs, {len(shots)} pictures, {len(pairs()) * len(WAYS)} calls")
    verdict(run(shots, ask))


if __name__ == "__main__":
    main()
