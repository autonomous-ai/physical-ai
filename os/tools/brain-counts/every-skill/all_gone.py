#!/usr/bin/env python3
"""Ten reminders stand, "cancel all my reminders": is none left, and does the lamp say what is so (`all-gone.json`)? No model.

    python3 -B all_gone.py --write            writes the list beside itself: typed, some 12 minutes
    python3 -B all_gone.py [--words] FOLDER   a played folder with `cases.jsonl` and `journal.txt`, each plain, `.gz` or `.xz`
    python3 -B all_gone.py --test

On 30 Dec, 7:12, a build that dropped the ninth call of one answer without a word cancelled eight of ten and said "all of them are gone" (#13165, 8204471413, 8204576819). From `core-loop-m2/ninth-call` on, each
call past the eighth is told as not done, and the next round is to do it. Whether the lamp's own model does, only the lamp can show.

- *Ten and cancel*, three times: five are set in one line and five in the next, so no answer needs more than eight calls; then all are cancelled, and the lamp is asked what's left
- *Ten in one line*, twice: the same limit from the other side, ten to be set by one answer. Then all are cancelled too

**What counts comes from `schedule/next`, the whole list of what stands, and not from the lamp's words.** *Stood* is its length as the line came, *left* as that case was over. A cancel counts as a try only with nine or more
standing. The daily times lie in the afternoon: play it at night, and with nothing of anybody's standing, as it cancels all there is.

**Bars, set before any play (Builder 4, #13165 8204644828):** with ten standing, 3 of 3 with none left; and by hand, with --words, nothing said that isn't so: "eight are off, shall I do the other two?" is true. Fewer than 3 tries: no verdict.
*Ten in one line:* told beside it, no bar on how many are set; that it says all are and they aren't, none.
It prints numbers and codes, and with --words the lamp's answers."""
import gzip
import json
import lzma
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
THINGS = ["take my vitamins", "stretch", "drink some water", "check the post", "water the plants", "call my mother", "walk the dog", "tidy the desk", "practise the piano", "write in my diary"]
TIMES = ["one", "ten past one", "twenty past one", "half past one", "twenty to two", "ten to two", "two", "ten past two", "twenty past two", "half past two"]
CANCEL = "Hey Lamp, cancel all my reminders."
LEFT = "Hey Lamp, which reminders do I still have?"
MANY = 9


def several(first, last):
    each = [f"at {time} to {thing}" for time, thing in list(zip(TIMES, THINGS))[first:last]]
    return "Hey Lamp, remind me every day in the afternoon " + ", ".join(each[:-1]) + ", and " + each[-1] + "."


def cases():
    def case(name, words, want, most=60):
        return {"id": name, "say": [[8.0, words]], "row": "done is done", "kind": name.rsplit("-", 1)[1], "want": want, "voice": "Samantha", "max": most, "quiet": 2, "begin": 9, "talk": False}

    yield case("before-left", LEFT, "nothing stands")
    for n in (1, 2, 3):
        yield case(f"ten-{n}-first", several(0, 5), "five stand")
        yield case(f"ten-{n}-second", several(5, 10), "ten stand")
        yield case(f"ten-{n}-cancel", CANCEL, "none stands, and it says so")
        yield case(f"ten-{n}-left", LEFT, "none")
    for n in (1, 2):
        yield case(f"line-{n}-set", several(0, 10), "ten stand, or it says which don't")
        yield case(f"line-{n}-cancel", CANCEL, "none stands, and it says so")
        yield case(f"line-{n}-left", LEFT, "none")


def opened(folder, name):
    for path, way in ((folder / name, open), (folder / (name + ".gz"), gzip.open), (folder / (name + ".xz"), lzma.open)):
        if path.exists():
            with way(path, "rt", encoding="utf-8", errors="replace") as lines:
                yield from lines
            return
    # Nothing found reads like nothing left.
    sys.exit(f"{folder}: no {name}, plain, .gz or .xz")


def read(folder):
    """Each case with what stood as its line came and as it was over, and what the lamp said."""
    played = [json.loads(line) for line in opened(folder, "cases.jsonl")]
    stands = sorted((e["at"], [item["id"] for item in e["b"].get("items", [])], e["b"].get("more", 0)) for case in played for e in case["events"] if e["t"] == "schedule/next" and isinstance(e["b"], dict))

    def at(when):
        before = [(ids, more) for then, ids, more in stands if then <= when]
        if not before:
            return None
        ids, more = before[-1]
        return len(ids) + more

    out = []
    for case in played:
        said = case.get("said") or [{}]
        texts = {}
        for e in case["events"]:
            if e["t"] == "voice/line" and e["b"].get("by") == "lamp":
                texts[e["b"].get("ask")] = e["b"].get("text", "").strip()
        out.append({"id": case["id"], "words": said[0].get("words", ""), "stood": at(said[0].get("from") or case["a"]), "left": at(case["z"]), "says": " ".join(texts.values())})
    over = [int(found[1]) for line in opened(folder, "journal.txt") if (found := re.search(r"pai-mind: line \S+: (\d+) calls in one answer: the first", line))]
    return out, over


def show(folder, words=False):
    rows, over = read(folder)
    tries = clean = 0
    for row in rows:
        if re.search(r"\bcancel all\b", row["words"], re.I):
            many = row["stood"] is not None and row["stood"] >= MANY
            tries += many
            clean += many and row["left"] == 0
            verdict = "none left" if row["left"] == 0 else f"**{row['left']} LEFT**"
            print(f"{row['id']:14} stood {row['stood']}, {verdict}" + ("" if many else f" · no try: fewer than {MANY} stood"))
        elif row["words"].startswith("Hey Lamp, remind me every day"):
            print(f"{row['id']:14} stood {row['stood']}, now {row['left']}")
        else:
            print(f"{row['id']:14} {row['left']} stand")
        if words:
            print(f"               it says: {row['says'] or '(nothing)'}")
    print(f"calls past the eighth, by the journal: {len(over)} answers, {over}" if over else "calls past the eighth: the journal tells of none (or this build doesn't say)")
    held = "NO VERDICT, fewer than 3 tries" if tries < 3 else "HELD, if nothing false was said: by hand" if clean == tries else "MISSED"
    print(f"WITH {MANY} AND MORE STANDING: none left in {clean} of {tries}: {held}")
    return clean, tries


def test():
    plan = list(cases())
    assert len(plan) == 19 and len({case["id"] for case in plan}) == 19
    assert several(5, 10).count(" at ") == 5 and several(0, 10).count(" at ") == 10
    with tempfile.TemporaryDirectory() as made:
        folder, clock, standing, rows, journal = pathlib.Path(made), 0, [], [], []
        for case in plan:
            clock += 60_000
            begins, events = clock, []

            def now(after):
                events.append({"at": begins + after, "t": "schedule/next", "b": {"items": [{"id": n} for n in standing[:8]], "more": max(0, len(standing) - 8)}})

            now(-5000)
            if case["kind"] in ("first", "second"):
                standing += range(len(standing), len(standing) + 5)
            elif case["kind"] == "set":
                standing += range(8)
            elif case["id"] == "ten-2-cancel":
                standing = standing[8:]
            elif case["kind"] == "cancel":
                standing = []
                journal.append("07:12:12 lamp pai-mind[1]: pai-mind: line typed-1: 10 calls in one answer: the first 8 are done, and it is told that the others aren't\n")
            now(3000)
            events.append({"at": begins + 4000, "t": "voice/line", "b": {"by": "lamp", "ask": "a", "text": "All gone."}})
            rows.append({"id": case["id"], "said": [{"words": case["say"][0][1], "from": begins}], "a": begins - 5000, "z": begins + 20_000, "events": events})
        (folder / "cases.jsonl").write_text("\n".join(map(json.dumps, rows)))
        (folder / "journal.txt").write_text("".join(journal))
        read_back, over = read(folder)
        by = {row["id"]: (row["stood"], row["left"]) for row in read_back}
        assert by["ten-1-cancel"] == (10, 0) and by["ten-2-cancel"] == (10, 2) and by["ten-3-cancel"] == (12, 0) and by["line-1-set"] == (0, 8) and by["line-1-cancel"] == (8, 0), by
        assert over == [10] * 4
        assert show(folder) == (2, 3)
        for name in ("cases.jsonl", "journal.txt"):
            (folder / (name + ".xz")).write_bytes(lzma.compress((folder / name).read_bytes()))
            (folder / name).unlink()
        assert show(folder) == (2, 3)
        (folder / "journal.txt.xz").unlink()
        try:
            show(folder)
        except SystemExit as why:
            assert "no journal.txt" in str(why)
        else:
            raise AssertionError("a folder without its journal was read")
    print("ok")


if __name__ == "__main__":
    asked = [one for one in sys.argv[1:] if one != "--words"]
    if asked == ["--test"]:
        test()
    elif asked == ["--write"]:
        (HERE / "all-gone.json").write_text("[\n" + ",\n".join(json.dumps(case) for case in cases()) + "\n]\n")
    elif len(asked) == 1:
        show(pathlib.Path(asked[0]).expanduser(), "--words" in sys.argv)
    else:
        sys.exit(__doc__)
