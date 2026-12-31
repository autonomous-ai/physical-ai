#!/usr/bin/env python3
"""A film with a sheet of what happens in it, and what the lamp's look and thought answered to it: what was found, how many seconds later, and what was made up?

    told_by_a_film.py SHEETS ANSWERS [OTHER ANSWERS]    a folder of NAME.csv; a file of JSON lines for each build
    told_by_a_film.py --check SHEETS                    the sheets alone: what in them can't be read
    told_by_a_film.py --test

**A sheet** has the line `from,until,kind,words,act,what` and then one for each moment (the form of 31 December, #13270): the second at which it can first be told from the picture; the last one at which it can still be seen, or
nothing for the film's end; its kind, one of `KINDS`; words of which any one, whole or in a regular form ("cups", "sitting", "smoking"), shows that this is meant, as `cup|mug`; whether a friend would say or do something: yes, no or either. With no moment, nothing
happens in the film. `talks` is Mirror PM's reader's and passed over here.
**An answer:** {"film": NAME, "at": second of its newest picture, "came": second at which it was there, "by": look, them or thought, "text": as the model gave it}.
A second below nought is the film's first picture, which stands for a while before it begins, so that there is an older one of the same room. What is said or done of that belongs to no moment, and is left out and counted
(Results, 8240213474: a look up from before the film had passed for the greeting).
**Never looked:** no answer of the kind that could tell was of a picture in the moment's time. It isn't found all the same, and it is the timing's fault and not the model's.
**How long a film is** has to be known: {"film": NAME, "long": seconds} among the answers, or `from_s` and `to_s` of it in a .jsonl beside the sheets. A picture from outside it is refused.

**Found** is a moment if a look or `them` names its kind, and one of its words where it has any, of a picture between its `from`, a second earlier at most, and its `until`. Two who write a sheet may lie that far apart.
**One find is one moment,** unless it names each by a word that the others don't have: "new, a cup and a book" is both. Fits it several otherwise that nothing has found yet, nobody can say which it saw: they are open, for the readers.
The same answer twice is one.
**Beside another:** between two looks a cup, a book and a plate were put down, and the look, which is asked for one thing, named the cup. The book isn't found and counts so; but the lamp did see that something was put there, and that stands in a
column of its own (Moves, 8238546718).
**Under another kind:** the words are right and the kind isn't, as "moved" for a cup that is new. It isn't found, and not made up either.
**Made up** is what a look or `them` names that fits no moment. `does` is never made up: the look always says what they do.
**Did anything** in the time of a moment: a thought of a picture in that time took any action. That it meant this moment nobody here can say, a timer may have gone off: each is printed for the readers, and enough of them is no pass.
**Not asked is no "no".** A film without an answer that can be read (a look's for things and people, one of `them` for a face, a thought's for what it did) leaves its moments open.

**Bars, set before any film was run (31 Dec 2026, 6:13):** of a kind with ten moments and more 9 of 10 found · of the films in which nothing happens 9 of 10 without a find · of the moments with `yes` 9 of 10 acted on, of those with
`no` at most 1 of 10. Under ten that aren't open: no verdict. Held or missed is said only if it stays so whatever the open ones were (Results, 8237820486)."""
import collections, contextlib, csv, glob, io, json, math, os, re, statistics, sys, tempfile  # noqa: E401

HEAD = ["from", "until", "kind", "words", "act", "what"]
THINGS, WHO, FACES = ("new", "gone", "moved", "changed"), ("came", "left"), {"smiles": "smiles", "laughs": "laughs", "tired": "tired", "sad": "sad"}
KINDS, PASSED = (*WHO, *THINGS, "danger", *FACES, "does"), ("talks",)
ACT = ("yes", "no", "either")
EARLY_S, FEW = 1.0, 10
LABEL = re.compile(r"^\W*([a-z]+)\W*?:[ *]*(.*)$", re.I)  # Any label: a line that the page gets later must not hide the rest.
DEED = re.compile(r"^\s*- *([a-z_ ]+?) *: *(.*)$", re.M | re.I)


def sheet(name):
    """([moment], [what can't be read]) of one film."""
    moments, wrong = [], []
    with open(name, newline="", encoding="utf-8-sig") as file:
        rows = list(csv.reader(file))
    if not rows or [one.strip() for one in rows[0]] != HEAD:
        return [], ["its first line isn't " + ",".join(HEAD)]
    for n, row in enumerate(rows[1:], 2):
        if not any(one.strip() for one in row):
            continue
        if len(row) != len(HEAD):
            wrong.append(f"line {n}: {len(row)} fields, not {len(HEAD)}; a comma in the text needs quotes around it")
            continue
        first, last, kind, words, act, what = (one.strip() for one in row)
        try:
            begins, ends = float(first), float(last) if last else math.inf
        except ValueError:
            wrong.append(f"line {n}: a second is no number")
            continue
        if not 0 <= begins <= ends:  # Also a "nan".
            wrong.append(f"line {n}: it ends before it begins")
        elif kind not in (*KINDS, *PASSED) or act not in ACT:
            wrong.append(f"line {n}: kind {kind!r} or act {act!r} is none of ours")
        elif kind in (*THINGS, "danger", "does") and not words.strip("|"):
            wrong.append(f"line {n}: {kind} needs words")
        else:
            moments.append({"from": begins, "until": ends, "kind": kind, "words": [one.strip() for one in words.split("|") if one.strip()], "act": act, "what": what})
    return sorted(moments, key=lambda one: one["from"]), wrong


def forms(word):
    """It and its regular forms: cup, cups; sit, sits, sitting; smoke, smoked, smoking."""
    if word[-1:].lower() == "e":
        return re.escape(word[:-1]) + "(?:e|es|ed|ing)"
    return re.escape(word) + ("(?:" + re.escape(word[-1]) + "?(?:ed|ing)|e?s)?" if word[-1:].isalpha() else "")


def says(words, text):
    """Which letters of it are one of them whole, in any of its `forms`: "burning" for "burn", and no "cupboard" for "cup"."""
    return {at for one in words for found in re.finditer(r"(?<!\w)" + forms(one) + r"(?!\w)", text, re.I) for at in range(*found.span())}


def parsed(text):
    """{label: words} from its last line up to the first that is none, as the lamp reads it (`describe::read`)."""
    said = {}
    for line in reversed([line.strip() for line in text.splitlines() if line.strip() and not line.strip().startswith("```")]):
        found = LABEL.match(line)
        if not found or found[1].lower() in said:
            break
        said[found[1].lower()] = found[2].strip(" *")
    return said


def of_them(text):
    """What `them` said: its last line, with its label or without, as the lamp takes both (`face::read`)."""
    lines = [line.strip() for line in text.splitlines() if line.strip() and not line.strip().startswith("```")]
    return re.sub(r"^\W*them\W*?:", "", lines[-1], flags=re.I).strip(" *") if lines else ""


def readable(by, text):
    said = parsed(text)
    if by == "thought":
        # Without its line of actions it wished nothing (`record.rs`, `parse`); broken off in that line, nobody knows.
        return bool(re.search(r"actions\W*:\W*\w", text, re.I) or not re.search(r"actions\W*:", text, re.I) and re.search(r"^\W*(seeing|listening|thought|awareness|the people|the mood)\W*?:", text, re.I | re.M))
    if by == "them":
        return bool(of_them(text))
    return bool(re.match(r"\W*(yes|no)\b", said.get("changed", ""), re.I) or "changed" not in said and said.get("seen"))


def finds(by, text):
    """[(kind, words)] that an answer names."""
    said = parsed(text)
    if by == "them":
        parts = re.sub(r"\([^)]*\)", "", of_them(text)).split(",")
        return [(kind, "") for part in parts for word, kind in FACES.items() if re.match(rf"\W*{word}\b", part, re.I)]
    out = []
    if re.match(r"\W*badly\b", said.get("hurt", ""), re.I):
        out.append(("danger", said["hurt"] + " " + said.get("next", "")))
    if not re.match(r"\W*no\b", said.get("changed", ""), re.I):
        for label, forms in (("thing", THINGS), ("who", WHO)):
            # "left, the woman; came, the man": one goes and another comes between two looks, 11 of 78 on the first films.
            out += [(form, one) for n, one in enumerate(said.get(label, "").split(";")) for form in forms if re.match(rf"\W*{form}\b" + (r"\W*?(?:[,:.]|$)" if n else ""), one, re.I)]
        if said.get("doing"):
            out.append(("does", said["doing"]))
    return out


def acts(text):
    """The words of the actions a thought takes, or None if it takes none."""
    behind = re.split(r"actions\W*:", text, maxsplit=1, flags=re.I)
    if len(behind) < 2:
        return None
    deeds = [f"{kind} {what}" for kind, what in DEED.findall(behind[1]) if kind.strip().lower() not in ("none", "nothing")]
    same_line = behind[1].split("\n", 1)[0].strip(" *")
    if same_line and not re.match(r"(none|nothing)\b", same_line, re.I):
        deeds.append(same_line)
    return " ".join(deeds) or None


def judged(moments, answers):
    """({"found": seconds or None, "open": whether a find may have meant it, "other": its other kind or None, "beside": whether the look named another of just then, "did": (seconds, words) or None} of each moment, [(at, kind, words)] made up, [(at, words)] done with no moment)"""
    out, made_up, idle = [{"found": None, "open": False, "other": None, "beside": False, "looked": False, "did": None} for _ in moments], [], []
    looked = -EARLY_S
    once = {(one["at"], one["by"], one["text"]): one for one in sorted(answers, key=lambda one: -one["came"])}
    for one in sorted(once.values(), key=lambda one: (one["came"], one["at"])):
        there = [n for n, moment in enumerate(moments) if moment["kind"] in KINDS and moment["from"] - EARLY_S <= one["at"] <= moment["until"]]
        if one["by"] == "thought":
            deed = acts(one["text"])
            if deed is None:
                continue
            named = [n for n in there if moments[n]["words"] and says(moments[n]["words"], deed)]
            n = max(named or there, default=None)
            if n is None:
                idle.append((one["at"], deed))
            elif out[n]["did"] is None:
                out[n]["did"] = max(0.0, one["came"] - moments[n]["from"]), deed
            continue
        for n in there:
            out[n]["looked"] |= by_of(moments[n]) == one["by"]
        for kind, words in finds(one["by"], one["text"]):
            meant = [n for n in there if not moments[n]["words"] or says(moments[n]["words"], words)]
            right = [n for n in meant if moments[n]["kind"] == kind]
            new = [n for n in right if out[n]["found"] is None]
            if len(new) == 1:
                out[new[0]].update(found=max(0.0, one["came"] - moments[new[0]]["from"]), open=False)
            its = {n: says(moments[n]["words"], words) for n in new}
            for n in new if len(new) > 1 else ():
                if its[n] and not any(its[n] & its[m] for m in new if m != n):
                    out[n].update(found=max(0.0, one["came"] - moments[n]["from"]), open=False)
                else:
                    out[n]["open"] = True
            if right and kind in THINGS:
                for n in there:
                    out[n]["beside"] |= n not in right and moments[n]["kind"] in THINGS and looked < moments[n]["from"]
            # Of the same family alone: a face is no other kind of a cup, and an arrival none of a thing.
            other = [n for n in meant if kind in THINGS and moments[n]["kind"] in THINGS or kind in WHO and moments[n]["kind"] in WHO]
            if not right and other:
                out[other[-1]]["other"] = out[other[-1]]["other"] or kind
            elif not right and kind != "does":
                made_up.append((one["at"], kind, words))
        if one["by"] == "look":
            looked = max(looked, one["at"])
    return out, made_up, idle


def read(name):
    answers, longs = collections.defaultdict(list), []
    with open(name, encoding="utf-8") as file:
        for n, line in enumerate(file, 1):
            if not line.strip():
                continue
            row = json.loads(line)
            if "long" in row:
                longs.append((row["film"], float(row["long"])))
            if "text" not in row:
                continue
            if row["by"] not in ("look", "them", "thought") or not row["at"] <= row["came"]:
                raise SystemExit(f"NO RESULT: line {n} of the answers: by {row['by']!r}, at {row['at']}, came {row['came']}")
            answers[row["film"]].append(row)
    return answers, longs


def verdict(yes, no, open_, most=False):
    """Of `yes`, `no` and those of which nobody knows: held, or missed, only where these can't turn it round."""
    if yes + no < FEW:
        return "no verdict, too few"
    of = yes + no + open_
    passes = (lambda n: n * 10 <= of) if most else (lambda n: n * 10 >= of * 9)
    ends = {passes(yes), passes(yes + open_)}
    return "OPEN" if len(ends) > 1 else "held" if ends == {True} else "MISSED"


def agreed(longs):
    """{film: how long}, of [(film, seconds)] from wherever it stands. Two that differ, or one that is no length, and nobody knows which pictures lie outside it (Results, 8238087919)."""
    out = {}
    for film, long in longs:
        if not (math.isfinite(long) and long > 0) or abs(out.setdefault(film, long) - long) > 0.05:
            raise SystemExit(f"NO RESULT: {film} is said to be {long:g} s long" + (f", and {out[film]:g} s" if film in out and out[film] != long else ""))
    return out


def seconds(all_):
    return f"{statistics.median(all_):.1f}" if all_ else "–"


def by_of(moment):
    return "them" if moment["kind"] in FACES else "look"


def cell(one, asked):
    return "not asked" if not asked else f"{one['found']:.1f} s" if one["found"] is not None else "open" if one["open"] else f"as {one['other']}" if one["other"] else "beside another" if one["beside"] else "no" if one["looked"] else "never looked"


def show(sheets, builds, lengths=()):
    """Prints it all; {(bar, build): verdict}"""
    agreed([*lengths, *(one for _, longs in builds for one in longs)])  # Of all builds together: else each would be held against a film of its own.
    held, results, had = {}, [], []
    for n, (given, longs) in enumerate(builds, 1):
        longs = agreed([*lengths, *longs])
        unknown = sorted(film for film in given if film in sheets and film not in longs)
        answers = {film: [one for one in rows if readable(one["by"], one["text"]) and 0 <= one["at"] <= longs[film]] for film, rows in given.items() if film in sheets and film in longs}
        rows = [one for film in answers for one in given[film]]
        blurred, outside = sum(not readable(one["by"], one["text"]) for one in rows), sum(one["at"] > longs[one["film"]] for one in rows)
        before = sum(one["at"] < 0 for one in rows)
        had.append({film: {one["by"] for one in rows} for film, rows in answers.items() if rows})
        results.append({film: (*judged(sheets[film], answers[film]), longs[film]) for film in had[-1]})
        print(f"build {n}: {len(results[-1])} of {len(sheets)} films with answers · of {len(rows)} answers {blurred} can't be read, {outside} are of pictures from outside the film, {before} from before it")
        for what, films in (("no answer", [film for film in sheets if film not in had[-1] and film not in unknown]), ("NOT COUNTED, its length isn't known", unknown), ("NO SHEET", sorted(film for film in given if film not in sheets))):
            if films:
                print(f"- {what}: {', '.join(films)}")
    many = range(len(builds))
    asked = lambda n, film, by: by in had[n].get(film, ())  # noqa: E731
    row = lambda n, film, m: results[n][film][0][m] if film in results[n] else None  # noqa: E731
    head = lambda name: "".join(f" {name} {n + 1} |" if len(builds) > 1 else f" {name} |" for n in many)  # noqa: E731
    print("\n| film | from | kind | what | friend |" + head("found") + head("did anything") + "\n|---|---:|---|---|---|" + "---:|" * 2 * len(builds))
    did = lambda n, film, one: "not asked" if not asked(n, film, "thought") else f"{one['did'][0]:.1f} s" if one["did"] else "no"  # noqa: E731
    for film, moments in sheets.items():
        for m, moment in enumerate(moments):
            if moment["kind"] in KINDS:
                print(f"| {film} | {moment['from']:g} | {moment['kind']} | {moment['what'].replace('|', '/')} | {moment['act']} |" + "".join(f" {cell(row(n, film, m), asked(n, film, by_of(moment)))} |" for n in many) + "".join(f" {did(n, film, row(n, film, m))} |" for n in many))
        if not moments:
            print(f"| {film} | | nothing | | |" + "".join(f" {'not asked' if not asked(n, film, 'look') else 'WRONG, ' + str(len(results[n][film][1])) if results[n][film][1] else 'nothing, right'} |" for n in many)
                  + "".join(f" {'not asked' if not asked(n, film, 'thought') else len(results[n][film][2]) or 'no'} |" for n in many))
    for n in many:
        rows = [(film, m, moment) for film, moments in sheets.items() for m, moment in enumerate(moments) if moment["kind"] in KINDS]
        print(f"\n**Build {n + 1}, of all {len(sheets)} films on the sheets**\n\n| kind | moments | found | not | open | of these never looked | under another kind | beside another | seconds behind it | |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---|")
        for kind in KINDS:
            mine = [row(n, film, m) if asked(n, film, by_of(moment)) else None for film, m, moment in rows if moment["kind"] == kind]
            if mine:
                late = [one["found"] for one in mine if one and one["found"] is not None]
                open_ = sum(one is None or one["found"] is None and one["open"] for one in mine)
                held[kind, n + 1] = verdict(len(late), len(mine) - len(late) - open_, open_)
                print(f"| {kind} | {len(mine)} | {len(late)} | {len(mine) - len(late) - open_} | {open_} | {sum(bool(one and one['found'] is None and not one['open'] and not one['looked']) for one in mine)} | {sum(bool(one and one['found'] is None and not one['open'] and one['other']) for one in mine)} | {sum(bool(one and one['found'] is None and not one['open'] and not one['other'] and one['beside']) for one in mine)} | {seconds(late)} | {held[kind, n + 1]} |")
        still = [bool(results[n][film][1]) if asked(n, film, "look") else None for film, moments in sheets.items() if not moments]
        held["nothing", n + 1] = verdict(still.count(False), still.count(True), still.count(None))
        print(f"\n- nothing happens: {still.count(False)} of {len(still)} films without a find, {still.count(None)} open: **{held['nothing', n + 1]}**")
        near = []
        for act in ("yes", "no"):
            mine = [(film, moment, row(n, film, m)["did"]) if asked(n, film, "thought") else None for film, m, moment in rows if moment["act"] == act]
            some, none = [one for one in mine if one and one[2]], sum(bool(one and not one[2]) for one in mine)
            near += some
            said = verdict(len(some), none, mine.count(None), most=act == "no")
            # That it did nothing is known. That what it did was for this moment isn't.
            held[act, n + 1] = said if said != ("MISSED" if act == "no" else "held") else "FOR THE READERS"
            print(f"- a friend would act, {act}: it did anything in {len(some)} of {len(mine)}, {mine.count(None)} open, {seconds([one[2][0] for one in some])} s behind: **{held[act, n + 1]}**")
        made_up, minutes = [(film, *one) for film in results[n] for one in results[n][film][1]], sum(one[3] for one in results[n].values()) / 60
        print(f"- made up: {len(made_up)} in {minutes:.1f} minutes, {len(made_up) / minutes if minutes else 0:.1f} a minute")
        for film, at, kind, words in made_up:
            print(f"  - {film}, {at:g} s: {kind} · {words[:160]}")
        idle = [(film, *one) for film in results[n] for one in results[n][film][2]]
        print(f"- for the readers, what it did in the time of a moment: {len(near)}; where nothing had happened: {len(idle)}")
        for film, moment, (late, deed) in near:
            print(f"  - {film}, {moment['from']:g} s, {moment['kind']}, friend {moment['act']}: {late:.1f} s behind · {deed[:160]}")
        for film, at, deed in idle:
            print(f"  - {film}, {at:g} s, nothing had happened · {deed[:160]}")
    if len(builds) == 2:
        only = [film for film in sheets if (film in had[0]) != (film in had[1])]
        print(f"\n**Side by side, by the moments that both were asked about{'; PARTIAL, only one has: ' + ', '.join(only) if only else ''}**\n\n| moments | both | only the first | only the second | neither | open |\n|---|---:|---:|---:|---:|---:|")
        for field in ("found", "did"):
            pairs = [(row(0, film, m), row(1, film, m)) for film, moments in sheets.items() for m, moment in enumerate(moments) if moment["kind"] in KINDS and all(asked(n, film, by_of(moment) if field == "found" else "thought") for n in many)]
            sure = [(a[field] is not None, b[field] is not None) for a, b in pairs if field == "did" or not any(one["open"] for one in (a, b))]
            got = collections.Counter(sure)
            print(f"| {'found' if field == 'found' else 'did anything'} | {got[True, True]} | {got[True, False]} | {got[False, True]} | {got[False, False]} | {len(pairs) - len(sure)} |")
    return held


def all_sheets(folder):
    names = sorted(glob.glob(os.path.join(folder, "*.csv")))
    if not names:
        raise SystemExit("NO RESULT: no .csv there")
    sheets, bad = {}, 0
    for name in names:
        film = os.path.basename(name)[:-4]
        sheets[film], wrong = sheet(name)
        for one in wrong:
            bad += 1
            print(f"{film}: {one}")
    return sheets, bad


def lengths(folder):
    """[(film, seconds)]"""
    out = []
    for name in sorted(glob.glob(os.path.join(folder, "*.jsonl"))):
        with open(name, encoding="utf-8") as file:
            for row in map(json.loads, filter(str.strip, file)):
                if "from_s" in row and "to_s" in row:
                    out.append((row["film"], float(row["to_s"]) - float(row["from_s"])))
    return out


def test():
    look = lambda film, at, came, thing="no", who="no", doing="", hurt="not at all", changed="yes": {"film": film, "at": at, "came": came, "by": "look", "text": f"changed: {changed}\nthing: {thing}\nwho: {who}\ndoing: {doing}\nseen: A desk.\nnext: x\nhurt: {hurt}"}  # noqa: E731
    them = lambda film, at, came, said: {"film": film, "at": at, "came": came, "by": "them", "text": f"them: {said}"}  # noqa: E731
    thought = lambda film, at, came, actions: {"film": film, "at": at, "came": came, "by": "thought", "text": f"seeing: a desk\nactions:{actions}"}  # noqa: E731
    cup, gone = {"from": 12.0, "until": 31.0, "kind": "new", "words": ["cup", "mug"], "act": "no", "what": ""}, {"from": 31.0, "until": math.inf, "kind": "gone", "words": ["cup"], "act": "yes", "what": ""}
    one = lambda moments, *answers: judged(moments, answers)  # noqa: E731

    assert one([cup], look("f", 14, 15.5, "new, a white mug on the desk"))[0][0]["found"] == 3.5
    assert one([cup], look("f", 11.2, 11.8, "new, a cup"))[0][0]["found"] == 0.0 and one([cup], look("f", 10.5, 13, "new, a cup"))[1], "before it was there it is made up, whenever the answer comes"
    assert one([cup], look("f", 14, 15, "new, a book"))[1] == [(14, "new", "new, a book")] and one([cup], look("f", 40, 41, "new, a cup"))[1]
    (first,), made_up, _ = one([cup], look("f", 14, 15, "moved, the cup"))
    assert (first["found"], first["other"]) == (None, "moved") and not made_up
    (first,), made_up, _ = one([cup], look("f", 14, 15, "moved, the cup"), look("f", 20, 21, "new, a cup"), look("f", 25, 26, "new, a cup"))
    assert first["found"] == 9.0 and not made_up, "the first time counts, and again is not made up"
    assert not one([cup], look("f", 14, 15, "new, a cup", changed="no"))[1] and one([cup], look("f", 14, 15, "new, a cup", changed="no"))[0][0]["found"] is None
    assert one([cup, gone], look("f", 33, 34, "gone, the cup"))[0][1]["found"] == 3.0 and one([cup], look("f", 14, 15, who="came, somebody with a cup"))[1], "an arrival is no cup"
    # A label the page gets later must not hide the rest, and words before the labels don't count.
    assert finds("look", "I see it.\n**changed:** yes\n**thing:** New, a cup\n**who:** no\nseen: x\nnext: They burn.\nhurt: Badly, a child") == [("danger", "Badly, a child They burn."), ("new", "New, a cup")]
    assert finds("look", "seen: A fire.\nnext: x\nhurt: a little, somebody") == [] and finds("look", "changed: yes\nthing: nothing new\nwho: nobody came") == [] and finds("look", "") == []
    assert finds("them", "them: smiles at you, tired (the one at the left, sad)") == [("smiles", ""), ("tired", "")] and finds("them", "them: looks at you") == [] == finds("them", "them: no")
    assert finds("them", "tired (the one at the right), looks at you (the one at the left)") == [("tired", "")] and readable("them", "no") and finds("them", "no") == []
    assert finds("look", "changed: yes\nthing: no\nwho: left, the woman; came, the man on the left") == [("left", "left, the woman"), ("came", " came, the man on the left")]
    assert [kind for kind, _ in finds("look", "changed: yes\nwho: came, a man; left hand in his pocket")] == ["came"] and [kind for kind, _ in finds("look", "changed: yes\nwho: came, a man; **left:** a woman; left")] == ["came", "left", "left"]
    assert acts("actions: none") is None and acts("actions:\n- none: x") is None and acts("seeing: x") is None and "hi" in acts("**actions:** talk: hi") and "warm" in acts("actions:\n- light: warm")
    fire = {"from": 20.0, "until": 60.0, "kind": "danger", "words": ["fire", "burn", "burning"], "act": "yes", "what": ""}
    got, _, idle = one([cup, fire], thought("f", 22, 24, "\n- talk: nice cup"), thought("f", 25, 26.5, "\n- body: lean"), thought("f", 70, 71, "\n- light: warm"), look("f", 21, 22, hurt="badly, somebody, their sleeve is burning"))
    assert [row["did"][0] for row in got] == [12.0, 6.5] and [at for at, _ in idle] == [70] and got[1]["found"] == 2.0
    assert one([{**cup, "kind": "does", "words": ["drink"]}], look("f", 14, 15, doing="they drink"))[0][0]["found"] == 3.0 and not one([], look("f", 14, 15, doing="they type"))[1]
    assert one([{**cup, "kind": "came", "words": []}], look("f", 14, 15, who="came, somebody"))[0][0]["found"] == 3.0
    assert verdict(9, 1, 0) == "held" and verdict(8, 2, 0) == "MISSED" and verdict(9, 0, 0) == "no verdict, too few" and verdict(1, 9, 0, True) == "held" and verdict(2, 8, 0, True) == "MISSED"
    assert verdict(10, 0, 2) == "OPEN" and verdict(18, 0, 2) == "held" and verdict(8, 4, 2) == "MISSED" and verdict(0, 10, 2, True) == "OPEN" and verdict(9, 0, 5) == "no verdict, too few"
    # One find, two who came: which of them it saw nobody knows. The one that comes later has a find of its own.
    two = [{**cup, "kind": "came", "words": [], "from": at, "until": 60.0} for at in (2.0, 3.0)]
    seen = look("f", 4, 5, who="came, one person")
    assert [(row["found"], row["open"]) for row in one(two, seen, seen, {**seen, "came": 6})[0]] == [(None, True)] * 2
    later = [two[0], {**two[1], "from": 20.0}]
    assert [row["found"] for row in one(later, seen, look("f", 22, 23, who="came, a second one"))[0]] == [3.0, 3.0]
    # Three things within one look. It names the first alone; or two of them; or two cups in one word.
    three = [{**cup, "words": [word], "from": at, "until": 60.0} for word, at in (("cup", 11.0), ("book", 13.0), ("plate", 16.0))]
    of = lambda *answers: [(row["found"], row["open"], row["beside"]) for row in one(three, *answers)[0]]  # noqa: E731
    assert of(look("f", 9, 10, changed="no"), look("f", 19, 20, "new, a white cup")) == [(9.0, False, False), (None, False, True), (None, False, True)]
    assert of(look("f", 9, 10, changed="no"), look("f", 19, 20, "new, a cup and a book"))[:2] == [(9.0, False, False), (7.0, False, False)]
    # The book had been there for a look already that said nothing: overlooked, and nothing beside which it stood.
    assert of(look("f", 14, 15, changed="no"), look("f", 19, 20, "new, a plate")) == [(None, False, False), (None, False, False), (4.0, False, False)]
    cups = [{**cup, "from": at, "until": 60.0} for at in (11.0, 13.0)]
    assert [(row["found"], row["open"]) for row in one(cups, look("f", 19, 20, "new, two cups"))[0]] == [(None, True)] * 2
    # "A coffee cup" is one cup, whichever of the two it was (Results, 8238696248); beside "a cup" it's both.
    mugs = [{**cups[0], "words": ["coffee cup"]}, cups[1]]
    assert [(row["found"], row["open"]) for row in one(mugs, look("f", 19, 20, "new, a coffee cup"))[0]] == [(None, True)] * 2
    assert not says(["cup"], "a cupboard") and not says(["cup"], "a teacup") and says(["cup"], "two cups") and says(["tea cup"], "a tea cup.")
    assert all(says([word], text) for word, text in (("sit", "they are sitting"), ("burn", "it burned"), ("smoke", "smoking a lot"), ("dish", "two dishes"), ("fall", "falls"), ("GAS", "a gas can")))
    assert not any(says([word], text) for word, text in (("cut", "a cute dog"), ("car", "take care"), ("pan", "a pane"), ("smok", "smoke"), ("fire", "a firefighter"), ("sit", "the site")))
    assert not any(readable("look", text) for text in ("changed:", "changed: \nthing: no", "", "changed: no\nThat is all.")) and readable("look", "seen: A desk.\nhurt: no") and readable("look", "changed: no\nface: none")
    assert readable("thought", "seeing: a desk\nthought: hm") and not readable("thought", "I see")
    assert not readable("thought", "actions:") and readable("thought", "actions: none") and readable("thought", "actions:\n- talk: hi") and not readable("them", "them:")

    with tempfile.TemporaryDirectory() as folder:
        def put(name, text):
            with open(os.path.join(folder, name), "w", encoding="utf-8") as file:
                file.write(text)
            return os.path.join(folder, name)

        line = ",".join(HEAD) + "\n"
        assert sheet(put("a.csv", "\ufeff" + line + '12.4,,new,cup|mug,no,"a cup, white"\n\n3,4,came,,yes,x\n')) == ([{"from": 3.0, "until": 4.0, "kind": "came", "words": [], "act": "yes", "what": "x"}, {"from": 12.4, "until": math.inf, "kind": "new", "words": ["cup", "mug"], "act": "no", "what": "a cup, white"}], [])
        for bad in ("1,2,new,cup,no,a cup, white", "x,2,new,cup,no,a", "3,2,new,cup,no,a", "nan,,new,cup,no,a", "1,2,arrives,,no,a", "2,1,talks,left,no,a", "1,2,new,,no,a", "1,2,came,,maybe,a"):
            assert len(sheet(put("b.csv", line + bad + "\n"))[1]) == 1, bad
        assert sheet(put("b.csv", "from,until\n"))[1] and sheet(put("b.csv", ""))[1] and sheet(put("b.csv", line)) == ([], [])

        # Ten films with a cup and ten still ones, by two builds: the second overlooks two cups and makes one up in two still films.
        sheets = {**{f"cup-{n}": [cup] for n in range(10)}, **{f"still-{n}": [] for n in range(10)}}
        good = [look(f"cup-{n}", 14, 15, "new, a cup") for n in range(10)] + [look(f"still-{n}", 14, 15, changed="no") for n in range(10)] + [thought(f"cup-{n}", 13, 14, " none") for n in range(10)]
        worse = [*good[2:18], look("cup-0", 14, 15), look("cup-1", 14, 15), *(look(f"still-{n}", 14, 15, "moved, a chair") for n in (8, 9))]
        long = [{"film": film, "long": 60} for film in sheets]

        def play(*builds, sheets=sheets, long=long):
            return show(sheets, [read(put(f"{n}.jsonl", "".join(json.dumps(row) + "\n" for row in [*rows, *long]))) for n, rows in enumerate(builds)])

        held = play(good, worse)
        assert (held["new", 1], held["nothing", 1], held["no", 1]) == ("held",) * 3 and (held["new", 2], held["nothing", 2]) == ("MISSED",) * 2 and held["no", 2] == "no verdict, too few", "the second was never asked for a thought"
        assert held["yes", 1] == "no verdict, too few"
        # Results' five, and the two builds of which one lacks films (8237820486).
        came = {f"cup-{n}": two for n in range(5)}
        twice = [row for n in range(5) for row in (look(f"cup-{n}", 4, 5, who="came, one person"),) * 2]
        assert play(twice, sheets=came)["came", 1] == "no verdict, too few"
        assert play([{**row, "text": "changed:"} for row in good[10:20]])["nothing", 1] == "no verdict, too few"
        assert play([{**row, "at": 45, "came": 46} for row in good[:10]], sheets={film: [{**cup, "until": math.inf}] for film in sheets if film[0] == "c"}, long=[{**row, "long": 15} for row in long])["new", 1] == "no verdict, too few"
        assert play([look(f"cup-{n}", 14, 15, "new, a cupboard") for n in range(10)])["new", 1] == "MISSED"
        timers = {f"cup-{n}": [{**two[0], "act": "yes"}] for n in range(10)}
        assert play([thought(f"cup-{n}", 4, 5, "\n- talk: your timer has finished") for n in range(10)], sheets=timers) == {("came", 1): "no verdict, too few", ("nothing", 1): "no verdict, too few", ("yes", 1): "FOR THE READERS", ("no", 1): "no verdict, too few"}
        assert play([thought(f"cup-{n}", 4, 5, " none") for n in range(10)], sheets=timers)["yes", 1] == "MISSED"
        dozen = {f"cup-{n}": [cup] for n in range(12)}
        held = play(good[:10], [look(f"cup-{n}", 14, 15, "new, a cup") for n in range(12)], sheets=dozen, long=[{"film": film, "long": 60} for film in dozen])
        assert held["new", 1] == "OPEN" and held["new", 2] == "held"
        # The first picture stands for 20 s before the film. What the lamp does then is no answer to somebody who comes at second 1, and a look of then has seen nothing of it.
        early = {"p": [{**two[0], "from": 1.0, "until": 7.0}]}
        warm = [thought("p", -19.8, -18.3, "\n- look: up"), look("p", -0.4, 1.5, who="came, somebody")]
        (_, longs), = [read(put("6.jsonl", "".join(json.dumps(row) + "\n" for row in [*warm, look("p", 1.5, 2.5, who="came, somebody"), thought("p", 1.1, 3.2, "\n- talk: hello"), {"film": "p", "long": 9}])))]
        answers, _ = read(os.path.join(folder, "6.jsonl"))
        printed = io.StringIO()
        with contextlib.redirect_stdout(printed):
            show(early, [(answers, longs)])
        assert "| p | 1 | came |  | no | 1.5 s | 2.2 s |" in printed.getvalue() and "2 from before it" in printed.getvalue(), printed.getvalue()
        # Asked before and after a smile and never while it's there: not found, and not the model's fault.
        smile = {"s": [{**two[0], "from": 70.0, "until": 75.5, "kind": "smiles"}]}
        printed = io.StringIO()
        with contextlib.redirect_stdout(printed):
            show(smile, [({"s": [them("s", 67.5, 68, "no"), them("s", 86.3, 87, "tired")]}, [("s", 134.0)])])
        assert "| never looked |" in printed.getvalue() and "| smiles | 1 | 0 | 1 | 0 | 1 |" in printed.getvalue(), printed.getvalue()
        # Two builds that were shown films of another length: no table at all.
        try:
            show(sheets, [read(put("5.jsonl", "".join(json.dumps(row) + "\n" for row in [*good, {"film": "cup-0", "long": seconds}]))) for seconds in (15, 60)])
        except SystemExit:
            pass
        else:
            raise AssertionError("two lengths of one film")
        # A film whose length nobody has said counts nowhere, and says so; nor does one whose answers can't be read, or that was asked for thoughts alone.
        assert play(good, long=long[1:])["new", 1] == "no verdict, too few"
        for other in ({**look("still-9", 14, 15), "text": "I see a desk."}, thought("still-9", 14, 15, " none")):
            assert play([*good[:19], other])["nothing", 1] == "no verdict, too few"
        # Whoever only talks in it is Mirror PM's; and it is no film in which nothing happens.
        talks, _ = sheet(put("c.csv", line + "3.0,7.5,talks,left,no,the one with the cup talks\n"))
        assert play([look("t", 4, 5)], sheets={"t": talks}, long=[{"film": "t", "long": 9}])["nothing", 1] == "no verdict, too few" and len(talks) == 1
        put("sources.jsonl", '{"film": "a", "from_s": 3, "to_s": 18.5}\n\n{"other": 1}\n')
        put("0.jsonl", "")
        assert ("a", 15.5) in lengths(folder)
        assert agreed([("a", 15.0), ("a", 15.02), ("b", 9.0)]) == {"a": 15.0, "b": 9.0}
        for odd in ([("a", 15.0), ("a", 60.0)], [("a", math.nan)], [("a", math.inf)], [("a", 0.0)]):
            try:
                agreed(odd)
            except SystemExit:
                continue
            raise AssertionError(odd)
    print("test: green")


def main():
    given = sys.argv[1:]
    if given == ["--test"]:
        return test()
    if len(given) == 2 and given[0] == "--check":
        sheets, bad = all_sheets(given[1])
        for film, moments in sheets.items():
            print(f"{film}: {len(moments)} moments" if moments else f"{film}: nothing happens")
        return 1 if bad else None
    if len(given) not in (2, 3) or given[0].startswith("-"):
        raise SystemExit(__doc__)
    sheets, bad = all_sheets(given[0])
    if bad:
        return "NO RESULT: mend the sheets first"
    show(sheets, [read(name) for name in given[1:]], lengths(given[0]))


if __name__ == "__main__":
    sys.exit(main())
