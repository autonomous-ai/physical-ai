#!/usr/bin/env python3
"""behind_its_loudest.py FILE... : do the scraps that stop the lamp's voice begin right behind its own loudest syllables more often than chance? `behind_its_loudest.py --test`

FILE is a day or a played list: a folder with bus.jsonl[.gz] (and cases.jsonl[.gz]), or one such file. It needs hearing/turn, hearing/line, speaker/played, and voice/line or voice/saying for its own words.
A scrap is a line that opened over an answer, that nobody was played for, without a word and with less than a second of speech. For each: the loudest of the lamp's own sound in the BEHIND_S before the
line began, by the lamp's clock on both sides, and how many of all the moments of the same answer, a twentieth of a second apart, were quieter by that measure: its place, 0 to 1. What has nothing to do
with the lamp's voice has places that lie evenly, 0.5 in the middle; what comes of it lies high. How far from even is told by DRAWS lots of as many moments drawn from the same answers.

Two rows beside it say whether this can see anything at all: lines whose words are the lamp's own, two and more (they ARE its voice and have to lie high), and lines with words that aren't.

Bars, written before it saw a day, over at least 20 scraps:
  its own voice   the mean place is 0.65 or more, and at most 1 lot in 100 is as high
  the room        the mean place is 0.55 or less
  between them, or fewer than 20: NOT TO BE SAID
And if ten or more of its own lines don't reach 0.65 themselves, the measure is BLIND, and neither is said. No model, no sound; prints no word."""
import bisect, json, gzip, os, random, sys, tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from who_broke_in import about_then, its_own, just_said, lines_of
from own_words import stands_in, words

BEHIND_S, DRAWS = 0.5, 2_000
NAMES = ("scraps without a word", "without a word, 1 s and more", "its own words", "somebody's words")


def places(path):
    listed = os.path.isdir(path) and any(os.path.exists(os.path.join(path, name)) for name in ("cases.jsonl", "cases.jsonl.gz"))
    said = [(one["from"], one["to"]) for case in (lines_of(path, "cases.jsonl") if listed else []) for one in case.get("said") or [] if one.get("from") and one.get("to")]
    played, begins, heard, saying, texts = {}, {}, {}, {}, []
    for row in lines_of(path, "bus.jsonl"):
        topic, at, body = row["t"], row["at"], row["b"]
        if not isinstance(body, dict):
            continue
        if topic == "speaker/played" and body.get("of") and body.get("end_us", 0) > body.get("start_us", 0):
            played.setdefault(body["of"], []).append((body["start_us"], body["end_us"], body.get("level") or 0, at, body.get("to") or 0))
        elif topic == "hearing/turn" and body["line"] not in begins:
            begins[body["line"]] = (body["since_us"], at)
        elif topic == "hearing/line" and body.get("final"):
            heard[body["line"]] = (body.get("words") or "", (body.get("sound") or {}).get("for_ms") or 0)
        elif topic == "voice/saying":
            saying.setdefault(body.get("of"), {})[body.get("from", 0)] = body.get("words") or ""
        elif topic == "voice/line" and body.get("text"):
            texts.append((at, body.get("ask"), body["text"]))
    out = []
    for of, rows in played.items():
        rows.sort()
        starts = [row[0] for row in rows]

        def loudest(us):
            """The loudest it was in the time before `us`; None where it wasn't sounding through most of that."""
            near = [row for row in rows[max(0, bisect.bisect_left(starts, us - BEHIND_S * 1e6) - 1):bisect.bisect_left(starts, us)] if row[1] > us - BEHIND_S * 1e6]
            whole = sum(min(row[1], us) - max(row[0], us - BEHIND_S * 1e6) for row in near)
            return max(row[2] for row in near) if whole >= 0.8 * BEHIND_S * 1e6 else None
        # Not in step with the pieces: a moment in the middle of one has a piece more behind it, and would lie higher by that alone.
        dice = random.Random(of)
        grid = [loud for us in range(rows[0][0], rows[-1][1], 50_000) if (loud := loudest(us + dice.randrange(50_000))) is not None]
        if len(grid) < 10 or max(grid) <= 0.02:
            continue
        whole = next((text for _, ask, text in texts if ask == of), None) or next((text for t, ask, text in texts if ask is None and 0 <= t - rows[-1][3] <= 3_000), None)
        for line, (us, at) in begins.items():
            loud = loudest(us) if rows[0][0] < us < rows[-1][1] + 100_000 else None
            if loud is None or line not in heard or any(since - 200 <= at <= until + 1_500 for since, until in said):
                continue
            text, ms = heard[line]
            its, by_at = words(text), [(row[3], row[2], row[4], 0) for row in rows]
            told = just_said(saying[of], by_at, at, max(ms, 500)) if saying.get(of) else about_then(whole, by_at, at)
            kind = NAMES[0] if not its and ms < 1_000 else NAMES[1] if not its else NAMES[2] if its_own(len(its), stands_in(its, told)) else NAMES[3] if told else None
            if kind:
                # Alike ones count half: a level that stands still says nothing.
                place = lambda loud: (sum(one < loud for one in grid) + sum(one <= loud for one in grid)) / 2 / len(grid)
                out.append((kind, place(loud), [place(one) for one in random.Random(line).choices(grid, k=DRAWS)]))
    return out


def verdict(rows):
    scraps, own = ([row for row in rows if row[0] == name] for name in (NAMES[0], NAMES[2]))
    mean = lambda rows: sum(row[1] for row in rows) / len(rows)
    lots = lambda rows: [sum(row[2][n] for row in rows) / len(rows) for n in range(DRAWS)]
    print("| lines over its voice | how many | mean place | in the upper fifth | lots of chance as high, of 100 |\n|---|---:|---:|---:|---:|")
    for name in NAMES:
        its = [row for row in rows if row[0] == name]
        if its:
            print(f"| {name} | {len(its)} | {mean(its):.2f} | {sum(row[1] >= 0.8 for row in its)} | {100 * sum(lot >= mean(its) for lot in lots(its)) / DRAWS:.1f} |")
        else:
            print(f"| {name} | 0 | – | – | – |")
    if len(own) >= 10 and mean(own) < 0.65:
        says = "BLIND: its own voice doesn't lie high either"
    elif len(scraps) < 20:
        says = "NOT TO BE SAID: under 20"
    elif mean(scraps) >= 0.65 and sum(lot >= mean(scraps) for lot in lots(scraps)) <= DRAWS / 100:
        says = "ITS OWN VOICE"
    elif mean(scraps) <= 0.55:
        says = "THE ROOM"
    else:
        says = "NOT TO BE SAID: between the two"
    print("\n" + says + ("" if len(own) >= 10 else f"; whether the measure sees its own voice isn't shown here, {len(own)} such lines"))
    return says


def test():
    dice = random.Random(1)

    def day(own, folder):
        """Sixty answers of 20 s, a scrap in each; `own`: it begins 0.2 s behind a loud syllable."""
        with open(folder + "/bus.jsonl", "w") as file:
            put = lambda us, topic, body: file.write(json.dumps(dict(t=topic, at=1_798_500_000_000 + us // 1_000, b=body)) + "\n")
            for n in range(60):
                t0 = 10_000_000 + n * 60_000_000
                loud = sorted(dice.sample(range(10, 190), 18))
                for k in range(200):
                    put(t0 + k * 100_000, "speaker/played", dict(of=f"a{n}", start_us=t0 + k * 100_000, end_us=t0 + (k + 1) * 100_000, level=0.5 + dice.random() / 10 if k in loud else 0.1 + dice.random() / 10, to=k))
                put(t0 + 100, "voice/saying", {"of": f"a{n}", "from": 0, "words": "the moon has no light"})
                for name, text, behind, ms in (("s", "", own, 90), ("w", "the moon has", True, 900), ("p", "did you call", False, 900)):
                    us = t0 + (dice.choice(loud) * 100_000 + 200_000 if behind else dice.randrange(1_000_000, 19_000_000))
                    put(us + 100_000, "hearing/turn", dict(line=f"{name}{n}", state="speaking", since_us=us))
                    put(us + 900_000, "hearing/line", dict(line=f"{name}{n}", final=True, words=text or None, sound=dict(for_ms=ms)))
        return places(folder)
    with tempfile.TemporaryDirectory() as folder:
        its = day(True, folder)
        assert sorted({row[0] for row in its}) == sorted([NAMES[0], NAMES[2], NAMES[3]]) and len(its) >= 170, len(its)
        assert verdict(its) == "ITS OWN VOICE"
        even = [row for _ in range(6) for row in day(False, folder)]
        middle = sum(row[1] for row in even if row[0] != NAMES[2]) / sum(row[0] != NAMES[2] for row in even)
        assert abs(middle - 0.5) < 0.03, f"chance lies in the middle, and here at {middle:.3f}"
        assert verdict(even) == "THE ROOM"
        # Its own lines spread like anybody's: then nothing is said of the scraps either.
        assert verdict([(NAMES[2] if row[0] == NAMES[3] else row[0], *row[1:]) for row in its if row[0] != NAMES[2]]).startswith("BLIND")
        assert verdict(its[:30]).startswith("NOT TO BE SAID")
    print("OK")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else verdict([row for path in sys.argv[1:] for row in places(path)])
