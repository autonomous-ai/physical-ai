#!/usr/bin/env python3
"""How many of the small looks see what a thought has just been shown? A thought is asked with the newest picture, and the look at the same room is asked beside it as if nobody had looked. Were a thought to write the look's
lines too, those looks needn't be asked. From the thinking's day record alone (`day.*.jsonl`): no model, no picture. It prints counts: no word, place or time of day.

    python3 -B -I look_behind_a_thought.py [--from "YYYY-MM-DD HH:MM"] [--to "YYYY-MM-DD HH:MM"] FOLDER
    python3 -B -I look_behind_a_thought.py --test

For each look's first question: the last thought whose newest picture was taken before the look's own, or is the same one. **Spared** could be a look whose picture is under ten seconds newer than that thought's, the look's own ten
seconds (`EVERY`), and that wasn't asked at once for a face that turned. Beside it whether it said "changed: yes": such a look had something to tell that the thought may have written, or that came since.
A look *before* a thought is no such one: it's often what began it. It's told apart, how many thoughts were asked within ten seconds behind a look's picture.
**Bar, before any run:** under 50 looks an hour to be spared, and the idea is dropped (#13331, 8246784241).
What it can't tell: whether the head stood the same way for both, so the number is the most it can be; and whether a thought that writes the look's lines too writes them as well, which only a count with the model says."""
import argparse, bisect, collections, datetime, json, pathlib, re, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from ring_moves import ZONE  # noqa: E402
from three_models import opened  # noqa: E402

CHANGED, WITHIN_US, LEAST = re.compile(r"\bchanged\W+(yes|no)\b", re.I), 10_000_000, 50


def rows(folder):
    """(looks: {id: [ms, newest picture, turned, answer or None]}, thoughts: [(ms, newest picture)], lines not read)"""
    looks, thoughts, bad = {}, {}, 0
    for path in sorted(pathlib.Path(folder).glob("day.*.jsonl*")):
        with opened(path) as lines:
            try:
                for line in lines:
                    if '"asked"' not in line and '"answered"' not in line:
                        continue
                    try:
                        row = json.loads(line)
                    except ValueError:
                        bad += 1
                        continue
                    name, facts = str(row.get("id") or ""), row.get("facts") or {}
                    key, pictures = (row.get("by"), name), facts.get("pictures") or []
                    if row.get("what") == "asked" and pictures and facts.get("round", 1) == 1:
                        if name.endswith("-look"):
                            looks.setdefault(key, [row["at_ms"], max(pictures), facts.get("new") == "turned", None])
                        elif not name.endswith(("-face", "-where")):
                            thoughts.setdefault(key, (row["at_ms"], max(pictures)))
                    elif row.get("what") == "answered" and key in looks and looks[key][3] is None:
                        found = CHANGED.search((row.get("words") or {}).get("text") or "")
                        looks[key][3] = found and found[1].lower()
            except (EOFError, OSError):
                bad += 1
    by = {key[0] for key in looks}  # An answer of the talk's has pictures too, and is another program's.
    return looks, sorted((one for key, one in thoughts.items() if key[0] in by), key=lambda one: one[1]), bad


def count(looks, thoughts, begin=0, end=float("inf")):
    n, shown = collections.Counter(), [picture for _, picture in thoughts]
    seen = set()
    for ms, picture, turned, said in sorted(looks.values()):
        if not begin <= ms < end or picture in seen:
            continue
        seen.add(picture)
        n["looks"] += 1
        n["looks", said] += 1
        at = bisect.bisect_right(shown, picture) - 1
        gap = picture - shown[at] if at >= 0 else None
        # The thought has to have been asked by then, or nobody could have waited for it.
        if gap is None or gap >= WITHIN_US or turned:
            continue
        n["spared"] += 1
        n["spared", said] += 1
        n["same picture"] += gap == 0
        n["under 3 s"] += 0 < gap < 3_000_000
    its = sorted(seen)
    for ms, picture in thoughts:
        if begin <= ms < end:
            n["thoughts"] += 1
            at = bisect.bisect_left(its, picture) - 1
            n["behind a look"] += at >= 0 and picture - its[at] < WITHIN_US
    return n


def report(n, bad, hours):
    print(f"{n['looks']} looks (changed {n['looks', 'yes']}, not {n['looks', 'no']}, else {n['looks', None]}) · {n['thoughts']} thoughts with a picture, {n['behind a look']} of them within ten seconds behind a look · {bad} lines not read")
    print("| looks within ten seconds behind a thought's picture | the very same picture | under 3 s newer | said changed | said not |\n|---:|---:|---:|---:|---:|")
    print(f"| {n['spared']} | {n['same picture']} | {n['under 3 s']} | {n['spared', 'yes']} | {n['spared', 'no']} |")
    word = "no verdict: under half an hour, or no looks" if hours is None or hours < .5 or not n["looks"] else "worth a count with the model" if n["spared"] / hours >= LEAST else "dropped: too few"
    print(f"{n['spared'] / hours if hours else 0:.0f} an hour could be spared at the most · **{word}**")
    return word


def test():
    import tempfile
    s = 1_000_000
    with tempfile.TemporaryDirectory() as folder:
        out = []

        def ask(name, at, pictures, new="another", n=1):
            out.append({"by": "stream", "id": name, "what": "asked", "at_ms": at * 1_000, "facts": {"round": n, "new": new, "pictures": [one * s for one in pictures]} if n == 1 else {"round": n}})

        def answer(name, at, text):
            out.append({"by": "stream", "id": name, "what": "answered", "at_ms": at * 1_000, "facts": {}, "words": {"text": text}})
        ask("r-1", 100, [90, 100])
        ask("r-1-look", 101, [50, 100])
        answer("r-1-look", 102, "changed: no")
        ask("r-1-look", 103, [], n=2)
        ask("r-2-look", 108, [100, 108])
        answer("r-2-look", 109, "Changed: yes\nseen: a cup")
        ask("r-3-look", 109, [100, 109], "turned")
        ask("r-4-look", 110, [100, 110])
        ask("r-5", 115, [115])
        ask("r-6-look", 114, [110, 114])
        ask("r-7", 116, [])
        out.append({"by": "mind", "id": "a-1", "what": "asked", "at_ms": 107_000, "facts": {"pictures": [107 * s]}})
        (pathlib.Path(folder) / "day.1.jsonl").write_text("\n".join(map(json.dumps, out)) + '\n{"what": "asked", "at')
        looks, thoughts, bad = rows(folder)
        n = count(looks, thoughts)
        # At 100 and 108 behind the thought's picture of 100; 109 turned; 110 and 114 are ten seconds and more behind it.
        assert (n["looks"], n["spared"], n["same picture"], n["under 3 s"], n["spared", "yes"], n["spared", "no"]) == (5, 2, 1, 0, 1, 1), n
        assert (n["thoughts"], n["behind a look"], bad) == (2, 1, 1), (n, bad)
        assert report(n, bad, 1) == "dropped: too few" and report(n, bad, .2).startswith("no verdict")
        assert report(count({k: [k, k * 60 * s, False, "no"] for k in range(60)}, [(k, k * 60 * s) for k in range(60)]), 0, 1) == "worth a count with the model"
    print("test: all as it should be")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--from", dest="begin")
    ask.add_argument("--to", dest="end")
    ask.add_argument("--test", action="store_true")
    ask.add_argument("folder", nargs="?")
    ask = ask.parse_args()
    if ask.test:
        return test()
    if not ask.folder:
        raise SystemExit("which record?")
    at = lambda text, other: datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1_000 if text else other  # noqa: E731
    looks, thoughts, bad = rows(ask.folder)
    begin, end = at(ask.begin, 0), at(ask.end, float("inf"))
    its = [one[0] for one in looks.values() if begin <= one[0] < end]
    report(count(looks, thoughts, begin, end), bad, (max(its) - min(its)) / 3_600_000 if its else None)


if __name__ == "__main__":
    main()
