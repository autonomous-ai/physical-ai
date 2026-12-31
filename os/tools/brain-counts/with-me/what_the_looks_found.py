#!/usr/bin/env python3
"""The looks of an hour and what each found, out of the lamp's own record, as `pai-thought replay` reads them (`--looks`, `--found`). No model, seconds.

    python3 -B what_the_looks_found.py RECORD --from "2026-12-31 13:30" --to "2026-12-31 14:30" --looks FILE --found FILE
    python3 -B what_the_looks_found.py --test

**A find is what the look itself said, true or not:** so today and a new head are given the same finds, and it says nothing of whether they were right. A look at a place it had never seen has nothing beside it and finds nothing.
`thing new, a cup`: by the look's own word `new` the thing wasn't here before. `[near]` at the end: the look has somebody at the lamp's own desk. A replay that doesn't know that word yet takes it for one of the words.
**The file `--found` holds what the looks said of people: it stays on the Mac.** Printed are numbers alone. An hour of whose looks not one can be read ends it."""
import argparse, collections, contextlib, datetime, io, json, pathlib, re, sys, tempfile  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "qwen")]
import interested  # noqa: E402
import what_was_lost as lost  # noqa: E402
from with_me import ZONE  # noqa: E402


def finds(look):
    """The lines a look's answer gives, without the time."""
    said = interested.fields(look["text"])
    if look["new"] == "never seen" or not said.get("changed", "").lower().startswith("yes"):
        return []
    near = " [near]" if re.match(r"(?i)\W*yes\b", said.get("near", "")) else ""
    out = []
    thing, who = (" ".join(said.get(name, "").split()) for name in ("thing", "who"))
    if thing and not re.match(r"(?i)(no|none|nothing)\b", thing):
        out.append(f"thing {thing}{near}")
    if re.match(r"(?i)(came|left)\b", who):
        out.append(f"who {who}{near}")
    return out


def write(folder, since, until, looks_file, found_file):
    looks = [look for look in lost.the_thoughts(folder)[1] if since <= look["at"] < until]
    if not any(interested.fields(look["text"]) for look in looks):
        sys.exit(f"{len(looks)} looks in that time and none that can be read")
    tell = collections.Counter()
    with open(looks_file, "w", encoding="utf-8") as asked, open(found_file, "w", encoding="utf-8") as found:
        for look in looks:
            alone = look["new"] == "never seen"
            tell["looks"] += 1
            tell["at a place never seen"] += alone
            asked.write(f"{int(look['at'])} {int(look['ended'] - look['at'])}{' alone' if alone else ''}\n")
            for line in finds(look):
                kind = "somebody came or left" if line.startswith("who") else "a thing that is new here" if re.match(r"(?i)thing \W*new\b", line) else "a thing moved, gone or changed"
                tell[kind] += 1
                tell[f"{kind}, somebody at its desk"] += line.endswith("[near]")
                found.write(f"{int(look['at'])} {line}\n")
    print(" · ".join(f"{name} {n}" for name, n in tell.items()))
    return tell


def when(text):
    return datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000


def test():
    given = [("another", "changed: yes\nthing: new, a cup\nwho: no\nnear: yes\nseen: a desk"), ("another", "changed: yes\nthing: no\nwho: came, a man\nnear: no\nseen: a desk"),
             ("never seen", "seen: a shelf"), ("another", "changed: no"), ("another", "changed: yes\nthing: moved, a cup\nwho: nobody\nseen: a desk")]
    with tempfile.TemporaryDirectory() as folder:
        rows = []
        for n, (new, text) in enumerate(given):
            row = {"by": "stream", "id": f"r-{n}-look"}
            rows += [{**row, "what": "asked", "at_ms": 10_000 * n + 1_000, "facts": {"cause": "look", "new": new}}, {**row, "what": "answered", "at_ms": 10_000 * n + 3_000, "facts": {"ended": "whole"}, "words": {"text": text}}]
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)) + "\n")
        looks, found = pathlib.Path(folder, "looks"), pathlib.Path(folder, "found")
        with contextlib.redirect_stdout(io.StringIO()) as shown:
            tell = write(folder, 0, 100_000, looks, found)
        assert found.read_text().splitlines() == ["1000 thing new, a cup [near]", "11000 who came, a man", "41000 thing moved, a cup"], found.read_text()
        assert looks.read_text().splitlines()[1:3] == ["11000 2000", "21000 2000 alone"], looks.read_text()
        assert (tell["looks"], tell["a thing that is new here, somebody at its desk"]) == (5, 1) and "man" not in shown.getvalue()
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    for name in ("from", "to", "looks", "found"):
        given.add_argument(f"--{name}")
    given.add_argument("--test", action="store_true")
    given = vars(given.parse_args())
    if given["test"]:
        return test()
    if not all(given[name] for name in ("record", "from", "to", "looks", "found")):
        sys.exit(__doc__)
    write(given["record"], when(given["from"]), when(given["to"]), given["looks"], given["found"])
    return None


if __name__ == "__main__":
    main()
