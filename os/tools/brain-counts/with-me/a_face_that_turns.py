#!/usr/bin/env python3
"""Somebody looks or smiles at the lamp: is it asked of, does the answer say so, and is there a thought soon after? (The PM on #13331, 8245701313, 1b.) By the day's record alone: no model, no picture, no word is printed.

    python3 -B a_face_that_turns.py RECORD --day YYYY-MM-DD --from HH:MM --to HH:MM        RECORD: the folder with `day.*.jsonl`
    python3 -B a_face_that_turns.py --test

The lamp asks of whoever is near "how somebody seems" (`them.md`, `crates/thought/src/face.rs`): at once as somebody has turned to it, else every 10 s at most and only of another picture. Its answers are read here as the
program reads them: `smiles` or `laughs` begins a thought when the answer before it had neither; `looks at you` does where somebody had just turned to it.
Of each that begins one: how long from its answer to the next whole thought, by which word that one began (`looked` is its own; anything else came by luck), and whether it was told of it.
**Bar, set on 31 December, 12:53, before any run:** 9 of 10 of them have a thought within 5 s of the answer. Under ten of them there is no verdict.
**What it can't say:** a smile that was never asked of isn't in the record; the readers' own moments say how many those were. That nobody was there in between, or that the camera was shut, clears what was noticed, and the record
doesn't say so here: a smile right behind such a gap counts as going on. A look that was seen to turn earlier, and asked of by the clock, isn't told apart in the record from one of nobody's turn: how many there were is printed."""
import argparse, collections, datetime, json, pathlib, re, sys, tempfile  # noqa: E401

from with_me import ZONE, of, rows, told

# Every other question has a cause of its own (`cause_name` in `stream.rs`).
THOUGHT = {"change", "clock"}
SOON_MS, FEW = 5_000, 10
TOLD = re.compile(r'by that one picture it seems to you, and you may be wrong: "+\s*([a-z]+)', re.I)


def said(answer):
    """The words of a line that the program makes something of: a set out of `smiles`, `laughs`, `looks`."""
    each = [line.strip() for line in (answer or "").splitlines()]
    each = [line for line in each if line and not line.startswith("```")]
    if not each:
        return None
    line = re.sub(r"^\W*them\W*:\W*", "", each[-1], flags=re.I)
    parts, deep = [""], 0
    for letter in line:
        deep = max(0, deep + (letter == "(") - (letter == ")"))
        if letter == "," and not deep:
            parts.append("")
        else:
            parts[-1] += letter
    out = set()
    for words in ([word.lower() for word in re.findall(r"\w+", part)] for part in parts):
        if words[:1] in (["smiles"], ["laughs"]) or words[:3] == ["looks", "at", "you"]:
            out.add(words[0])
    return out


def read(folder, since, until):
    """(the questions of a face with their answers, the whole thoughts), each by its time."""
    faces, thoughts, parts = {}, [], {}
    for row in rows(folder):
        what, name = row.get("what"), str(row.get("id", ""))
        if what == "part":
            parts[row["is"]] = row["text"]
        elif what == "asked" and since <= row["at_ms"] < until and of(row, "facts", "round") in (None, 1):
            cause = of(row, "facts", "cause")
            if cause == "face":
                faces[name] = {"at": row["at_ms"], "turned": of(row, "facts", "new") == "turned", "said": None, "back": None, "pictures": of(row, "facts", "pictures")}
            elif cause in THOUGHT:
                messages = [told(message.get("content"), parts) or "" for message in of(row, "words", "messages") or []]
                thoughts.append((row["at_ms"], of(row, "facts", "new") or "not said", {word.lower() for word in TOLD.findall("\n".join(messages[1:]))}))
        elif what == "answered" and name in faces and of(row, "facts", "ended") == "whole":
            faces[name].update(said=said(of(row, "words", "text")), back=row["at_ms"])
    return sorted(faces.values(), key=lambda one: one["back"] or one["at"]), sorted(thoughts, key=lambda one: one[0])


def noticed(faces):
    """Those that begin a thought, as `Faces::notices` has it, and how many looks at it no turn stood right in front of."""
    glad, out, beside = False, [], 0
    for one in faces:
        if one["said"] is None:
            continue
        smile, look = bool(one["said"] & {"smiles", "laughs"}), "looks" in one["said"]
        beside += look and not one["turned"]
        if smile and not glad or look and one["turned"]:
            out.append({**one, "kind": "a smile or a laugh" if smile and not glad else "a look at it"})
        glad = smile
    return out, beside


def count(faces, thoughts, hours):
    whole = [one for one in faces if one["said"] is not None]
    turns = [one for one in whole if one["turned"]]
    found, beside = noticed(faces)
    print("| | in all | an hour |\n|---|---:|---:|")
    for name, many in (("asked how somebody seems", faces), ("of these as somebody had turned to it", [one for one in faces if one["turned"]]), ("answered", whole),
                       ("a smile or a laugh in it", [one for one in whole if one["said"] & {"smiles", "laughs"}]), ("behind a turn: a smile, a laugh or a look at it", [one for one in turns if one["said"]]),
                       ("new, so that it begins a thought", found), ("whole thoughts", thoughts), ("of these begun by `turned`", [one for one in thoughts if one[1] == "turned"])):
        print(f"| {name} | {len(many)} | {len(many) / hours:.0f} |")
    print(f"\n- A look at it in {beside} answers with no turn right in front: of these the record can't say whether one counted.")
    took = sorted(one["back"] - one["at"] for one in whole)
    if took:
        print(f"- An answer took {took[len(took) // 2] / 1000:.1f} s in the middle, nine in ten at most {took[len(took) * 9 // 10] / 1000:.1f} s.")
    print("\n| new: | from the answer to the thought, s | begun by | told of it |\n|---|---:|---|---|")
    soon = 0
    for one in found:
        after = next((thought for thought in thoughts if thought[0] >= one["back"]), None)
        late = after and after[0] - one["back"]
        soon += after is not None and late <= SOON_MS
        print(f"| {one['kind']} | " + (f"{late / 1000:.1f} | {after[1]} | {'yes' if after[2] & one['said'] else 'no'} |" if after else "none came | | |"))
    if len(found) < FEW:
        print(f"\nNO VERDICT: {len(found)} of them, {FEW} are wanted; {soon} had a thought within 5 s")
        return None
    held = 10 * soon >= 9 * len(found)
    print(f"\n- a thought within 5 s of the answer: {soon} of {len(found)}, at least 9 of 10 wanted: {'HELD' if held else 'missed'}")
    return held


def test():
    assert said('them: "smiles at you (at the left, in red)", tired') == {"smiles"} and said("Laughs, looks at you") == {"laughs", "looks"}
    assert said("them: looks at the screen") == set() and said("no") == set() and said("") is None and said("x\n```") == set()
    begin = int(datetime.datetime(2026, 12, 31, 9, 45, tzinfo=ZONE).timestamp() * 1000)
    row_ = [{"what": "part", "is": "p1", "text": 'by that one picture it seems to you, and you may be wrong: "smiles at you"'}]

    def ask(name, at_s, cause, new, text="", back_s=None, words=None):
        row_.append({"what": "asked", "id": name, "at_ms": begin + at_s * 1000, "facts": {"cause": cause, "new": new, "round": 1}, "words": {"messages": words or [{"role": "system", "content": "x"}]}})
        if back_s is not None:
            row_.append({"what": "answered", "id": name, "at_ms": begin + back_s * 1000, "facts": {"ended": "whole", "round": 1}, "words": {"text": text}})

    for n in range(12):
        at = 100 * n
        ask(f"r-{n}1-face", at, "face", "turned", "them: smiles at you", at + 2)
        # Goes on: no news a second time, and a look with no turn in front is none either.
        ask(f"r-{n}2-face", at + 12, "face", "another", "smiles at you, looks at you", at + 14)
        ask(f"r-{n}3-face", at + 30, "face", "another", "no", at + 32)
        ask(f"r-{n}4", at + (3 if n else 20), "change", "looked", words=[{"role": "system", "content": "x"}, {"role": "user", "content": [{"part": "p1"}]}])
        ask(f"r-{n}6-once", at + 2, "once", "another")
        ask(f"r-{n}5-look", at + 2, "look", "another")
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, row_)))
        faces, thoughts = read(folder, 0, float("inf"))
    assert (len(faces), len(thoughts)) == (36, 12), (len(faces), len(thoughts))
    found, beside = noticed(faces)
    assert len(found) == 12 and beside == 12 and all(thought[2] == {"smiles"} for thought in thoughts)
    assert count(faces, thoughts, 1) is True
    assert count(faces, thoughts[2:], 1) is False
    assert count(faces[:6], thoughts, 1) is None
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.strptime(f"{given.day} {clock}", "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1000)
    since, until = ms(given.begin), ms(given.to)
    faces, thoughts = read(given.record, since, until)
    if not faces:
        sys.exit(f"NOTHING READ: no question of a face in that time, {len(thoughts)} thoughts")
    count(faces, thoughts, (until - since) / 3_600_000)


if __name__ == "__main__":
    main()
