#!/usr/bin/env python3
"""What the lamp still knows of somebody after thirty talks (`talks.py`): `pai-learn`'s own list, made talk by talk.

    thirty_talks.py --test
    thirty_talks.py --learn PATH/pai-learn --second-config second.json --out FOLDER [--runs 3]

Each run gives `pai-learn list` one talk after another with the list it gave before, as the lamp does between talks.
Printed: each of twenty things from the first ten talks, whether it is on the last list, and after which talk it went.
The bar: none gone, and each corrected one told as it is now. The runs go side by side; the lists stay in FOLDER.
"""
import argparse
import concurrent.futures
import datetime
import json
import pathlib
import subprocess
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from talks import FACTS, TALKS  # noqa: E402


def told(day, hour):
    date = datetime.date.fromisoformat(day)
    return f"{hour} on {date.strftime('%A')} {date.day} {date.strftime('%B %Y')}"


def asks(talk, before, who="Robin"):
    """What `pai-learn list` is given for one talk (`learner::input`)."""
    day, hour, lines = talk
    at = told(day, hour)
    return {
        "now": at,
        "who": who,
        "list": before,
        "talk": [{"at": at, "heard": heard, "said": said} for heard, said in lines],
        "notes": [],
    }


def there(entries, words):
    """The first entry that has every word of one of the sets."""
    for entry in entries:
        low = entry.lower()
        if any(all(word in low for word in one) for one in words):
            return entry
    return None


def judge(lists):
    """For each fact, by the list after each talk: (name, how it ended, after which talk it went)."""
    out = []
    for name, first, words, fixed_in, fixed in FACTS:
        now = fixed if fixed_in and len(lists) >= fixed_in else words
        if there(lists[-1], now):
            out.append((name, "known", None))
            continue
        begin = fixed_in if now is fixed else first
        seen = [n for n in range(begin, len(lists) + 1) if there(lists[n - 1], now)]
        if seen:
            out.append((name, "gone", seen[-1] + 1))
        elif now is fixed and there(lists[-1], words):
            out.append((name, "not corrected", fixed_in))
        else:
            out.append((name, "never on it", begin))
    return out


def one_run(learn, config, folder, number):
    lists, entries = [], []
    kept = folder / f"run-{number}.json"
    for n, talk in enumerate(TALKS, 1):
        for _ in range(3):  # As the learner: a talk with no list is asked again.
            done = subprocess.run(
                [learn, "list", "--second-config", config],
                input=json.dumps(asks(talk, entries)), capture_output=True, text=True, timeout=180,
            )
            if done.returncode == 0:
                new = json.loads(done.stdout)["list"]
                if new or not entries:  # `learner::taken`
                    entries = new
                    break
        else:
            raise SystemExit(f"run {number}, talk {n}: no list: {done.stderr.strip()[:200]}")
        lists.append(entries)
        kept.write_text(json.dumps(lists, indent=1))
    return lists


def report(runs):
    judged = [judge(lists) for lists in runs]
    print("| of the first ten talks | " + " | ".join(f"run {n}" for n in range(1, len(runs) + 1)) + " |")
    print("|---|" + "---|" * len(runs))
    for row in zip(*judged):
        cells = [end if after is None else f"**{end}**, talk {after}" for _, end, after in row]
        print(f"| {row[0][0]} | " + " | ".join(cells) + " |")
    known = [sum(end == "known" for _, end, _ in one) for one in judged]
    print("| **known, of 20** | " + " | ".join(f"**{n}**" for n in known) + " |")
    print("| entries on the last list | " + " | ".join(str(len(lists[-1])) for lists in runs) + " |")
    return all(n == len(FACTS) for n in known)


def test():
    assert len(TALKS) == 30 and len(FACTS) == 20
    days = [(day, hour) for day, hour, _ in TALKS]
    assert days == sorted(days), "the talks are in their order"
    said = [[line for pair in talk[2] for line in pair] for talk in TALKS]
    for name, first, words, fixed_in, fixed in FACTS:
        assert first <= 10, name
        for talk, sets in ((first, words), (fixed_in, fixed)):
            if talk:
                whole = " ".join(said[talk - 1]).lower().replace("grandfather was", "grandfather")
                assert any(all(word in whole for word in one) for one in sets), (name, talk)
    # A list that keeps every line keeps every fact; one that keeps its newest forty lines loses some.
    everything, newest, lists, short = [], [], [], []
    for n, (_, _, lines) in enumerate(TALKS, 1):
        everything = everything + [" ".join(heard for heard, _ in lines)]
        lists.append(everything)
        newest = everything[-10:]
        short.append(newest)
    ends = {name: end for name, end, _ in judge(lists)}
    assert all(end == "known" for end in ends.values()), ends
    gone = {name: (end, after) for name, end, after in judge(short)}
    assert gone["the bike's name"] == ("gone", 17), gone["the bike's name"]
    assert gone["where Ines lives"][0] == "known"
    # Not corrected is another thing than gone.
    stuck = [["Their sister Ines lives in Porto."]] * 30
    assert ("where Ines lives", "not corrected", 23) in judge(stuck)
    assert ("the cat", "never on it", 1) in judge(stuck)
    assert told("2026-10-05", "08:40") == "08:40 on Monday 5 October 2026"
    given = asks(TALKS[0], ["x"])
    assert given["list"] == ["x"] and given["talk"][0]["heard"].startswith("Morning")
    print("ok")


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--test", action="store_true")
    ask.add_argument("--learn")
    ask.add_argument("--second-config")
    ask.add_argument("--out", type=pathlib.Path)
    ask.add_argument("--runs", type=int, default=3)
    given = ask.parse_args()
    if given.test:
        return test()
    if not (given.learn and given.second_config and given.out):
        ask.error("--learn, --second-config and --out are needed")
    given.out.mkdir(parents=True, exist_ok=True)
    with concurrent.futures.ThreadPoolExecutor(given.runs) as pool:
        runs = list(pool.map(lambda n: one_run(given.learn, given.second_config, given.out, n), range(1, given.runs + 1)))
    if not report(runs):
        sys.exit(1)


if __name__ == "__main__":
    main()
