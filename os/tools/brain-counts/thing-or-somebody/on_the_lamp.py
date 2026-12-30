#!/usr/bin/env python3
"""What the look's fields say on the lamp itself (`fields_short.md`, in the door since `d4aa3764e5`): the four numbers that the pictures of `in_fields.py` can't show.

    python3 -B on_the_lamp.py --day YYYY-MM-DD --from HH:MM --to HH:MM FOLDER     FOLDER: the thinking's day.*.jsonl
    python3 -B on_the_lamp.py --test

- **looks:** `answered` with an id that ends in `-look` and whole, beside another picture. *The same:* `changed: no`.
- **Found something,** as the program goes by it: `thing:` begins with new, gone, moved or changed, or `who:` with came or left, or there is no `thing:` line at all, as there may be one then (Reviewer 5). An hour of these is what "looked" costs.
- **In other words** (Reviewer 5, 8222815741): a `thing:` that begins with none of the four and isn't a no in any wording I know. Its words are dropped by the program, so it begins no thought and is told nowhere but in the day.
- **Gone and back:** a thing said to be gone, and one said to be new with at least one word of its name in the looks of the next 5 min: it was behind something. *By words, so a guide and no proof.*

**Bars, before any run,** over 30 looks that changed: in other words at most 1 in 20, else the program should tell them without beginning a thought. The others have none: they are numbers to go beside today's 30 and 44 an hour.
It prints counts, never a word: on the lamp these are people's own rooms. `--words` prints the first words of the other wordings, for whoever may read that record, on that Mac and nowhere else."""
import argparse, collections, datetime, glob, gzip, json, os, re, sys, tempfile  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(1, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "with-me"))
import in_fields  # noqa: E402
import with_me  # noqa: E402

ZONE = datetime.timezone(datetime.timedelta(hours=7))
NOTHING = ("no", "none", "nothing", "nobody", "not", "n", "na", "same", "")
SOON_MS = 300_000
PLAIN = {"the", "and", "with", "that", "one", "new", "gone", "moved", "changed", "their", "desk", "left", "right", "side", "from", "was", "now", "front", "small", "bottom", "top"}


def looks(folder, since, until):
    """[(ms, the answer)]"""
    for path in sorted(glob.glob(os.path.join(folder, "day.*.jsonl*"))):
        # By its first bytes: the lamp packs its day and calls it `.jsonl` all the same.
        for line in with_me.lines(path):
            try:
                row = json.loads(line)
            except ValueError:
                continue
            if row.get("what") == "answered" and str(row.get("id")).endswith("-look") and (row.get("facts") or {}).get("ended") == "whole" and since <= row.get("at_ms", 0) < until:
                yield row["at_ms"], (row.get("words") or {}).get("text") or ""


def names(text):
    return {word.lower() for word in re.findall(r"[^\W\d_]{3,}", text)} - PLAIN


def count(its):
    out, gone, other = collections.Counter(), [], []
    for at, answer in sorted(its):
        said = in_fields.read(answer)
        if "changed" not in said:
            out["alone, or not to be read"] += 1
            continue
        out["looks"] += 1
        if in_fields.first(said["changed"]) != "yes":
            out["the same"] += 1
            continue
        thing, who = said.get("thing", ""), in_fields.first(said.get("who"))
        how = in_fields.first(thing)
        out["changed"] += 1
        out["thing " + how] += how in in_fields.HOW
        out["who " + who] += who in ("came", "left")
        out["no line"] += "thing" not in said
        out["found"] += "thing" not in said or how in in_fields.HOW or who in ("came", "left")
        if how not in (*in_fields.HOW, *NOTHING):
            out["other words"] += 1
            other.append(" ".join(thing.split()[:4]))
        if how == "gone":
            gone.append((at, names(thing)))
        elif how == "new":
            back = next((one for one in gone if at - one[0] <= SOON_MS and one[1] & names(thing)), None)
            if back:
                gone.remove(back)
                out["gone and back"] += 1
    return out, other


def show(its, hours, words=False):
    out, other = count(its)
    an_hour = lambda name: f"{out[name]} · {out[name] / hours:.0f}"
    print(f"{hours:.1f} h, each beside what an hour would have\n\n| | looks · an hour |\n|---|---:|\n" + "\n".join(f"| {name} | {an_hour(what)} |" for name, what in (
        ("beside an older picture", "looks"), ("the same", "the same"), ("changed", "changed"), ("**found something**", "found"), *((f"a thing {how}", f"thing {how}") for how in in_fields.HOW), ("somebody came", "who came"), ("somebody left", "who left"),
        ("no `thing:` line", "no line"), ("`thing:` in other words", "other words"), ("gone, and new again within 5 min", "gone and back"), ("a place seen for the first time, or not to be read", "alone, or not to be read"))))
    said = "too few to say" if out["changed"] < 30 else "held" if out["other words"] * 20 <= out["changed"] else "MISSED"
    print(f"\n**In other words: {out['other words']} of {out['changed']} that changed, 1 in 20 at most: {said}**")
    if words:
        print("\n".join(other))
    return said


def test():
    look = lambda thing, who="no", changed="yes": f"changed: {changed}\nthing: {thing}\nwho: {who}\ndoing: they type\nseen: A desk."
    its = [(0, "seen: A desk."), (1_000, "changed: no"), (2_000, look("gone, a red cup at the left")), (60_000, look("new, a red cup")), (70_000, look("a cup, new")), (80_000, look("nothing", "came, somebody")), (90_000, look("no")), (95_000, "changed: yes\nwho: no\ndoing: they type\nseen: A desk."), (900_000, look("new, a cup"))]
    with tempfile.TemporaryDirectory() as folder:
        rows = [{"what": "answered", "id": f"r-{at}-look", "at_ms": at + 1, "facts": {"ended": "whole"}, "words": {"text": text}} for at, text in its]
        rows += [{"what": "answered", "id": "r-5", "at_ms": 5, "facts": {"ended": "whole"}, "words": {"text": look("new, a hat")}}, {"what": "answered", "id": "r-6-look", "at_ms": 6, "facts": {"ended": "failed"}, "words": {"text": None}}]
        with open(os.path.join(folder, "day.1.jsonl"), "w", encoding="utf-8") as file:
            file.write("\n".join(map(json.dumps, rows)))
        found = list(looks(folder, 0, 10**9))
        # As the lamp has it: packed under the plain name, and the newest without its end, as it's still being written.
        with open(os.path.join(folder, "day.1.jsonl"), "rb") as file:
            packed = gzip.compress(file.read())
        for end in (len(packed), -8):
            with open(os.path.join(folder, "day.1.jsonl"), "wb") as file:
                file.write(packed[:end])
            assert list(looks(folder, 0, 10**9)) == found, "packed under the plain name"
    out, other = count(found)
    wanted = {"looks": 8, "the same": 1, "changed": 7, "found": 5, "no line": 1, "thing gone": 1, "thing new": 2, "who came": 1, "other words": 1, "gone and back": 1, "alone, or not to be read": 1}
    assert {name: n for name, n in out.items() if n} == wanted and other == ["a cup, new"], (out, other)
    assert show(found, 1) == "too few to say" and show([(n, look("a cup" if n < 2 else "new, a cup")) for n in range(40)], 1) == "held" and show([(n, look("a cup" if n < 3 else "no")) for n in range(40)], 1) == "MISSED"
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("folder", nargs="?")
    given.add_argument("--day")
    given.add_argument("--from", dest="begin")
    given.add_argument("--to")
    given.add_argument("--words", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    since, until = (int(datetime.datetime.fromisoformat(f"{given.day}T{time}").replace(tzinfo=ZONE).timestamp() * 1000) for time in (given.begin, given.to))
    until += 86_400_000 * (until < since)     # past midnight
    found = list(looks(given.folder, since, until))
    if not found:
        sys.exit("not one look in this record: written by a build without their rows, or it didn't look")
    show(found, (until - since) / 3_600_000, given.words)


if __name__ == "__main__":
    main()
