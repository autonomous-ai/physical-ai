"""An answer that waited behind another line's place at the voice, and for how long that place was held.

owed.py RECORD.jsonl.gz [HH:MM:SS HH:MM:SS]... (ICT; stretches to count, all of it without)
Reads `act/now` alone. Prints times and lengths, no word. A line has the voice's place from when it is settled as said to
the lamp until its answer is over; there the place has the line's own name. Shown is each place behind which the answer to
ANOTHER line waited: when it was taken, how long it was held, how long that answer waited, and how many remarks of the
lamp's own waited too.
"""
import gzip
import json
import sys


def ict(ms):
    s = ms // 1000 + 25200
    return f"{s // 3600 % 24:02}:{s // 60 % 60:02}:{s % 60:02}"


def rows(path):
    with gzip.open(path, "rt") as lines:
        try:
            for line in lines:
                if '"act/now"' in line:
                    try:
                        yield json.loads(line)
                    except ValueError:
                        continue
        except EOFError:
            return


def main():
    path, hours = sys.argv[1], sys.argv[2:]
    spans = list(zip(hours[::2], hours[1::2]))
    place, places, shown = None, 0, []
    for row in rows(path):
        at = row["at"]
        if row["t"] != "act/now" or spans and not any(a <= ict(at) < z for a, z in spans):
            continue
        voice = row["b"].get("voice") or {}
        now = voice.get("now") or {}
        line = now.get("asked_by") if now.get("from") == "talk" else None
        line = line if line and now.get("id") == line else None
        # Told each second: a hole in the record ends what is known.
        if place and (line != place["line"] or at - place["seen"] > 5000):
            place["until"] = at if at - place["seen"] <= 5000 else place["seen"]
            if place["behind"]:
                shown.append(place)
            place = None
        if line and not place:
            places += 1
            place = {"line": line, "from": at, "behind": {}, "own": set()}
        if place:
            place["seen"] = at
            for one in voice.get("waiting") or []:
                if one.get("from") == "talk" and one.get("asked_by") not in (None, line):
                    first, _ = place["behind"].get(one["id"], (at, at))
                    place["behind"][one["id"]] = (first, at)
                elif one.get("from") != "talk":
                    place["own"].add(one["id"])
    if place and place["behind"]:
        shown.append({**place, "until": place["seen"]})
    print(f"{places} places of a line, {len(shown)} with the answer to another line behind it")
    print("taken | held, s | the answer waited, s | own remarks that waited | line")
    for one in shown:
        waited = max(last - first for first, last in one["behind"].values()) / 1000
        held = (one["until"] - one["from"]) / 1000
        tail = one["line"].rsplit("-line-", 1)[-1]
        print(f"{ict(one['from'])} | {held:.0f} | {waited:.1f} | {len(one['own'])} | {tail}")


main()
