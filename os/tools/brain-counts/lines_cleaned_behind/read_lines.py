#!/usr/bin/env python3
"""Are the words of somebody who talks into the lamp's own voice read better when that voice is taken out of the line once it is over? `RELAY_ENV=FILE read_lines.py PIECES [--live]` · `--test`

PIECES has plan.json, a row for each line: `file`, `kind`, `words` that were said, `lamp` what the lamp was saying in it, by an open reader; and for each two sounds, FILE.today.pcm as the better reader
gets it now (`mic2/over_voice`) and FILE.behind.pcm, cleaned once the line was over. Kinds: `stops`, the lamp falls silent half a second into the line, as it should; `through`, it talks on to the end;
`silent`, it had fallen silent a second before. All voices are from a public set. The better reader alone is asked, as the lamp asks it; --live asks it by the stream, at the stream's address. Python 3.12. Whether a line is right says `judge` of words_right.py.

Bars, by Hear 2, written before the first call, for `stops`:
- for each line spoiled at least three made right, and more than none made right;
- of the lines right today at most 1 in 50 wrong when cleaned;
- of the lamp's words that stand in the lines at most half of today's;
and of the 20 `silent` ones not one word another. `through` is told beside it and carries nothing. Prints counts alone; what was read stays in PIECES/lines.jsonl."""
import collections, concurrent.futures as cf, difflib, json, pathlib, random, sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "words-right")]
import ask
from words_right import judge, plain

SOUNDS = ("today", "behind")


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
    lines = [dict(one, **read[one["file"]]) for one in plan if len(read[one["file"]]) == 2]
    out = {}
    print("| | lines | right today | right cleaned | made right | spoiled | the lamp's words in them, today | cleaned |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    for kind in ("stops", "through", "silent"):
        of = [one for one in lines if one["kind"] == kind]
        right = {way: [judge(one[way], one["words"])[0] == "right" for one in of] for way in SOUNDS}
        made = sum(new and not old for old, new in zip(right["today"], right["behind"]))
        spoiled = sum(old and not new for old, new in zip(right["today"], right["behind"]))
        its = {way: sum(along(one[way], one["words"], one["lamp"]) for one in of) for way in SOUNDS}
        another = sum(plain(one["today"]) != plain(one["behind"]) for one in of)
        out[kind] = dict(lines=len(of), today=sum(right["today"]), made=made, spoiled=spoiled, its=its, another=another)
        print(f"| {kind} | {len(of)} | {sum(right['today'])} | {sum(right['behind'])} | {made} | {spoiled} | {its['today']} | {its['behind']} |")
    if len(lines) * 20 < len(plan) * 19:
        print("\nNOT ALL READ")
        return None
    stops = out["stops"]
    bars = {
        "three made right for each one spoiled": stops["made"] > 0 and stops["made"] >= 3 * stops["spoiled"],
        "of those right today at most 1 in 50 spoiled": stops["spoiled"] * 50 <= stops["today"],
        "at most half of the lamp's words": stops["its"]["behind"] * 2 <= stops["its"]["today"],
        "with no voice of the lamp's not one word another": out["silent"]["another"] == 0,
    }
    print()
    for bar, held in bars.items():
        print(f"- {bar}: {'HELD' if held else 'MISSED'}")
    print("It came to: " + ("HELD" if all(bars.values()) else "MISSED"))
    return bars


def main(folder, stream):
    folder = pathlib.Path(folder)
    if stream:
        ask.PATHS["better"] = "/api/v1/ai/v1/ws/audio/transcriptions"
        ask.whole = ask.live
    plan = json.loads((folder / "plan.json").read_text())
    jobs = [(dict(file=one["file"], reader="better", way=way), (folder / f"{one['file']}.{way}.pcm").read_bytes()) for one in plan for way in SOUNDS]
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

    def rows(made, spoiled, another=False, lost=0):
        out = []
        for one in plan:
            n = int(one["file"].lstrip("stophrugilen"))
            wrong = {"today": one["kind"] == "stops" and n < 10, "behind": one["kind"] == "stops" and (made <= n < 10 or 10 <= n < 10 + spoiled)}
            for way in SOUNDS:
                words = said + " the keeper lit the lamp" if wrong[way] else said.replace("rains", "snows") if another and one["file"] == "silent0" and way == "behind" else said
                out.append(dict(file=one["file"], way=way, **({"error": "late"} if n < lost else {"words": words})))
        return out
    assert all(table(plan, rows(9, 0)).values())
    assert list(table(plan, rows(9, 2)).values()) == [True, False, True, True], "2 of 50"
    assert list(table(plan, rows(4, 2)).values()) == [False, False, False, True]
    assert list(table(plan, rows(9, 0, another=True)).values()) == [True, True, True, False]
    assert table(plan, rows(9, 0, lost=2)) is None
    print("OK")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1], "--live" in sys.argv) if len(sys.argv) > 1 else sys.exit(__doc__)
