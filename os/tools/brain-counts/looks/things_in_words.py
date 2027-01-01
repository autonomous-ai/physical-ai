#!/usr/bin/env python3
"""Where the older PICTURE has to go, as somebody else may be in it, the next look gets its WORDS, of the things alone (Radio, 8283469724 on #13392, 1 January; the PM's yes 8283507224). Does a look find again by them what is new, gone or
moved? Without either it can't say any of the three: it's asked as a first look then (`describe.md`), so what that way finds is none, and it isn't asked here.

    python3 -B ../films/moves/films.py FILMS      once, and only where they aren't yet: the free films
    URL=… KEY=… uv run --no-project --with opencv-python-headless python -B things_in_words.py FILMS > PRINT      four calls at once; how many there are it says first. `--dry` says that alone
    python3 -B things_in_words.py --from PRINT    the tables once more, asks nobody
    python3 -B things_in_words.py --page          both pages that are asked with words
    python3 -B things_in_words.py --test

Of each of the 63 films (`gathered.py`) every two pictures that follow each other are one pair, a desk every seven seconds, one in which things are put down every four; each pair by itself, so no answer hangs on the one before.
- `list`, once for each older picture: today's page of a first look with one line more, `things:`, each thing and where it is, and nobody (Reviewer 6, 8283481149)
- `picture`, twice: today's page with both pictures, as where the same face stays in view
- `words`, twice: the newer picture alone, and that line of the older one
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
The same once more with every "moved" left out of the answers by words, as words may be too coarse for that one (Reviewer 6): then the found ones are held against the picture's without its "moved". *If only this one holds, the page says "new" and "gone" alone.*
Under 10 things found with the picture there is no verdict.
**What it can't show:** two of the sheets' 79 things are *gone*, so nothing is said of these. A list written from another turn of the head, the lamp's own room and lens, and a list that is older than some seconds. The line costs letters in
each look that writes a place down: how many is told."""
import argparse, collections, concurrent.futures, json, os, pathlib, re, sys, time, urllib.error  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import gathered  # noqa: E402
from gathered import told  # noqa: E402

WAYS, AT_ONCE, FEW = {"list": 1, "picture": 2, "words": 2}, 4, 10
SEEN = "Answer in one line, which begins with \"seen:\", as the next one does:"
THINGS_LINE = ("things: each thing that is there and where it is, in a few words each, \"; \" between two, so that you would know later whether it is still there. Things alone: nobody, no part of anybody, nothing they wear or hold, and not "
               "whose it is. If there is none: no")
EDITS = (
    ("You get two pictures from your own eyes: the one you last wrote down, and the one you see now. Write down what you see now,",
     "You get one picture from your own eyes, what you see now, and the things that you wrote down when you last looked at this place. Write down what you see now,"),
    ("thing: the thing that is different, first how, then its name and its place:",
     "thing: the thing that is different from your list, first how, then its name and its place:"),
    ("how they sit and what they do are no thing.",
     "how they sit and what they do are no thing. Your list may lack a thing that had stood there all the while: call one new only if you would surely have written it down."),
    ("who: somebody who is in only one of the two pictures: \"came, ...\" or \"left, ...\" and who. Somebody who is in both and only moved did neither. If nobody did: no",
     "who: no, as your list says nothing of anybody"),
    ("doing: what they do now, in a few plain words, and what they did before if that was something else", "doing: what they do now, in a few plain words"),
    ("seen: what the newer picture shows,", "seen: what the picture shows,"),
    ("\"changed\" is whether the newer picture shows anything else than the older one: someone or something came, left, moved or does something new.",
     "\"changed\" is whether a thing came, is gone, was moved or is open, lit or done now, held against your list."),
)
# A thing that lies there may be somebody's; that somebody stands in the line is what mustn't be. Each is printed, to be read.
SOMEBODY = re.compile(r"\b(somebody|someone|person|people|man|men|woman|women|boy|girl|child|children|they|their|them|he|she|his|her|hers|hand|hands|finger|fingers|arm|arms|face|hair|head|wearing|wears|worn|held|holding|sitting|sits)\b", re.I)


def pages():
    """(the page of a first look with the line of things, the page with words in place of the older picture)"""
    folder = gathered.OS / "deploy/robots/lamp/thought"
    first, again = ((folder / name).read_text(encoding="utf-8").strip() for name in ("describe.md", "describe-again.md"))
    assert first.count(SEEN) == 1, "the page of a first look has changed"
    first = first.replace(SEEN, "Answer in two lines, each with its label:") + "\n" + THINGS_LINE
    for was, now in EDITS:
        assert again.count(was) == 1, f"the page has changed: {was[:50]}"
        again = again.replace(was, now)
    return first, again


def line_of_things(text):
    """What stands behind "things:", or None where the answer has no such line."""
    found = re.search(r"^\W*things\W*:[ *]*(.*)$", text, re.I | re.M)
    return found and found[1].strip(" *")


def before(things, seconds):
    there = "no thing" if re.fullmatch(r"\W*(no|none|nothing)?\W*", things, re.I) else f"these things: {things}"
    return f"One picture of the place, taken just now. When you last looked there, {seconds:g} s ago, you wrote down {there}"


def pairs_of(pictures):
    times = sorted(pictures)
    return list(zip(times, times[1:]))


def one_call(job, ask, lists):
    """{"way", "run", "film", "older", "newer", "text", "s"}"""
    way, run_, film, older, newer, pictures = job
    first, by_words = pages()
    began = time.time()
    for tried in (1, 2):
        try:
            if way == "list":
                text = ask(first, "What you see now:", [pictures[older]])
                good = line_of_things(text) is not None
            elif way == "picture":
                text = ask(gathered.pages()[0], gathered.words([older, newer]), [pictures[older], pictures[newer]])
                good = told.readable("look", text)
            else:
                things = lists.get((film, older))
                if things is None:  # No list, and the lamp would ask as at a first look.
                    text, good = "", False
                    break
                text = ask(by_words, before(things, newer - older), [pictures[newer]])
                good = told.readable("look", text)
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
    out, lists = [], {}

    def asks(jobs):
        with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as many:
            for one in many.map(lambda job: one_call(job, ask, lists), jobs):
                out.append(one)
                print(json.dumps(one, ensure_ascii=False), flush=True)
    all_ = [(film, older, newer, pictures) for film, pictures in films.items() for older, newer in pairs_of(pictures)]
    asks([("list", 1, *one) for one in all_])
    lists.update({(one["film"], one["older"]): line_of_things(one["text"]) for one in out if one["text"]})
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
    table = {("picture", ()): None, ("words", ()): None, ("picture", ("moved",)): None, ("words", ("moved",)): None}
    for way, leave in table:
        one = table[way, leave] = sums(way, leave)
        print(f"| {way}{', no `moved`' if leave else ''} | {one['asked']} | {len(one['found'])} of {2 * sum(sheets[film][n]['kind'] not in leave for film, n in could)} | {len(one['new'])} | {sum(what[5] for what in one['new'])} | {len(one['wrong'])} | "
              f"{one['unread']} | {one['letters']} |")
    long = sorted(map(len, things)) or [0]
    print(f"\nThe line of things: {long[len(long) // 2]} letters in the middle, {long[-1]} at the most, {sum(one['text'] == '' for one in by['list'])} looks without one, {sum(bool(re.fullmatch(r'(no|none|nothing)?[. ]*', line, re.I)) for line in things)} that name none.")
    print(f"**Lines with somebody in them, by these words: {len(somebody)}**" + "".join(f"\n- {film}, {at} s: {line[:200]}" for film, at, line in somebody))
    kinds = {way: collections.Counter(what[3] for what in table[way, ()]["wrong"]) for way in ("picture", "words")}
    print("\nTold wrongly, by kind: " + " · ".join(f"{way} " + ", ".join(f"{kind} {kinds[way][kind]}" for kind in told.THINGS) for way in kinds))
    sets = {way: {run_: {(film, n) for r, film, n in table[way, ()]["found"] if r == run_} for run_ in (1, 2)} for way in ("picture", "words")}
    lost = sorted((sets["picture"][1] & sets["picture"][2]) - sets["words"][1] - sets["words"][2])
    print(f"\n**Found with the picture both times, by words never: {len(lost)}**" + "".join(f"\n- {film}, {sheets[film][n]['from']:g} s, {sheets[film][n]['kind']}: {sheets[film][n]['what']}" for film, n in lost))
    print("\nCalled new by words though nothing came:" + "".join(f"\n- run {r}, {film}, {at} s{', stood there' if stood else ''}: {said[:120]}" for r, film, at, _, said, stood in table["words", ()]["new"]))
    ends = {}
    for leave in ((), ("moved",)):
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
        ends["words" + (", no moved" if leave else "")] = why
    print()
    for way, why in ends.items():
        print(f"**{way}: {'HELD' if not why else 'MISSED: ' + '; '.join(why)}**")
    return ends


def test():
    import contextlib
    import io
    first, by_words = pages()
    assert "things:" in first and "seen:" in first and "two pictures" not in by_words and "two lines" in first
    assert before("a mug, left of the keyboard", 7).endswith("7 s ago, you wrote down these things: a mug, left of the keyboard") and before("No.", 4).endswith("you wrote down no thing")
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
            name, now = pictures[-1].split()
            full, now = int(name[1:]) % 2, float(now)
            if "things:" in page and "five lines" not in page:
                assert len(pictures) == 1
                things = ["a pen", "a book at the left" if now < 17 or not full else "a book at the right"] + ["a cup"] * (full and now >= 10)
                return "seen: a desk\nthings: " + "; ".join(things + ["a phone in their hand"] * (fault == "names somebody" and name == "f03"))
            was = float(pictures[0].split()[1]) if len(pictures) == 2 else now - float(re.search(r"([\d.]+) s ago", text)[1])
            words_ = len(pictures) == 1
            assert words_ == ("you wrote down these things: a pen" in text) and words_ == ("held against your list" in page)
            things = ["new, a cup"] * bool(full and was < 10 <= now and not (words_ and fault == "blind")) + ["moved, the book"] * bool(full and was < 17 <= now and not (words_ and fault in ("blind", "coarse")))
            things += ["new, a pen"] * (words_ and fault == "forgetful" and name < "f30") + ["moved, a pen"] * (words_ and fault == "shaky" and name < "f30")
            return "" if words_ and fault == "silent" else say("; ".join(things) or "no")
        return ask
    for fault, whole, no_moved in (("", None, None), ("blind", "found", "found"), ("coarse", None, None), ("forgetful", "called new", "called new"), ("shaky", "told wrongly", None), ("names somebody", "somebody", "somebody"), ("silent", "unread", "unread")):
        with contextlib.redirect_stdout(io.StringIO()):
            ends = verdict(run(films, lamp(fault)), sheets)
        for why, word in zip(ends.values(), (whole, no_moved)):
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
        return print("\n\n=====\n\n".join(pages()))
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
