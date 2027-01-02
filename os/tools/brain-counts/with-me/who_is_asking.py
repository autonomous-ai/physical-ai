#!/usr/bin/env python3
"""Somebody says something to the lamp. Does it know who? And who else is there? By the record alone: no model is asked, and no word, name or id is printed.

    python3 -B who_is_asking.py --part "2026-12-31 09:45" "2026-12-31 10:45" [--part ...] FILE...
    python3 -B who_is_asking.py --test
    FILE: bus.jsonl, or the topic's own file (.gz, .xz), or a folder with a bus.jsonl in it. Topic: world/state

**Why:** "whom it tells is its own judgement" (#13470, 2 January: 8298170228). A judgement needs the facts. By the code the talk is told beside each line (`who_note`, `pai-mind`): the name, or "somebody whose face you know", or "you don't know
whose face it is", or "you didn't see who this line is from, so you don't know who is speaking"; and of everybody in view, four at most, whether their face is known. A face is put to a line by the lips alone (`pai-world`'s `speaker.rs`).

**Counted,** for each line with words that was for the lamp, and apart from them for those that weren't: what it knew of who said it, as the line was first known to be for the lamp (or not), and at the end, as a face may come a second later · who was in view then.

**Bar, set before any run, for real people and not for films,** whose voices come out of a loudspeaker: of the lines for the lamp
- it knew who, or that it was a stranger, **in 3 of 4: the sentence stands;**
- in fewer than half: it's a hope, and the page has to say so; between the two, it's told with the number.
Fewer than 20 such lines: no verdict.
*It can't show* whether the face was put to the right line, or the name to the right face."""
import collections
import concurrent.futures
import contextlib
import datetime
import io
import json
import pathlib
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "restless")]
import real_talk  # noqa: E402

KNOWN, STRANGER, UNSEEN, CANT = "somebody it knows", "a face it doesn't know", "nobody in view said it", "it can't tell who"
WHO = (KNOWN, STRANGER, UNSEEN, CANT)
ZONE = datetime.timezone(datetime.timedelta(hours=7))
LEAST = 20


def who(heard):
    if heard.get("person"):
        return KNOWN
    if heard.get("face"):
        return STRANGER
    return UNSEEN if heard.get("unseen") or heard.get("seen_by") == "nobody_in_view" else CANT


def for_the_lamp(entry, judged):
    """As `WorldHappened::to_the_lamp`: the last word on it may stand in an entry of its own. None while nobody has said."""
    by = judged.get(entry.get("ref"))
    called, by = (by["judged"], by) if by else (entry["heard"].get("called"), entry)
    if not called:
        return None
    if by.get("to_the_lamp") is not None:
        return by["to_the_lamp"]
    return True if called.get("open") else False if by.get("said_to") else None


def in_view(world):
    people = world.get("people") or []
    known = sum(1 for one in people if one.get("known") is True or one.get("person"))
    if not people:
        return "nobody"
    if len(people) == 1:
        return "one it knows" if known else "one it doesn't"
    return "several, all known" if known == len(people) else "several, not all known"


def read(file, parts):
    """{(part, line): [for the lamp, who at first, who at the end, in view at first]}"""
    real_talk.WANTED, lines = ("world/state",), {}
    for at, _, body in real_talk.rows(file):
        part = next((n for n, (since, until) in enumerate(parts) if since <= at < until), None)
        entries = (body.get("happened") or {}).get("entries") if part is not None else None
        if not entries:
            continue
        judged = {one.get("ref"): one for one in entries if one.get("judged") and one.get("ref")}
        for entry in entries:
            heard = entry.get("heard")
            if not heard or not (heard.get("words") or "").strip() or not entry.get("ref"):
                continue
            settled = for_the_lamp(entry, judged)
            if settled is None:
                continue
            row = lines.setdefault((part, entry["ref"]), [settled, who(heard), None, in_view(body)])
            row[0], row[2] = settled, who(heard)
    return lines


def tell(lines, names):
    """The tables; the verdict for real people."""
    for mine, title in ((True, "Lines for the lamp"), (False, "Lines that weren't")):
        print(f"\n**{title}**\n\n| | lines | " + " | ".join(WHO) + " | *at the end: " + " · ".join(WHO) + "* |\n|---|" + "---:|" * (len(WHO) + 2))
        for part, name in [*enumerate(names), (None, "**all**")]:
            rows = [row for (at, _), row in lines.items() if row[0] is mine and part in (None, at)]
            first, last = (collections.Counter(row[n] for row in rows) for n in (1, 2))
            print(f"| {name} | {len(rows)} | " + " | ".join(str(first[one]) for one in WHO) + " | " + " · ".join(str(last[one]) for one in WHO) + " |")
    rows = [row for row in lines.values() if row[0]]
    there = collections.Counter((row[3], row[1]) for row in rows)
    print("\n**For the lamp: who was in view, and what it knew of who said it**\n\n| in view | " + " | ".join(WHO) + " |\n|---|" + "---:|" * len(WHO))
    for seen in sorted({seen for seen, _ in there}):
        print(f"| {seen} | " + " | ".join(str(there[seen, one]) for one in WHO) + " |")
    knew = sum(row[1] in (KNOWN, STRANGER) for row in rows)
    verdict = ("NO VERDICT, too few" if len(rows) < LEAST else "HELD, the sentence stands" if 4 * knew >= 3 * len(rows) else
               "MISSED, it's a hope and the page has to say so" if 2 * knew < len(rows) else "BETWEEN, told with the number")
    print(f"\n**It knew who, or that it was a stranger, in {knew} of {len(rows)}: {verdict}**")
    return verdict


def test():
    def heard(ref, called=None, **of):
        return {"ref": ref, "heard": {"words": "SECRET", **({"called": called} if called else {}), **of}}

    yes, no = {"open": True}, {"open": False}
    one, two = [{"known": True}], [{"known": True}, {"known": False}]
    worlds = [
        (one, [heard("a", yes)]),  # nobody can tell yet, a face comes a second later
        (one, [heard("a", yes, face="t-1", person="SECRET-id"), heard("b", yes, face="t-2"), heard("c", yes, unseen=True), heard("d")]),
        (two, [heard("d", no, face="t-1", person="p"), {"ref": "d", "judged": yes, "to_the_lamp": True}, heard("e", no), heard("f", no, face="t-9")]),
        (two, [{**heard("g", no), "said_to": "person"}, {**heard("h", no, face="t-3"), "to_the_lamp": False}, {"ref": "x", "said": {"words": "SECRET"}}]),
    ]
    with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as shown:
        file = pathlib.Path(folder, "bus.jsonl")
        file.write_text("\n".join(json.dumps({"t": "world/state", "at": 1_000 * n, "b": {"people": people, "happened": {"entries": entries}}}) for n, (people, entries) in enumerate(worlds)))
        lines = read(str(file), [(0, 10_000)])
        assert lines[0, "a"] == [True, CANT, KNOWN, "one it knows"], lines
        assert lines[0, "b"][1] == STRANGER and lines[0, "c"][1] == UNSEEN
        assert lines[0, "d"] == [True, KNOWN, KNOWN, "several, not all known"], "the later word on it counts, and before it nobody had said"
        assert (0, "e") not in lines and (0, "f") not in lines, "a no that says nothing of whom it was for is none"
        assert lines[0, "g"][0] is False and lines[0, "h"][:2] == [False, STRANGER]
        assert read(str(file), [(50_000, 60_000)]) == {}
        assert tell(lines, ["now"]).startswith("NO VERDICT")
        row = lambda known: [True, KNOWN if known else CANT, CANT, "nobody"]  # noqa: E731
        for knew, word in ((30, "HELD"), (29, "BETWEEN"), (20, "BETWEEN"), (19, "MISSED")):
            assert tell({(0, n): row(n < knew) for n in range(40)}, ["x"]).startswith(word), (knew, word)
    assert "SECRET" not in shown.getvalue()
    print("the test holds")


def main(args):
    if args == ["--test"]:
        return test()
    parts, files = [], []
    while args:
        one = args.pop(0)
        if one == "--part":
            parts.append((args.pop(0), args.pop(0)))
        else:
            files.append(one)
    if not parts or not files:
        sys.exit(__doc__)
    ms = lambda text: datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1_000  # noqa: E731
    spans, lines = [(ms(since), ms(until)) for since, until in parts], {}
    with concurrent.futures.ProcessPoolExecutor(min(4, len(files))) as pool:
        for found in pool.map(read, files, [spans] * len(files)):
            for key, row in found.items():
                lines.setdefault(key, row)
    tell(lines, [f"{since} to {until[-5:]}" for since, until in parts])


if __name__ == "__main__":
    main(sys.argv[1:])
