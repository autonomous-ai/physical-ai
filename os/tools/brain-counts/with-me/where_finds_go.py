#!/usr/bin/env python3
"""Every find of a look, from `look/found` on the bus to the thoughts of the day's record: told, or where it stayed.

    python3 -B where_finds_go.py --test
    python3 -B where_finds_go.py FOLDER [--from HH:MM:SS --to HH:MM:SS]      FOLDER: bus.jsonl(.gz) and day.*.jsonl(.gz) in it or beneath it

On 1 January three finds of the meeting film were in no thought on train 7, and none on train 6 (tests-9674, #13392 8278196615). By the code a find is taken by the thinking at once, and
leaves it again only by the world taking it back, by a forget, as the oldest of too many that wait (`KEPT_UNTOLD`), or as the oldest of all once the list is over 24,000
letters (`keep_to_room`). So each one that isn't told gets the first of these that is so:

- `cut`: a thought has its first 300 letters, as every quoted line is cut there (`SAID_CHARS`). What somebody does stands last in it
- `broke off`: only thoughts have it that didn't end whole. It waits for the next one, so behind that it is told after all
- `behind the last`: no thought began after it in the time that is read: it waits, and the record ends. Nothing is lost
- `no text`: a thought that began after it has a part that isn't in the record: nobody can say
- `taken back`: the world's list had it as the next thought began or before, and names its number as taken back
- `GONE`: none of these. **That is a loss.** With how many thoughts and finds came behind it, and whether the world's list had it

No model; it prints kinds, seconds and lengths, never a word."""
import argparse
import datetime
import glob
import gzip
import json
import os
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import with_me  # noqa: E402

MOST = 300
WAYS = ("told", "cut", "broke off", "behind the last", "no text", "taken back", "GONE")


def one_line(words):
    return words.strip().replace('"', "'").replace("\n", " ").replace("\r", " ")


def finds(path):
    with (gzip.open if path.endswith(".gz") else open)(path, "rt", encoding="utf-8", errors="replace") as file:
        for line in file:
            if '"look/found"' in line[:200]:
                try:
                    row = json.loads(line)
                except ValueError:
                    continue
                body = row["b"]
                yield row["at"], body["at_us"], body["find"]


def thoughts(rows):
    """Each thought of the stream: (began ms, its words or None, whether it ended whole, the world's list as it began)."""
    parts, lists, asked, whole, order = {}, {}, {}, {}, []
    for row in rows:
        what, name = row.get("what"), row.get("id")
        if what == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") != "stream":
            continue
        elif what == "facts":
            lists[name] = with_me.of(row, "words", "world", "happened") or {}
        elif what == "asked" and row["facts"].get("cause") in ("clock", "change") and row["facts"].get("round") == 1:
            each = [with_me.told(one.get("content"), parts) for one in with_me.of(row, "words", "messages") or []]
            asked[name] = (row["at_ms"], None if None in each or not each else "\n".join(each))
            order.append(name)
        elif what == "answered" and name in asked:
            whole[name] = (row.get("facts") or {}).get("ended") == "whole"
    return [(*asked[name], whole.get(name, False), lists.get(name) or {}) for name in order]


def follow(found, thought, until=None):
    """For each find: (way, kind, letters, s to the next thought or None, s to the end of what is read, thoughts behind it, finds behind it, whether the world's list had it)."""
    out = []
    end = until or max([one[0] for one in thought] + [one[0] for one in found], default=0)
    for n, (at, at_us, find) in enumerate(found):
        words = one_line(find["what"])
        behind = [one for one in thought if one[0] >= at]
        texts = [one for one in behind if one[1] is not None]
        in_list = [(one["n"], lists) for *_, lists in behind for one in lists.get("entries") or [] if one.get("at_us") == at_us and one.get("found") is not None]
        if any(words[:MOST] in text for _, text, whole, _ in texts if whole):
            way = "told" if len(words) <= MOST else "cut"
        elif any(words[:MOST] in text for _, text, _, _ in texts):
            way = "broke off"
        elif not behind:
            way = "behind the last"
        elif len(texts) < len(behind):
            way = "no text"
        elif any(number in (lists.get("taken_back") or []) for number, _ in in_list for *_, lists in behind):
            way = "taken back"
        else:
            way = "GONE"
        kind = "+".join(name for name, so in (("thing", find.get("thing")), ("who", find.get("who"))) if so) or "only what somebody does"
        out.append((way, kind, len(words), (behind[0][0] - at) / 1000 if behind else None, (end - at) / 1000, len(behind), len(found) - n - 1, bool(in_list)))
    return out


def test():
    def find(at, what, **more):
        return at, at * 1000, {"what": what, "thing": False, "who": False, **more}

    def listed(*numbers, back=()):
        return {"entries": [{"n": n, "at_us": at * 1000, "found": {}} for n, at in numbers], "taken_back": list(back)}

    found = [
        find(1_000, 'new, a "red" cup', thing=True),
        find(2_000, "x" * 290 + "; they write a letter", thing=True),
        find(3_000, "they drum on the desk"),
        find(4_000, "they stretch"),
        find(5_000, "they look for something"),
        find(9_000, "they pack up"),
    ]
    thought = [
        (1_500, "you looked: \"new, a 'red' cup\"", True, {}),
        (2_500, "x" * 290 + "; they wri", True, {}),
        (3_500, "they drum on the desk", False, {}),
        (4_500, "nothing", True, listed((7, 4_000))),
        (6_000, "nothing", True, listed(back=[7])),
    ]
    assert [(one[0], one[1]) for one in follow(found, thought)] == [
        ("told", "thing"),
        ("cut", "thing"),
        ("broke off", "only what somebody does"),
        ("taken back", "only what somebody does"),
        ("GONE", "only what somebody does"),
        ("behind the last", "only what somebody does"),
    ], follow(found, thought)
    lost = follow(found, thought)[4]
    assert lost[3:] == (1.0, 4.0, 1, 1, False), lost
    assert follow(found[:1], [(2_000, None, True, {})])[0][0] == "no text"
    rows = [
        {"what": "part", "is": "p", "text": "you looked: they stretch"},
        {"what": "facts", "by": "stream", "id": "a", "words": {"world": {"happened": {"n": 1, "entries": []}}}},
        {"what": "asked", "by": "stream", "id": "a", "at_ms": 5_000, "facts": {"round": 1, "cause": "clock"}, "words": {"messages": [{"role": "user", "content": [{"part": "p"}]}]}},
        {"what": "answered", "by": "stream", "id": "a", "facts": {"ended": "whole"}},
    ]
    assert follow(found[3:4], thoughts(rows))[0][0] == "told"
    print("test: green")


def under(folder, name):
    return sorted(glob.glob(os.path.join(folder, "**", name), recursive=True))


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("folder", nargs="?")
    ask.add_argument("--from", dest="since")
    ask.add_argument("--to", dest="until")
    ask.add_argument("--test", action="store_true")
    given = ask.parse_args()
    if given.test:
        return test()
    found = sorted({(at, at_us): find for path in under(given.folder, "bus.jsonl*") for at, at_us, find in finds(path)}.items())
    found = [(at, at_us, find) for (at, at_us), find in found]
    days = sorted({os.path.dirname(path) for path in under(given.folder, "day.*.jsonl*")})
    thought = sorted((one for day in days for one in thoughts(with_me.rows(day))), key=lambda one: one[0])
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, with_me.ZONE).strftime("%H:%M:%S")
    inside = lambda at: (not given.since or clock(at) >= given.since) and (not given.until or clock(at) < given.until)
    found, thought = [one for one in found if inside(one[0])], [one for one in thought if inside(one[0])]
    each = follow(found, thought)
    print(f"{len(found)} finds, {len(thought)} thoughts: " + ", ".join(f"{way} {count}" for way in WAYS if (count := sum(one[0] == way for one in each))))
    print("\n| way | what it is | letters | s to the next thought | s to the end | thoughts behind it | finds behind it | in the world's list |\n|---|---|---:|---:|---:|---:|---:|---|")
    for way, kind, letters, after, left, many, more, listed in each:
        if way != "told":
            print(f"| {way} | {kind} | {letters} | {'-' if after is None else f'{after:.1f}'} | {left:.0f} | {many} | {more} | {'yes' if listed else 'no'} |")


if __name__ == "__main__":
    main()
