#!/usr/bin/env python3
"""Somebody calls beside others. From then on the better reader hears that line live (`since_name`), and at each pause the whole line goes to the very same reader once more as a recording. What are the recordings good for there? (Hearing, #13331, 8243575651)

    python3 -B -I better_beside.py BUS...      a day's folder, or a list's `lamp` folder; hearing/line hearing/turn call/pause call/verdict; no model, no word printed
    python3 -B -I better_beside.py --test

Counted are lines with at least one message by the live hearing. Of the recordings only those are on the bus that were there in time (`again: better`, not final).
  the same       what stands behind the name's last "lamp" is, to the letter, what the live hearing had last
  other words    it isn't; *which of the two was right nobody can say from here*
  no name        the recording has no "lamp"
  none to hold   the live hearing had told nothing yet
And the price, should none be begun at a pause any more: how the line ended. Cut out with the caller's words (`theirs`), no whole reading is waited for; else the line's better words come behind its end, today with what was begun at the last pause.
**Bar, set before any run:** other words, or a recording where the live hearing had nothing, in fewer than one line in ten, and nine lines in ten cut out or read within a second of today's middle: then none needs to be begun while the live hearing runs.
Missed: one at a time instead. Under 20 such lines: no verdict."""
import collections, os, statistics, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "told_as_finished"))
import changed, why_it_took_them

TOPICS = ("hearing/line", "hearing/turn", "call/pause", "call/verdict")
KINDS = ("the same", "other words", "no name", "none to hold")
bare = lambda text: ["".join(one for one in word.lower() if one.isalnum()) for word in (text or "").split()]


def behind(text):
    words = [word for word in bare(text) if word]
    return words[len(words) - words[::-1].index("lamp"):] if "lamp" in words else None


def lay_out(bus):
    lines = collections.defaultdict(lambda: {"live": None, "asked": 0, "kinds": [], "over": None, "better": None, "cut": False, "called": False})
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        if not body.get("line"):
            continue
        one = lines[body["line"]]
        if topic == "hearing/line":
            if body.get("since_name"):
                one["live"], one["asked"] = body.get("words") or "", one["asked"] + 1
            elif body.get("again") == "better":
                if body.get("final"):
                    one["better"] = one["better"] or at
                elif one["over"] is None:
                    its = behind(body.get("words"))
                    held = None if one["live"] is None else behind(one["live"])
                    one["kinds"].append("no name" if its is None else "none to hold" if held is None else "the same" if its == held else "other words")
        elif topic == "hearing/turn" and body.get("state") == "ended":
            one["over"] = one["over"] or at
        elif topic == "call/pause" and body.get("finished") == "yes" and body.get("theirs") and one["over"] is None:
            one["cut"] = True
        elif topic == "call/verdict" and body.get("settled"):
            one["called"] = bool((body.get("called") or {}).get("open"))
    return [one for one in lines.values() if one["asked"]]


def report(lines, out=print):
    called = [one for one in lines if one["called"]]
    out(f"{len(lines)} lines with the live hearing in them, {len(called)} of them the lamp's in the end; asked whose words, a line: the middle {statistics.median(one['asked'] for one in lines) if lines else 0:g}, the most {max((one['asked'] for one in lines), default=0)}\n")
    kinds = collections.Counter(kind for one in lines for kind in one["kinds"])
    out("| a recording that was there in time | of them | in lines |\n|---|---:|---:|")
    for kind in KINDS:
        out(f"| {kind} | {kinds[kind]} | {sum(kind in one['kinds'] for one in lines)} |")
    out(f"\nlines in which not one was there in time: {sum(not one['kinds'] for one in lines)}")
    cut = sum(one["cut"] for one in lines)
    waits = sorted(one["better"] - one["over"] for one in lines if not one["cut"] and one["better"] and one["over"])
    out(f"cut out with the caller's words: {cut}; not cut, and read whole behind the end: {len(waits)}" + (f", after ms: middle {statistics.median(waits):.0f}, nine in ten {waits[int(len(waits) * 0.9)]:.0f}" if waits else "") + f"; neither: {len(lines) - cut - len(waits)}")
    if len(lines) < 20:
        return out(f"\n**under 20 lines: no verdict ({len(lines)})**")
    needed = sum(any(kind in ("other words", "none to hold") for kind in one["kinds"]) for one in lines)
    middle = statistics.median(waits) if waits else 0
    soon = cut + sum(wait <= middle + 1_000 for wait in waits)
    held = 10 * needed < len(lines) and 10 * soon >= 9 * (cut + len(waits))
    out(f"\n**{'none needs to be begun while the live hearing runs' if held else 'one at a time instead'}: needed in {needed} of {len(lines)}; in time behind the end {soon} of {cut + len(waits)}**")


def test():
    line = lambda at, name, words, **more: (at, "hearing/line", {"line": name, "words": words, **more})
    end = lambda at, name: (at, "hearing/turn", {"line": name, "state": "ended"})
    better, live = {"again": "better", "until_us": 1}, {"since_name": True, "until_us": 1}
    verdict = lambda at, name, is_open: (at, "call/verdict", {"line": name, "settled": True, "called": {"open": is_open}})
    rows = [line(1, "a", "so then hey lamp what's this", **live), line(2, "a", "So then. Hey, Lamp, what's this?", **better), line(3, "a", "so then hey lamp what is this", **live), line(4, "a", "Hey Lamp, what's this?", **better), end(5, "a"),
            line(1_005, "a", "Hey Lamp, what's this?", again="better", final=True), verdict(1_100, "a", True),
            line(1, "b", "a secret", **better), line(2, "b", "x hey lamp", **live), (3, "call/pause", {"line": "b", "finished": "yes", "theirs": [1, 3], "until_us": 1}), end(4, "b"), line(9, "b", "hey lamp", **better), verdict(10, "b", True),
            line(1, "c", "hey lamp", **better), line(2, "c", "hey lamp", **live), end(3, "c"),
            line(1, "d", "hey lamp and no live hearing", **better), end(2, "d")]
    lines = lay_out(rows)
    assert [one["kinds"] for one in lines] == [["the same", "other words"], ["no name"], ["none to hold"]], lines
    assert [one["cut"] for one in lines] == [False, True, False] and lines[0]["better"] - lines[0]["over"] == 1_000
    said = []
    report(lines, said.append)
    assert "under 20 lines" in said[-1] and "secret" not in "\n".join(said)
    said.clear()
    report([lines[1]] * 20 + [lines[0]], said.append)
    assert "**none needs to be begun while the live hearing runs: needed in 1 of 21; in time behind the end 21 of 21**" in said[-1], said[-1]
    report([lines[1]] * 15 + [lines[0]] * 6, said.append)
    assert "one at a time instead: needed in 6 of 21" in said[-1], said[-1]
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if not sys.argv[1:]:
        sys.exit(__doc__)
    changed.WANTED, every = TOPICS, []
    for name in sys.argv[1:]:
        rows = list(why_it_took_them.rows([name]))
        missing = set(TOPICS) - {topic for _, topic, _ in rows}
        if missing:
            print(f"{os.path.basename(name.rstrip('/'))}: no {', '.join(sorted(missing))}: NOT COUNTED")
            continue
        every += lay_out(rows)
    report(every)


if __name__ == "__main__":
    main()
