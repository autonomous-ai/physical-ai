#!/usr/bin/env python3
"""Something in an open line sounds like the lamp's name, however unsure, and from then on all of that line goes to the better reader at every breath, for as long as it's open. In the hour among people that was 199 minutes of sound, and not one
of those lines was the lamp's (Hear 2, #13331). Had the mind said by then that the words are for somebody else?

    python3 -B -I sent_for_nobody.py BUS...      a day's folder, or a list's `lamp` folder; name/heard hearing/turn hearing/line call/pause call/verdict; no model, no word printed
    python3 -B -I sent_for_nobody.py --test

A pause (`hearing/turn` pausing) behind the first such sound, or behind a verdict that calls the line, sends the line so far: from its first turn to that pause. Counted in seconds of sound, as that's what is paid for.
  said to others    `call/pause` had said `to_others` of this line, and hadn't taken it back; and nothing had called it since
Beside it what would be lost, were nothing sent there: better words told at a pause (`again: better`, not final), and lines that were the lamp's in the end though it stood at their last pause.
**Bar, set before any run:** half and more of the seconds lie behind it, and at most one in ten of the better words told, and at most one in twenty of the lamp's own lines. Then nothing is sent of a line while that stands. Missed on the seconds: it
doesn't help enough. Missed on the others: it would cost callers. Under 20 of the lamp's own lines with such a pause: the last isn't settled."""
import collections, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "told_as_finished"))
import changed, why_it_took_them

TOPICS = ("name/heard", "hearing/turn", "hearing/line", "call/pause", "call/verdict")
SURE = 0.9


def lay_out(bus):
    lines, open_ = {}, None
    for at, topic, body in sorted(bus, key=lambda row: row[0]):
        if topic == "name/heard":
            if open_:
                lines[open_]["sent"] = True
                if (body.get("score") or 0) >= SURE:
                    lines[open_].update(sure=True, others=False)
            continue
        if not body.get("line"):
            continue
        one = lines.setdefault(body["line"], {"from": at, "sent": False, "sure": False, "others": False, "state": None, "pauses": [], "better": [], "ours": False, "over": False})
        if topic == "hearing/turn":
            now = (body.get("state"), body.get("since_us"))
            if now[0] == "ended":
                one["over"], open_ = True, None if open_ == body["line"] else open_
            else:
                open_ = body["line"]
                if now[0] == "pausing" and now != one["state"] and one["sent"]:
                    one["pauses"].append(((at - one["from"]) / 1000, one["others"]))
            one["state"] = now
        elif topic == "hearing/line":
            if body.get("again") == "better" and not body.get("final") and not one["over"]:
                one["better"].append(one["others"])
        elif topic == "call/pause":
            if body.get("to_others") is not None and not one["over"]:
                one["others"] = body["to_others"]
        elif (body.get("called") or {}).get("open"):
            one["ours"] = True
            if not one["over"]:
                one.update(sent=True, others=False)
        elif body.get("settled"):
            one["ours"] = False
    return [one for one in lines.values() if one["pauses"] or one["better"]]


def report(lines, out=print):
    sent = [one for one in lines if one["pauses"]]
    whole = lambda some: sum(seconds for one in some for seconds, _ in one["pauses"])
    behind = sum(seconds for one in sent for seconds, others in one["pauses"] if others)
    out(f"{len(sent)} lines sent at {sum(len(one['pauses']) for one in sent)} pauses, {whole(sent) / 60:.1f} minutes of sound\n")
    out("| the line was | lines | pauses | minutes | of 100 |\n|---|---:|---:|---:|---:|")
    for name, some in (("the lamp's in the end", [one for one in sent if one["ours"]]), ("somebody else's, its name sure in it", [one for one in sent if not one["ours"] and one["sure"]]), ("somebody else's, only a sign of it", [one for one in sent if not one["ours"] and not one["sure"]])):
        out(f"| {name} | {len(some)} | {sum(len(one['pauses']) for one in some)} | {whole(some) / 60:.1f} | {100 * whole(some) / (whole(sent) or 1):.0f} |")
    better = [others for one in lines for others in one["better"]]
    ours = [one for one in sent if one["ours"]]
    lost = sum(one["pauses"][-1][1] for one in ours)
    out(f"\nbehind \"said to others\": {behind / 60:.1f} minutes, **{100 * behind / (whole(sent) or 1):.0f} of 100** · better words told there {sum(better)} of {len(better)} · the lamp's own lines with it at their last pause {lost} of {len(ours)}")
    helps, words, callers = 2 * behind >= whole(sent) > 0, 10 * sum(better) <= len(better), 20 * lost <= len(ours)
    out("\n**" + ("doesn't help enough" if not helps else "would cost callers" if not (words and callers) else "nothing need be sent of a line while that stands" + ("; under 20 of its own lines, so what callers lose isn't settled" if len(ours) < 20 else "")) + "**")


def test():
    turn = lambda at, name, state, since=0: (at, "hearing/turn", {"line": name, "state": state, "since_us": since})
    name = lambda at, score: (at, "name/heard", {"score": score})
    others = lambda at, line, said: (at, "call/pause", {"line": line, "to_others": said, "finished": "not_known"})
    better = lambda at, line: (at, "hearing/line", {"line": line, "again": "better", "words": "a secret"})
    verdict = lambda at, line, is_open: (at, "call/verdict", {"line": line, "settled": True, "called": {"open": is_open}})
    rows = [turn(0, "a", "speaking"), turn(1_000, "a", "pausing", 1), name(1_500, 0.6), turn(2_000, "a", "pausing", 2), turn(2_050, "a", "pausing", 2), others(3_000, "a", True), turn(4_000, "a", "pausing", 4), turn(6_000, "a", "pausing", 6),
            better(6_100, "a"), turn(7_000, "a", "ended"), others(7_100, "a", True), verdict(8_000, "a", False),
            turn(10_000, "b", "speaking"), others(11_000, "b", True), name(12_000, 0.95), turn(13_000, "b", "pausing", 13), better(13_500, "b"), turn(14_000, "b", "ended"), verdict(14_100, "b", True)]
    a, b = lay_out(rows)
    assert a["pauses"] == [(2.0, False), (4.0, True), (6.0, True)] and a["better"] == [True] and not a["ours"] and not a["sure"], a
    # Its name sure in it takes back what was said of the words before.
    assert b["pauses"] == [(3.0, False)] and b["better"] == [False] and b["ours"] and b["sure"], b
    said = []
    report([{**a, "better": []}] + [b] * 20, said.append)
    assert "doesn't help enough" in said[-1] and "secret" not in "\n".join(said), said
    report([{**a, "better": []}] * 20 + [b] * 20, said.append)
    assert said[-1] == "\n**nothing need be sent of a line while that stands**" and "| somebody else's, only a sign of it | 20 | 60 | 4.0 | 80 |" in said, said
    report([a] * 20 + [b] * 5, said.append)
    assert "would cost callers" in said[-1]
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
