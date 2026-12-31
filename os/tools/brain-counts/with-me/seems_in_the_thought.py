#!/usr/bin/env python3
"""Could "how does somebody seem" (`face.rs`, 114 calls an hour with somebody at the desk) be left to the thought, which sees the same person at the same moment? (the PM's 8247371590 on #13331, 31 December.) No model is asked, and no word of anybody's is printed.

    seems_in_the_thought.py RECORD --from "2026-12-31 13:30" --to "2026-12-31 14:30"
    seems_in_the_thought.py --test

For each such question: was a thought asked within ten seconds before it, or up to when its answer came? Only those thoughts know nothing of the answer; one behind it was told of it, or had begun by it.
- **no such thought:** there's nobody to leave the question to. With it left out, what it found would be lost, and the thought that it begins with it.
- **a thought was there:** does its own record say of anybody that they smile or laugh, where the question found that? It has a line for it today, `the people: ... how they look`.
**Lost** is each smile, laugh or look at the lamp that the question found and no such thought has. **Bar: 0.** It can't show what a thought would write that is asked for it in a line of its own: that wants the model."""
import json
import pathlib
import re
import sys
import tempfile

sys.path[:0] = [str(pathlib.Path(__file__).resolve().parent.parent / name) for name in ("restless", "qwen")]
import with_me  # noqa: E402
from what_it_sees import moment_of  # noqa: E402

BEFORE = 10_000
GLAD = re.compile(r"\b(smil\w*|laugh\w*|grin(s|ned|ning)?|giggl\w*|chuckl\w*)\b", re.I)
AT_YOU = re.compile(r"\b(look(s|ed|ing)?|turn(s|ed|ing)?|star(es|ing)|gaz(es|ing)|fac(es|ing)|eyes)\b[^.;]{0,30}\b(at|to|on) (you|me|the lamp)\b", re.I)


def read(folder, since, until):
    """([(asked, answered, what it found)], [(asked, its text)])"""
    asked, faces, thoughts = {}, [], []
    for row in with_me.rows(folder):
        if row.get("by") != "stream" or not since - BEFORE <= row.get("at_ms", 0) < until + BEFORE:
            continue
        name, what = str(row.get("id", "")), row.get("what")
        if what == "asked" and with_me.of(row, "facts", "round") == 1:
            asked[name] = row["at_ms"], with_me.of(row, "facts", "cause")
        elif what == "answered" and name in asked and with_me.of(row, "facts", "ended") == "whole":
            (at, cause), text = asked.pop(name), with_me.of(row, "words", "text") or ""
            if cause == "face" or name.endswith("-face"):
                if since <= at < until:
                    faces.append((at, row["at_ms"], found(text)))
            elif cause in ("clock", "change"):
                thoughts.append((at, text))
    return sorted(faces), sorted(thoughts)


def found(text):
    """What the program makes something of: "glad", "at you", both or none (`face.rs`)."""
    lines = [line.strip() for line in text.splitlines() if line.strip() and not line.strip().startswith("```")]
    line = re.sub(r"^\W*them\W*?:", "", lines[-1], flags=re.I) if lines else ""
    parts = [re.findall(r"[a-z]+", part.lower())[:3] for part in re.sub(r"\([^)]*\)", "", line).split(",")]
    return {"glad" for part in parts if part[:1] in (["smiles"], ["laughs"])} | {"at you" for part in parts if part == ["looks", "at", "you"]}


def says(text):
    return {name for name, form in (("glad", GLAD), ("at you", AT_YOU)) if form.search(text)}


def counted(faces, thoughts):
    out = dict.fromkeys(("asked", "no thought there", "found something", "of these no thought there", "the thought has it", "lost: a smile or a laugh", "lost: a look at the lamp"), 0)
    lost = []
    for at, answered, what in faces:
        there = [text for when, text in thoughts if at - BEFORE <= when <= answered]
        has = set().union(*map(says, there)) if there else set()
        out["asked"] += 1
        out["no thought there"] += not there
        out["found something"] += bool(what)
        out["of these no thought there"] += bool(what) and not there
        out["the thought has it"] += bool(what) and what <= has
        out["lost: a smile or a laugh"] += "glad" in what - has
        out["lost: a look at the lamp"] += "at you" in what - has
        if what - has:
            lost.append(at)
    return out, lost


def tell(faces, thoughts):
    if not faces:
        return "NOT COUNTED: the question wasn't asked in that time"
    out, lost = counted(faces, thoughts)
    print("| | |\n|---|---:|")
    for name, many in out.items():
        print(f"| {name} | {many} |")
    verdict = "no verdict, it found nothing" if not out["found something"] else "HELD" if not lost else "MISSED"
    print(f"\n**{verdict}**: {len(lost)} of {out['found something']} would be lost")
    return verdict, len(lost)


def test():
    assert [found(text) for text in ("them: smiles at you (the one at the left), tired", "laughs", "them: no", "looks at the screen", "x\nthem: looks at you", "", "them: tired, looks at you (left, in white)")] == [{"glad"}, {"glad"}, set(), set(), {"at you"}, set(), {"at you"}]
    assert [says(text) for text in ("the people: one, smiling", "seeing: they looked at you", "seeing: they look at the screen, a grinder", "the people: two, busy. thought: he turned to me", "seeing: a grin")] == [{"glad"}, {"at you"}, set(), {"at you"}, {"glad"}]
    assert says("seeing: she looks at you") == {"at you"} and says("the people: Anna laughs") == {"glad"} and says("seeing: a desk") == set()
    faces = [(100_000, 101_000, {"glad"}), (200_000, 201_000, {"at you"}), (300_000, 301_000, set()), (400_000, 401_000, {"glad", "at you"})]
    thoughts = [(95_000, "the people: one, smiling"), (201_500, "seeing: they look at you"), (399_000, "the people: one, laughing")]
    out, lost = counted(faces, thoughts)
    assert list(out.values()) == [4, 2, 3, 1, 1, 0, 2] and lost == [200_000, 400_000], (out, lost)
    assert tell(faces, thoughts) == ("MISSED", 2) and tell(faces[:1], thoughts) == ("HELD", 0) and tell(faces[2:3], thoughts)[0].startswith("no verdict") and tell([], []).startswith("NOT")
    base = 1_800_000_000_000
    with tempfile.TemporaryDirectory() as folder:
        def pair(name, cause, at, took, text, ended="whole"):
            return [{"by": "stream", "id": name, "what": "asked", "at_ms": base + at, "facts": {"round": 1, "cause": cause}}, {"by": "stream", "id": name, "what": "answered", "at_ms": base + at + took, "facts": {"round": 1, "ended": ended}, "words": {"text": text}}]
        rows = pair("r-1", "change", 95_000, 2_000, thoughts[0][1]) + pair("r-2-face", "face", 100_000, 1_000, "them: smiles") + pair("r-3-look", "look", 100_500, 900, "changed: no") + pair("r-4-face", "face", 120_000, 900, "", "failed") + pair("r-5-face", "face", 900_000, 900, "them: laughs")
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
        got = read(folder, base, base + 600_000)
        assert got == ([(base + 100_000, base + 101_000, {"glad"})], [(base + 95_000, thoughts[0][1])]), got
    print("ok")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    elif len(sys.argv) > 1 and "--from" in sys.argv:
        result = tell(*read(sys.argv[1], *(moment_of(sys.argv[sys.argv.index(name) + 1]) for name in ("--from", "--to"))))
        if isinstance(result, str):
            sys.exit(result)
    else:
        sys.exit(__doc__)
