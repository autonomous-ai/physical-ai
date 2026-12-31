#!/usr/bin/env python3
"""A film played in the real lamp's camera: what did the lamp do about each moment of its sheet, how late was each step, and where did the way end? `film_way.py` is the same for the virtual lamp.

    way_on_the_lamp.py EXPORT.jsonl SHEETS [SHEETS ...] [--as NAME=SHEET ...] [--answers OUT.jsonl]    one build's export; folders of NAME.csv, or a .json whose films have `truth_s`, what is so from which second on
    way_on_the_lamp.py --test

**The export,** a JSON line each, every time in seconds of the film (below 0 while its first picture stands):
- {"film": NAME, "long": seconds, "off": the second at which the camera was given back}. Without `off` nobody can tell the room from the film's last picture, and what is of a picture behind the film's end is left out.
- {"film", "at": of its newest picture, "came", "by": "look", "them" or "thought", "text"}. For a thought also "id" (the step's) and "began" (when it was asked), if there.
- {"film", "at": first sound, "to": last sound, "by": "said", "text", "for": the step's id}.
- {"film", "at", "by": "held", "text": why, "for"} for a word that was wished and not said (`mind/decision.quiet`), {"film", "at", "by": "act", "text": which, "ended", "for"} for a deed.
- "play": 1, 2, 3 in each line if a film was played more than once.
All but the first two may be missing; then the table says so, and doesn't guess. One thing it does guess, and marks with ~: words without "for" belong to the last thought before them that wished a talk.

**Named** is a moment by a look (or `them`), as `told_by_a_film.py` judges it: "came, one person" of two who came is open for both. One thought stands beside one moment, and beside the next as "the same thought". The lamp also knows of somebody by its senses, which no look tells: where none named it, the first thought of a picture in its time that wished anything is shown, marked "unnamed".
A thought after it that began when the moment was over says so.
Whether that was meant for this moment nobody here can say. **All that was wished, said and held stands below the table with its second, for whoever reads it.**"""
import argparse, collections, json, math, os, statistics, sys, tempfile  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import told_by_a_film as told  # noqa: E402

TRUTH = {"came": "came", "left": "left", "smile": "smiles", "sad": "sad", "fire": "danger"}  # As the first list of films calls them.
# The lines of a thought of which one is enough for the lamp to take it for one (`record.rs`, `parse`): without `actions` it wished nothing.
LINES = ("seeing", "listening", "people", "the people", "mood", "the mood", "awareness", "thought", "habits", "action selection", "selection", "learning", "my notes", "notes", "actions")
ANSWERS, BESIDE = ("look", "them", "thought"), ("said", "held", "act")


def read(name):
    """({film: {"long", "off"}}, {(film, play): [row]})"""
    films, plays = {}, collections.defaultdict(list)
    with open(name, encoding="utf-8") as file:
        for n, line in enumerate(file, 1):
            if not line.strip():
                continue
            row = json.loads(line)
            key = row["film"], row.get("play", 1)
            if "long" in row:
                long_s, off = float(row["long"]), row.get("off")
                if films.setdefault(row["film"], long_s) != long_s or not 0 < long_s < math.inf:
                    raise SystemExit(f"NO RESULT: line {n}: {row['film']} has no length, or two")
                plays[key].append({"by": "off", "at": None if off is None else float(off)})
            if "by" not in row:
                continue
            if row["by"] not in (*ANSWERS, *BESIDE) or not isinstance(row.get("text"), str) or not math.isfinite(row["at"]) or row["by"] in ANSWERS and not row["at"] <= row["came"]:
                raise SystemExit(f"NO RESULT: line {n}: by {row['by']!r}, at {row['at']}, came {row.get('came')}")
            if row["by"] == "them" and "them" not in told.parsed(row["text"]):
                # The model often leaves the label out, and the lamp then takes the last line whole (`face.rs`, `read`).
                row["text"] = "them: " + next((one.strip() for one in reversed(row["text"].splitlines()) if one.strip() and not one.strip().startswith("```")), "")
            plays[key].append(row)
    return films, plays


def by_truth(name):
    """{film: [moment]} of a list that says of each film at which seconds something in `TRUTH` was so."""
    with open(name, encoding="utf-8") as file:
        films = json.load(file)["films"]
    sheets = {}
    for film in films:
        truth = film.get("truth_s")
        at = sorted((float(second), TRUTH[what], what) for what, seconds in (truth.items() if isinstance(truth, dict) else ()) if what in TRUTH for second in seconds)
        if at:
            # Who came or left is so until the next of either. How long anything else is to be seen isn't said there: to the film's end, so the seconds behind it say how late it is.
            until = lambda second, kind: next((one for one, other, _ in at if one > second and other in told.WHO), math.inf) if kind in told.WHO else math.inf  # noqa: E731
            sheets[film["film"]] = [{"from": second, "until": until(second, kind), "kind": kind, "words": [], "act": "either", "what": what} for second, kind, what in at]
    return sheets


def deeds(text):
    """[(kind, what)] a thought wished."""
    if told.acts(text) is None:
        return []
    behind = told.re.split(r"actions\W*:", text, maxsplit=1, flags=told.re.I)[1]
    # An answer may have its list twice.
    return list(dict.fromkeys((kind.strip().lower(), what.strip()) for kind, what in told.DEED.findall(behind) if kind.strip().lower() not in ("none", "nothing"))) or [("?", told.acts(text))]


def a_thought(text):
    """"yes"; "no actions" where it has other lines and not that one; or None: the lamp makes nothing of it."""
    labels = {found[1].lower().replace("_", " ") for found in told.re.finditer(r"^\W*([a-z][a-z _]*?)[ *]*:", text, told.re.M | told.re.I)}
    return "yes" if "actions" in labels else "no actions" if labels & set(LINES) else None


def of_a_play(rows, long_s):
    """(looks, thoughts, what was said, held and done, how many answers were left out, whether `off` is known)"""
    off = next((row["at"] for row in rows if row["by"] == "off" and row["at"] is not None), None)
    last = long_s if off is None else off
    answers = [row for row in rows if row["by"] in ANSWERS]
    kept = sorted((row for row in answers if 0 <= row["at"] <= last), key=lambda row: (row["came"], row["at"]))
    looks = [row for row in kept if row["by"] != "thought"]
    thoughts = [{**row, "began": row.get("began", row["at"]), "wishes": deeds(row["text"])} for row in kept if row["by"] == "thought"]
    beside = sorted(({**row, "guessed": False} for row in rows if row["by"] in BESIDE and row["at"] >= 0), key=lambda row: row["at"])
    for row in beside:
        if row["by"] == "said" and row.get("for") is None:
            before = [one for one in thoughts if one["came"] <= row["at"] and any(kind == "talk" for kind, _ in one["wishes"])]
            row.update(guessed=bool(before), thought=before[-1] if before else None)
        else:
            of = str(row.get("for") or "")
            row["thought"] = next((one for one in thoughts if one.get("id") and (of == one["id"] or of.startswith(one["id"] + "-"))), None)
    return looks, thoughts, beside, len(answers) - len(kept), off is not None


def ways_of(moments, looks, thoughts, beside):
    """What became of each moment. A look that names one of several is open for them. One thought, with its words, stands beside one moment alone: the first in whose time it began, else the first that led to it."""
    seen = told.judged(moments, looks)[0]
    rows = [way(moment, one, looks, thoughts, beside) for moment, one in zip(moments, seen)]
    for thought in [one for one in thoughts if sum(used is one for _, used in rows) > 1]:
        its = [n for n, (_, used) in enumerate(rows) if used is thought]
        owner = next((n for n in its if moments[n]["from"] - told.EARLY_S <= thought["began"] <= moments[n]["until"]), its[0])
        for n in its:
            if n != owner:
                rows[n][0].update(first=None, last=None, ended=f"the same thought as beside {moments[owner]['from']:g} s, {moments[owner]['kind']}")
    return [row for row, _ in rows]


def way(moment, seen, looks, thoughts, beside):
    """(its row, the thought in it or None)"""
    out = dict.fromkeys(("looked", "named", "thought", "wished", "first", "last"))
    behind = lambda at: max(0.0, at - moment["from"])  # noqa: E731
    ended = lambda how, thought=None: ({**out, "ended": how}, thought)  # noqa: E731
    in_time = lambda row: moment["from"] - told.EARLY_S <= row["at"] <= moment["until"]  # noqa: E731
    there = [row for row in looks if row["by"] == told.by_of(moment) and in_time(row)]
    if there:
        out["looked"] = behind(min(row["at"] for row in there))
    if seen["open"]:
        out["named"] = "open"
        return ended("OPEN: a look names one, and of which of several nobody can say")
    if seen["found"] is not None:
        out["named"] = seen["found"]
        # An answer that was there before the moment's second is so only by the second that two sheets may lie apart.
        named = moment["from"] + seen["found"] if seen["found"] else min(row["came"] for row in there if row["came"] <= moment["from"])
        thought = next((one for one in thoughts if one["began"] >= named), None)
        if thought is None:
            return ended("no thought after it")
        how = "only once it was over: " if thought["began"] > moment["until"] else ""
    else:
        thought = next((one for one in thoughts if in_time(one) and one["wishes"]), None)
        how = "unnamed: "
        if thought is None:
            if not there:
                return ended("never looked in time, and wished nothing")
            return ended("a look can't be read" if not all(told.readable(row["by"], row["text"]) for row in there) else "looked at, not named, and wished nothing")
    out.update(thought=behind(thought["began"]), wished=behind(thought["came"]))
    if not thought["wishes"]:
        return ended(how + {"yes": "wished nothing", "no actions": "wished nothing, it wrote no line of actions", None: "the thought can't be read"}[a_thought(thought["text"])], thought)
    its = [row for row in beside if row["thought"] is thought]
    said, held, done = ([row for row in its if row["by"] == by] for by in BESIDE)
    if said:
        out.update(first=behind(said[0]["at"]), last=None if any(row.get("to") is None for row in said) else behind(max(row["to"] for row in said)))
        how += ("~" if said[0]["guessed"] else "") + "said"
    elif held:
        how += "held: " + held[0]["text"]
    elif any(kind == "talk" for kind, _ in thought["wishes"]):
        how += "a word was wished, and none is in the export"
    else:
        how += "; ".join(f"{row['text']}: {row.get('ended', '?')}" for row in done) or "wished " + ", ".join(kind for kind, _ in thought["wishes"]) + "; its end isn't in the export"
    return ended(how, thought)


def cell(value):
    return "–" if value is None else f"{value:.1f}" if isinstance(value, (int, float)) else str(value)


def show(films, plays, sheets, out=print):
    """{(film, play): [way]}, all printed."""
    ways = {}
    for (film, play), rows in sorted(plays.items(), key=str):
        if film not in films or film not in sheets:
            out(f"\n### {film}\n\nNOT COUNTED: " + ("its length isn't in the export" if film not in films else "no sheet of that name (`--as NAME=SHEET`)"))
            continue
        looks, thoughts, beside, away, off = of_a_play(rows, films[film])
        out(f"\n### {film}, play {play}, {films[film]:g} s\n\n{len(looks)} looks, {len(thoughts)} thoughts, {sum(bool(one['wishes']) for one in thoughts)} of them wished something · {away} answers left out, of a picture before the film" + (" or behind `off`" if off else " or behind its end, as `off` isn't in the export"))
        if not looks and not thoughts:
            out("\nNOT COUNTED: no answer of a picture of the film")
            continue
        moments = [one for one in sheets[film] if one["kind"] in told.KINDS]
        ways[film, play] = ways_of(moments, looks, thoughts, beside)
        out("\n| from | the film | friend | looked | named | thought | wished | heard | to | the way ended |\n|---:|---|---|---:|---:|---:|---:|---:|---:|---|")
        for moment, one in zip(moments, ways[film, play]):
            out(f"| {moment['from']:g} | {moment['kind']}: {moment['what'].replace('|', '/')} | {moment['act']} | " + " | ".join(cell(one[key]).replace("|", "/") for key in ("looked", "named", "thought", "wished", "first", "last", "ended")) + " |")
        lines = [(one["came"], f"wished, of the picture at {one['at']:.1f}: " + "; ".join(f"{kind}: {what}" for kind, what in one["wishes"])) for one in thoughts if one["wishes"]]
        lines += [(row["at"], f"{'~' if row['guessed'] else ''}{row['by']}" + ("" if row["thought"] else ", for no thought of these") + f": {row['text']}" + (f" → {row['ended']}" if row.get("ended") else "")) for row in beside]
        out("")
        for at, words in sorted(lines, key=lambda one: one[0]):
            out(f"- {at:.1f} s: {words}")
    many = {film: [play for name, play in ways if name == film] for film, _ in ways}
    if any(len(mine) > 1 for mine in many.values()):
        out("\n### All plays of a film together\n\n| film | from | the film | plays | named | in the middle | heard | in the middle |\n|---|---:|---|---:|---:|---:|---:|---:|")
        for film, mine in many.items():
            for m, moment in enumerate([one for one in sheets[film] if one["kind"] in told.KINDS]) if len(mine) > 1 else ():
                got = {key: [ways[film, play][m][key] for play in mine if isinstance(ways[film, play][m][key], float)] for key in ("named", "first")}
                out(f"| {film} | {moment['from']:g} | {moment['kind']}: {moment['what'].replace('|', '/')} | {len(mine)} | " + " | ".join(f"{len(all_)} | {cell(statistics.median(all_) if all_ else None)}" for all_ in got.values()) + " |")
    return ways


def as_answers(films, plays):
    """What `told_by_a_film.py` reads. While the last picture stands, that is the one looked at."""
    if len({film for film, _ in plays}) < len(plays):
        raise SystemExit("--answers: a film stands there more than once, and that reader would take its plays for one")
    lines = [{"film": film, "long": long_s} for film, long_s in films.items()]
    for (film, _), rows in plays.items():
        if film in films:
            looks, thoughts, *_ = of_a_play(rows, films[film])
            lines += [{"film": film, "at": min(row["at"], films[film]), "came": row["came"], "by": row["by"], "text": row["text"]} for row in looks + thoughts]
    return lines


def test():
    line = lambda **row: {"film": "walk", **row}  # noqa: E731
    look = lambda at, came, who="no", thing="no", **more: line(at=at, came=came, by="look", text=f"changed: yes\nthing: {thing}\nwho: {who}\nseen: a hallway", **more)  # noqa: E731
    thought = lambda at, came, wish, **more: line(at=at, came=came, by="thought", text=f"seeing: x\nactions:{wish}\nwaits for: the room", **more)  # noqa: E731
    said = lambda at, words="Hi!", **more: line(at=at, by="said", text=words, **more)  # noqa: E731
    long, came = line(long=60, off=80), {"from": 10.0, "until": 40.0, "kind": "came", "words": [], "act": "yes", "what": "a man"}
    hello = "\n- talk: hello"
    with tempfile.TemporaryDirectory() as folder:
        def put(name, text):
            with open(os.path.join(folder, name), "w", encoding="utf-8") as file:
                file.write(text)
            return os.path.join(folder, name)

        def play(*rows, moments=(came,)):
            printed = []
            films, plays = read(put("e.jsonl", "".join(json.dumps(row) + "\n" for row in rows)))
            ways = show(films, plays, {"walk": list(moments)}, printed.append)
            return next(iter(ways.values()))[0] if ways and moments else None, "\n".join(printed), (films, plays)

        base = [long, look(12, 13, "came, a man"), thought(12.8, 14, hello, id="s-1", began=13.2)]
        one, printed, _ = play(*base, said(15, to=16, **{"for": "s-1-0"}))
        for key, value in (("looked", 2), ("named", 3), ("thought", 3.2), ("wished", 4), ("first", 5), ("last", 6)):
            assert abs(one[key] - value) < 1e-9, (key, one)
        assert one["ended"] == "said" and "- 15.0 s: said: Hi!" in printed
        for want, rows in (
                ("~said", [*base, said(15)]), ("held: already_said", [*base, line(at=14.2, by="held", text="already_said", **{"for": "s-1-0"})]), ("a word was wished, and none is in the export", base),
                ("a word was wished, and none is in the export", [*base, said(15, **{"for": "s-11"})]), ("no thought after it", base[:2]), ("wished nothing", [*base[:2], thought(13.5, 14, " none")]),
                ("wished light; its end isn't in the export", [*base[:2], thought(13.5, 14, "\n- light: warm")]), ("light: done", [*base[:2], thought(13.5, 14, "\n- light: warm", id="s-1"), line(at=15, by="act", text="light", ended="done", **{"for": "s-1-0"})]),
                ("wished nothing, it wrote no line of actions", [*base[:2], line(at=13.5, came=14, by="thought", text="**the people:** one, there\naction selection: a kid would wait")]), ("wished nothing", [*base[:2], line(at=13.5, came=14, by="thought", text="seeing: x\nactions:")]),
                ("the thought can't be read", [*base[:2], line(at=13.5, came=14, by="thought", text="I see")]),
                ("only once it was over: ~said", [*base[:2], thought(50, 51, hello + hello), said(52)]),
                # By its senses alone: nothing is claimed of whom it meant.
                ("unnamed: ~said", [long, look(12, 13), base[2], said(15)]), ("unnamed: ~said", [long, base[2], said(15)]), ("looked at, not named, and wished nothing", [long, look(12, 13)]),
                ("never looked in time, and wished nothing", [long, look(5, 6), thought(50, 51, hello)]), ("a look can't be read", [long, line(at=12, came=13, by="look", text="changed:")])):
            assert play(*rows)[0]["ended"] == want, (want, play(*rows)[0])
        # A picture before the film, or one of the room behind it, is none of the film's.
        _, printed, _ = play(*base, look(-3, 1, "came, x"), look(85, 86, "came, x"), said(90, "To the room."))
        assert "2 answers left out" in printed and "To the room." in printed
        end = {**came, "from": 58.0, "until": math.inf}
        assert play(long, look(65, 66, "came, a man"), moments=(end,))[0]["named"] == 8.0 and play(line(long=60), look(65, 66, "came, a man"), look(1, 2), moments=(end,))[0]["named"] is None
        smile = {**came, "kind": "smiles"}
        one, printed, _ = play(long, line(at=12, came=13, by="them", text="I look.\nsmiles at you\n"), line(at=11, came=12, by="them", text="them: no"), thought(13, 14, hello + "\nactions:" + hello), moments=(smile,))
        assert one["named"] == 3.0 and printed.count("talk: hello") == 1
        # Two who come, one find, one "Hello!" (Quiet 2, 31 December): nobody can say who was meant, and it's heard once.
        two = ({**came, "from": 2.0, "until": 60.0}, {**came, "from": 3.0, "until": 60.0})
        both = lambda *rows, moments=two: next(iter(show(*read(put("e.jsonl", "".join(json.dumps(row) + "\n" for row in rows))), {"walk": list(moments)}, lambda line: None).values()))  # noqa: E731
        hi = [thought(5, 6, hello, id="s-1"), said(7, to=8, **{"for": "s-1"})]
        got = both(long, look(4, 5, "came, one person"), *hi)
        assert [(one["named"], one["first"]) for one in got] == [("open", None)] * 2 and got[1]["ended"].startswith("OPEN")
        got = both(long, look(4, 5), *hi)
        assert [one["first"] for one in got] == [5.0, None] and got[0]["ended"] == "unnamed: said" and got[1]["ended"] == "the same thought as beside 2 s, came"
        # The next one has a find of their own, and one line may name who left and who came.
        assert [one["named"] for one in both(long, look(4, 5, "came, one person"), look(22, 23, "came, a second"), moments=(two[0], {**two[1], "from": 20.0}))] == [3.0, 3.0]
        assert [one["named"] for one in both(long, look(22, 23, "left, the woman; came, the man"), moments=({**two[0], "kind": "left", "from": 20.0}, {**two[1], "from": 21.0}))] == [3.0, 2.0]
        # Seen too late that one had left, and the next is there already: the hello is the next one's.
        gone_by = ({**came, "kind": "left", "from": 7.0, "until": 15.0}, {**came, "from": 15.0})
        got = both(long, look(14, 15.2, "left, a man"), look(16, 17, "came, a man"), thought(17.5, 19, hello, id="s-1"), said(20, **{"for": "s-1"}), moments=gone_by)
        assert [(one["first"], one["ended"]) for one in got] == [(None, "the same thought as beside 15 s, came"), (5.0, "said")], got
        # Three plays are three, and Quiet 2's reader gets one of them at most.
        three = [{**row, "play": n} for n in (1, 2, 3) for row in (base if n < 3 else [long, look(12, 13)])]
        _, printed, got = play(*three)
        assert "| walk | 10 | came: a man | 3 | 2 | 3.0 | 0 | – |" in printed
        try:
            as_answers(*got)
        except SystemExit:
            pass
        else:
            raise AssertionError("three plays taken for one")
        answers, longs = told.read(put("a.jsonl", "".join(json.dumps(row) + "\n" for row in as_answers(*play(*base, look(65, 66), said(15))[2]))))
        assert longs == [("walk", 60.0)] and max(row["at"] for row in answers["walk"]) == 60 and told.judged([came], answers["walk"])[0][0]["found"] == 3.0
        assert "NOT COUNTED" in play(look(12, 13))[1] and "NOT COUNTED" in play(long)[1] and play(*base, moments=())[1].count("- 14.0 s") == 1
        truth = by_truth(put("films.json", json.dumps({"films": [{"film": "walk", "truth_s": {"came": [4, 28], "left": [19]}}, {"film": "tent", "truth_s": "not written yet"}, {"film": "fat", "truth_s": {"came": []}}, {"film": "face", "truth_s": {"smile": [70]}}]})))
        assert list(truth) == ["walk", "face"] and (truth["face"][0]["kind"], truth["face"][0]["until"]) == ("smiles", math.inf) and [(one["from"], one["until"], one["kind"]) for one in truth["walk"]] == [(4, 19, "came"), (19, 28, "left"), (28, math.inf, "came")]
        for wrong in ([look(12, 11)], [line(at=1, came=2, by="ear", text="x")], [long, line(long=61)]):
            try:
                play(*wrong)
            except SystemExit as error:
                assert "NO RESULT" in str(error)
            else:
                raise AssertionError(wrong)
    print("test: green")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    parser = argparse.ArgumentParser()
    parser.add_argument("export")
    parser.add_argument("sheets", nargs="+")
    parser.add_argument("--as", dest="named", action="append", default=[], metavar="NAME=SHEET")
    parser.add_argument("--answers")
    given = parser.parse_args()
    sheets, bad = {}, 0
    for folder in given.sheets:
        more, wrong = (by_truth(folder), 0) if folder.endswith(".json") else told.all_sheets(folder)
        bad += wrong
        twice = sorted(set(sheets) & set(more))
        if twice:
            raise SystemExit("NO RESULT: two sheets of one film: " + ", ".join(twice))
        sheets.update(more)
    if bad:
        raise SystemExit("NO RESULT: mend the sheets first")
    for one in given.named:
        name, _, sheet = one.partition("=")
        if sheet not in sheets:
            raise SystemExit(f"NO RESULT: no sheet {sheet!r}")
        sheets[name] = sheets[sheet]
    films, plays = read(given.export)
    if given.answers:
        lines = as_answers(films, plays)
        with open(given.answers, "w", encoding="utf-8") as file:
            file.writelines(json.dumps(row, ensure_ascii=False) + "\n" for row in lines)
    if not show(films, plays, sheets):
        raise SystemExit("NO RESULT: no film with a length, a sheet and an answer")


if __name__ == "__main__":
    main()
