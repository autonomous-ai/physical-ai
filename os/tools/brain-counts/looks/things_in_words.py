#!/usr/bin/env python3
"""Where the older PICTURE has to go, as somebody else may be in it, the next look gets its WORDS, of the things alone (Radio, 8283469724 on #13392, 1 January; the PM's yes 8283507224). Does a look find again by them what is new, gone or
moved? Without either it can't say any of the three: it's asked as a first look then (`describe.md`), so what that way finds is none, and it isn't asked here.

    python3 -B ../films/moves/films.py FILMS      once, and only where they aren't yet: the free films
    URL=… KEY=… uv run --no-project --with opencv-python-headless python -B things_in_words.py FILMS > PRINT      four calls at once; how many there are it says first. `--dry` says that alone
    python3 -B things_in_words.py --from PRINT    the tables once more, asks nobody
    python3 -B things_in_words.py --page          both pages that are asked with words
    python3 -B things_in_words.py --test

Of each of the 63 films (`gathered.py`) every two pictures that follow each other are one pair, a desk every seven seconds, one in which things are put down every four; each pair by itself, so no answer hangs on the one before.
- `first`, once for each older picture: today's page of a first look, `seen:` in 45 words
- `list`, once for each of these: the things out of those words, by a question of its own without a picture (`things_out_of_words.md`); nobody, and nobody's (Reviewer 6, 8283481149). *So no look writes a word more than today: a line of
  its own in each would cost some 21 s of a card an hour, and this is asked only where a picture goes (Builder 3, 8283568374)*
- `picture`, twice: today's page with both pictures, as where the same face stays in view
- `words`, twice: the newer picture alone and that list, by Builder 3's page (`by_words.md`, from `416d207845`, without its own line of things). It says "new" and "gone" and neither "moved" nor "changed": for those words are too coarse
**Found** is a thing of the sheets (new, gone, moved, changed) that began between the two pictures, told by its kind and any of the sheet's words; each ticks one. **Told wrongly** is any other thing that an answer calls so. Of these a thing
that is called *new* though nothing came is counted apart, as each begins a thought; where the sheet itself has it there from before, it says so.

**Bars, set before any run, 1 January, 21:48; `words` against `picture`, both runs of each together:**
| | |
|---|---|
| things found | at least half as many |
| called new though nothing came | no more |
| told wrongly, of all four kinds | no more |
| lines of things with somebody in them | 0 |
| unread or without an answer | at most 3 in 100 of each way |
The picture's are of all four kinds, those by words of two: what was only moved is lost to them, and that's in the first bar. The same once more for "new" and "gone" alone in both, which says how well the words do what they can.
Under 10 things found with the picture there is no verdict.
**What it can't show:** two of the sheets' 79 things are *gone*, so nothing is said of these. A list written from another turn of the head, the lamp's own room and lens, and a list that is older than some seconds. How many letters the question for the list writes is told."""
import argparse, collections, concurrent.futures, json, os, pathlib, re, sys, time, urllib.error  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import gathered  # noqa: E402
from gathered import told  # noqa: E402

WAYS, AT_ONCE, FEW, ONLY = {"first": 1, "list": 1, "picture": 2, "words": 2}, 4, 10, ("moved", "changed")
# A thing that lies there may be somebody's; that somebody stands in the line is what mustn't be. Each is printed, to be read.
SOMEBODY = re.compile(r"\b(somebody|someone|person|people|man|men|woman|women|boy|girl|child|children|they|their|them|he|she|his|her|hers|hand|hands|finger|fingers|arm|arms|face|hair|head|wearing|wears|worn|held|holding|sitting|sits)\b", re.I)


def pages():
    """{way: its page}"""
    return {"first": (gathered.OS / "deploy/robots/lamp/thought/describe.md").read_text(encoding="utf-8").strip(), "list": (HERE / "things_out_of_words.md").read_text(encoding="utf-8").strip(),
            "picture": gathered.pages()[0], "words": (HERE / "by_words.md").read_text(encoding="utf-8").strip()}


def line_of_things(text):
    """What stands behind "things:", or None where the answer has no such line."""
    found = re.search(r"^\W*things\W*:[ *]*(.*)$", text, re.I | re.M)
    return found and found[1].strip(" *")


def before(things, seconds):
    """What stands before the picture, as the program has it."""
    return f'The things you saw at this place {seconds:g} seconds ago: "{things}"'


def pairs_of(pictures):
    times = sorted(pictures)
    return list(zip(times, times[1:]))


def one_call(job, ask, had):
    """{"way", "run", "film", "older", "newer", "text", "s"}"""
    way, run_, film, older, newer, pictures = job
    page, key, began = pages()[way], (film, older), time.time()
    if way == "list" and "first" not in had.get(key, {}) or way == "words" and "list" not in had.get(key, {}):
        return {"way": way, "run": run_, "film": film, "older": older, "newer": newer, "text": "", "s": 0}
    for tried in (1, 2):
        try:
            if way == "first":
                text = ask(page, "What you see now:", [pictures[older]])
                good = bool(told.parsed(text).get("seen"))
            elif way == "list":
                text = ask(page, had[key]["first"], [])
                good = line_of_things(text) is not None
            elif way == "picture":
                text = ask(page, gathered.words([older, newer]), [pictures[older], pictures[newer]])
                good = told.readable("look", text)
            else:
                text = ask(page, before(had[key]["list"], newer - older), [pictures[newer]])
                good = {"thing", "seen"} <= set(told.parsed(text))
        except urllib.error.HTTPError as why:
            if why.code in (401, 403):
                raise
            text, good = "", False
        except (OSError, ValueError, KeyError):
            text, good = "", False
        if good:
            break
    return {"way": way, "run": run_, "film": film, "older": older, "newer": newer, "text": text if good else "", "s": round(time.time() - began, 1)}


def run(films, ask):
    out, had = [], collections.defaultdict(dict)

    def asks(jobs):
        with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as many:
            for one in many.map(lambda job: one_call(job, ask, had), jobs):
                out.append(one)
                print(json.dumps(one, ensure_ascii=False), flush=True)
                if one["text"] and one["way"] in ("first", "list"):
                    had[one["film"], one["older"]][one["way"]] = told.parsed(one["text"])["seen"] if one["way"] == "first" else line_of_things(one["text"])
    all_ = [(film, older, newer, pictures) for film, pictures in films.items() for older, newer in pairs_of(pictures)]
    for way in ("first", "list"):
        asks([(way, 1, *one) for one in all_])
    for n in (1, 2):
        asks([(way, n, *one) for one in all_ for way in ("picture", "words")])
    return out


def judged(moments, older, newer, text, leave=()):
    """([the moments found, by number], [(kind, what was told wrongly, whether the sheet has it there from before)])"""
    since = [n for n, moment in enumerate(moments) if moment["kind"] in told.THINGS and older < moment["from"] <= newer + told.EARLY_S and gathered.shows(moment, newer)]
    found, wrong = [], []
    for kind, said in gathered.parts(text):
        if kind not in told.THINGS or kind in leave:
            continue
        meant = [n for n in since if not moments[n]["words"] or told.says(moments[n]["words"], said)]
        right = [n for n in meant if moments[n]["kind"] == kind and n not in found]
        if right:
            found.append(right[0])
        elif not meant:  # Told of under another kind it is neither found nor wrong, as in `gathered.py`.
            stood = any(moment["kind"] in ("new", "moved") and moment["from"] <= older and told.says(moment["words"], said) for moment in moments if moment["words"])
            wrong.append((kind, said.strip(), stood))
    return found, wrong


def verdict(lines, sheets):
    by = collections.defaultdict(list)
    for one in lines:
        by[one["way"]].append(one)
    could = {(one["film"], n) for one in by["picture"] for n, moment in enumerate(sheets[one["film"]])
             if moment["kind"] in told.THINGS and one["older"] < moment["from"] <= one["newer"] + told.EARLY_S and gathered.shows(moment, one["newer"])}

    def sums(way, leave=()):
        out = {"found": [], "new": [], "wrong": [], "asked": len(by[way]), "unread": sum(not one["text"] for one in by[way]), "letters": sum(len(one["text"]) for one in by[way])}
        for one in by[way]:
            found, wrong = judged(sheets[one["film"]], one["older"], one["newer"], one["text"], leave)
            out["found"] += [(one["run"], one["film"], n) for n in found]
            out["wrong"] += [(one["run"], one["film"], one["newer"], *what) for what in wrong]
        out["new"] = [what for what in out["wrong"] if what[3] == "new"]
        return out
    things = [line_of_things(one["text"]) or "" for one in by["list"]]
    somebody = [(one["film"], one["older"], line) for one, line in zip(by["list"], things) if SOMEBODY.search(line)]
    print(f"\n{len({one['film'] for one in lines})} films, {len(by['list'])} pairs of pictures, {len(could)} things that came, went, were moved or changed between two of them\n")
    print("| | questions | found, both runs | called new though nothing came | … that had stood there by the sheet | told wrongly, all four | unread | letters |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    table = {("picture", ()): None, ("words", ()): None, ("picture", ONLY): None, ("words", ONLY): None}
    for way, leave in table:
        one = table[way, leave] = sums(way, leave)
        print(f"| {way}{', `new` and `gone` alone' if leave else ''} | {one['asked']} | {len(one['found'])} of {2 * sum(sheets[film][n]['kind'] not in leave for film, n in could)} | {len(one['new'])} | {sum(what[5] for what in one['new'])} | {len(one['wrong'])} | "
              f"{one['unread']} | {one['letters']} |")
    long = sorted(map(len, things)) or [0]
    print(f"\nThe line of things: {long[len(long) // 2]} letters in the middle, {long[-1]} at the most, {sum(len(one['text']) for one in by['list'])} in all, {sum(one['text'] == '' for one in by['list'])} pairs without one, {sum(bool(re.fullmatch(r'(no|none|nothing)?[. ]*', line, re.I)) for line in things)} that name none.")
    print(f"**Lines with somebody in them, by these words: {len(somebody)}**" + "".join(f"\n- {film}, {at} s: {line[:200]}" for film, at, line in somebody))
    kinds = {way: collections.Counter(what[3] for what in table[way, ()]["wrong"]) for way in ("picture", "words")}
    print("\nTold wrongly, by kind: " + " · ".join(f"{way} " + ", ".join(f"{kind} {kinds[way][kind]}" for kind in told.THINGS) for way in kinds))
    sets = {way: {run_: {(film, n) for r, film, n in table[way, ()]["found"] if r == run_} for run_ in (1, 2)} for way in ("picture", "words")}
    lost = sorted((sets["picture"][1] & sets["picture"][2]) - sets["words"][1] - sets["words"][2])
    print(f"\n**Found with the picture both times, by words never: {len(lost)}**" + "".join(f"\n- {film}, {sheets[film][n]['from']:g} s, {sheets[film][n]['kind']}: {sheets[film][n]['what']}" for film, n in lost))
    print("\nCalled new by words though nothing came:" + "".join(f"\n- run {r}, {film}, {at} s{', stood there' if stood else ''}: {said[:120]}" for r, film, at, _, said, stood in table["words", ()]["new"]))
    ends = {}
    for leave in ((), ONLY):
        its, was, why = table["words", leave], table["picture", leave], []
        if len(was["found"]) < FEW:
            why.append(f"no verdict, only {len(was['found'])} found with the picture")
        if 2 * len(its["found"]) < len(was["found"]):
            why.append(f"found: {len(its['found'])} for {len(was['found']) / 2:g}")
        for what, name in (("new", "called new"), ("wrong", "told wrongly")):
            if len(its[what]) > len(was[what]):
                why.append(f"{name}: {len(its[what])} for {len(was[what])}")
        if somebody:
            why.append(f"somebody in the line: {len(somebody)}")
        if any(100 * one["unread"] > 3 * one["asked"] for one in (its, was)):
            why.append("too many unread")
        ends["words" + (", new and gone alone" if leave else "")] = why
    print()
    for way, why in ends.items():
        print(f"**{way}: {'HELD' if not why else 'MISSED: ' + '; '.join(why)}**")
    return ends


def test():
    import contextlib
    import io
    page = pages()
    assert "seen:" in page["first"] and "things:" in page["list"] and "two pictures" in page["picture"] and "the list would surely have named" in page["words"] and "moved" not in page["words"]
    assert before("a mug, left of the keyboard", 7) == 'The things you saw at this place 7 seconds ago: "a mug, left of the keyboard"'
    assert line_of_things("seen: a desk\n**things:** a mug; a pen") == "a mug; a pen" and line_of_things("seen: a desk") is None
    moment = lambda at, until, kind, *words_: {"from": at, "until": until, "kind": kind, "words": list(words_), "act": "no", "what": " ".join(words_)}  # noqa: E731
    say = lambda thing: f"changed: {'yes' if thing != 'no' else 'no'}\nthing: {thing}\nwho: no\ndoing:\nseen: a desk"  # noqa: E731
    sheet = [moment(3, 99, "new", "cup"), moment(9, 99, "new", "cup"), moment(9, 99, "moved", "book"), moment(9, 99, "came")]
    assert judged(sheet, 8, 15, say("new, a cup; moved, the book")) == ([1, 2], [])
    assert judged(sheet, 15, 22, say("new, a cup")) == ([], [("new", "new, a cup", True)]) and judged(sheet, 8, 15, say("new, a hat"))[1] == [("new", "new, a hat", False)]
    assert judged(sheet, 8, 15, say("gone, the cup")) == ([], []) and judged(sheet, 8, 15, say("moved, the book"), ("moved",)) == ([], [])
    assert judged(sheet, 8, 15, say("new, a cup; new, another cup"))[0] == [1], "one came, so one is found"
    assert SOMEBODY.search("a letter in her hand") and not SOMEBODY.search("a handbag on the chair; a armchair; a lamp")

    # A lamp on made films: a cup comes at 10 and a book is moved at 17 in every other one; a pen stands there all along.
    sheets = {f"f{n:02}": [moment(10, 99, "new", "cup"), moment(17, 99, "moved", "book")] if n % 2 else [] for n in range(40)}
    films = {name: {at: f"{name} {at}" for at in range(1, 30, 7)} for name in sheets}

    def lamp(fault=""):
        def ask(page, text, pictures):
            if page == pages()["list"]:
                assert not pictures and text.startswith("somebody at a desk; ")
                return "things: " + text.partition("; ")[2] + "; a phone in their hand" * (fault == "names somebody" and "cup" in text)
            name, now = pictures[-1].split()
            full, now = int(name[1:]) % 2, float(now)
            if page == pages()["first"]:
                assert len(pictures) == 1
                things = ["a pen", "a book at the left" if now < 17 or not full else "a book at the right"] + ["a cup"] * (full and now >= 10)
                return "seen: somebody at a desk; " + "; ".join(things)
            was = float(pictures[0].split()[1]) if len(pictures) == 2 else now - float(re.search(r"([\d.]+) seconds ago", text)[1])
            words_ = len(pictures) == 1
            assert words_ == ('ago: "a pen' in text) and words_ == (page == pages()["words"])
            things = ["new, a cup"] * bool(full and was < 10 <= now and not (words_ and fault == "blind")) + ["moved, the book"] * bool(full and was < 17 <= now and not words_)
            things += ["new, a pen"] * (words_ and fault == "forgetful" and name < "f30") + ["gone, the pen"] * (words_ and fault == "shaky" and name < "f30")
            return "" if words_ and fault == "silent" else (f"thing: {'; '.join(things) or 'no'}\nseen: a desk" if words_ else say("; ".join(things) or "no"))
        return ask
    for fault, whole, two in (("", None, None), ("blind", "found", "found"), ("forgetful", "called new", "called new"), ("shaky", "told wrongly", "told wrongly"), ("names somebody", "somebody", "somebody"), ("silent", "unread", "unread")):
        with contextlib.redirect_stdout(io.StringIO()):
            ends = verdict(run(films, lamp(fault)), sheets)
        for why, word in zip(ends.values(), (whole, two)):
            assert not why if word is None else any(word in one for one in why), (fault, ends)
    assert len(gathered.sheets_of(gathered.SHEETS)) == 63
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("films", nargs="?", type=pathlib.Path)
    given.add_argument("--from", dest="printed", type=pathlib.Path)
    given.add_argument("--page", action="store_true")
    given.add_argument("--dry", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.page:
        return print("\n\n=====\n\n".join(pages()[way] for way in ("list", "words")))
    sheets = gathered.sheets_of(gathered.SHEETS)
    if given.printed:
        return verdict([json.loads(line) for line in given.printed.read_text(encoding="utf-8").splitlines() if line.startswith("{")], sheets)
    paths = {path.stem: path for path in sorted(given.films.glob("*.mp4")) if path.stem in sheets} if given.films else {}
    if set(paths) != set(sheets):
        sys.exit(f"ended before the first call: {len(sheets) - len(paths)} films are missing")
    with concurrent.futures.ProcessPoolExecutor(4) as pool:
        films = {name: pictures for name, (pictures, _) in zip(paths, pool.map(gathered.pictures_of, paths.values()))}
    many = sum(len(pairs_of(pictures)) for pictures in films.values())
    print(f"{many} pairs, {many * sum(WAYS.values())} calls", file=sys.stderr)
    if given.dry:
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    return verdict(run(films, gathered.asked), sheets)


if __name__ == "__main__":
    main()
