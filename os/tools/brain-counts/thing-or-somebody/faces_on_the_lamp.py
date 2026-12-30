#!/usr/bin/env python3
"""How many thoughts an hour a face begins on the lamp: a smile or a laugh, and "looks at you", each by itself (`face.rs`; its journal line has them in one number).

    python3 -B faces_on_the_lamp.py --day YYYY-MM-DD --from HH:MM --to HH:MM FOLDER     FOLDER: the thinking's day.*.jsonl
    python3 -B faces_on_the_lamp.py --test

Read from the rows whose id ends in `-face`, as the program goes by them: `asked` with `new: turned` where somebody had turned to it, `answered` with the words, read by `them.py`.
- **A smile or a laugh:** in an answer, and not in the one before. One that can't be read takes nothing back.
- **"Looks at you", at most:** in an answer behind a turn that no answer had taken for a look yet. The program also lets a turn go once they have turned away, and the record doesn't say when: so it is at most this.
- **Too many by a little:** the program begins anew after nobody was here, and the record doesn't say that either. Then the same smile is one more than counted here.

**Bars, before any run:** "looks at you" at most 60 an hour, else it goes out (Brain Loop, 8226928874 on #13270). A smile has none that a record can give: some 15 an hour about a face that shows nothing is what the PM will have (8226228006),
and whether a face showed something only somebody who was there can say. It prints counts and no word; an hour with fewer than 30 answers gives no verdict."""
import argparse, collections, datetime, glob, gzip, json, os, sys, tempfile  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import them  # noqa: E402

ZONE = datetime.timezone(datetime.timedelta(hours=7))
MOST_LOOKS = 60


def lines_of(path):
    """Open, unpacked where it is packed: by its first bytes, as the lamp's own files are packed and are called `.jsonl` all the same (Pipeline, 8227429040 on #13270)."""
    with open(path, "rb") as file:
        packed = file.read(2) == b"\x1f\x8b"
    return (gzip.open if packed else open)(path, "rt", encoding="utf-8", errors="replace")


def rows(folder, since, until):
    """The rows of the faces, oldest first."""
    out = []
    for path in sorted(glob.glob(os.path.join(folder, "day.*.jsonl*"))):
        with lines_of(path) as lines:
            for line in lines:
                if "-face" not in line:
                    continue
                try:
                    row = json.loads(line)
                except ValueError:
                    continue
                if str(row.get("id")).endswith("-face") and since <= row.get("at_ms", 0) < until:
                    out.append(row)
    return sorted(out, key=lambda row: row["at_ms"])


def count(its):
    out, glad, turned = collections.Counter(), False, False
    for row in its:
        facts = row.get("facts") or {}
        if row.get("what") == "asked":
            out["asked"] += 1
            if facts.get("new") == "turned":
                turned = True
                out["turned"] += 1
        elif row.get("what") == "answered":
            text = (row.get("words") or {}).get("text") or ""
            if facts.get("ended") != "whole" or not text.strip():
                out["failed"] += 1
                continue
            has = them.kinds(text) or set()
            out["answers"] += 1
            out["tired or sad, told nobody"] += bool(has & {"tired", "sad"})
            out["glad"] += bool(has & {"smiles", "laughs"})
            out["glad, new"] += bool(has & {"smiles", "laughs"}) and not glad
            glad = bool(has & {"smiles", "laughs"})
            out["looks"] += "looks" in has
            if "looks" in has and turned:
                out["looks, behind a turn"] += 1
                turned = False
    return out


def show(its, hours):
    out = count(its)
    print(f"{hours:.1f} h\n\n| | all | an hour |\n|---|---:|---:|")
    for name, what in (("asked of a face", "asked"), ("of these at once, as somebody turned", "turned"), ("no answer", "failed"), ("smiles or laughs", "glad"), ("**new, so it begins a thought**", "glad, new"), ("\"looks at you\"", "looks"),
                       ("**behind a turn, so it begins one, at most**", "looks, behind a turn"), ("tired or sad: nothing is made of it", "tired or sad, told nobody")):
        print(f"| {name} | {out[what]} | {out[what] / hours:.0f} |")
    said = "too few to say" if out["answers"] < 30 else "held" if out["looks, behind a turn"] <= MOST_LOOKS * hours else "MISSED"
    print(f"\n**\"Looks at you\" begins at most {out['looks, behind a turn'] / hours:.0f} thoughts an hour, {MOST_LOOKS} allowed: {said}**")
    return said


def test():
    def record(answers):
        out = []
        for n, (new, text) in enumerate(answers):
            out.append({"what": "asked", "id": f"r-{n}-face", "at_ms": n * 10_000, "facts": {"cause": "face", "new": new}, "words": {}})
            out.append({"what": "answered", "id": f"r-{n}-face", "at_ms": n * 10_000 + 1_700, "facts": {"ended": "whole" if text is not None else "failed"}, "words": {"text": text}})
        return out
    its = record([("another", "smiles at you (at the left)"), ("another", 'them: "laughs"'), ("another", None), ("another", "laughs"), ("another", "no"), ("turned", "looks at the screen"), ("another", "looks at you"), ("another", "looks at you"),
                  ("turned", "smiles at you, looks at you"), ("another", "tired (at the desk)")])
    with tempfile.TemporaryDirectory() as folder:
        others = [{"what": "answered", "id": "r-1-look", "at_ms": 5, "facts": {"ended": "whole"}, "words": {"text": "them: laughs"}}, {**its[0], "at_ms": 10**10}]
        with open(os.path.join(folder, "day.1.jsonl"), "w", encoding="utf-8") as file:
            file.write("\n".join(map(json.dumps, [*reversed(its), *others])) + "\n{broken -face\n")
        found = rows(folder, 0, 10**9)
        with open(os.path.join(folder, "day.1.jsonl"), "rb") as file:
            plain = file.read()
        with open(os.path.join(folder, "day.1.jsonl"), "wb") as file:
            file.write(gzip.compress(plain))
        assert rows(folder, 0, 10**9) == found
    assert len(found) == 20
    out = {name: n for name, n in count(found).items() if n}
    assert out == {"asked": 10, "turned": 2, "failed": 1, "answers": 9, "glad": 4, "glad, new": 2, "looks": 3, "looks, behind a turn": 2, "tired or sad, told nobody": 1}, out
    turns = lambda n: record([("turned", "looks at you")] * n + [("another", "no")] * 40)
    assert show(found, 1) == "too few to say" and show(turns(60), 1) == "held" and show(turns(61), 1) == "MISSED"
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("folder", nargs="?")
    given.add_argument("--day")
    given.add_argument("--from", dest="begin")
    given.add_argument("--to")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    since, until = (int(datetime.datetime.fromisoformat(f"{given.day}T{time}").replace(tzinfo=ZONE).timestamp() * 1000) for time in (given.begin, given.to))
    until += 86_400_000 * (until < since)     # past midnight
    found = rows(given.folder, since, until)
    if not found:
        sys.exit("not one question about a face in this record: a build without `face.rs`, or nobody was near")
    show(found, (until - since) / 3_600_000)


if __name__ == "__main__":
    main()
