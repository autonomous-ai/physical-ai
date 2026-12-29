#!/usr/bin/env python3
"""Are the words of somebody who talks into the lamp's own voice read better when that voice is taken out of the line once it is over? `RELAY_ENV=FILE read_lines.py PIECES [--live]` · `--test`

PIECES has plan.json, a row for each line: `file`, `kind`, `words` that were said, `lamp` what the lamp was saying in it, by an open reader; and for each two sounds, FILE.today.pcm as the better reader
gets it now (`mic2/over_voice`) and FILE.behind.pcm, cleaned once the line was over. Kinds: `stops`, the lamp falls silent half a second into the line, as it should; `through`, it talks on to the end;
`silent`, it had fallen silent a second before. All voices are from a public set. The better reader alone is asked, as the lamp asks it; --live asks it by the stream, at the stream's address. Python 3.12. Whether a line is right says `judge` of words_right.py.

The reader doesn't write the same words for the same sound each time (Hear 2: 133 and 131 of 174). So today's sound is read twice, and what a cleaning spoils is held against what a second reading spoils by itself.

Bars, by Hear 2, written before the first call, for `stops`:
- for each line spoiled at least three made right, and more than none made right;
- right today and wrong when cleaned, less those right today and wrong at today's second reading: at most 1 in 50 of those right today;
- of the lamp's words that stand in the lines at most half of today's; under ten of them there is nothing to clean, and it says so;
and of the 20 `silent` ones, other words when cleaned in at most one line more than between today's two readings. `through` is told beside it and carries nothing. A HELD is worth something here, a narrow MISSED less.
Prints counts alone; what was read stays in PIECES/lines.jsonl."""
import collections, concurrent.futures as cf, difflib, json, pathlib, random, sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "words-right")]
import ask
from words_right import judge, plain

# Each way of reading, and the sound it is of.
WAYS = {"today": "today", "again": "today", "behind": "behind"}


def along(read, words, lamp):
    """How many of the lamp's words stand in what was read, beside those that were said: at least two in a row, as one alone is anybody's."""
    got, want = plain(read), plain(words)
    left = [word for what, a, b, _, _ in difflib.SequenceMatcher(None, got, want, autojunk=False).get_opcodes() if what != "equal" for word in [*got[a:b], None]]
    return sum(match.size for match in difflib.SequenceMatcher(None, left, plain(lamp), autojunk=False).get_matching_blocks() if match.size > 1)


def table(plan, rows):
    read = collections.defaultdict(dict)
    for row in rows:
        if "error" not in row:
            read[row["file"]][row["way"]] = row["words"]
    lines = [dict(one, **read[one["file"]]) for one in plan if len(read[one["file"]]) == len(WAYS)]
    out = {}
    print("| | lines | right today | right cleaned | made right | spoiled | spoiled by a second reading alone | other words: cleaned, second reading | the lamp's words in them, today | cleaned |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for kind in ("stops", "through", "silent"):
        of = [one for one in lines if one["kind"] == kind]
        right = {way: [judge(one[way], one["words"])[0] == "right" for one in of] for way in WAYS}
        made = sum(new and not old for old, new in zip(right["today"], right["behind"]))
        spoiled = sum(old and not new for old, new in zip(right["today"], right["behind"]))
        its = {way: sum(along(one[way], one["words"], one["lamp"]) for one in of) for way in WAYS}
        by_itself = sum(old and not new for old, new in zip(right["today"], right["again"]))
        another = {way: sum(plain(one["today"]) != plain(one[way]) for one in of) for way in ("again", "behind")}
        out[kind] = dict(lines=len(of), today=sum(right["today"]), made=made, spoiled=spoiled, by_itself=by_itself, its=its, another=another)
        print(f"| {kind} | {len(of)} | {sum(right['today'])} | {sum(right['behind'])} | {made} | {spoiled} | {by_itself} | {another['behind']}, {another['again']} | {its['today']} | {its['behind']} |")
    if len(lines) * 20 < len(plan) * 19:
        print("\nNOT ALL READ")
        return None
    stops = out["stops"]
    silent, words = out["silent"]["another"], stops["its"]
    bars = {
        "three made right for each one spoiled": stops["made"] > 0 and stops["made"] >= 3 * stops["spoiled"],
        "of those right today at most 1 in 50 spoiled, beyond a second reading's": (stops["spoiled"] - stops["by_itself"]) * 50 <= stops["today"],
        "at most half of the lamp's words": words["behind"] * 2 <= words["today"] if words["today"] >= 10 else None,
        "with no voice of the lamp's at most one line more with other words": silent["behind"] <= silent["again"] + 1,
    }
    print()
    for bar, held in bars.items():
        print(f"- {bar}: {'NOTHING TO CLEAN' if held is None else 'HELD' if held else 'MISSED'}")
    print("It came to: " + ("MISSED" if False in bars.values() else "HELD" if all(bars.values()) else "NOTHING TO CLEAN, so nothing is said"))
    return bars


def main(folder, stream):
    folder = pathlib.Path(folder)
    if stream:
        ask.PATHS["better"] = "/api/v1/ai/v1/ws/audio/transcriptions"
        ask.whole = ask.live
    plan = json.loads((folder / "plan.json").read_text())
    jobs = [(dict(file=one["file"], reader="better", way=way), (folder / f"{one['file']}.{sound}.pcm").read_bytes()) for one in plan for way, sound in WAYS.items()]
    random.Random(1).shuffle(jobs)
    with cf.ThreadPoolExecutor(2) as two:
        rows = list(two.map(ask.read, jobs))
    (folder / "lines.jsonl").write_text("".join(json.dumps(row) + "\n" for row in rows))
    print(f"{len(rows)} readings, {sum('error' in row for row in rows)} without an answer: {dict(collections.Counter(row['error'] for row in rows if 'error' in row))}\n")
    table(plan, rows)


def test():
    said, its = "Please open the window before it rains", "the keeper lit the lamp and waited"
    assert along("Please open the window before it rains", said, its) == 0
    assert along("Please the keeper lit open the window before it rains", said, its) == 2, "keeper, lit"
    plan = [dict(file=f"{kind}{n}", kind=kind, words=said, lamp="" if kind == "silent" else its) for kind, many in (("stops", 60), ("through", 5), ("silent", 5)) for n in range(many)]

    def rows(made, spoiled, another=0, lost=0, flips=0, its=" the keeper lit the lamp"):
        """Of 60 lines ten are wrong today, by `its`; `made` of them are right when cleaned, `spoiled` others wrong. The second reading has `flips` others wrong."""
        out = []
        for one in plan:
            n, stops = int(one["file"].lstrip("stophrugilen")), one["kind"] == "stops"
            wrong = {"today": stops and n < 10, "again": stops and (n < 10 or 59 - flips < n), "behind": stops and (made <= n < 10 or 10 <= n < 10 + spoiled)}
            for way in WAYS:
                words = said + its if wrong[way] else said.replace("rains", "snows") if way == "behind" and one["kind"] == "silent" and n < another else said
                out.append(dict(file=one["file"], way=way, **({"error": "late"} if n < lost else {"words": words})))
        return out
    held = lambda *args, **more: list(table(plan, rows(*args, **more)).values())
    assert held(9, 0) == [True] * 4
    assert held(9, 2) == [True, False, True, True], "2 of 50"
    assert held(9, 2, flips=1) == [True] * 4, "a second reading spoils one by itself"
    assert held(4, 2) == [False, False, False, True]
    assert held(9, 0, another=1) == [True] * 4 and held(9, 0, another=2) == [True, True, True, False]
    assert held(9, 0, its=" tomorrow") == [True, True, None, True], "none of the lamp's words"
    assert table(plan, rows(9, 0, lost=2)) is None
    print("OK")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1], "--live" in sys.argv) if len(sys.argv) > 1 else sys.exit(__doc__)
