#!/usr/bin/env python3
"""With nobody at the lamp nobody waits: can one look over four pictures say what three looks say, each beside the picture before it? (the PM, 8248548415 on #13331, 31 December: 247 looks in an hour went out with nobody there. It saves two looks in three.)

    URL=… KEY=… python3 -B one_look_for_a_while.py [--films FOLDER SHEETS] [--page FILE]     needs a Mac (`sips`) for the drawn things, ffmpeg for the films
    python3 -B one_look_for_a_while.py --from PRINT
    python3 -B one_look_for_a_while.py --dry      how many calls, asks nobody
    python3 -B one_look_for_a_while.py --test

A row is four pictures of one camera, and what happened in it is known:
- **drawn,** from the pictures of `in_fields.py`: a box comes and stays, comes and is gone again, is gone, is moved, a screen is lit; somebody comes, leaves, comes and leaves again; and rows in which somebody only moves
- **`--films`,** desk films with a sheet (`NAME.mp4`, `NAME.csv`: from,until,kind,...): the pictures at 0, 10, 20 and 30 s, closer in one that is shorter; those in which somebody comes or leaves by the sheet
**`three`:** `fields_short.md`, today's look without its lines on danger, asked of 1 and 2, of 2 and 3, of 3 and 4. Two pictures that are the very same aren't asked of, as on the lamp. **`three again`:** the same once more, so that what it finds now and then is told from what it knows. **`one`:** all four at once, by `while.md`, or the page given.

**Bars, set on 31 December, 15:20, before any call:**
| | |
|---|---|
| **what `three` names in both askings, and `one` doesn't name** | **none** *(the product owner: "fewer calls with zero loss")* |
| what is named that isn't in the row | no more often than in the worse of the two askings of `three` |
| answers of `one` that can't be read | none |
*Beside them, without a bar:* named, but with another picture's number, as only the order is lost by that; and what is there and only `one` names.
Of a film the same is held by "somebody came" and "somebody left": two in one film are two.
*It can't show* the lamp's own light and room, its breath, nor pictures a minute and more apart: these lie seconds apart, in the drawn rows 22."""
import argparse
import base64
import collections
import concurrent.futures
import csv
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

import in_fields

AT_ONCE, PAGE, TODAY = 4, in_fields.HERE / "while.md", in_fields.PROMPTS["short"]
OS = in_fields.HERE.parents[2]
# (the four pictures, what happens: (what, how, the first picture that shows it))
DRAWN = {
    "comes": (("first", "second", "second box", "first box"), (("thing", "new", 3),)),
    "comes and goes": (("first", "second box", "first box", "second"), (("thing", "new", 2), ("thing", "gone", 4))),
    "moved": (("first box", "second box", "second right", "second right"), (("thing", "moved", 3),)),
    "lit": (("first dark", "first dark", "second lit", "second lit"), (("thing", "changed", 3),)),
    "goes": (("second box", "second box", "first", "second"), (("thing", "gone", 3),)),
    "somebody comes": (("without", "without", "with", "with"), (("who", "came", 3),)),
    "somebody leaves": (("with", "with", "with", "without"), (("who", "left", 4),)),
    "somebody comes and leaves": (("without", "with", "with", "without"), (("who", "came", 2), ("who", "left", 4))),
    "only moves": (("first", "second", "first", "second"), ()),
}
MOST = {"comes": 12, "comes and goes": 12, "moved": 12, "lit": 12, "goes": 15, "only moves": 15}
STEP_S = 10
LINE = re.compile(r"^(three|three again|one) · (.+?) · (.+?) · wanted (\S+) · named (\S+) · else (\S+) · (ok|unread) · ")


def rows(folder):
    """[(name, kind, (four JPEGs), what happens)]"""
    out, had = [], collections.Counter()
    for name, _, _, shown in in_fields.rooms(folder):
        for kind, (four, happens) in DRAWN.items():
            if all(one in shown for one in four) and had[kind] < MOST.get(kind, 99):
                # In a room that lends itself to more, the calm rows stay with those that have nothing else.
                if kind == "only moves" and "second box" in shown and had["goes"] < MOST["goes"]:
                    continue
                had[kind] += 1
                out.append((name, kind, tuple(shown[one] for one in four), happens))
    return out


def films(folder, sheets):
    out = []
    for sheet in sorted(pathlib.Path(sheets).glob("*.csv")):
        film = pathlib.Path(folder, sheet.stem + ".mp4")
        if not film.exists():
            continue
        long = float(subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", str(film)], capture_output=True, text=True, check=True).stdout)
        times = [n * min(STEP_S, (long - .5) / 3) for n in range(4)]
        with open(sheet, newline="", encoding="utf-8-sig") as file:
            its = [(float(one["from"]), one["kind"].strip()) for one in csv.DictReader(file)]
        happens = tuple(("who", kind, next(n for n, at in enumerate(times, 1) if since < at)) for since, kind in sorted(its) if kind in ("came", "left") and 0 < since < times[-1])
        if happens:
            out.append((sheet.stem, "a film", tuple(cut(film, at) for at in times), happens))
    return out


def cut(film, at):
    shape = "scale=1280:720:force_original_aspect_ratio=increase,crop=1280:720,scale=320:-2"
    out = subprocess.run(["ffmpeg", "-v", "error", "-ss", str(at), "-i", str(film), "-frames:v", "1", "-vf", shape, "-q:v", "4", "-f", "mjpeg", "-"], capture_output=True, check=True).stdout
    if not out:
        sys.exit(f"{film.name}: no picture at {at:g} s")
    return base64.b64encode(out).decode()


def events_of_a_look(answer, n):
    """[(what, how, picture, its words)] of a look that has picture `n` as its newer one; None where it can't be read."""
    has = in_fields.fields(answer, "short")
    if not has["ok"]:
        return None
    said = in_fields.read(answer)
    out = [("thing", has["how"] or "?", n, has["thing"])] if has["thing"] else []
    return out + ([("who", has["who"], n, said.get("who", ""))] if has["who"] else [])


def events_of_a_while(answer):
    """The same of the look over all four; None without a `changed:`, or where a line on a thing or somebody says no how."""
    changed = re.search(r"^\W*changed\W*?:\W*(yes|no)\b", answer, re.I | re.M)
    if not changed:
        return None
    out = []
    if changed[1].lower() == "no":
        return out
    for what, said in re.findall(r"^\W*(thing|who)\W*?:[ *]*(.*)$", answer, re.I | re.M):
        how, at = in_fields.first(said), re.search(r"\bpictures? *(\d)", said, re.I)
        if how in ("no", "none", "nobody", "nothing", ""):
            continue
        if how not in (*in_fields.HOW, "came", "left"):
            return None
        out.append((what.lower(), how, int(at[1]) if at else 0, said.strip()))
    return out


def held(wanted, said, drawn):
    """({which of the wanted were named}, {which of these at its own picture}, how many were said that aren't in the row). Each line stands for one of them at the most."""
    left, found, right = list(said), set(), set()

    def fits(want, one):
        if want[0] != one[0]:
            return False
        if want[0] == "who":
            return want[1] == one[1]
        # Moved and lit are said in more ways than one; what came or is gone only so.
        return (one[1] == want[1] or want[1] in ("moved", "changed")) and (not drawn or bool(in_fields.apart.DRAWN.search(one[3])))
    for strict in (True, False):
        for k, want in enumerate(wanted):
            if k not in found and (one := next((one for one in left if fits(want, one) and (not strict or one[2] == want[2])), None)):
                left.remove(one)
                found.add(k)
                right |= {k} if strict else set()
    # A box that was moved is "gone" at its old place and "new" at the new one: said twice, and no dream.
    moved = [want for want in wanted if want[1] in ("moved", "changed")]
    return found, right, sum(not any(one[0] == want[0] and in_fields.apart.DRAWN.search(one[3]) for want in moved) for one in left)


def ask(page, words, shown):
    model, base = next(line.split() for line in (OS / "deploy/robots/lamp/models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))[1:3]
    base = (os.environ.get("URL") or base).rstrip("/").removesuffix("/chat/completions")
    content = [{"type": "text", "text": words + "\n/no_think"}, *({"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + one}} for one in shown)]
    body = {"model": os.environ.get("MODEL") or model, "stream": False, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 900, "messages": [{"role": "system", "content": page}, {"role": "user", "content": content}]}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=60) as answer:
        return json.load(answer)["choices"][0]["message"].get("content") or ""


def jobs(todo):
    """[(row, way, [(the pictures of a call, its newer one's number)])]"""
    pairs = lambda four: [((four[n - 2], four[n - 1]), n) for n in (2, 3, 4) if four[n - 2] != four[n - 1]]  # noqa: E731
    return [(row, way, [(row[2], 0)] if way == "one" else pairs(row[2])) for row in todo for way in ("three", "one", "three again")]


def run(todo, ask, page):
    today, ended, out = TODAY.read_text(encoding="utf-8").strip(), [], []

    def tried(shown, n):
        for wait in (5, 0):
            if ended:
                return None
            try:
                return ask(*((today, "The older one, then the newer one:") if n else (page, "The four, oldest first:")), shown)
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None
            except (OSError, KeyError, ValueError):
                pass
            time.sleep(wait)
        return None

    def one(job):
        (_, kind, _, wanted), way, calls = job
        answers = [(n, tried(shown, n)) for shown, n in calls]
        if any(answer is None for _, answer in answers):
            return None
        said = [events_of_a_look(answer, n) if n else events_of_a_while(answer) for n, answer in answers]
        named, right, more = held(wanted, [one for its in said for one in its or []], kind != "a film")
        marks = "".join(str(k) + ("" if k in right else "~") for k in sorted(named)) or "-"
        words = " / ".join(f"{one[0]} {one[2]}: {one[3]}" for its in said for one in its or [])
        return f"{marks} · else {more} · {'unread' if None in said else 'ok'} · {words[:500]}"
    its = jobs(todo)
    print(f"{len(todo)} rows, {sum(len(calls) for *_, calls in its)} calls, {AT_ONCE} at once", flush=True)
    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as many:
        for ((name, kind, _, wanted), way, _), got in zip(its, many.map(one, its)):
            if got is None:
                print(f"no answer: {way}, {name}, {kind}", flush=True)
                continue
            out.append(f"{way} · {name} · {kind} · wanted {len(wanted)} · named {got}")
            print(out[-1], flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return out, len(todo)


def verdict(lines, many):
    got = collections.defaultdict(dict)
    for line in lines:
        if found := LINE.match(line):
            way, name, kind, wanted, named, more, read = found.groups()
            got[name, kind][way] = ({int(k) for k in re.findall(r"\d", named)}, len(re.findall("~", named)), int(more), read == "unread", int(wanted))
    whole = {key: its for key, its in got.items() if len(its) == 3}
    print("\n| | rows | happened | `three` | again | **both** | `one` | **lost** | its picture's number is another | only `one` has it |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    lost, unread = [], sum(its["one"][3] for its in whole.values())
    for kind in dict.fromkeys(key[1] for key in whole):
        n = collections.Counter()
        for (name, its_kind), its in whole.items():
            if its_kind != kind:
                continue
            a, b, c = (its[way] for way in ("three", "three again", "one"))
            gone = (a[0] & b[0]) - c[0]
            lost += [f"{name} ({kind})"] * len(gone)
            n.update(rows=1, all=a[4], a=len(a[0]), b=len(b[0]), both=len(a[0] & b[0]), one=len(c[0]), lost=len(gone), other=c[1], only=len(c[0] - a[0] - b[0]))
        print(f"| {kind} | " + " | ".join(str(n[k]) for k in ("rows", "all", "a", "b")) + f" | **{n['both']}** | {n['one']} | **{n['lost']}** | {n['other']} | {n['only']} |")
    more = {way: sum(its[way][2] for its in whole.values()) for way in ("three", "three again", "one")}
    print("\nsaid, and not in the row: " + " · ".join(f"{way} {n}" for way, n in more.items()) + f" · `one` unread: {unread}")
    if len(whole) < many or not whole:
        print(f"\n**no verdict: {len(whole)} of {many} rows have all their answers**")
        return None
    misses = [f"{len(lost)} lost: " + ", ".join(lost)] * bool(lost) + [f"says {more['one']} that aren't there, `three` {max(more['three'], more['three again'])} at the most"] * (more["one"] > max(more["three"], more["three again"])) + [f"{unread} unread"] * bool(unread)
    print(f"\n**{'MISSED: ' + '; '.join(misses) if misses else 'held'}**")
    return misses


def test():
    four = lambda *said: "changed: yes\n" + "\n".join(said) + "\ndoing: they type\nseen: A desk."  # noqa: E731
    assert events_of_a_while("changed: no") == [] and events_of_a_while("nothing") is None and events_of_a_while(four("thing: a box, picture 2")) is None
    said = events_of_a_while(four("thing: new, a red box at the left, picture 2", "**thing:** gone, the red box, picture 4", "who: no"))
    assert [one[:3] for one in said] == [("thing", "new", 2), ("thing", "gone", 4)], said
    passing, moved, visit = (DRAWN[kind][1] for kind in ("comes and goes", "moved", "somebody comes and leaves"))
    assert held(passing, said, True) == ({0, 1}, {0, 1}, 0) and held(passing, said[:1], True) == ({0}, {0}, 0) and held(passing, [("thing", "new", 3, "a red box")], True) == ({0}, set(), 0)
    # Another thing isn't the box, and moved may be said as gone and new.
    assert held(passing, [("thing", "new", 2, "a pen")], True) == (set(), set(), 1) and held(moved, [("thing", "gone", 3, "the red box"), ("thing", "new", 3, "a red box at the right")], True) == ({0}, {0}, 0)
    assert held(visit, [("who", "came", 2, "somebody"), ("who", "left", 4, "somebody"), ("who", "came", 3, "another")], True) == ({0, 1}, {0, 1}, 1)
    look = lambda thing, who: f"changed: yes\nthing: {thing}\nwho: {who}\ndoing: x\nseen: A desk."  # noqa: E731
    assert events_of_a_look(look("new, a red box", "no"), 2) == [("thing", "new", 2, "new, a red box")] and events_of_a_look(look("no", "left, somebody"), 4) == [("who", "left", 4, "left, somebody")]
    assert events_of_a_look("changed: no\nthing:\nwho:\ndoing:\nseen:", 3) == [] and events_of_a_look("hm", 3) is None
    # A lamp that sees right by each pair, against one look that is as good, that knows first and last alone, and that dreams.
    todo = [(f"r{n}", kind, tuple(f"{n} {one}" for one in four), happens) for kind, (four, happens) in DRAWN.items() for n in range(3)]
    by = {(row[2]): row for row in todo}
    calls = {way: sum(len(its) for _, its_way, its in jobs(todo) if its_way == way) for way in ("three", "one")}
    assert calls == {"three": 3 * (3 + 3 + 2 + 1 + 2 + 1 + 1 + 2 + 3), "one": 27}, calls

    def told(happens, n=None):
        for what, how, at in happens:
            if n in (None, at):
                yield f"{what}: {how}, {'a red box' if what == 'thing' else 'somebody'}" + (f", picture {at}" if n is None else "")

    def model(kind):
        def asked(page, _, shown):
            if len(shown) == 4:
                happens = by[shown][3]
                if kind == "ends":
                    happens = happens if len(happens) == 1 else ()
                its = list(told(happens)) + ["thing: new, a lamp, picture 3"] * (kind == "dreams")
                return "hm" if kind == "mute" else four(*its) if its else "changed: no"
            row = next(row for row in todo if any(row[2][k:k + 2] == shown for k in range(3)))
            its = [line for k in range(3) if row[2][k:k + 2] == shown for line in told(row[3], k + 2)][:1]
            thing, who = (next((line.split(": ", 1)[1] for line in its if line.startswith(label)), "no") for label in ("thing", "who"))
            return look(thing, who) if its else "changed: no\nthing:\nwho:\ndoing:\nseen:"
        return asked
    assert verdict(*run(todo, model("good"), "x")) == []
    ends = verdict(*run(todo, model("ends"), "x"))
    assert len(ends) == 1 and ends[0].startswith("12 lost: r0 (comes and goes)"), ends
    assert verdict(*run(todo, model("dreams"), "x")) == ["says 27 that aren't there, `three` 0 at the most"] and "27 unread" in verdict(*run(todo, model("mute"), "x"))

    def refused(*_):
        raise urllib.error.HTTPError("", 401, "", {}, None)
    assert verdict(*run(todo, refused, "x")) is None and verdict([], 0) is None
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--films", nargs=2, metavar=("FOLDER", "SHEETS"))
    given.add_argument("--page", type=pathlib.Path, default=PAGE)
    given.add_argument("--from", dest="printed", type=pathlib.Path)
    given.add_argument("--dry", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.printed:
        lines = given.printed.read_text(encoding="utf-8").splitlines()
        return verdict(lines, next((int(found[1]) for line in lines if (found := re.match(r"(\d+) rows, ", line))), 0))
    if not given.dry and not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    with tempfile.TemporaryDirectory() as made:
        todo = rows(pathlib.Path(made))
    todo += films(*given.films) if given.films else []
    if given.dry:
        print(collections.Counter(kind for _, kind, *_ in todo), sum(len(happens) for *_, happens in todo), "happen")
        return print(collections.Counter(way for _, way, calls in jobs(todo) for _ in calls))
    verdict(*run(todo, ask, given.page.read_text(encoding="utf-8").strip()))


if __name__ == "__main__":
    main()
