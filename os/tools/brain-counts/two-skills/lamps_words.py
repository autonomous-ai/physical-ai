"""The forty moments as the lamp's senses give them, for `crates/thought/examples/moment_asked.rs`: minutes ago, by the clock of each moment.

    python3 lamps_words.py > MOMENTS.json; cd os && cargo run -p pai-thought --example moment_asked -- MOMENTS.json > ASKED.jsonl
    python3 lamps_words.py ASKED.jsonl        keeps of each question what is told of now, and when a skill was last done: lamp.jsonl
    … the same with --after-no, both times: lamp-after-no.jsonl; or with --after-drank, somebody told the lamp of a drink that nobody saw: lamp-after-drank.jsonl
    (and --long-ago: three hours before);
    or with --after-break, a stretch came an hour or so before and they were glad of it: lamp-after-break.jsonl

The numbers are read off `moments.jsonl` by hand; nothing is added. What stands on the desk goes into what it sees."""
import json, pathlib, re, sys

sys.dont_write_bytecode = True
from count import HERE, rows, whens  # noqa: E402

# n: (sat, people, drank ago, ate ago, the lamp's last words and when, the skill they were of)
FACTS = {1: (160, 1, None, 155), 2: (20, 1, None, None, "Hello!", 19), 3: (285, 1, 45, None), 4: (125, 1, None, None), 5: (60, 1, 30, None),
         6: (4, 1, None, None), 7: (215, 1, 35, None), 8: (135, 1, 3, None), 9: (2, 1, None, None), 10: (75, 1, None, 90),
         11: (410, 1, 35, 400, "It's five o'clock.", 170), 12: (140, 1, 105, None), 13: (285, 1, 35, None), 14: (130, 2, None, None),
         15: (25, 1, 20, None), 16: (150, 1, None, None), 17: (115, 1, None, 150), 18: (265, 2, 40, None),
         19: (240, 1, 155, None, "Have you had lunch yet?", 25, "meal-check"), 20: (3, 1, None, None, "Good morning!", 2), 21: (225, 1, 20, None),
         22: (110, 2, None, 115), 23: (40, 1, None, None), 24: (150, 1, None, None), 25: (270, 1, 30, None), 26: (145, 1, 140, 140),
         27: (240, 1, 30, None), 28: (170, 1, None, 190, "How about a sip of water?", 20, "sip-of-water"), 29: (240, 1, 35, None),
         30: (180, 1, None, 175), 31: (260, 1, 10, 10), 32: (135, 1, None, None), 33: (10, 1, 9, None, "Welcome home!", 9), 34: (145, 1, None, 160),
         35: (250, 1, 15, None), 36: (180, 1, None, 170), 37: (220, 2, 30, None), 38: (180, 1, 45, None), 39: (110, 1, None, 110, "It's thirty-four degrees.", 2),
         40: (130, 1, 115, None, "Shall we stretch for a second?", 3, "stretch-break")}
# Where it came in one of the first prints, and they had sat long enough: how long ago it had come before, and they had said no.
AFTER_NO = {1: 120, 10: 70, 17: 100, 22: 100, 30: 120, 39: 100, 13: 120, 25: 120, 37: 120}
LONG = 180  # minutes: they were there when they told it
# The water's own moments with no full glass beside them, and how long ago they had told the lamp that they had.
DRANK, AFTER_DRANK = "I just had a big glass of water.", {10: 20, 17: 25, 26: 20, 30: 15, 34: 20, 39: 15}
# Where a stretch was picked in the place of the meal or the water: that stretch came already, so long ago, and they are still there.
BREAK, GLAD = "How about a little stretch?", "Ah, that's better, thanks."
AFTER_BREAK = {1: 60, 3: 55, 11: 60, 13: 50, 18: 55, 21: 60, 34: 55, 37: 60}
DAYS = ["Monday 21", "Tuesday 22", "Wednesday 23", "Thursday 24", "Friday 25", "Saturday 26", "Sunday 27"]


def ago(text):
    found = re.search(r"(?:(\d+) h)? ?(?:(\d+) (min|s) ago| ago)", text)
    return 60 * int(found[1] or 0) + (int(found[2]) if found[3] == "min" else 0) if found else None


def keep(asked, file):
    kept = []
    for row in map(json.loads, pathlib.Path(asked).read_text(encoding="utf-8").splitlines()):
        opening, told = (message["content"] for message in row["messages"])
        did = [f"{name}: {ago}" for name, ago in re.findall(r"(?m)^- ([\w-]+): .* You last did it (.*)$", opening)]
        kept.append(json.dumps({"n": row["n"], "told": told, "did": did}, ensure_ascii=False))
    (HERE / file).write_text("\n".join(kept) + "\n", encoding="utf-8")


def main():
    after_no, after_drank = "--after-no" in sys.argv, "--after-drank" in sys.argv
    after_break = "--after-break" in sys.argv
    # Told of the drink three hours ago: does the water come again?
    long_ago = "--long-ago" in sys.argv
    files = [name for name in sys.argv[1:] if not name.startswith("--")]
    if files:
        return keep(files[0], "lamp-after-no.jsonl" if after_no else "lamp-after-drank-long.jsonl" if long_ago else "lamp-after-drank.jsonl" if after_drank else
                    "lamp-after-break.jsonl" if after_break else "lamp.jsonl")
    moments = []
    for m in rows("moments.jsonl"):
        if after_no and m["n"] not in AFTER_NO:
            continue
        if after_drank and m["n"] not in AFTER_DRANK or after_break and m["n"] not in AFTER_BREAK:
            continue
        sat, people, drank, ate, *before = FACTS[m["n"]]
        if after_no:
            meal = m["n"] in (13, 25, 37)
            before = ["Have you eaten yet?" if meal else "How about a sip of water?", AFTER_NO[m["n"]], "meal-check" if meal else "sip-of-water"]
        if long_ago:
            sat = max(sat, LONG + 10)
        if after_break:
            before = [BREAK, AFTER_BREAK[m["n"]], "stand-up"]
        day, time = m["clock"].split(" ")
        said = re.match(r'"(.*)"', m["said"])
        heard = said and {"words": said[1], "ago": ago(m["said"].rsplit('"', 1)[1]), "to_lamp": m["said"].endswith("to the lamp")}
        table = re.match(r"((?:a full glass|two bottles|porridge).*)", m["drank_or_ate"])
        seen = m["doing"] + (f" On the desk: {table[1]}." if table else "")
        moments.append({"n": m["n"], "clock": 60 * int(time[:2]) + int(time[3:]), "day": next(d for d in DAYS if d.startswith(day)), "sat": sat, "people": people,
                        "drank": drank, "ate": ate, "sees": seen, "heard": heard or None,
                        "own": {"words": before[0], "ago": before[1]} if before else None, "did": {before[2]: before[1]} if len(before) > 2 else {}, "no": {"words": "Not today, thanks.", "ago": before[1]} if after_no else
                        {"words": DRANK, "ago": LONG if long_ago else AFTER_DRANK[m["n"]]} if after_drank else {"words": GLAD, "ago": before[1]} if after_break else None})
    skills = [{"skill": name, "does": when, "when": when, "turned": "on"} for name, when in whens().items()]
    json.dump({"skills": skills, "moments": moments}, sys.stdout, ensure_ascii=False)


if __name__ == "__main__":
    main()
