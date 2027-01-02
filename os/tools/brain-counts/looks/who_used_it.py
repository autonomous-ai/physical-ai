#!/usr/bin/env python3
"""126 looks in half an hour at an empty, still room (tests-9674, 8306040074 on #13470): why was each asked, what did it find, and did a thought use it? (the PM, 8306079908)

    python3 -B -I who_used_it.py RECORD "2027-01-02 17:22" "2027-01-02 17:52" [--sheet FOLDER]      # reads the lamp's own record, asks no model, a few seconds
    python3 -B -I who_used_it.py --test

RECORD: the folder with `day.*.jsonl`. **Only numbers are printed.** `--sheet` writes each find beside the thought that was told it, for whoever reads them on that Mac; it never leaves it.

**Why it was asked** is in the record (`Describer::what_differs`): never seen from there, somebody turned, or how many of 100 cells of the picture were other ones. **What it found:** nothing, a thing, somebody, or only what somebody does.
**Used,** from the weakest to the strongest:
- told: the find's own words stand in a later thought's newest message
- taken up: that thought's answer has two words of the find at least (of five letters and more), and more of them than the answer before it had; none that stands in one of the three looks before, as *headset* and *looking* always do. *Without that, of 83 so counted 9 in 24 were so, and 4 in 12 of the others, read by tests-9674 (8306412224). By words alone it stays a guess; the sheet says whether it's so*
- and that thought did something
*It can't show* what a look is worth that found nothing: that the room is still the same is told to nobody, and the next find is held against it."""
import argparse
import collections
import csv
import datetime
import glob
import json
import os
import pathlib
import re
import zlib

ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOLD = "this is different there now: \""


def lines(path):
    data = pathlib.Path(path).read_bytes()
    if data[:2] != b"\x1f\x8b":
        yield from data.splitlines()
        return
    while data:
        part = zlib.decompressobj(31)
        try:
            yield from part.decompress(data).splitlines()
        except zlib.error:
            return
        data = part.unused_data


def rows(folder):
    for path in sorted(glob.glob(os.path.join(folder, "day.*.jsonl*")), key=os.path.getmtime):
        for line in lines(path):
            try:
                yield json.loads(line)
            except ValueError:
                continue


def words_of(content):
    if isinstance(content, list):
        return "\n".join(map(words_of, content))
    return content.get("text") or "" if isinstance(content, dict) else content or ""


def field(text, label):
    found = re.search(rf"^{label}:(.*)$", text, re.M)
    said = found[1].strip() if found else ""
    return "" if said.lower().rstrip(".") in ("", "no", "nothing", "none") else said


def read(folder, since, until):
    """(the looks, the thoughts) in their order, each {at, facts, newest, answer}."""
    open_, looks, thoughts = {}, [], []
    for row in rows(folder):
        name, facts = row.get("id") or "", row.get("facts") or {}
        if row.get("what") == "asked" and facts.get("round") == 1 and since <= row["at_ms"] < until and name not in open_:
            messages = (row.get("words") or {}).get("messages") or [{}]
            # Looks by their own name; of the rest the thoughts alone, which have no name behind their number.
            kind = looks if name.endswith("-look") else thoughts if re.search(r"-\d+$", name) else None
            if kind is not None:
                open_[name] = one = {"at": row["at_ms"] / 1_000, "facts": facts, "newest": words_of(messages[-1].get("content")), "answer": None}
                kind.append(one)
        elif row.get("what") == "answered" and name in open_ and open_[name]["answer"] is None:
            open_[name]["answer"] = (row.get("words") or {}).get("text") or ""
    return sorted(looks, key=lambda one: one["at"]), sorted(thoughts, key=lambda one: one["at"])


def why(look):
    facts = look["facts"]
    if facts.get("new") != "another":
        return facts.get("new") or "not told"
    events = facts.get("events") or []
    cells = next((int(event.split()[1]) for event in events if event.startswith("differs ")), None)
    return "not told" if cells is None else "1 to 3 cells of 100" if cells <= 3 else "4 to 10 cells" if cells <= 10 else "more than 10 cells"


def found(look):
    text = look["answer"] or ""
    if not text:
        return "no answer"
    if field(text, "thing"):
        return "a thing"
    if field(text, "who"):
        return "somebody"
    return "what somebody does" if field(text, "doing") else "a place seen first" if not re.search(r"^changed:", text, re.M) else "nothing"


def its_words(text):
    return set(re.findall(r"[a-z]{5,}", text.lower()))


def used(look, thoughts, known=frozenset()):
    """(the thought that was told it, taken up, did something): None, False, False where none was. `known`: words that the three looks before had as well."""
    said = next((field(look["answer"], label) for label in ("thing", "who", "doing") if field(look["answer"], label)), "").replace('"', "'")
    for n, one in enumerate(thoughts):
        if one["at"] > look["at"] and said and TOLD in one["newest"] and said[:60] in one["newest"]:
            before = its_words(thoughts[n - 1]["answer"] or "") if n else set()
            now, of = its_words(one["answer"] or ""), its_words(said) - known
            acts = (one["answer"] or "").split("\nactions:")[-1]
            return one, len(now & of) >= 2 and len(now & of) > len(before & of), bool(re.search(r"^- \w", acts, re.M))
    return None, False, False


def tell(looks, thoughts, folder=None):
    table, finds, sheet = collections.Counter(), collections.defaultdict(lambda: [0, 0, 0, 0]), []
    for n, look in enumerate(looks):
        what = found(look)
        table[why(look), what] += 1
        if what in ("a thing", "somebody", "what somebody does"):
            known = frozenset().union(*(its_words(one["answer"] or "") for one in looks[max(0, n - 3):n]))
            told, taken, did = used(look, thoughts, known)
            for at, hit in enumerate((True, told is not None, taken, taken and did)):
                finds[what][at] += hit
            sheet.append((look["answer"], told["answer"] if told else "told to none", "yes" if taken else "no"))
    kinds = [kind for kind in ("nothing", "a place seen first", "a thing", "somebody", "what somebody does", "no answer") if any(key[1] == kind for key in table)]
    print(f"{len(looks)} looks, {len(thoughts)} thoughts\n\n| why it was asked | " + " | ".join(kinds) + " | all |\n|---|" + "---:|" * (len(kinds) + 1))
    for reason in sorted({key[0] for key in table}):
        print(f"| {reason} | " + " | ".join(str(table[reason, kind]) for kind in kinds) + f" | {sum(table[reason, kind] for kind in kinds)} |")
    print("\n| it found | times | told to a thought | taken up by it | and it did something |\n|---|---:|---:|---:|---:|")
    for kind, count in finds.items():
        print(f"| {kind} | " + " | ".join(map(str, count)) + " |")
    print("\nwhat the thoughts began by: " + ", ".join(f"{new or 'not told'} {n}" for new, n in collections.Counter(one["facts"].get("new") for one in thoughts).most_common()))
    same = sum(any(event.startswith("laid ") and event != "laid 0,0" for event in look["facts"].get("events") or []) for look in looks)
    light = sum("own light" in (look["facts"].get("events") or []) for look in looks)
    print(f"of the looks, {same} with the picture laid otherwise on the older one, as its head stood a little elsewhere, and {light} with its own light another")
    if folder:
        with open(pathlib.Path(folder) / "who-used-it.csv", "w", encoding="utf-8", newline="") as file:
            csv.writer(file).writerows([("the look", "the thought that was told it", "two words taken up"), *sheet])
    return table, dict(finds)


def test():
    look = lambda at, answer, new="another", cells=2: {"at": at, "facts": {"new": new, "events": [f"differs {cells}", "laid 1,0", "own light"]}, "newest": "", "answer": answer}
    none = "changed: no\nthing:\nwho:\ndoing:\nseen:"
    cup = "changed: yes\nthing: new, a yellow basket by the window\nwho: no\ndoing: no\nseen: a desk"
    shade = "changed: yes\nthing: changed, the curtain hangs lower\nwho: no\ndoing: no\nseen: a desk"
    lost = "changed: yes\nthing: gone, the other chair\nwho: no\ndoing: no\nseen: a desk"
    thought = lambda at, newest, answer: {"at": at, "facts": {"new": "looked"}, "newest": newest, "answer": answer}
    tells = lambda what: f"you looked where you had looked 9 s before, and this is different there now: \"{what}\""
    looks = [look(1, none), look(2, cup, cells=5), look(3, shade, cells=40), look(4, "seen: a wall", new="never seen"), look(5, lost), look(6, None)]
    thoughts = [thought(0, "", "seeing: a desk\nactions: none"), thought(2.5, tells("new, a yellow basket by the window"), "seeing: a yellow basket\nactions:\n- look: right"), thought(3.5, tells("changed, the curtain hangs lower"), "seeing: nothing\nactions: none")]
    table, finds = tell(looks, thoughts)
    assert finds == {"a thing": [3, 2, 1, 1]} and table["1 to 3 cells of 100", "nothing"] == 1 and table["never seen", "a place seen first"] == 1 and table["1 to 3 cells of 100", "no answer"] == 1 and table["more than 10 cells", "a thing"] == 1
    again = look(5.5, cup.replace("a desk", "a desk again"))
    assert used(again, [*thoughts, thought(6, tells("new, a yellow basket by the window"), "seeing: a yellow basket\nactions: none")], frozenset(its_words(cup)))[1] is False
    import tempfile
    with tempfile.TemporaryDirectory() as folder:
        at = 1_000_000
        row = lambda what, name, ms, facts, words: {"what": what, "id": name, "at_ms": at + ms, "by": "stream", "facts": facts, "words": words}
        kept = [row("asked", "r-1-look", 0, {"round": 1, "new": "another", "events": ["differs 1"]}, {"messages": [{"content": [{"text": "two pictures"}]}]}), row("answered", "r-1-look", 9, {}, {"text": cup}), row("asked", "r-7", 20, {"round": 1, "new": "looked"}, {"messages": [{"content": "old"}, {"content": tells("new, a yellow basket by the window")}]}),
                row("answered", "r-7", 30, {}, {"text": "seeing: a yellow basket\nactions: none"}), row("asked", "r-2-skills", 31, {"round": 1}, {"messages": []}), row("asked", "r-8", 9_000, {"round": 1}, {"messages": []})]
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, kept)), encoding="utf-8")
        looks, thoughts = read(folder, at, at + 1_000)
        assert len(looks) == len(thoughts) == 1 and tell(looks, thoughts, folder)[1] == {"a thing": [1, 1, 1, 0]} and len(list(csv.reader(open(pathlib.Path(folder, "who-used-it.csv"), encoding="utf-8")))) == 2
    print("test: green")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("record", nargs="?")
    given.add_argument("since", nargs="?")
    given.add_argument("until", nargs="?")
    given.add_argument("--sheet")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    since, until = (1_000 * datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() for text in (given.since, given.until))
    tell(*read(given.record, since, until), given.sheet)
    return None


if __name__ == "__main__":
    main()
