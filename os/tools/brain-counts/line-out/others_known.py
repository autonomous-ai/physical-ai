#!/usr/bin/env python3
"""At each breath in a called line all of it goes to the better reader, and is given up as somebody speaks on. In a quiet room that recording brings the better words at the pause, so it can't simply go. Beside others it brings nothing. Does the
ear know by then which of the two it is? (the PM's 17 readings, #13331, 8243395965, 2)

    python3 -B -I others_known.py BUS...      a day's folder, or a list's `lamp` folder; hearing/line hearing/turn call/pause call/verdict; no model, no word printed
    python3 -B -I others_known.py --test

Counted are pauses (`hearing/turn` pausing) of lines in which the live hearing told something, from that on. Known by then:
  another voice     `another_voice`: whoever speaks now sounds like somebody else than whoever called
  others' words     the mind said so at a pause before: `others_follow`, or `theirs`
  before the call   three words and more stood before the name as the live hearing first told of the line (a "good morning" is the caller's own): somebody was speaking already
And of the better words told at a pause (`again: better`, not final), how many came behind that: these would be lost.
**Bar, set before any run, each sign by itself and all three together:** in lines with four such pauses and more it was known at half and more of the pauses, and of all better words told at a pause at most one in ten lies behind it.
Holds one: where that is known, no recording is begun. Holds none: the ear can't tell, and nothing is built by it. Under 20 lines with four pauses: no verdict."""
import collections, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "told_as_finished"))
import changed, why_it_took_them

TOPICS = ("hearing/line", "hearing/turn", "call/pause", "call/verdict")
SIGNS = ("another voice", "others' words", "before the call")
FOUR = 4


def lay_out(bus):
    lines = collections.defaultdict(lambda: {"live": False, "known": set(), "state": None, "pauses": [], "better": [], "over": False})
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        if not body.get("line"):
            continue
        one = lines[body["line"]]
        if topic == "hearing/line":
            if body.get("since_name"):
                name = body.get("name_in_line") or {}
                if not one["live"] and name.get("word", 0) > 2:
                    one["known"].add("before the call")
                one["live"] = True
                if body.get("another_voice"):
                    one["known"].add("another voice")
            elif body.get("again") == "better" and not body.get("final") and not one["over"]:
                one["better"].append(frozenset(one["known"]))
        elif topic == "hearing/turn":
            now = (body.get("state"), body.get("since_us"))
            if now[0] == "pausing" and now != one["state"] and one["live"]:
                one["pauses"].append(frozenset(one["known"]))
            one["state"], one["over"] = now, one["over"] or now[0] == "ended"
        elif topic == "call/pause" and (body.get("others_follow") or body.get("theirs")):
            one["known"].add("others' words")
    return list(lines.values())


def report(lines, out=print):
    live = [one for one in lines if one["live"]]
    long = [one for one in live if len(one["pauses"]) >= FOUR]
    pauses, better = [known for one in long for known in one["pauses"]], [known for one in lines for known in one["better"]]
    out(f"{len(live)} lines with the live hearing, {len(long)} of them with {FOUR} pauses and more behind it, {len(pauses)} pauses in these; better words told at a pause, in all lines: {len(better)}, of them in lines without the live hearing {sum(len(one['better']) for one in lines if not one['live'])}\n")
    out("| known by then | at so many of the pauses | of 100 | better words told behind it | of 100 | |\n|---|---:|---:|---:|---:|---|")
    held = []
    for name, signs in [*((sign, {sign}) for sign in SIGNS), ("any of the three", set(SIGNS))]:
        at, lost = (sum(bool(known & signs) for known in kind) for kind in (pauses, better))
        good = 2 * at >= len(pauses) > 0 and 10 * lost <= len(better)
        held += [name] * good
        out(f"| {name} | {at} | {100 * at / (len(pauses) or 1):.0f} | {lost} | {100 * lost / (len(better) or 1):.0f} | {'held' if good else 'missed'} |")
    out("\n**" + (f"under 20 lines: no verdict ({len(long)})" if len(long) < 20 else "held by: " + ", ".join(held) if held else "the ear can't tell: nothing is built by it") + "**")


def test():
    line = lambda at, name, **more: (at, "hearing/line", {"line": name, "words": "a secret", **more})
    turn = lambda at, name, state, since=0: (at, "hearing/turn", {"line": name, "state": state, "since_us": since})
    rows = [line(1, "a", since_name=True, name_in_line={"word": 0}), turn(2, "a", "pausing", 2), turn(3, "a", "pausing", 2), line(4, "a", again="better"), turn(5, "a", "resumed"), line(6, "a", since_name=True, another_voice=True),
            *(turn(10 + n, "a", "pausing", 10 + n) for n in range(3)), (20, "call/pause", {"line": "a", "others_follow": True}), turn(21, "a", "pausing", 21), line(22, "a", again="better"), turn(23, "a", "ended"), line(24, "a", again="better", final=True),
            turn(1, "b", "pausing", 1), line(2, "b", again="better"), line(1, "c", since_name=True, name_in_line={"word": 4}), line(1, "d", since_name=True, name_in_line={"word": 2}), turn(2, "d", "pausing", 2), turn(2, "c", "pausing", 2)]
    lines = lay_out(rows)
    a, b, c, d = lines
    assert d["pauses"] == [frozenset()], d
    assert [sorted(known) for known in a["pauses"]] == [[], *[["another voice"]] * 3, ["another voice", "others' words"]], a
    assert len(a["better"]) == 2 and len(b["better"]) == 1 and not b["live"] and not b["pauses"] and c["pauses"] == [{"before the call"}], lines
    said = []
    report(lines, said.append)
    assert "under 20 lines" in said[-1] and "secret" not in "\n".join(said)
    said.clear()
    report([a] * 20 + [b] * 200, said.append)
    assert "| another voice | 80 | 80 | 20 | 8 | held |" in said and "| before the call | 0 | 0 | 0 | 0 | missed |" in said and "held by: another voice, any of the three" in said[-1], said
    report([a] * 20, said.append)
    assert "can't tell" in said[-1]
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
