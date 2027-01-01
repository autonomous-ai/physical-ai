#!/usr/bin/env python3
"""Pictures gather and go along in ONE look, in their order, in place of a look for each (the PM, 8273572390 on #13392, 1 January). Of 307 looks with somebody there 204 found nothing, and each of them was asked by itself. Does a question
with three or four new pictures find as much as so many questions with one?

    python3 -B ../films/moves/films.py FILMS      once, and only where they aren't yet: the free films, some GB to fetch
    URL=… KEY=… uv run --no-project --with opencv-python-headless python -B gathered.py FILMS > PRINT     some 730 calls, four at once, about ten minutes
    python3 -B gathered.py --from PRINT           the tables once more, asks nobody
    URL=… KEY=… uv run --no-project --with opencv-python-headless python -B gathered.py --eight --with PRINT FILMS > PRINT2     behind it: some 170 calls, and held against that print's single looks; `--lines` and `--comes` the same with that page
    … gathered.py --lines FILMS > PRINT           without a print: today's single looks once more beside it, some 590 calls
    python3 -B gathered.py --page                 the page that is asked with several
    python3 -B gathered.py --test

Each of the 63 films is looked at from its first second on, a desk every seven seconds, one in which things are put down every four. *The lamp looks some every ten, but these films are half a minute long and those with things shorter still: a question
with four would hardly have any, and two in three of the things would be in no picture.* The first picture is the one last written
down. Every way gets the very same pictures, in the same order, each held against the last one in which something was different, as the program does it:
- `one`: today's page, one new picture a question; asked twice, all of it
- `three`, once, and `four`, twice: so many new ones in a question. What is left at a film's end goes along in a smaller one
- `rest`, once: what has gathered goes as soon as nothing has moved for three seconds, by the lamp's own measure, and with four at the latest (Brain Loop, 8274027504). *So a cup that stands there is asked of once the hand has gone. In these films somebody nearly always moves, 11 of 210 pictures are at rest: it can hardly differ from `four` here, and the lamp's own hour has to say what it costs*
- `eight`, twice, in a run of its own (`--eight`): twice as many pictures over the same seconds. Over 38 minutes of a quiet desk a picture each 5 s in place of 10 has 42 of 46 moments in it, where today's looks have 32 (`quiet_desk.py`): does our Qwen still tell
  what it sees in so many? *By the same bars, against the single looks of the first print, over the moments that those could see; what only these pictures show has a column of its own*
- `lines`, twice, in a run of its own (`--lines`): those pictures, seven new ones at the most as on the lamp, by the PM's page with a short line for each of them (`a_line_each.md`, 8277379638; its examples are of things that no sheet of ours has, as hear-m2 found the first ones in it). It saw 33 of 44 moments of a meeting, where today's looks saw 24; hardly a
  thing is put down there, and that is what these films have
- `comes`, twice (`--comes`): the same, and what has gathered goes as soon as more people are in the picture than in the last one asked of, as `has_a_reason` has it by the eyes; here by a small free detector's boxes (`room/boxes.json`) and never by the sheet, and no
  sooner behind the last question than today's looks follow each other
- `more`, twice, in a run of its own (`--more`): single looks as in `one`, by a page that has most of its words in `doing:`, the one line of what somebody does that a thought is ever told (`tells_more.md`). Today it asks for "a few plain words" there and gets 14 by the middle, and 56 for `seen:`, much of it walls and
  furniture, which goes into the day's record alone. *Its bars, set before any run, 1 January, 21:15: things and who came or left, each at most 1 in 20 fewer than `one`; what somebody does, at least as many; made up, no more; letters, at most a quarter more.* A longer line has more words that may fit the sheet by luck, so that is told beside it
- `--comes --by a_line_each_more.md`: as `comes`, by a page whose lines may have 60 words together, most of them for the picture in which the most happens, and no examples. On the sealed film the short one, ten words a picture, told too little (tests-9674, 1 January). *The bars of `comes` but for the letters, three quarters of today's for half; set before any run, 2 January, 2:35*
A picture that shows no cell of another light than the one before it is asked of in no way, as on the lamp.
**What is found,** by the sheets of Moves and Mirror PM (`../films/moves`): a thing (new, gone, moved, changed), who came or left, what somebody does, by any of the sheet's words, of a picture from a second before it begins until it's over. Each
part behind a ";" counts by itself, in both pages, and ticks one moment of the sheet, one that began since the older picture before all others, and none twice in one answer (core-loop-m2 on #13392); only what somebody does ticks all that it has a word of. Only moments that at least one of the pictures can show are counted. **Made up** is a thing, or somebody who came or left, that fits no moment of the sheet then, whatever its kind.

**Bars, set before any run, 1 January, 12:45; `four` against `one`, both runs of each together:**
| | |
|---|---|
| things found | at least as many |
| who came or left, what somebody does | each at most 1 in 20 fewer |
| made up | no more |
| letters written for all films | at most half |
| unread or without an answer | at most 3 in 100 of each way |
The same for `rest`, but letters: at most two thirds, as it asks oftener. *Set with this way, 1 January, 12:50, before any run.*
Told beside it without a bar: things and people found in a picture at most 20 s behind the moment, by the newest picture of the question, as the lamp gives a find that time.
Beside it, no bar: how many moments the same answers would tell by luck, each film's held against the next film's sheet. A question with four has more seconds in reach, so more of what it makes up finds something to fit.
If `four` and `rest` miss and `three` holds by its one run, that one is asked once more by itself before anything is built.
**What it can't show:** the lamp's own room and lens, a head that turns (the cameras stand still), pictures ten seconds apart (a cup that comes and goes between two is in none), and whether it matters that something is told half a minute later."""
import argparse, base64, collections, concurrent.futures, functools, json, os, pathlib, re, sys, time, urllib.error, urllib.request  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
OS = HERE.parents[2]
sys.path.insert(0, str(HERE.parent / "films"))
import told_by_a_film as told  # noqa: E402

SHEETS = HERE.parent / "films/moves"
EACH, MORE = HERE / "a_line_each.md", HERE / "tells_more.md"
EVERY_S, FIRST_S, WIDE, AT_ONCE = {"desk": 7, "thing": 4}, 1, 320, 4
WAYS = {"one": (1, 2), "three": (3, 1), "four": (4, 2), "rest": (4, 1), "eight": (8, 2), "lines": (7, 2), "comes": (7, 2), "more": (1, 2)}  # how many new pictures in a question at the most, how often it is all asked
APART = {"eight": 2, "lines": 2, "comes": 2, "more": 1}  # each only in a run of its own: so many times as many pictures, over the same seconds as four
STEP, STILL_S = 8, 3  # as `another.rs` has them: how far a cell's light moves, and for how long none has
KINDS = {"things": told.THINGS, "who": told.WHO, "does": ("does",)}
EDITS = (
    ("You get two pictures from your own eyes: the one you last wrote down, and the one you see now. Write down what you see now, so that",
     "You get several pictures from your own eyes of the same place, in the order they were taken: the one you last wrote down, those you took since, and last the one you see now. Write down what happened from each to the next and what you see now, so that"),
    ("thing: the thing that is different, first how, then its name and its place:",
     "thing: each thing that is different from one picture to a later one, in the order it happened, \"; \" between two, and one that came and went again twice; of each first how, then its name and its place:"),
    ("who: somebody who is in only one of the two pictures: \"came, ...\" or \"left, ...\" and who. Somebody who is in both and only moved did neither.",
     "who: everybody who isn't in all of the pictures, in the order it happened, \"; \" between two: \"came, ...\" or \"left, ...\" and who. Somebody who is in all of them and only moved did neither."),
    ("doing: what they do now, in a few plain words, and what they did before if that was something else",
     "doing: what they do, in a few plain words, and where it is something else in a later picture, that as well, in the order it happened, \"; \" between two"),
    ("seen: what the newer picture shows,", "seen: what the last picture shows,"),
    ("\"changed\" is whether the newer picture shows anything else than the older one:", "\"changed\" is whether any of the pictures shows anything else than the one before it:"),
)


def pages():
    page = (OS / "deploy/robots/lamp/thought/describe-again.md").read_text(encoding="utf-8").strip()
    several = page
    for was, now in EDITS:
        assert several.count(was) == 1, f"the page has changed: {was[:50]}"
        several = several.replace(was, now)
    return page, several


def words(times):
    """What stands before the pictures: with one new one as the program has it."""
    ago = lambda at: "just now" if at == times[-1] else f"{times[-1] - at:.0f} s ago"  # noqa: E731
    if len(times) == 2:
        return f"Two pictures of the same place, the older one first. The one you last wrote down was taken {ago(times[0])}, the one you see now {ago(times[1])}."
    between = ", ".join(ago(at) for at in times[1:-1])
    return f"{len(times)} pictures of the same place, the oldest first. The one you last wrote down was taken {ago(times[0])}, those since {between}, the one you see now just now."


def by_second(times):
    """The same with a second for each, from the one last written down on, as `a_line_each.md` wants them."""
    at = [f"{one - times[0]:.0f} s" for one in times]
    return f"{len(times)} pictures of the same place, in the order they were taken: {at[0]}, the one you last wrote down; {', '.join(at[1:-1])}; and {at[-1]}, the one you see now."


def asked(page, text, pictures):
    model, base = next(line.split() for line in (OS / "deploy/robots/lamp/models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))[1:3]
    base = (os.environ.get("URL") or base).rstrip("/").removesuffix("/chat/completions")
    content = [{"type": "text", "text": text + "\n/no_think"}, *({"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + one}} for one in pictures)]
    body = {"model": os.environ.get("MODEL") or model, "stream": False, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 900, "messages": [{"role": "system", "content": page}, {"role": "user", "content": content}]}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=90) as answer:
        return json.load(answer)["choices"][0]["message"].get("content") or ""


def pictures_of(path, often=1):
    """({second: a small picture as the lamp has it, as base64}, the seconds at which nothing has moved for a while)"""
    import cv2
    import numpy as np
    film, out, rests, had = cv2.VideoCapture(str(path)), {}, set(), None
    rate, count = film.get(cv2.CAP_PROP_FPS), int(film.get(cv2.CAP_PROP_FRAME_COUNT))

    whole = lambda at: int(at) if at == int(at) else at  # noqa: E731

    def light(at):
        film.set(cv2.CAP_PROP_POS_FRAMES, round(at * rate))
        there, picture = film.read()
        # The cameras stand still, so nothing has to be laid on each other first.
        return cv2.resize(cv2.resize(cv2.cvtColor(picture, cv2.COLOR_BGR2GRAY), (160, 120), interpolation=cv2.INTER_AREA).astype(np.float32), (16, 12), interpolation=cv2.INTER_AREA) if there else None
    other = lambda a, b: a is None or b is None or bool((np.abs(a - b) >= STEP).any())  # noqa: E731
    step, until = EVERY_S[path.stem.split("-")[0]] / often, int(count / rate)
    for at in (whole(FIRST_S + n * step) for n in range(until) if FIRST_S + n * step < until):
        now = light(at)
        if had is not None and not other(now, had):
            continue
        had = now
        before = [light(at - n) for n in range(STILL_S + 1) if at - n >= 0]
        if len(before) > STILL_S and not any(other(a, b) for a, b in zip(before, before[1:])):
            rests.add(at)
        film.set(cv2.CAP_PROP_POS_FRAMES, round(at * rate))
        there, picture = film.read()
        if there:
            high = round(picture.shape[0] * WIDE / picture.shape[1])
            out[at] = base64.b64encode(cv2.imencode(".jpg", cv2.resize(picture, (WIDE, high), interpolation=cv2.INTER_AREA), [cv2.IMWRITE_JPEG_QUALITY, 80])[1].tobytes()).decode()
    return out, rests


LINE = re.compile(r"^\W*(\d+)\s*s\b\W*?:[ *]*(.*)$", re.I | re.M)
SAME = re.compile(r"\W*(same|nobody)\W*$", re.I)  # and nothing else: "same, but smiles now" says something (Reviewer 4)
AT = re.compile(r"^\W*\d+\s*s\b\W*?:[ *]*", re.I)


def is_read(text):
    """An answer by either page. By the one with a line for each picture it has such lines, and says something of things and of who."""
    return told.readable("look", text) if not LINE.search(text) else {"thing", "who"} <= set(told.parsed(text))


LONG = {}  # how many seconds each film has


def says_yes(text):
    if LINE.search(text):
        return any(kind for kind, _ in parts(text))
    return not re.match(r"\W*no\b", told.parsed(text).get("changed", ""), re.I)


def in_picture(name, at, long):
    """How many people a small detector has in the film's picture of that second."""
    frames = boxes()[name]
    return sum(sure >= .5 and wide * high >= .03 for _, _, wide, high, sure in frames[min(len(frames) - 1, int(at / long * len(frames)))])


@functools.lru_cache
def boxes():
    return json.loads((HERE / "room/boxes.json").read_text(encoding="utf-8"))


def look_through(name, pictures, way, ask, rests=(), lines=False, many=None, least=0, single=None):
    """Its answers one behind the other: [{"times": the new pictures' seconds, "text", "s"}]. What was last written down stays the older one until something is different."""
    (one_page, several), times, out = pages(), sorted(pictures), []
    older, new, asked_last = times[0], times[1:], times[0]
    one_page = single or one_page
    while new:
        # Of more who are there than at the last look, by whoever sees them; and what nobody saw come waits for the seventh.
        goes = lambda at: at in rests or many is not None and many[at] > many[asked_last] and at - asked_last >= least  # noqa: E731
        size = next((n for n, at in enumerate(new[:way], 1) if goes(at)), way)
        these, new = new[:size], new[size:]
        shown = [older, *these]
        for tried in (1, 2):
            began = time.time()
            try:
                page, before = (one_page, words(shown)) if len(these) == 1 else (EACH.read_text(encoding="utf-8").strip(), by_second(shown)) if lines else (several, words(shown))
                text = ask(page, before, [pictures[at] for at in shown])
            except urllib.error.HTTPError as why:
                if why.code in (401, 403):
                    raise
                text = ""
            except (OSError, ValueError, KeyError):
                text = ""
            if is_read(text):
                break
        good = is_read(text)
        out.append({"film": name, "older": older, "times": these, "text": text if good else "", "s": round(time.time() - began, 1)})
        asked_last = these[-1]
        if good and says_yes(text):
            older = these[-1]
    return out


def who_comes(name, pictures):
    long = LONG.get(name) or max(pictures)
    return {"many": {at: in_picture(name, at, long) for at in pictures}, "least": EVERY_S[name.split("-")[0]]}


def run(films, ask, ways=tuple(way for way in WAYS if way not in APART)):
    """Every film in every way; the calls of one film and way go one behind the other, as each goes by the one before."""
    jobs = [(name, pictures, way, n) for n in (1, 2) for name, (pictures, _) in films.items() for way in ways if n <= WAYS[way][1]]
    lines = []
    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as many:
        for (_, _, way, n), answers in zip(jobs, many.map(lambda job: look_through(job[0], job[1], WAYS[job[2]][0], ask, films[job[0]][1] if job[2] == "rest" else (), job[2] in ("lines", "comes"), **(who_comes(*job[:2]) if job[2] == "comes" else {"single": MORE.read_text(encoding="utf-8").strip()} if job[2] == "more" else {})), jobs)):
            for one in answers:
                lines.append({"way": way, "run": n, **one})
                print(json.dumps(lines[-1], ensure_ascii=False), flush=True)
    return lines


def parts(text):
    """[(kind, words)] that an answer names, each part behind a ";" by itself. One without a how goes with the one before."""
    said, out, lines = told.parsed(text), [], [(int(at), what) for at, what in LINE.findall(text)]
    if re.match(r"\W*no\b", said.get("changed", ""), re.I):
        return out
    for label, forms in (("thing", told.THINGS), ("who", told.WHO)):
        for part in said.get(label, "").split(";"):
            part = AT.sub("", part)
            how = re.match(r"\W*(\w+)", part)
            if how and how[1].lower() in forms:
                out.append((how[1].lower(), part))
            elif how and out and out[-1][0] in forms:
                out[-1] = (out[-1][0], out[-1][1] + ";" + part)
    does = "; ".join(what for _, what in lines if not SAME.match(what)) if lines else said.get("doing")
    return out + ([("does", does)] if does else [])


def how_many(said):
    """Of those who came or left in one part: "left, three people" tells three. Without a number it tells one, and "some" and "others" are no number."""
    number = re.match(r"\W*\w+\W+(?:the\s+|all\s+|about\s+)*(\d|two|both|three|four|five)\b", said, re.I)
    return {"both": 2, "two": 2, "three": 3, "four": 4, "five": 5}.get(number[1].lower()) or int(number[1]) if number else 1


def shows(moment, at):
    return moment["from"] - told.EARLY_S <= at <= moment["until"]


def judged(moments, answers):
    """({a moment found, by number: how many seconds behind its beginning}, [what was made up])"""
    found, made_up = {}, []
    for one in answers:
        ticked = set()
        there = [n for n, moment in enumerate(moments) if any(shows(moment, at) for at in one["times"])]
        for kind, said in parts(one["text"]):
            meant = [n for n in there if not moments[n]["words"] or told.says(moments[n]["words"], said)]
            right = [n for n in meant if moments[n]["kind"] == kind]
            # One thing told is one moment: the first that fits and that nothing in this answer has told yet, before all others one that began since the older picture. Else a question with four that tells the first of three who came would have told all three (core-loop-m2).
            new = right if kind == "does" else sorted((n for n in right if n not in ticked), key=lambda n: not one["older"] < moments[n]["from"] <= one["times"][-1] + told.EARLY_S)[:how_many(said) if kind in told.WHO else 1]
            ticked.update(new)
            for n in new:
                found.setdefault(n, max(0, one["times"][-1] - moments[n]["from"]))
            family = next(forms for forms in KINDS.values() if kind in forms)
            if kind != "does" and not any(moments[n]["kind"] in family for n in meant):
                made_up.append((one["times"][-1], said.strip()))
    return found, made_up


def verdict(lines, sheets, seconds=None):
    by = collections.defaultdict(list)
    for one in lines:
        by[one["way"], one["run"], one["film"]].append(one)
    films = sorted({one["film"] for one in lines})
    # What today's looks could have seen: by that "nothing lost" is judged. What only denser pictures show stands by itself, or ten lost would be made good by ten others (core-loop-m2).
    times = {film: sorted({at for one in lines if one["film"] == film and one["way"] == "one" for at in one["times"]}) for film in films}
    could = {(film, n): moment for film in films for n, moment in enumerate(sheets[film]) if any(moment["kind"] in kinds for kinds in KINDS.values()) and any(shows(moment, at) for at in times[film])}
    had = [way for way in WAYS if any(one["way"] == way for one in lines)]
    runs = {}
    for way, often in ((way, WAYS[way][1]) for way in had):
        for run_ in range(1, often + 1):
            hits, made_up, more_seen = {}, [], 0
            for film in films:
                found, more = judged(sheets[film], by[way, run_, film])
                hits.update({(film, n): late for n, late in found.items() if (film, n) in could})
                more_seen += sum((film, n) not in could and any(sheets[film][n]["kind"] in kinds for kinds in KINDS.values()) for n in found)
                made_up += [(film, *one) for one in more]
            mine = [one for one in lines if one["way"] == way and one["run"] == run_]
            luck = sum(len({n for n in judged(sheets[other], by[way, run_, film])[0] if sheets[other][n]["kind"] != "does"}) for film, other in zip(films, films[1:] + films[:1]))
            runs[way, run_] = {"more": more_seen, "luck": luck, "hits": hits, "made up": made_up, "letters": sum(len(one["text"]) for one in mine), "asked": len(mine), "unread": sum(not one["text"] for one in mine), "s": sum(one["s"] for one in mine)}
    many = {name: sum(moment["kind"] in kinds for moment in could.values()) for name, kinds in KINDS.items()}
    of = lambda key, name: sum(could[hit]["kind"] in KINDS[name] for hit in runs[key]["hits"])  # noqa: E731
    print(f"\n{len(films)} films, moments that a picture of the single looks can show: " + ", ".join(f"{name} {n}" for name, n in many.items()) + "\n\n| new pictures a question | questions | things | who | does | and more, that no single look could see | things and who within 20 s | made up | things and who, by luck | letters in all | a question | unread |\n|---|" + "---:|" * 11)
    for key, one in runs.items():
        print(f"| {key[0]}, run {key[1]} | {one['asked']} | " + " | ".join(str(of(key, name)) for name in KINDS) + f" | {one['more']} | {sum(late <= 20 and could[hit]['kind'] != 'does' for hit, late in one['hits'].items())} | {len(one['made up'])} | {one['luck']} | {one['letters']} | {one['letters'] / max(one['asked'], 1):.0f} | {one['unread']} |")
    each = [what for one in lines if one["way"] in ("lines", "comes") for _, what in LINE.findall(one["text"])]
    if each:
        begins = [what for what in each if re.match(r"\W*(same|nobody)\b", what, re.I)]
        print(f"\nOf {len(each)} lines {len(begins)} begin with \"same\" or \"nobody\", and {sum(not SAME.match(what) for what in begins)} of these go on.")
    if {"more", "lines", "comes"} & set(had):
        told_ = lambda way: [" ".join(what.split()) for one in lines if one["way"] == way for kind, what in parts(one["text"]) if kind == "does"]  # noqa: E731
        luck = lambda way: sum(len({n for n in judged(sheets[other], by[way, run_, film])[0] if sheets[other][n]["kind"] == "does"}) for run_ in (1, 2) for film, other in zip(films, films[1:] + films[:1]))  # noqa: E731
        long = lambda way: sorted(len(what.split()) for what in told_(way)) or [0]  # noqa: E731
        cut = lambda way: sum(len("; ".join(what for _, what in parts(one["text"]))) > 480 for one in lines if one["way"] == way)  # noqa: E731
        print("\n| | words in `doing:`, middle and most | longer than the 480 letters a thought is told | what somebody does, by luck, both runs |\n|---|---:|---:|---:|" + "".join(f"\n| {way} | {long(way)[len(long(way)) // 2]} · {long(way)[-1]} | {cut(way)} | {luck(way)} |" for way in ("one", "lines", "comes", "more") if way in had))
    both = lambda way: [runs[way, n + 1] for n in range(WAYS[way][1])]  # noqa: E731
    always = lambda way: {hit for hit in could if all(hit in one["hits"] for one in both(way))}  # noqa: E731
    never = lambda way: {hit for hit in could if not any(hit in one["hits"] for one in both(way))}  # noqa: E731
    for way in (way for way in ("four", "rest", "eight", "lines", "comes", "more") if way in had):
        for word, which in ((f"found by single looks both times, not by `{way}`", always("one") & never(way)), (f"by `{way}` each time, by single looks neither time", always(way) & never("one"))):
            print(f"\n**{word}: {len(which)}**" + "".join(f"\n- {film}, {could[film, n]['from']:g} s, {could[film, n]['kind']}: {could[film, n]['what']}" for film, n in sorted(which)))
        print(f"\nMade up by `{way}`:" + "".join(f"\n- run {n}, {film}, {at} s: {said[:120]}" for n in range(1, WAYS[way][1] + 1) for film, at, said in runs[way, n]["made up"]))

    def misses(way):
        """By the runs that way has, against as many of today's."""
        mine, often = both(way), WAYS[way][1]
        share = often / WAYS["one"][1]
        total = lambda way_, name: sum(of((way_, n + 1), name) for n in range(WAYS[way_][1]))  # noqa: E731
        sums = lambda all_, what: sum(len(one[what]) if what == "made up" else one[what] for one in all_)  # noqa: E731
        out = [f"{name}: {total(way, name)} for {total('one', name) * share:g}" for name, least in ((("things", .95), ("who", .95), ("does", 1)) if way == "more" else (("things", 1), ("who", .95), ("does", .95))) if total(way, name) < least * share * total("one", name)]
        if sums(mine, "made up") > share * sums(both("one"), "made up"):
            out.append(f"made up: {sums(mine, 'made up')} for {share * sums(both('one'), 'made up'):g}")
        if sums(mine, "letters") > (2 / 3 if way == "rest" else 5 / 4 if way == "more" else 3 / 4 if way == "comes" and EACH.name != "a_line_each.md" else 1 / 2) * share * sums(both("one"), "letters"):
            out.append(f"letters: {100 * sums(mine, 'letters') / max(1, share * sums(both('one'), 'letters')):.0f} of 100")
        if any(100 * sums(all_, "unread") > 3 * sums(all_, "asked") for all_ in (mine, both("one"))):
            out.append("too many unread")
        return out
    ends = {way: misses(way) for way in ("four", "rest", "three", "eight", "lines", "comes", "more") if way in had}
    print()
    for way, why in ends.items():
        print(f"**{way}: {'HELD' if not why else 'MISSED: ' + '; '.join(why)}**" + (" *(one run; no verdict by itself)*" if WAYS[way][1] == 1 else ""))
    return ends


def sheets_of(folder):
    sheets, wrong = told.all_sheets(str(folder))
    assert not wrong, "a sheet can't be read"
    return sheets


def test():
    today, several = pages()
    assert "two pictures" in today and "two pictures" not in several and "; " in several and len(several) < 1.5 * len(today)
    assert words([1, 8]) == "Two pictures of the same place, the older one first. The one you last wrote down was taken 7 s ago, the one you see now just now."
    assert words([1, 8, 15, 22]) == "4 pictures of the same place, the oldest first. The one you last wrote down was taken 21 s ago, those since 14 s ago, 7 s ago, the one you see now just now."
    answer = lambda thing="no", who="no", doing="", changed="yes", seen="a desk": f"changed: {changed}\nthing: {thing}\nwho: {who}\ndoing: {doing}\nseen: {seen}"  # noqa: E731
    assert parts(answer("new, a cup, at the left; gone, the cup", "came, somebody in red", "they drink; they read")) == [("new", "new, a cup, at the left"), ("gone", " gone, the cup"), ("came", "came, somebody in red"), ("does", "they drink; they read")]
    assert parts(answer("new, a cup; blue", changed="yes"))[0] == ("new", "new, a cup; blue") and not parts(answer("new, a cup", changed="no")) and not parts(answer())
    moment = lambda at, until, kind, *words_: {"from": at, "until": until, "kind": kind, "words": list(words_), "act": "no", "what": "x"}  # noqa: E731
    cup = [moment(9, 20, "new", "cup"), moment(20, 99, "gone", "cup"), moment(3, 30, "does", "drink")]
    found, made_up = judged(cup, [{"older": 1, "times": [8, 15, 22], "text": answer("new, a cup; gone, the cup; new, a hat", doing="they drink")}])
    assert set(found) == {0, 1, 2} and found[0] == 13 and [said for _, said in made_up] == ["new, a hat"]
    assert judged(cup, [{"older": 8, "times": [15], "text": answer("moved, the cup")}]) == ({}, []), "under another kind it is neither found nor made up"
    assert judged(cup, [{"older": 0, "times": [1], "text": answer("new, a cup")}])[1], "before it was there"
    two = [moment(2, 99, "came"), moment(9, 99, "came"), moment(3, 99, "new", "cup"), moment(9, 99, "new", "cup")]
    assert judged(two, [{"older": 1, "times": [8, 15], "text": answer("new, a cup", "came, somebody")}])[0].keys() == {0, 2}, "one told is one"
    assert judged(two, [{"older": 8, "times": [15], "text": answer("new, a cup")}])[0].keys() == {3}, "the one that came since"
    assert judged(two, [{"older": 1, "times": [8, 15], "text": answer("new, a cup; new, a red cup", "came, somebody; came, another")}])[0].keys() == {0, 1, 2, 3}

    # A lamp on made films: a cup comes at 10 and somebody drinks, every other film has nobody and nothing.
    sheets = {f"f{n:02}": [moment(10, 99, "new", "cup"), moment(10, 99, "does", "drink"), moment(16, 99, "came"), moment(16, 99, "new", "book"), moment(23, 99, "came")] if n % 2 else [] for n in range(40)}
    films = {name: ({at: f"{name} {at}" for at in range(1, 30, 7)}, {15}) for name in sheets}

    def lamp(fault=""):
        def ask(page, text, pictures):
            name, older = pictures[0].split()
            seconds = [float(one.split()[1]) for one in pictures]
            full, four = int(name[1:]) % 2, len(pictures) > 2
            new = any(was < 10 <= now for was, now in zip(seconds, seconds[1:]))
            if fault == "nothing":
                return ""
            if not full and not (fault == "makes up" and four):
                return answer(changed="no")
            if fault == "makes up" and four and not full:
                return answer("new, a hat")
            between = lambda at: any(was < at <= now for was, now in zip(seconds, seconds[1:]))  # noqa: E731
            things = ["new, a cup"] * (new and not (fault == "loses" and four and name == "f01")) + ["new, a book"] * between(16)
            things += ["new, a pen"] * (len(pictures) > 5 and seconds[0] < 3)
            if fault == "another instead" and len(pictures) > 5 and "new, a cup" in things:
                things.remove("new, a cup")
            who = ["came, somebody"] * between(16) + ["came, another"] * between(23)
            if fault == "only the first" or fault == "many" and len(pictures) > 5:
                things, who = things[:1], who[:1]
            return answer("; ".join(things) or "no", "; ".join(who) or "no", "they drink" if seconds[-1] >= 10 else "", seen="a desk " * (400 if fault == "long" and four else 20))
        return ask
    import contextlib
    import io
    for fault, word in (("", None), ("loses", "things"), ("only the first", "things"), ("only the first", "who"), ("makes up", "made up"), ("long", "letters"), ("nothing", "unread")):
        with contextlib.redirect_stdout(io.StringIO()):
            ends = verdict(run(films, lamp(fault)), sheets)
        assert (not ends["four"]) if word is None else any(word in why for why in ends["four"]), (fault, ends)
    dense = {name: ({at: f"{name} {at}" for at in (1, 4.5, 8, 11.5, 15, 18.5, 22, 25.5, 29)}, ()) for name in sheets}
    sheets = {name: [*its, *([moment(3, 5, "new", "pen")] if its else [])] for name, its in sheets.items()}  # only the denser pictures have it
    for fault, held in (("", True), ("many", False), ("another instead", False)):
        with contextlib.redirect_stdout(io.StringIO()):
            ends = verdict(run(films, lamp(), ("one",)) + run(dense, lamp(fault), ("eight",)), sheets)
        assert set(ends) == {"eight"} and (not ends["eight"]) == held, (fault, ends)
    def by_line(fault=""):
        def ask(page, text, pictures):
            if len(pictures) == 2:
                return lamp()(page, text, pictures)
            assert page.startswith("You are a small robot lamp") and "one short line for each picture" in page and text.startswith(f"{len(pictures)} pictures")
            seconds = [float(one.split()[1]) for one in pictures]
            full, at = int(pictures[0][1:3]) % 2, [f"{one - seconds[0]:.0f} s" for one in seconds]
            came = lambda when: next((at[n + 1] for n, (was, now) in enumerate(zip(seconds, seconds[1:])) if was < when <= now), None)  # noqa: E731
            things = [f"{came(when)}: new, a {what}" for when, what in ((3, "pen"), (10, "cup"), (16, "book")) if full and came(when) and (fault, what) != ("loses", "cup")]
            who = [f"{came(when)}: came, somebody" for when in (16, 23) if full and came(when)]
            return "\n".join(f"{one}: " + ("they drink" if full and when >= 10 else "same") for one, when in zip(at[1:], seconds[1:])) + f"\nthing: {'; '.join(things) or 'no'}\nwho: {'; '.join(who) or 'no'}\nseen: " + ("a desk" if things or who else "no")
        return ask
    for fault, held in (("", True), ("loses", False)):
        with contextlib.redirect_stdout(io.StringIO()):
            ends = verdict(run(films, lamp(), ("one",)) + run(dense, by_line(fault), ("lines",)), sheets)
        # The made single looks write next to nothing, so how much is written isn't tried here.
        assert set(ends) == {"lines"} and (not [why for why in ends["lines"] if not why.startswith("letters")]) == held, (fault, ends)
    for fault, word in (("", None), ("forgets", "does"), ("dreams", "made up")):
        def told_more(page, text, pictures, fault=fault):
            assert "most of your words go here" in page and len(pictures) == 2
            said = lamp()(page, text, pictures)
            return said.replace("they drink", "they sit") if fault == "forgets" else answer("new, a hat") if fault == "dreams" and "changed: no" in said else said
        with contextlib.redirect_stdout(io.StringIO()):
            ends = verdict(run(films, lamp(), ("one",)) + run(films, told_more, ("more",)), sheets)
        assert set(ends) == {"more"} and ((not ends["more"]) if word is None else any(word in why for why in ends["more"])), (fault, ends)
    line = "5 s: talks\n10 s: same\n15 s: nobody\nthing: 5 s: new, a cup; 10 s: gone, the cup\nwho: **15 s:** left, somebody\nseen: a desk"
    assert parts(line) == [("new", "new, a cup"), ("gone", "gone, the cup"), ("left", "left, somebody"), ("does", "talks")] and is_read(line) and not is_read("5 s: talks")
    assert ("does", "same, but smiles now") in parts("5 s: same, but smiles now\nthing: no\nwho: no\nseen: no") and says_yes("5 s: nobody new, they write\nthing: no\nwho: no\nseen: no")
    assert not says_yes("5 s: same\n10 s: Nobody.\nthing: no\nwho: no\nseen: no") and by_second([1, 4.5, 8]) == "3 pictures of the same place, in the order they were taken: 0 s, the one you last wrote down; 4 s; and 7 s, the one you see now."
    assert [how_many(said) for said in ("left, three people in grey", "left, the two others", "came, both", "came, somebody with two cups", "left, 4 of them", "left, others")] == [3, 2, 2, 1, 4, 1]
    three = [moment(at, 99, "left") for at in (9, 12, 14)]
    assert judged(three, [{"older": 1, "times": [8, 15], "text": answer(who="left, three people")}])[0].keys() == {0, 1, 2} and len(judged(three, [{"older": 1, "times": [8, 15], "text": answer(who="left, somebody")}])[0]) == 1
    went = look_through("f01", dense["f01"][0], 7, by_line(), lines=True, many={1: 0, 4.5: 0, 8: 1, 11.5: 1, 15: 2, 18.5: 1, 22: 1, 25.5: 1, 29: 1}, least=7)
    assert [one["times"] for one in went] == [[4.5, 8], [11.5, 15], [18.5, 22, 25.5, 29]], "as soon as more are there than at the last look"
    first = look_through("f00", films["f00"][0], 1, lamp())
    assert [one["times"] for one in first] == [[8], [15], [22], [29]] and [len(one["times"]) for one in look_through("f00", films["f00"][0], 3, lamp())] == [3, 1]
    assert [one["times"] for one in look_through("f00", films["f00"][0], 4, lamp(), {15})] == [[8, 15], [22, 29]], "it goes once it's still"
    seen = []
    look_through("f00", films["f00"][0], 1, lambda page, text, pictures: seen.append(pictures[0]) or answer(changed="no"))
    assert seen == ["f00 1"] * 4, "nothing was different: the one last written down stays the older one"
    assert len(sheets_of(SHEETS)) == 63
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("films", nargs="?", type=pathlib.Path)
    given.add_argument("--from", dest="printed", type=pathlib.Path)
    given.add_argument("--page", action="store_true")
    given.add_argument("--eight", action="store_true")
    given.add_argument("--lines", action="store_true")
    given.add_argument("--comes", action="store_true")
    given.add_argument("--more", action="store_true")
    given.add_argument("--by", type=pathlib.Path)
    given.add_argument("--with", dest="beside", type=pathlib.Path)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.by:
        global EACH
        EACH = given.by
        assert "one short line for each picture" in EACH.read_text(encoding="utf-8"), "no page for several pictures"
    if given.page:
        return print(pages()[1])
    sheets = sheets_of(SHEETS)
    printed = lambda path: [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line.startswith("{")]  # noqa: E731
    beside = [one for one in printed(given.beside) if one["way"] == "one"] if given.beside else []
    if given.printed:
        return verdict(beside + printed(given.printed), sheets)
    if given.eight and not beside:
        sys.exit("ended before the first call: --eight is held against the single looks of a first print, --with PRINT")
    paths = {path.stem: path for path in sorted(given.films.glob("*.mp4")) if path.stem in sheets}
    if set(paths) != set(sheets):
        sys.exit(f"ended before the first call: {len(sheets) - len(paths)} films are missing")
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    own = next((way for way in APART if getattr(given, way)), None)
    of = lambda often: dict(zip(paths, pool.map(pictures_of, paths.values(), [often] * len(paths))))  # noqa: E731
    LONG.update({film: long for film, long in told.agreed(told.lengths(str(SHEETS))).items()})
    with concurrent.futures.ProcessPoolExecutor(4) as pool:
        films, dense = of(1) if not own or not beside else {}, of(APART[own]) if own else {}
    if not own:
        return verdict(run(films, asked), sheets)
    verdict((beside or run(films, asked, ("one",))) + run(dense, asked, (own,)), sheets)


if __name__ == "__main__":
    main()
