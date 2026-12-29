#!/usr/bin/env python3
"""It spoke up by itself while others were talking: did the ear know by then? No model is asked, nothing is written.

    python3 -B broke_in.py FILE_OR_FOLDER...        a day's record, as a_word_in.py reads it
    python3 -B broke_in.py --test

a_word_in.py (Mirror PM) says of what it said by itself how often it began where there was no room (its row b). This one takes exactly those that began into somebody's line or right behind it, and lays
the ear's own report beside each (`hearing/turn`, told ten times a second while a line is open; `hearing/line`, what was read of it later). By that they fall apart:

| | whose fault |
|---|---|
| the ear had told of somebody, who was speaking as it began | the desk's: it began over a voice it was told of. *Known for under half a second: hardly anybody's* |
| the same, in a pause of theirs | the desk's, by its rule for a pause |
| told of only after it had begun, within half a second | two began at once, or the ear was late: from outside that's one thing |
| the line never had a word | no breach: a sound in the room, and the world took it for a line |
| nobody's line open, somebody had just ended | the gap was short |

It prints counts and seconds: no word, no id, no time of day. No bar: it says where the eleven of the 28th come from, before anybody builds."""
import collections
import json
import os
import statistics
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import a_word_in

TURN, LINE = "hearing/turn", "hearing/line"
# A line is told every 100 ms while it's open: one not told for this long is over, whether its end was recorded or not.
OPEN = 500
KINDS = ("told of somebody speaking", "told of somebody in a pause", "told of only after it had begun", "a line without a word", "right behind somebody", "not to be told apart")


def lines_of(found):
    """Each line of the ear: when it was told of, in what state, and whether it had any words."""
    there = collections.defaultdict(lambda: {"told": [], "words": None})
    for at, topic, body in found:
        if topic == TURN and body.get("line"):
            one = there[body["line"]]
            one["told"].append((at, body.get("state")))
            if body.get("words") is not None:
                one["words"] = body["words"]
        elif topic == LINE and body.get("line"):
            # Said again and again while it's open: that it has none, its last one alone can say.
            if (body.get("words") or "").strip():
                there[body["line"]]["words"] = True
            elif body.get("final"):
                there[body["line"]]["words"] = False
    return there


def kind(start, lines):
    """(what it was, how long the ear had told of them by then, in ms)."""
    now = []
    for one in lines.values():
        before = [(at, state) for at, state in one["told"] if at <= start]
        after = [at for at, state in one["told"] if at > start and state != "ended"]
        if before and before[-1][1] != "ended" and start - before[-1][0] <= OPEN:
            now.append((before[0][0], before[-1][1], one["words"]))
        elif not before and after and after[0] - start <= OPEN and one["words"] is not False:
            now.append((after[0], "after", one["words"]))
    real = [one for one in now if one[2] is not False]
    if now and not real:
        return "a line without a word", start - min(now)[0]
    for name, states in (("told of somebody speaking", ("speaking", "resumed", "goes_on")), ("told of somebody in a pause", ("pausing",))):
        its = [first for first, state, _ in real if state in states]
        if its:
            return name, start - min(its)
    if real:
        return "told of only after it had begun", start - min(real)[0]
    ended = [at for one in lines.values() if one["words"] is not False for at, state in one["told"] if state == "ended" and at <= start]
    if ended and start - max(ended) <= a_word_in.QUIET:
        return "right behind somebody", start - max(ended)
    return "not to be told apart", None


def tell(found):
    lines = lines_of(found)
    heard = [one for one in a_word_in.matters(found) if not one["before"] and not one["turned"] and one["heard"] and one["start"] and one["began in"] != a_word_in.DARK]
    into = [one for one in heard if one["began in"] == a_word_in.TALK]
    out = collections.defaultdict(list)
    for one in into:
        name, ms = kind(one["heard"], lines)
        out[name].append((ms, one["against"]))
    print(f"{len(heard)} things said by itself whose start is in the record; {len(into)} began where others had the word, as a_word_in.py has it.\n")
    print("| as it began | how many | for how long, in the middle | what stood against it by the world |\n|---|---:|---:|---|")
    for name in KINDS:
        if out[name]:
            known = [ms / 1000 for ms, _ in out[name] if ms is not None]
            print(f"| {name}{f', {sum(ms < 0.5 for ms in known)} of them for under half a second' if name == KINDS[0] else ''} | {len(out[name])} | {f'{statistics.median(known):.1f} s ({min(known):.1f} to {max(known):.1f})' if known else '-'} | "
                  + ", ".join(f"{why} {n}" for why, n in collections.Counter(why for _, why in out[name]).most_common()) + " |")
    clear = [one for one in heard if one["began in"] == a_word_in.ROOM]
    also = collections.Counter(kind(one["heard"], lines)[0] for one in clear)
    print(f"\nThe other way round, of the {len(clear)} that had room by the world: " + (", ".join(f"{name} {n}" for name, n in also.most_common() if name != "not to be told apart") or "none began over somebody by the ear's report") + ".")
    return {name: len(out[name]) for name in KINDS if out[name]}


def main(argv):
    if argv == ["--test"]:
        return test()
    if not argv:
        sys.exit(__doc__)
    a_word_in.TOPICS = (*a_word_in.TOPICS, TURN, LINE)
    files = [os.path.join(one, name) for one in argv if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name and not name.startswith("day.")] + [one for one in argv if os.path.isfile(one)]
    found = a_word_in.rows(files)
    if not any(topic == TURN for _, topic, _ in found):
        sys.exit("no hearing/turn in it: nothing is shown")
    return tell(found)


def test():
    turn = lambda line, begin, end, state="speaking", **more: [(at, TURN, {"line": line, "state": state, **more}) for at in range(begin, end, 100)]
    over = lambda line, at: [(at, TURN, {"line": line, "state": "ended"})]
    words = lambda line, at, said, final=True: [(at, LINE, {"line": line, "final": final, "called": {}, "words": said})]
    for rows, want in ((turn("a", 5_000, 12_000) + over("a", 12_000) + words("a", 12_300, "x"), (KINDS[0], 5_000)), (turn("a", 9_700, 12_000), (KINDS[0], 300)),
                       (turn("a", 5_000, 9_000) + turn("a", 9_000, 12_000, "pausing"), (KINDS[1], 5_000)), (turn("a", 10_300, 12_000), (KINDS[2], -300)), (turn("a", 11_000, 12_000), (KINDS[5], None)),
                       (turn("a", 5_000, 12_000) + words("a", 12_300, " "), (KINDS[3], 5_000)), (turn("a", 5_000, 12_000, words=False), (KINDS[3], 5_000)),
                       (turn("a", 5_000, 12_000) + words("a", 8_000, None, final=False), (KINDS[0], 5_000)),
                       # Nobody's sound beside somebody: somebody counts.
                       (turn("a", 5_000, 12_000) + words("a", 12_300, "") + turn("b", 8_000, 12_000), (KINDS[0], 2_000)),
                       (turn("a", 5_000, 8_500) + over("a", 8_500), (KINDS[4], 1_500)), (turn("a", 1_000, 5_000) + over("a", 5_000), (KINDS[5], None)), (turn("a", 1_000, 5_000), (KINDS[5], None))):
        assert kind(10_000, lines_of(sorted(rows, key=lambda row: row[0]))) == want, (rows[0], want, kind(10_000, lines_of(rows)))
    # Through a file, as the bus writes it: one said into somebody's line, one with room.
    world = lambda begin, end, **more: [(at, "world/state", {"here": {"someone": True, "since_us": 7}, "watching_s": 60, **more}) for at in range(begin, end, 500)]
    def said(at, name, what):
        return [(at, "act/request", {"id": name, "from": "thought", "action": {"kind": "talk", "what": what}}), (at + 100, "mind/decision", {"cause_id": name, "says": [f"d-{name}"]}),
                (at + 600, "act/progress", {"id": f"d-{name}", "status": "started", "kind": "speech"}), (at + 2_000, "act/progress", {"id": f"d-{name}", "status": "done", "kind": "speech", "heard": 9})]
    found = world(0, 20_000, turn={"state": "speaking"}) + world(20_000, 90_000) + said(9_400, "a", "whose umbrella") + said(40_000, "b", "green tea") + turn("l", 6_000, 12_000)
    with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as file:
        for at, topic, body in sorted(found, key=lambda row: row[0]):
            print(json.dumps({"t": topic, "at": at, "b": body}), file=file)
        file.flush()
        assert main([file.name]) == {KINDS[0]: 1}
    print("ok")


if __name__ == "__main__":
    main(sys.argv[1:])
