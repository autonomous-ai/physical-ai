#!/usr/bin/env python3
"""A film with a sheet of what happens in it, and what the lamp's look and thought answered to it: what was found, how many seconds later, and what was made up?

    told_by_a_film.py SHEETS ANSWERS [OTHER ANSWERS]    a folder of NAME.csv; a file of JSON lines for each build
    told_by_a_film.py --check SHEETS                    the sheets alone: what in them can't be read
    told_by_a_film.py --test

**A sheet** has the line `from,until,kind,words,act,what` and then one for each moment (the form of 31 December, #13270): the second at which it can first be told from the picture; the last one at which it can still be seen, or
nothing for the film's end; its kind, one of `KINDS`; words of which any one shows that this is meant, as `cup|mug`; whether a friend would say or do something: yes, no or either. With no moment, nothing happens in the film.
**An answer:** {"film": NAME, "at": second of its newest picture, "came": second at which it was there, "by": look, them or thought, "text": as the model gave it}. The film's length may stand in {"film": NAME, "long": seconds}.

**Found** is a moment if a look or `them` names its kind, and one of its words where it has any, of a picture between its `from`, a second earlier at most, and its `until`. Two who write a sheet may lie that far apart.
**Under another kind:** the words are right and the kind isn't, as "moved" for a cup that is new. It isn't found, and not made up either.
**Made up** is what a look or `them` names that fits no moment. `does` is never made up: the look always says what they do.
**Acted on** is a moment if a thought of a picture in that time takes any action. It goes to the moment one of whose words it says, else to the one that began last.
**Not asked is no "no":** a moment counts as found or not only in a film with an answer of a look that can be read (a face: one of `them`), as acted on or not only in one with a thought. An answer that can't be read is counted and is none.
A film with none at all is named, and counts nowhere.

**Bars, set before any film was run (31 Dec 2026, 6:13):** of a kind with ten moments and more 9 of 10 found · of the films in which nothing happens 9 of 10 without a find · of the moments with `yes` 9 of 10 acted on, of those with
`no` at most 1 of 10. Under ten: no verdict."""
import collections, csv, glob, json, math, os, re, statistics, sys, tempfile  # noqa: E401

HEAD = ["from", "until", "kind", "words", "act", "what"]
THINGS, WHO, FACES = ("new", "gone", "moved", "changed"), ("came", "left"), {"smiles": "smiles", "laughs": "laughs", "tired": "tired", "sad": "sad"}
KINDS = (*WHO, *THINGS, "danger", *FACES, "does")
ACT = ("yes", "no", "either")
EARLY_S, FEW = 1.0, 10
LABEL = re.compile(r"^\W*(changed|thing|who|doing|seen|next|hurt|them)\W*?:[ *]*(.*)$", re.I)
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
        elif kind not in KINDS or act not in ACT:
            wrong.append(f"line {n}: kind {kind!r} or act {act!r} is none of ours")
        elif kind in (*THINGS, "danger", "does") and not words.strip("|"):
            wrong.append(f"line {n}: {kind} needs words")
        else:
            moments.append({"from": begins, "until": ends, "kind": kind, "words": [one.strip() for one in words.split("|") if one.strip()], "act": act, "what": what})
    return sorted(moments, key=lambda one: one["from"]), wrong


def says(words, text):
    """Whether one of them stands in it as a word, or as the beginning of one: "burn" in "burning"."""
    return any(re.search(r"(?<!\w)" + re.escape(one), text, re.I) for one in words)


def readable(by, text):
    needs = {"look": r"^\W*(changed|seen)\W*?:", "them": r"^\W*them\W*?:", "thought": r"actions\W*:"}[by]
    return bool(re.search(needs, text, re.I | re.M))


def finds(by, text):
    """[(kind, words)] that an answer names, as the lamp reads it (`describe::read`: from its last line up to the first that is none of its labels)."""
    said = {}
    for line in reversed([line.strip() for line in text.splitlines() if line.strip() and not line.strip().startswith("```")]):
        found = LABEL.match(line)
        if not found or found[1].lower() in said:
            break
        said[found[1].lower()] = found[2].strip(" *")
    if by == "them":
        parts = re.sub(r"\([^)]*\)", "", said.get("them", "")).split(",")
        return [(kind, "") for part in parts for word, kind in FACES.items() if re.match(rf"\W*{word}\b", part, re.I)]
    out = []
    if re.match(r"\W*badly\b", said.get("hurt", ""), re.I):
        out.append(("danger", said["hurt"] + " " + said.get("next", "")))
    if not re.match(r"\W*no\b", said.get("changed", ""), re.I):
        for label, forms in (("thing", THINGS), ("who", WHO)):
            out += [(form, said[label]) for form in forms if re.match(rf"\W*{form}\b", said.get(label, ""), re.I)]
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
    """({"found": seconds or None, "other": its other kind or None, "acted": seconds or None} of each moment, [(at, kind, words)] made up, [at] of acts with no moment)"""
    out, made_up, idle = [{"found": None, "other": None, "acted": None} for _ in moments], [], []
    for one in sorted(answers, key=lambda one: one["came"]):
        open_ = [n for n, moment in enumerate(moments) if moment["from"] - EARLY_S <= one["at"] <= moment["until"]]
        if one["by"] == "thought":
            deed = acts(one["text"])
            if deed is None:
                continue
            named = [n for n in open_ if moments[n]["words"] and says(moments[n]["words"], deed)]
            n = max(named or open_, default=None)
            if n is None:
                idle.append(one["at"])
            elif out[n]["acted"] is None:
                out[n]["acted"] = max(0.0, one["came"] - moments[n]["from"])
            continue
        for kind, words in finds(one["by"], one["text"]):
            meant = [n for n in open_ if not moments[n]["words"] or says(moments[n]["words"], words)]
            right = [n for n in meant if moments[n]["kind"] == kind]
            for n in right:
                if out[n]["found"] is None:
                    out[n]["found"] = max(0.0, one["came"] - moments[n]["from"])
            # Of the same family alone: a face is no other kind of a cup, and an arrival none of a thing.
            other = [n for n in meant if kind in THINGS and moments[n]["kind"] in THINGS or kind in WHO and moments[n]["kind"] in WHO]
            if not right and other:
                out[other[-1]]["other"] = out[other[-1]]["other"] or kind
            elif not right and kind != "does":
                made_up.append((one["at"], kind, words))
    return out, made_up, idle


def read(name):
    answers, longs = collections.defaultdict(list), {}
    with open(name, encoding="utf-8") as file:
        for n, line in enumerate(file, 1):
            if not line.strip():
                continue
            row = json.loads(line)
            if "long" in row:
                longs[row["film"]] = float(row["long"])
            if "text" not in row:
                continue
            if row["by"] not in ("look", "them", "thought") or row["came"] < row["at"]:
                raise SystemExit(f"NO RESULT: line {n} of the answers: by {row['by']!r}, at {row['at']}, came {row['came']}")
            answers[row["film"]].append(row)
    return answers, longs


def verdict(right, of, most=None):
    if of < FEW:
        return "no verdict, too few"
    return "held" if (right * 10 <= of if most else right * 10 >= of * 9) else "MISSED"


def seconds(all_):
    return f"{statistics.median(all_):.1f}" if all_ else "–"


def by_of(moment):
    return "them" if moment["kind"] in FACES else "look"


def cell(one, asked, field="found"):
    if not asked:
        return "not asked"
    return f"{one[field]:.1f} s" if one[field] is not None else f"as {one['other']}" if field == "found" and one["other"] else "no"


def show(sheets, builds):
    """Prints it all; {(bar, build): verdict}"""
    held, results, had = {}, [], []
    for given, longs in builds:
        answers = {film: [one for one in rows if readable(one["by"], one["text"])] for film, rows in given.items()}
        lost = sum(map(len, given.values())) - sum(map(len, answers.values()))
        if lost:
            print(f"{lost} of {sum(map(len, given.values()))} answers can't be read")
        had.append({film: {one["by"] for one in rows} for film, rows in answers.items()})
        results.append({film: (judged(moments, answers[film]), longs.get(film) or max(one["came"] for one in answers[film])) for film, moments in sheets.items() if answers.get(film)})
    for n, (answers, result) in enumerate(zip(had, results), 1):
        print(f"build {n}: {len(result)} of {len(sheets)} films with answers" + "".join(f"; none: {film}" for film in sheets if film not in result) + "".join(f"; NO SHEET: {film}" for film in answers if film not in sheets))
    asked = lambda n, film, by: by in had[n][film]  # noqa: E731
    # What only one of two builds was shown can't be held against the other.
    both = [film for film in sheets if all(film in result for result in results)]
    if len(builds) > 1:
        print(f"side by side: the {len(both)} films that both have")
    many = range(len(builds))
    head = lambda name: "".join(f" {name} {n + 1} |" if len(builds) > 1 else f" {name} |" for n in many)  # noqa: E731
    print("\n| film | from | kind | what | friend |" + head("found") + head("acted") + "\n|---|---:|---|---|---|" + "---:|" * 2 * len(builds))
    for film in both:
        for m, moment in enumerate(sheets[film]):
            mine = [result[film][0][0][m] for result in results]
            print(f"| {film} | {moment['from']:g} | {moment['kind']} | {moment['what'].replace('|', '/')} | {moment['act']} |" + "".join(f" {cell(one, asked(n, film, by_of(moment)))} |" for n, one in enumerate(mine)) + "".join(f" {cell(one, asked(n, film, 'thought'), 'acted')} |" for n, one in enumerate(mine)))
        if not sheets[film]:
            print(f"| {film} | | nothing | | |" + "".join(f" {'WRONG, ' + str(len(result[film][0][1])) if result[film][0][1] else 'nothing, right' if asked(n, film, 'look') else 'not asked'} |" for n, result in enumerate(results)) + "".join(f" {len(result[film][0][2]) or ('no' if asked(n, film, 'thought') else 'not asked')} |" for n, result in enumerate(results)))
    for n, result in enumerate(results, 1):
        rows = [(film, moment, one) for film in both for moment, one in zip(sheets[film], result[film][0][0])]
        print(f"\n**Build {n}**\n\n| kind | moments | found | under another kind | seconds behind it | |\n|---|---:|---:|---:|---:|---|")
        for kind in KINDS:
            mine = [one for film, moment, one in rows if moment["kind"] == kind and asked(n - 1, film, by_of(moment))]
            if mine:
                late = [one["found"] for one in mine if one["found"] is not None]
                held[kind, n] = verdict(len(late), len(mine))
                print(f"| {kind} | {len(mine)} | {len(late)} | {sum(one['found'] is None and one['other'] is not None for one in mine)} | {seconds(late)} | {held[kind, n]} |")
        still = [result[film][0][1] for film in both if not sheets[film] and asked(n - 1, film, "look")]
        held["nothing", n] = verdict(sum(not one for one in still), len(still))
        print(f"\n- nothing happens: {sum(not one for one in still)} of {len(still)} films without a find: **{held['nothing', n]}**")
        for act in ("yes", "no"):
            mine = [one for film, moment, one in rows if moment["act"] == act and asked(n - 1, film, "thought")]
            late = [one["acted"] for one in mine if one["acted"] is not None]
            held[act, n] = verdict(len(late), len(mine), most=act == "no")
            print(f"- a friend would act, {act}: acted on {len(late)} of {len(mine)}, {seconds(late)} s behind it: **{held[act, n]}**")
        made_up, minutes = [(film, *one) for film in both for one in result[film][0][1]], sum(result[film][1] for film in both) / 60
        idle = sum(len(result[film][0][2]) for film in both)
        print(f"- made up: {len(made_up)} in {minutes:.1f} minutes, {len(made_up) / minutes if minutes else 0:.1f} a minute; acts where nothing had happened: {idle}")
        for film, at, kind, words in made_up:
            print(f"  - {film}, {at:g} s: {kind} · {words[:160]}")
    if len(builds) == 2:
        print("\n| moments | both | only the first | only the second | neither |\n|---|---:|---:|---:|---:|")
        for field in ("found", "acted"):
            got = collections.Counter((a[field] is not None, b[field] is not None) for film in both for moment, a, b in zip(sheets[film], results[0][film][0][0], results[1][film][0][0])
                                      if all(asked(n, film, by_of(moment) if field == "found" else "thought") for n in many))
            print(f"| {field} | {got[True, True]} | {got[True, False]} | {got[False, True]} | {got[False, False]} |")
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
    assert first == {"found": None, "other": "moved", "acted": None} and not made_up
    (first,), made_up, _ = one([cup], look("f", 14, 15, "moved, the cup"), look("f", 20, 21, "new, a cup"), look("f", 25, 26, "new, a cup"))
    assert first["found"] == 9.0 and not made_up, "the first time counts, and again is not made up"
    assert not one([cup], look("f", 14, 15, "new, a cup", changed="no"))[1] and one([cup], look("f", 14, 15, "new, a cup", changed="no"))[0][0]["found"] is None
    assert one([cup, gone], look("f", 33, 34, "gone, the cup"))[0][1]["found"] == 3.0 and one([cup], look("f", 14, 15, who="came, somebody with a cup"))[1], "an arrival is no cup"
    # A label the page gets later must not hide the rest, and words before the labels don't count.
    assert finds("look", "I see it.\n**changed:** yes\n**thing:** New, a cup\n**who:** no\nseen: x\nnext: They burn.\nhurt: Badly, a child") == [("danger", "Badly, a child They burn."), ("new", "New, a cup")]
    assert finds("look", "seen: A fire.\nnext: x\nhurt: a little, somebody") == [] and finds("look", "changed: yes\nthing: nothing new\nwho: nobody came") == [] and finds("look", "") == []
    assert finds("them", "them: smiles at you, tired (the one at the left, sad)") == [("smiles", ""), ("tired", "")] and finds("them", "them: looks at you") == [] == finds("them", "them: no")
    assert acts("actions: none") is None and acts("actions:\n- none: x") is None and acts("seeing: x") is None and "hi" in acts("**actions:** talk: hi") and "warm" in acts("actions:\n- light: warm")
    fire = {"from": 20.0, "until": 60.0, "kind": "danger", "words": ["fire", "burn"], "act": "yes", "what": ""}
    got, _, idle = one([cup, fire], thought("f", 22, 24, "\n- talk: nice cup"), thought("f", 25, 26.5, "\n- body: lean"), thought("f", 70, 71, "\n- light: warm"), look("f", 21, 22, hurt="badly, somebody, their sleeve is burning"))
    assert [row["acted"] for row in got] == [12.0, 6.5] and idle == [70] and got[1]["found"] == 2.0
    assert one([{**cup, "kind": "does", "words": ["drink"]}], look("f", 14, 15, doing="they drink"))[0][0]["found"] == 3.0 and not one([], look("f", 14, 15, doing="they type"))[1]
    assert one([{**cup, "kind": "came", "words": []}], look("f", 14, 15, who="came, somebody"))[0][0]["found"] == 3.0
    assert verdict(9, 10) == "held" and verdict(8, 10) == "MISSED" and verdict(9, 9) == "no verdict, too few" and verdict(1, 10, True) == "held" and verdict(2, 10, True) == "MISSED"

    with tempfile.TemporaryDirectory() as folder:
        def put(name, text):
            with open(os.path.join(folder, name), "w", encoding="utf-8") as file:
                file.write(text)
            return os.path.join(folder, name)

        line = ",".join(HEAD) + "\n"
        assert sheet(put("a.csv", "\ufeff" + line + '12.4,,new,cup|mug,no,"a cup, white"\n\n3,4,came,,yes,x\n')) == ([{"from": 3.0, "until": 4.0, "kind": "came", "words": [], "act": "yes", "what": "x"}, {"from": 12.4, "until": math.inf, "kind": "new", "words": ["cup", "mug"], "act": "no", "what": "a cup, white"}], [])
        for bad in ("1,2,new,cup,no,a cup, white", "x,2,new,cup,no,a", "3,2,new,cup,no,a", "nan,,new,cup,no,a", "1,2,arrives,,no,a", "1,2,new,,no,a", "1,2,came,,maybe,a"):
            assert len(sheet(put("b.csv", line + bad + "\n"))[1]) == 1, bad
        assert sheet(put("b.csv", "from,until\n"))[1] and sheet(put("b.csv", ""))[1] and sheet(put("b.csv", line)) == ([], [])

        # Ten films with a cup and ten still ones, by two builds: the second overlooks two cups and makes one up in two still films.
        sheets = {f"cup-{n}": [cup] for n in range(10)} | {f"still-{n}": [] for n in range(10)}
        good = [thought(f"cup-{n}", 13, 14, " none") for n in range(10)] + [look(f"cup-{n}", 14, 15, "new, a cup") for n in range(10)] + [look(f"still-{n}", 14, 15, changed="no") for n in range(10)]
        worse = [*good[12:28], look("cup-0", 14, 15), look("cup-1", 14, 15), *(look(f"still-{n}", 14, 15, "moved, a chair") for n in (8, 9))]
        files = [read(put(name, "".join(json.dumps(row) + "\n" for row in rows))) for name, rows in (("1.jsonl", [*good, {"film": "cup-0", "long": 60}]), ("2.jsonl", worse))]
        held = show(sheets, files)
        assert (held["new", 1], held["nothing", 1], held["no", 1]) == ("held",) * 3 and held["no", 2] == "no verdict, too few", "the second was never asked for a thought"
        assert (held["new", 2], held["nothing", 2]) == ("MISSED",) * 2 and held["yes", 1] == "no verdict, too few"
        # A film that nobody answered isn't one where nothing was found.
        held = show(sheets, [read(put("3.jsonl", "".join(json.dumps(row) + "\n" for row in good[:29])))])
        assert held["nothing", 1] == "no verdict, too few" and held["new", 1] == "held"
        # Nor one whose answers can't be read, or that was asked for thoughts alone.
        for other in ({**look("still-9", 14, 15), "text": "I see a desk."}, thought("still-9", 14, 15, " none")):
            assert show(sheets, [read(put("4.jsonl", "".join(json.dumps(row) + "\n" for row in [*good[:29], other])))])["nothing", 1] == "no verdict, too few"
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
    show(sheets, [read(name) for name in given[1:]])


if __name__ == "__main__":
    sys.exit(main())
