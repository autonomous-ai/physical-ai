#!/usr/bin/env python3
"""With nobody at the lamp nobody waits: can one look over four pictures say what three looks say, each beside the picture before it? (the PM, 8248548415 on #13331, 31 December: 247 looks in an hour went out with nobody there. It saves two looks in three.)

    URL=… KEY=… python3 -B one_look_for_a_while.py [--films FOLDER SHEETS]     needs a Mac (`sips`) for the drawn things, ffmpeg for the films
    python3 -B one_look_for_a_while.py --from PRINT
    python3 -B one_look_for_a_while.py --dry      how many calls, asks nobody
    python3 -B one_look_for_a_while.py --test

A row is four pictures of one camera, and what happened in it is known:
- **drawn,** from the pictures of `in_fields.py`: a box comes and stays, comes and is gone again, is gone, is moved, a screen is lit; somebody comes, leaves, comes and leaves again; and rows in which somebody only moves
- **`--films`,** desk films with a sheet (`NAME.mp4`, `NAME.csv`: from,until,kind,...): the pictures at 0, 10, 20 and 30 s, closer in one that is shorter; those in which somebody comes or leaves by the sheet
**`three`:** `fields_short.md`, today's look without its lines on danger, asked of 1 and 2, of 2 and 3, of 3 and 4. Two pictures that are the very same aren't asked of, as on the lamp. **`three again`:** the same once more, so that what it finds now and then is told from what it knows. **`one`** and **`each`:** all four at once, `one` as one story by `while.md`, a line for each thing with the first picture that shows it, and
`each` by Look-up's `a_while.md`, gone through one after the other. Asked once each, as the lamp would.

**Bars, set on 31 December, 15:20, before any call:**
| | |
|---|---|
| **what `three` names in both askings, and the way of one ask doesn't name** | **none** *(the product owner: "fewer calls with zero loss")* |
| what is named that isn't in the row | no more often than in the worse of the two askings of `three` |
| answers that can't be read | none |
A group of kinds in which `three` names fewer than ten things both times has no word (Stage, 8248902227): with nothing found nothing can be lost.
*Beside them, without a bar:* what is there and only the one ask names. And for a reader: what each wrote under `doing:` and `seen:` wherever somebody is in the pictures, as today three looks tell what they did and one tells it once (Stage).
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
from over_a_while import AGO, ONE

AT_ONCE, TODAY = 4, in_fields.PROMPTS["short"]
PAGES = {"one": in_fields.HERE / "while.md", "each": in_fields.HERE / "a_while.md"}
WAYS, FLOOR = ("three", "one", "three again", "each"), 10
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
GROUPS = {"a thing that stays so": ("comes", "moved", "lit", "goes"), "a thing that comes and goes": ("comes and goes",), "somebody": ("somebody comes", "somebody leaves", "somebody comes and leaves"), "the desk films": ("a film",)}
LINE = re.compile(r"^(three|three again|one|each) · (.+?) · (.+?) · wanted (\S+) · named (\S+) · else (\S+) · (ok|unread) · ")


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
    """The same of a look over all four, by either page: with one `changed:` its lines say the picture's number themselves, 0 if they don't; with three each belongs to its own picture. None where it can't be read."""
    parts = re.split(r"^\W*changed\W*?:\W*(yes|no)\b", answer, flags=re.I | re.M)
    blocks = [(parts[k].lower(), parts[k + 1]) for k in range(1, len(parts), 2)]
    if len(blocks) not in (1, 3):
        return None
    out = []
    for n, (changed, lines) in enumerate(blocks, 2):
        for what, said in re.findall(r"^\W*(thing|who)\W*?:[ *\"]*(.*)$", lines, re.I | re.M):
            how = in_fields.first(said)
            if changed == "no" or how in ("no", "none", "nobody", "nothing", ""):
                continue
            if how not in (*in_fields.HOW, "came", "left"):
                return None
            at = re.search(r"\bpictures? *(\d)", said, re.I)
            out.append((what.lower(), how, n if len(blocks) == 3 else int(at[1]) if at else 0, said.strip()))
    return out


def told(answer):
    """What it wrote of what they do and of what it sees, for a reader."""
    return " ".join(line.strip() for line in answer.splitlines() if re.match(r"\W*(doing|seen)\b", line, re.I))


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
    return [(row, way, [(row[2], 0)] if way in PAGES else pairs(row[2])) for row in todo for way in WAYS]


def run(todo, ask):
    pages = {way: page.read_text(encoding="utf-8").strip() for way, page in PAGES.items()}
    today, ended, out = TODAY.read_text(encoding="utf-8").strip(), [], []

    def tried(way, shown, n):
        for wait in (5, 0):
            if ended:
                return None
            try:
                return ask(*((today, "The older one, then the newer one:") if n else (pages[way], ONE.format(*AGO))), shown)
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
        answers = [(n, tried(way, shown, n)) for shown, n in calls]
        if any(answer is None for _, answer in answers):
            return None
        said = [events_of_a_look(answer, n) if n else events_of_a_while(answer) for n, answer in answers]
        named, right, more = held(wanted, [one for its in said for one in its or []], kind != "a film")
        marks = "".join(str(k) + ("" if k in right else "~") for k in sorted(named)) or "-"
        words = " / ".join(f"{one[0]} {one[2]}: {one[3]}" for its in said for one in its or [])
        line = f"{marks} · else {more} · {'unread' if None in said else 'ok'} · {words[:500]}"
        return line, " | ".join(f"{n or 'all'}: {told(answer)[:700]}" for n, answer in answers) if kind == "a film" or "somebody" in kind else ""
    its = jobs(todo)
    print(f"{len(todo)} rows, {sum(len(calls) for *_, calls in its)} calls, {AT_ONCE} at once", flush=True)
    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as many:
        for ((name, kind, _, wanted), way, _), got in zip(its, many.map(one, its)):
            if got is None:
                print(f"no answer: {way}, {name}, {kind}", flush=True)
                continue
            out.append(f"{way} · {name} · {kind} · wanted {len(wanted)} · named {got[0]}")
            print(out[-1], flush=True)
            if got[1]:
                print(f"   wrote · {way} · {name} · {kind} · {got[1]}", flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return out, len(todo)


def verdict(lines, many):
    got = collections.defaultdict(dict)
    for line in lines:
        if found := LINE.match(line):
            way, name, kind, wanted, named, more, read = found.groups()
            got[name, kind][way] = ({int(k) for k in re.findall(r"\d", named)}, len(re.findall("~", named)), int(more), read == "unread", int(wanted))
    whole = {key: its for key, its in got.items() if len(its) == len(WAYS)}
    if len(whole) < many or not whole:
        print(f"\n**no verdict: {len(whole)} of {many} rows have all their answers**")
        return None
    out = {}
    more = {way: sum(its[way][2] for its in whole.values()) for way in WAYS}
    print("\nsaid, and not in the row: " + " · ".join(f"{way} {n}" for way, n in more.items()))
    for new in PAGES:
        print(f"\n| `{new}`: what happens | rows | happened | `three` | again | **both** | named | **lost** | only it has it |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|")
        lost, thin, unread = [], [], sum(its[new][3] for its in whole.values())
        for group, kinds in {**GROUPS, "only moves": ("only moves",)}.items():
            n = collections.Counter()
            for (name, kind), its in whole.items():
                if kind not in kinds:
                    continue
                a, b, c = (its[way] for way in ("three", "three again", new))
                gone = (a[0] & b[0]) - c[0]
                lost += [f"{name} ({kind})"] * len(gone)
                n.update(rows=1, all=a[4], a=len(a[0]), b=len(b[0]), both=len(a[0] & b[0]), named=len(c[0]), lost=len(gone), only=len(c[0] - a[0] - b[0]))
            if n["rows"]:
                print(f"| {group} | " + " | ".join(str(n[k]) for k in ("rows", "all", "a", "b")) + f" | **{n['both']}** | {n['named']} | **{n['lost']}** | {n['only']} |")
            if group in GROUPS and n["both"] < FLOOR:
                thin.append(group)
        out[new] = ([f"{len(lost)} lost: " + ", ".join(lost)] * bool(lost) + [f"says {more[new]} that aren't there, `three` {max(more['three'], more['three again'])} at the most"] * (more[new] > max(more["three"], more["three again"]))
                    + [f"{unread} unread"] * bool(unread))
        print(f"\n**`{new}`: {'MISSED: ' + '; '.join(out[new]) if out[new] else 'no word yet' if thin else 'held'}**" + (f" · too few to say, under {FLOOR} that `three` names both times: {', '.join(thin)}" if thin else ""))
        out[new] = out[new] or (["too few"] if thin else [])
    return out


def test():
    four = lambda *said: "changed: yes\n" + "\n".join(said) + "\ndoing: they type\nseen: A desk."  # noqa: E731
    assert events_of_a_while("changed: no") == [] and events_of_a_while("nothing") is None and events_of_a_while(four("thing: a box")) is None
    said = events_of_a_while(four('thing: "new, a red box at the left"', "**thing:** gone, the red box, picture 4", "who: no"))
    assert [one[:3] for one in said] == [("thing", "new", 0), ("thing", "gone", 4)] and told(four("who: no")) == "doing: they type seen: A desk.", said
    # Gone through one by one: a "no" ends only its own picture.
    said = events_of_a_while("changed: yes\nthing: new, a red box\nwho: no\nchanged: no\nthing: no\nwho: no\nchanged: yes\nthing: gone, the red box\nwho: no\ndoing: no\nseen: a desk")
    assert [one[:3] for one in said] == [("thing", "new", 2), ("thing", "gone", 4)] and events_of_a_while("changed: no\nchanged: no\nseen: x") is None, said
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

    def lines(happens, n=None):
        for what, how, at in happens:
            if n in (None, at):
                yield f"{what}: {how}, {'a red box' if what == 'thing' else 'somebody'}"

    def model(kind):
        def asked(page, _, shown):
            if len(shown) == 4:
                happens = by[shown][3]
                if kind == "ends":
                    happens = happens if len(happens) == 1 else ()
                its = list(lines(happens)) + ["thing: new, a lamp, picture 3"] * (kind == "dreams")
                return "hm" if kind == "mute" else four(*its) if its else "changed: no"
            row = next(row for row in todo if any(row[2][k:k + 2] == shown for k in range(3)))
            its = [line for k in range(3) if row[2][k:k + 2] == shown for line in lines(row[3], k + 2)][:1]
            thing, who = (next((line.split(": ", 1)[1] for line in its if line.startswith(label)), "no") for label in ("thing", "who"))
            return look(thing, who) if its else "changed: no\nthing:\nwho:\ndoing:\nseen:"
        return asked
    alike = lambda *misses: {way: list(misses) for way in PAGES}  # noqa: E731
    big = todo + [(f"f{n}", "a film", tuple(f"f{n} {k}" for k in "abcd"), (("who", "came", 2), ("who", "left", 3))) for n in range(5)]
    by.update({row[2]: row for row in big})
    todo_, todo = todo, big
    more = [(f"x{n}{k}", kind, tuple(f"x{n}{k} {one}" for one in DRAWN[kind][0]), DRAWN[kind][1]) for n, kind in enumerate(("comes and goes", "somebody comes and leaves")) for k in range(3)]
    todo += more
    by.update({row[2]: row for row in more})
    assert verdict(*run(todo, model("good"))) == alike()
    ends = verdict(*run(todo, model("ends")))["one"]
    assert len(ends) == 1 and ends[0].startswith("34 lost: r0 (comes and goes)"), ends
    dreams = verdict(*run(todo, model("dreams")))
    assert dreams["each"] == [f"says {len(todo)} that aren't there, `three` 0 at the most"] and f"{len(todo)} unread" in verdict(*run(todo, model("mute")))["one"], dreams
    # Where nobody finds anything there is no word; nor where a kind is too thin.
    assert verdict(*run(todo, lambda *_: "changed: no\nthing:\nwho:\ndoing:\nseen:")) == alike("too few") and verdict(*run(todo_, model("good"))) == alike("too few")

    def refused(*_):
        raise urllib.error.HTTPError("", 401, "", {}, None)
    assert verdict(*run(todo, refused)) is None and verdict([], 0) is None
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--films", nargs=2, metavar=("FOLDER", "SHEETS"))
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
    verdict(*run(todo, ask))


if __name__ == "__main__":
    main()
