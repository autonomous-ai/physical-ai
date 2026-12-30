#!/usr/bin/env python3
"""A remark that found others talking is kept until there is room (`Stream::for_room`). On 29 December 37 were, room came, and two were heard (Mirror PM's `a_word_in.py`, #13122). What ended the others?

    what_ended_it.py --record FOLDER --bus BUS... --day 2026-12-29 --span 08:02-12:38 --span 12:58-17:49 [--gave-way]     # what the lamp wrote down itself: no model, a minute
    what_ended_it.py --test

BUS as the day's record has it, plain or packed (`act/request`, `mind/decision`, `act/progress`); RECORD, the folder with `day.*.jsonl`, where each step's page tells the step what became of its remarks.
Each wish to say something of the thinking's own whose voice said, once or more, that there was no room or that somebody spoke first, by how it ended:
- *heard*: its voice began to say it, at the first or at a later try
- *let go*: the program's own word why, as it told the thinking on its next page: "you have spoken since", "they went before there was room for it", "somebody else is there", a stop
- *its voice said no at a later try*: by the code of that
- *a newer one took its place*: the program keeps one, the one chosen last, and drops the other without a word. *Told from the bus: another was kept later, and nothing more was said of this one*
- *nobody can say*: none of these
And how long it was kept, and how often its voice was asked again.
**What I take from it, set before the run,** over both stretches of the day together and only with 20 or more that weren't heard: the largest cause is what gets looked at, if it is a third or more. Then and only then something is counted that would mend it.
- "you have spoken since": then an answer to somebody ends what the lamp had wished to say itself. *What gave way to a question is spared that already, what found no room isn't*
- never asked again, and let go only as they went: then its bar for room is never reached. It wants a longer quiet than the one in which there was none, and that only grows
- its voice said no again: then the judge of "do they still talk with each other?" is what decides, and that is `pai-mind`'s
**Read, 29 Dec 23:15, the whole day of the 29th:** 178 kept, 3 heard. "A newer one took its place" 124, "let go: they spoke to you" 32, gone 6. The first may be no loss at all, as the lamp often wishes for the same in other words. *So a second table: the program keeps one, and each hands its place on.* **Set before its run:**
- the newer was about something else in half or more: then keeping only one is what loses them
- else the place's own end is the cause, and by the first print that is "they spoke to you", 32 of some 50. *Known already, so no blind bar.* Any line taken for the lamp's ends it, a false call as well; what gave way to somebody's words is spared that
"About the same" is six of ten words alike, so one that came back in quite other words counts as another: the first number is rather too high than too low.
**By the build** (Reviewer 5): what gave way to somebody's words is kept since `bdf4432363`, and was dropped at once before. So `--gave-way` for that build and later ones, and without it for `9f9ff6e4af`. *So it counts fewer than Mirror PM's 37, which asks what a person would notice, and each remark by itself where that takes the matter.*
If a third or more end as "nobody can say", the count can't tell, and nothing is looked at.
It prints counts and seconds, no word: the words are only compared."""
import argparse
import collections
import datetime
import gzip
import json
import pathlib
import re
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "qwen"))
import what_it_sees  # noqa: E402
import with_me  # noqa: E402

NO_ROOM, GAVE_WAY = {"others_are_talking", "on_a_call"}, {"superseded", "user_interrupted"}
UNKNOWN = "nobody can say"
TAKEN = "a newer one took its place"
AGAIN = re.compile(r"-again-\d+$")
LET_GO = re.compile(r"your act: (?:talk )?(.*) \(let go, ([^()]*)\)")
LATER = 15 * 60_000        # a page may tell it this much later; nothing is kept longer than somebody stays


def of_the_bus(name):
    with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
        for text in file:
            if '"act/request"' in text or '"mind/decision"' in text or '"act/progress"' in text:
                try:
                    one = json.loads(text)
                    yield one["at"], one["t"], one["b"]
                except (ValueError, KeyError, TypeError):
                    continue


def pages(folder):
    """[(when, the words of the remark, why)], each once: what a step's newest page tells of a remark that was let go."""
    parts, out, told = {}, [], set()
    for row in with_me.rows(folder):
        if row.get("what") == "part":
            parts[row["is"]] = row["text"]
        elif row.get("what") == "asked" and row.get("by") == "stream":
            messages = with_me.of(row, "words", "messages") or []
            newest = with_me.told(messages[-1].get("content"), parts) if messages and isinstance(messages[-1], dict) else None
            for words, why in LET_GO.findall(newest or ""):
                # The same line may stand on two pages, where the first of them failed.
                if (words, why, row["at_ms"] // 60_000) not in told:
                    told |= {(words, why, row["at_ms"] // 60_000), (words, why, row["at_ms"] // 60_000 + 1)}
                    out.append((row["at_ms"], words, why))
    return out


def plain(words):
    return " ".join(re.findall(r"\w+", words.lower()))


def kept(told, gone, codes=NO_ROOM):
    """[{how, for how long, tries}] of each wish that was kept."""
    wishes, spoken = {}, {}
    for at, topic, body in sorted(told, key=lambda one: one[0]):
        if topic == "act/request":
            action = body.get("action") or {}
            if body.get("from") == "thought" and action.get("kind") == "talk" and not action.get("answers") and not body.get("asked_by"):
                one = wishes.setdefault(AGAIN.sub("", body["id"]), {"words": plain(str(action.get("what") or "")), "codes": [], "tries": 0, "heard": None, "asked": []})
                one["tries"] += 1
                one["asked"].append(at)
        elif topic == "mind/decision":
            root = AGAIN.sub("", str(body.get("cause_id")))
            for name in body.get("says") or []:
                spoken[name] = root
            if body.get("cause") == "moment" and body.get("quiet") and root in wishes:
                wishes[root]["codes"].append((at, body["quiet"]))
        elif topic == "act/progress" and body.get("kind") == "speech":
            root = next((AGAIN.sub("", str(name)) for name in (spoken.get(body.get("id")), body.get("id"), spoken.get(body.get("cause")), body.get("cause")) if name and AGAIN.sub("", str(name)) in wishes), None)
            if root and body.get("status") == "started":
                wishes[root]["heard"] = wishes[root]["heard"] or at
            elif root and body.get("why") and body.get("status") != "done" and (not wishes[root]["codes"] or wishes[root]["codes"][-1][1] != body["why"]):
                wishes[root]["codes"].append((at, body["why"]))
    held = sorted((at, root) for root, one in wishes.items() for at, code in one["codes"] if code in codes)
    out, gone = [], list(gone)
    for root, one in sorted(wishes.items(), key=lambda pair: pair[1]["codes"][0][0] if pair[1]["codes"] else 0):
        first = next((at for at, code in one["codes"] if code in codes), None)
        if first is None:
            continue
        last_at, last = one["codes"][-1]
        why = next((line for line in gone if first <= line[0] <= last_at + LATER and plain(line[1]) == one["words"]), None)
        newer = next(((at, other) for at, other in held if other != root and at > last_at), None)
        if one["heard"] and one["heard"] > first:
            how, end = "heard", one["heard"]
        elif why:
            gone.remove(why)
            how, end = f"let go: {why[2]}", why[0]
        elif last not in codes:
            how, end = f"its voice said no at a later try: {last}", last_at
        elif newer and newer[0] - last_at <= LATER:
            how, end = TAKEN, newer[0]
        else:
            how, end = UNKNOWN, last_at
        out.append({"root": root, "words": what_it_sees.bag(one["words"]), "by": newer[1] if how == TAKEN else None, "at": first, "how": how, "s": (end - first) / 1000, "again": one["tries"] - 1, "no room": sum(code in codes for _, code in one["codes"]), "noes": [at for at, code in one["codes"] if code in codes], "asked": one["asked"], "last": None if last in codes else last, "gave way": last in GAVE_WAY})
    return out


def places(found):
    """The program keeps one remark, so each hands its place to the next until one of them ends."""
    by, heirs = {one["root"]: one for one in found}, {one["by"] for one in found}
    rows = []
    for one in found:
        if one["root"] in heirs:
            continue
        row = [one]
        while row[-1]["by"] in by and by[row[-1]["by"]] not in row:
            row.append(by[row[-1]["by"]])
        rows.append(row)
    return rows


def through(found):
    """Those rows of places, and whether the next was about the same."""
    rows = places(found)
    pairs = [(a, b) for row in rows for a, b in zip(row, row[1:])]
    same = sum(what_it_sees.alike(a["words"], b["words"]) for a, b in pairs)
    lost = sum(not any(what_it_sees.alike(one["words"], other["words"]) for other in row[n + 1:]) for row in rows for n, one in enumerate(row[:-1]))
    print(f"\n{len(found)} remarks, one behind the other in {len(rows)} places kept. The one that took the place was about the same in {same} of {len(pairs)}; {lost} of {len(pairs)} came back later in that place in no words like them")
    print("| how the place ended | places | different matters in it, in the middle | from its first remark on, s, in the middle |\n|---|---:|---:|---:|")
    each = collections.Counter(row[-1]["how"] for row in rows)
    for how, many in each.most_common():
        its = [row for row in rows if row[-1]["how"] == how]
        matters = []
        for row in its:
            different = []
            for one in row:
                if not any(what_it_sees.alike(one["words"], other) for other in different):
                    different.append(one["words"])
            matters.append(len(different))
        print(f"| {how} | {many} | {sorted(matters)[many // 2]} | {sorted((row[-1]['at'] - row[0]['at']) / 1000 + row[-1]['s'] for row in its)[many // 2]:.0f} |")
    return each, same, lost


def tell(found):
    through(found)
    not_heard = [one for one in found if one["how"] != "heard"]
    print(f"{len(found)} remarks of its own were kept, {len(found) - len(not_heard)} of them heard\n")
    print("| how it ended | remarks | kept for, s, in the middle | its voice asked again: never | once | more often |\n|---|---:|---:|---:|---:|---:|")
    each = collections.Counter(one["how"] for one in found)
    for how, many in each.most_common():
        its = [one for one in found if one["how"] == how]
        print(f"| {how} | {many} | {sorted(one['s'] for one in its)[many // 2]:.0f} | " + " | ".join(str(sum(test(one["again"]) for one in its)) for test in (lambda n: n <= 0, lambda n: n == 1, lambda n: n > 1)) + " |")
    if len(not_heard) < 20:
        print(f"\nonly {len(not_heard)} that weren't heard: no verdict")
        return None
    (how, many), = collections.Counter(one["how"] for one in not_heard).most_common(1)
    if how == UNKNOWN or 3 * each[UNKNOWN] >= len(not_heard):
        print(f"\n{UNKNOWN}: {each[UNKNOWN]} of {len(not_heard)}. This count can't tell")
        return None
    print(f"\nthe largest: {how}, {many} of {len(not_heard)}: " + ("**a third or more, so that is looked at**" if 3 * many >= len(not_heard) else "under a third, so there is no one cause"))
    return how if 3 * many >= len(not_heard) else None


def test():
    ask = lambda at, name, words: (at, "act/request", {"id": name, "from": "thought", "action": {"kind": "talk", "what": words}})
    no = lambda at, name, code: (at, "mind/decision", {"id": f"d-{at}", "cause": "moment", "cause_id": name, "quiet": code})
    said = lambda at, name: [(at, "mind/decision", {"id": f"d-{at}", "cause": "moment", "cause_id": name, "says": [f"d-{at}-s1"], "said": True}), (at + 300, "act/progress", {"id": f"d-{at}-s1", "kind": "speech", "status": "started"})]
    told = [ask(1_000, "a", "whose umbrella"), no(2_000, "a", "others_are_talking"),
            ask(20_000, "b", "the cup"), no(21_000, "b", "others_are_talking"), ask(40_000, "b-again-1", "the cup"), *said(41_000, "b-again-1"),
            ask(50_000, "c", "red lamp"), no(51_000, "c", "others_are_talking"), ask(70_000, "c-again-1", "red lamp"), no(71_000, "c-again-1", "asked_before"),
            ask(80_000, "d", "a bird"), no(81_000, "d", "on_a_call"), ask(90_000, "e", "a dog"), no(91_000, "e", "superseded"),
            ask(95_000, "f", "never kept"), no(96_000, "f", "asked_before")]
    assert len(kept(told, [])) == 4, "one that gave way was dropped by the build of the 29th"
    out = kept(told, [(9_000, "whose umbrella?", "you have spoken since")], NO_ROOM | GAVE_WAY)
    assert [one["how"] for one in out] == ["let go: you have spoken since", "heard", "its voice said no at a later try: asked_before", "a newer one took its place", "nobody can say"], out
    assert [one["again"] for one in out] == [0, 1, 1, 0, 0] and out[1]["s"] == 20.3 and tell(out) is None
    twice = [row for n, (name, words) in enumerate((("t1", "the red cup there"), ("t2", "that red cup there"), ("t3", "a bird sings"))) for row in (ask(n * 9_000, name, words), no(n * 9_000 + 1_000, name, "on_a_call"))]
    each, same, lost = through(kept(twice, [(30_000, "a bird sings", "they spoke to you")]))
    assert dict(each) == {"let go: they spoke to you": 1} and (same, lost) == (1, 1), (each, same, lost)
    many = [row for n in range(20) for row in (ask(n * 10 ** 7, f"m{n}", f"thing {n}"), no(n * 10 ** 7 + 1_000, f"m{n}", "others_are_talking"))]
    assert tell(kept(many, [(n * 10 ** 7 + 5_000, f"thing {n}", "they went before there was room for it") for n in range(20)])).startswith("let go: they went")
    assert tell(kept(many, [])) is None, "what nobody can say is no cause"
    page = lambda at, text: {"by": "stream", "id": f"s-{at}", "at_ms": at, "what": "asked", "words": {"messages": [{"role": "system", "content": {"part": "p"}}, {"role": "user", "content": text}]}}
    line = '  - 0 s ago, your act: talk ask whose umbrella that is (let go, you have spoken since)'
    with tempfile.TemporaryDirectory() as folder:
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, [{"what": "part", "is": "p", "text": "page"}, page(60_000, line), page(61_000, line), page(400_000, "nothing")])))
        assert pages(folder) == [(60_000, "ask whose umbrella that is", "you have spoken since")], pages(folder)
    print("ok")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("--record")
    given.add_argument("--bus", nargs="+")
    given.add_argument("--day", default="2026-12-29")
    given.add_argument("--span", action="append", default=[], help="HH:MM-HH:MM; added up")
    given.add_argument("--gave-way", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=with_me.ZONE).timestamp() * 1000
    spans = [[ms(clock) for clock in span.split("-")] for span in given.span or ["00:00-23:59"]]
    bus, all_gone, codes, found = [one for name in given.bus for one in of_the_bus(name)], pages(given.record), NO_ROOM | GAVE_WAY if given.gave_way else NO_ROOM, []
    for since, until in spans:
        told = [one for one in bus if since <= one[0] <= until]
        gone = [one for one in all_gone if since <= one[0] <= until + LATER]
        print(f"{len(told)} lines of the bus; {len(gone)} times a page told that a remark was let go: " + (" · ".join(f"{why} {many}" for why, many in collections.Counter(one[2] for one in gone).most_common()) or "none"))
        found += kept(told, gone, codes)
    print()
    return tell(found)


if __name__ == "__main__":
    main()
