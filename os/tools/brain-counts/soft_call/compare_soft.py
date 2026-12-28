"""compare_soft.py BEFORE [AFTER]

Compare soft15 in the original order, using the same recording windows as
soft_call.py. Use the same 15 WAV files, output level and placement. This
checks the recorded IDs, voices and sequence, not the audio or room itself.
No text is printed. A whole reply is evidence of playback, not correctness.
"""
import argparse
import json
from pathlib import Path

from opening import observed_pair, opening
from soft15 import order
from soft_call import listed_results, packed, read_stream


def load(run):
    path = packed(run / "cases.jsonl")
    expected = list(order())
    with read_stream(path) as stream:
        rows = [json.loads(row) for row in stream]
    plays = []
    for row in rows:
        if len(row.get("said") or []) != 1:
            raise ValueError("Need one recorded play per case")
        item = row["said"][0]
        plays.append((item["from"], row["id"], item["voice"]))
    if [(k, v) for _, k, v in sorted(plays)] != [(k, v) for k, v, _ in expected]:
        raise ValueError("Expected the original 15 voices, levels and order")
    if not packed(run / "bus.jsonl").exists():
        raise ValueError("Need the full list bus recording")
    results = listed_results(path, [run], 0)
    by_key = {row["id"]: row for row in rows}
    if len(results) != len(expected):
        raise ValueError("Missing playback results")
    paired = {}
    for (key, _, _), (_, (status, facts)) in zip(expected, results):
        facts["opening"], facts["timing"] = opening(by_key[key])
        facts["pair"] = observed_pair(by_key[key])
        paired[key] = status, facts
    return tuple(t for t, _, _ in sorted(plays)), paired


def measures(pair):
    status, f = pair
    return dict(turn=bool(f["turns"]), began=f["opening"] == "began",
                opening_pair=f["pair"].startswith("pair+"),
                already_open=f["opening"] == "already-open", name=f.get("name_read") == 1,
                question=f.get("intact") == 1, yes=f.get("address") == "lamp",
                complete=f.get("reply") == "whole", all_three=status == "whole")


def description(pair):
    status, facts = pair
    person = facts.get("person")
    fields = [str(person) if type(person) in (int, float) else "?",
              facts.get("name", "-"), facts.get("reader", "?"),
              str(facts.get("name_read", "?")), str(facts.get("intact", "?")),
              facts.get("address", "?"), facts.get("reply", "?"), status,
              facts["opening"], facts["timing"], facts["pair"]]
    return "/".join(fields)


def compare(before, after=None):
    runs = [load(before)]
    if after is not None:
        runs.append(load(after))
        if runs[0][0][-1] >= runs[1][0][0]:
            raise ValueError("Need two distinct runs, earlier first")
    print("person_sure/name score/reader/name written/question intact/address/reply/status/opening/relative-to-play/pair(turn,line)")
    for loss in (0, 10, 20):
        keys = [k for k, _, db in order() if db == loss]
        for key in keys:
            print(key, " -> ".join(description(result[key]) for _, result in runs))
        metrics = [[measures(result[k]) for k in keys] for _, result in runs]
        for field in metrics[0][0]:
            counts = [sum(m[field] for m in group) for group in metrics]
            change = ""
            if after is not None:
                pairs = [(a[field], b[field]) for a, b in zip(*metrics)]
                change = f" gained {pairs.count((False, True))} lost {pairs.count((True, False))}"
            print(loss, "dB down", field, " -> ".join(map(str, counts)), "of 5" + change)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path, nargs="?")
    args = parser.parse_args()
    compare(args.before, args.after)
