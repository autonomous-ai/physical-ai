#!/usr/bin/env python3
"""`smooth20`, eleven to twenty: "Stop." into a story, and once more 2.5 s behind it. Which ones land, who heard them, and what did the second one do?

    python3 -B -I stops_land.py FOLDER          FOLDER: the played list, cases.jsonl or .gz

A stop lands if the story falls silent for a second at the latest one second behind the word's end. Who heard it, up to then: the stop's own ear (`stop/heard`), a line (`call/verdict`
of kind stop), both or nobody. A second one counts only where the first hadn't landed. A case whose story wasn't sounding as they began says nothing. Of each lost one its name in
the list is printed, so that it can be listened to; no word that anybody said is."""
import gzip, json, sys
from pathlib import Path

LOUD, SOON_MS, STILL_MS = 0.03, 1_000, 1_000


def rows(folder):
    at = Path(folder) / "cases.jsonl"
    with at.open() if at.exists() else gzip.open(f"{at}.gz", "rt") as lines:
        return [json.loads(line) for line in lines if line.endswith("\n")]


def silent_from(sounds, begun):
    """The last sound before a whole second without any, from just before `begun` on; none if it wasn't sounding then."""
    behind = [at for at in sounds if at >= begun - STILL_MS]
    if not behind or behind[0] >= begun:
        return None
    return next(at for at, after in zip(behind, behind[1:] + [float("inf")]) if after - at >= STILL_MS)


def heard_by(case, said, until):
    ear = any(e["t"] == "stop/heard" and said["from"] <= e["at"] <= until for e in case["events"])
    line = any(e["t"] == "call/verdict" and said["from"] <= e["at"] <= until and (e["b"] or {}).get("kind") == "stop" for e in case["events"])
    return "both" if ear and line else "its own ear" if ear else "a line" if line else "nobody"


def judged(case):
    """What became of each stop: [(landed, ms behind the word's end, who heard it)]; empty where the story wasn't sounding."""
    sounds = sorted(e["at"] for e in case["events"] if e["t"] == "speaker/played" and (e["b"] or {}).get("level", 0) > LOUD)
    out = []
    for said in case["said"][1:]:
        silent = silent_from(sounds, said["from"])
        if silent is None:
            break
        landed = silent - said["to"] <= SOON_MS
        out.append((landed, silent - said["to"], heard_by(case, said, said["to"] + 2 * SOON_MS)))
        if landed:
            break
    return out


def main(folder):
    found = [(case["id"], judged(case)) for case in rows(folder) if len(case["said"]) > 1]
    says = [(name, stops) for name, stops in found if stops]
    first, second = [stops[0] for _, stops in says], [stops[1] for _, stops in says if len(stops) > 1]
    print(f"stopped as it told: {len(says)} of {len(found)}; the first landed {sum(s[0] for s in first)}, heard by: "
          + ", ".join(f"{who} {sum(s[2] == who for s in first)}" for who in ("both", "its own ear", "a line", "nobody")))
    print(f"where it hadn't, the second landed {sum(s[0] for s in second)} of {len(second)}")
    for name, stops in says:
        if not stops[0][0]:
            print(f"  {name}: the first told on for {stops[0][1]} ms, heard by {stops[0][2]}; the second "
                  + (("landed" if stops[1][0] else "didn't land") + f", heard by {stops[1][2]}" if len(stops) > 1 else "wasn't needed: it had ended by itself"))
    return says


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    main(sys.argv[1])
