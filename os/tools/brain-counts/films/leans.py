"""When the lamp is asked whether a skill fits, beside somebody leaning in: `python3 -B leans.py PLAYED...`, folders of a played `leans-alone` (`gather_films.py`)."""
import json
import re
import sys


def read(played):
    zero, asked = None, []
    with open(played + "/brain/thought.asked.jsonl", encoding="utf-8") as file:
        for row in map(json.loads, file):
            at = row["scene_us"] / 1e6
            zero = at if zero is None else zero
            first = row["body"]["messages"][0]["content"]
            first = first if isinstance(first, str) else "\n".join(part.get("text", "") for part in first)
            if "these are your skills" in first:
                asked.append((round(at - zero, 1), re.findall(r"(?m)^- ([a-z-]+):", first)))
    with open(played + "/made.scene", encoding="utf-8") as file:
        leans = [(int(one[1]) * 60 + float(one[2]), one[3]) for one in re.finditer(r"(?m)^(\d+):(\d+(?:\.\d+)?) leans (in|back)$", file.read())]
    spans = [(at, back) for (at, how), (back, _) in zip(leans, leans[1:]) if how == "in"]
    return asked, spans


if __name__ == "__main__":
    for played in sys.argv[1:] or sys.exit(__doc__):
        asked, spans = read(played.rstrip("/"))
        # A question whose thought began just before they leaned back is still of that time.
        during = [one for one in asked if any(at <= one[0] <= back + 2 for at, back in spans)]
        print(f"{played.rstrip('/').split('/')[-2]}: leans in {spans}, {len(asked)} questions, {len(during)} of them while they lean in: {during}; the others: {[one for one in asked if one not in during]}")
