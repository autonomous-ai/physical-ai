#!/usr/bin/env python3
"""Somebody asks the lamp behind a film: "What did they talk about?" How much of the talk has it still got to answer from? By the record alone; no model is asked and no word is printed.

    python3 -B how_far_back.py --film "2027-01-02 00:00" "2027-01-02 00:30" FILE... [--film ...]
    python3 -B how_far_back.py --test
    FILE: bus.jsonl, or the topic's own file (.gz, .xz), or a folder with a bus.jsonl in it. Topics: world/state (its `happened`), hearing/line

**What a line that was said to somebody else has to come from, by reading S+B, `c68beb9899`:** the talk is told `world/state`'s `happened` (`lately::note`): at most 64 entries beside the newest finds, of everything that happened: lines, whom they were for, who came and turned, the lamp's own words and acts.
Memory is given the lines that the lamp answered (`Mind::journal`), and none that it only overheard. So what has left that list, the talk has no longer by its words.

**Counted,** at the film's end and at every fifth minute of it: how many entries the list has and what they are · of the lines with words that the ear wrote since the film began, how many still stand in it · how long ago the oldest of them was said.
**What I expect, written before any run:** in a lively half hour it reaches back under ten minutes, and has less than half of the lines. *Has it three quarters and more, the list isn't what is missing, and I say so.*"""
import collections, io, contextlib, json, pathlib, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "qwen"), str(HERE.parent / "restless")]
import real_talk  # noqa: E402
import what_it_sees as sees  # noqa: E402

MINUTE, EVERY = 60_000, 5
TOPICS = ("world/state", "hearing/line")


def read(files, since, until):
    """([(ms, its list, the host's clock then)], {line: ms of its last words}) of the film"""
    real_talk.WANTED = TOPICS
    lists, lines = [], {}
    for file in files:
        for at, topic, body in real_talk.rows(file):
            if not since <= at < until:
                continue
            if topic == "world/state" and isinstance(body.get("happened"), dict):
                lists.append((at, body["happened"].get("entries") or []))
            elif topic == "hearing/line" and body.get("final") is True and (body.get("words") or "").strip():
                lines[body.get("line")] = at
    return sorted(lists, key=lambda one: one[0]), lines


def kind(entry):
    if entry.get("heard"):
        return "a line of somebody's"
    if entry.get("said"):
        return "the lamp's own words"
    if entry.get("went"):
        return "the lamp's own acts"
    if entry.get("found"):
        return "a find of a look"
    return "whom a line was for" if entry.get("kind") == "judged" else "who came, went, turned"


def line_of(entry):
    return (entry.get("heard") or {}).get("line") or entry.get("ref")


def at(film, when):
    """What the list had at `when`: {kind: entries}, lines said so far, of these still there, minutes back to the oldest of them"""
    lists, lines = film
    told = [entries for moment, entries in lists if moment <= when]
    so_far = {line: moment for line, moment in lines.items() if moment <= when}
    entries = told[-1] if told else []
    there = {line_of(entry) for entry in entries if entry.get("heard")} & set(so_far)
    return collections.Counter(map(kind, entries)), len(so_far), len(there), (when - min(so_far[line] for line in there)) / MINUTE if there else 0.0


def tell(films):
    """films: [(name, film, since, until)]; whether what I expect was so, for each"""
    held = []
    for name, film, since, until in films:
        kinds, said, there, back = at(film, until)
        print(f"**{name}**\n\n| minute | lines said | still in the list | reaches back, min | entries |\n|---:|---:|---:|---:|---:|")
        for minute in range(EVERY, int((until - since) / MINUTE) + 1, EVERY):
            its, so_far, left, far = at(film, since + minute * MINUTE)
            print(f"| {minute} | {so_far} | {left} | {far:.1f} | {sum(its.values())} |")
        print("\nAt the end: " + " · ".join(f"{what} {n}" for what, n in kinds.most_common()) + f"\n**{there} of {said} lines still there, {back:.1f} min back: {'as I expected' if said and 2 * there < said and back < 10 else 'the list is not what is missing' if said and 4 * there >= 3 * said else 'between the two'}**\n")
        held.append(None if not said else 2 * there < said and back < 10)
    return held


def test():
    said = lambda n, ms: (ms, "hearing/line", {"line": f"l-{n}", "final": True, "words": "SECRET"})  # noqa: E731
    entry = lambda n: {"kind": "heard", "ref": f"l-{n}", "heard": {"words": "SECRET"}}  # noqa: E731
    rows = [said(n, n * 20_000) for n in range(90)]
    for n in range(90):
        kept = [one for m in range(n + 1) for one in (entry(m), {"kind": "judged", "ref": f"l-{m}"}, {"kind": "facing"})][-64:]
        rows.append((n * 20_000 + 1, "world/state", {"happened": {"entries": kept}}))
    with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as shown:
        file = pathlib.Path(folder, "bus.jsonl")
        file.write_text("\n".join(json.dumps({"t": topic, "at": ms, "b": body}) for ms, topic, body in rows))
        until = 30 * MINUTE
        film = read([str(file)], 0, until)
        kinds, lines, there, back = at(film, until)
        # 64 entries of three kinds alike: 21 lines, the oldest of them 7 minutes old.
        assert (lines, there) == (90, 21) and sum(kinds.values()) == 64 and abs(back - 7) < 0.4, (lines, there, back)
        assert tell([("full", film, 0, until)]) == [True]
        # The same list with nothing in it but lines.
        few = ([(n * 20_000 + 1, [entry(m) for m in range(n + 1)][-64:]) for n in range(90)], film[1])
        assert at(few, until)[1:3] == (90, 64)
        assert tell([("roomy", few, 0, until)]) == [False] and tell([("nobody spoke", (film[0], {}), 0, until)]) == [None]
    assert "SECRET" not in shown.getvalue()
    print("test: green")


def main():
    given, films = sys.argv[1:], []
    if given == ["--test"]:
        return test()
    parts = " ".join("\0" if one == "--film" else one.replace(" ", "\1") for one in given).split("\0")
    for part in parts[1:]:
        begin, end, *files = [one.replace("\1", " ") for one in part.split()]
        since, until = (int(sees.moment_of(text)) for text in (begin, end))
        film = read(files, since, until)
        if not film[0]:
            sys.exit(f"NO COUNT: {begin} has no world/state with its list")
        films.append((f"{begin} to {end[11:]}", film, since, until))
    if not films:
        sys.exit(__doc__)
    return tell(films)


if __name__ == "__main__":
    main()
