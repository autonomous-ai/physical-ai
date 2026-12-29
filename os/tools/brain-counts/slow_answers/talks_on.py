#!/usr/bin/env python3
"""Somebody asks the lamp, is done, and others talk on in the same line. What did the lamp know as they were done, and what kept the line open?

    python3 -B talks_on.py [--from HH:MM] [--to HH:MM] RUN...        RUN as slow.py reads it
    python3 -B talks_on.py --test

It prints counts, clocks, times, codes and the ends of line ids: no word anybody said.

Every line that was settled as for the lamp and in which another voice became known, answered aloud or not. Whoever asked was done at their last pause with words before
that; a question of whose the words are (`since_name`) is no pause. Each line goes to the first of these that is so:
  no pause     no pause of theirs was told before the other voice was known, so nobody can say from the record when they were done: counted, and in no share
  cut out      `call/pause` gave their words out of the line (`theirs`, or `others_follow`), so the lamp knew, and what is left is how soon
  quick        somebody spoke on before the first answer to that pause was there: no answer could have ended the line in time
  held open    the last answer to that pause was "no": the judge took them to be in the middle
  not said     the pause had no answer but `asked` or `not_known`
  not ended    the last answer was "yes", in time, and the line went on all the same
"Kept": from their last pause to the line's last sound. "Quiet": from that pause to the next sound in the line.

Set before the first run: only lines kept over 1 s count, ten at least, else it says "too few" and the lines are read one by one. The largest group is the cause only
with half of them or more; else there is no one cause, and it says so.

"Called": from that pause to the first thing that made the line the lamp's, a sure hearing of its name in it or an open `call/verdict`, whichever came first. **Where that came
after the pause by more than the 2 s a judge takes, nobody had called yet, as far as anybody could know: the pause may be somebody else's, and "kept" is no wait of an asker.**
Those lines are told apart, "called later", and are in no other row. Only of lines called by the name: one that is the lamp's by its words is judged when it is over, so there the moment says nothing.

Below it, of the lines that were "cut out" and kept over 1 s: the lamp knew, so what became of it? By the ear's own way (`called_beside.rs`), the first that is so:
  no name      no sure hearing of the name (`name/heard`) in the line by the first `others_follow`, and no question of whose the words are after it: the ear begins
               its cutting at the name, so with none it has nowhere to begin
  not asked    the name was heard, and nobody was asked whose the words are after the lamp knew
  no answer    that was asked, and no `theirs` came
  late         `theirs` came: how long after the lamp knew, and how long the line went on after it
Set before this table's first run: half of them or more in one row is where to look, as there are fewer than ten; it is no cause proven, only a test to be written."""
import argparse
import bisect
import collections
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import slow

slow.WANTED += ("call/pause", "name/heard")
ITS_NAME = 0.9  # NameHeard::ITS_NAME
WAYS = ("no name", "not asked", "no answer", "late")
GROUPS = ("called later", "cut out", "quick", "held open", "not said", "not ended")
KEPT_MS, ENOUGH, CALLED_MS = 1_000, 10, 2_000


def lay_out(told):
    told = sorted(told, key=lambda one: one[0])
    clocks = [(at, at * 1000 - body["at_us"]) for at, topic, body in told if topic in ("call/verdict", "act/progress", "call/pause") and body.get("at_us")]
    times = [at for at, _ in clocks]

    def wall(us, near):
        here = bisect.bisect(times, near)
        some = sorted(clock for _, clock in clocks[max(0, here - 10):here + 10])
        return (us + some[len(some) // 2]) / 1000

    if not clocks:
        return []
    lines = collections.defaultdict(lambda: {"pauses": {}, "answers": collections.defaultdict(list), "cut": [], "theirs": [], "called": None, "whose": [], "why": None, "start": None, "other": None, "end": None, "open": False, "sounds": []})
    names = [at - body.get("ago_ms", 0) for at, topic, body in told if topic == "name/heard" and body.get("score", 0) >= ITS_NAME]
    for at, topic, body in told:
        name = body.get("line")
        if not name or topic not in ("hearing/line", "hearing/turn", "call/pause", "call/verdict"):
            continue
        line = lines[name]
        if topic == "hearing/turn":
            if body["state"] in ("speaking", "resumed", "goes_on"):
                line["sounds"].append(at)
        elif topic == "call/verdict":
            if body["called"]["open"]:
                line["called"] = line["called"] or at
            if body.get("settled"):
                line["why"] = body["called"].get("why") or line["why"]
            line["open"] |= bool(body.get("settled") and body["called"]["open"])
        elif topic == "call/pause":
            line["answers"][body["until_us"]].append((at, body["finished"]))
            if body.get("theirs") or body.get("others_follow"):
                line["cut"].append(at)
                if body.get("theirs"):
                    line["theirs"].append(at)
                line["other"] = line["other"] or at
        elif body.get("final"):
            line["start"] = wall(body["start_us"], at)
            if line["end"] is None and body.get("sound"):
                line["end"] = wall(body["start_us"] + body["sound"]["for_ms"] * 1000, at)
        else:
            if body.get("since_name"):
                line["whose"].append(at)
            if body.get("another_voice"):
                line["other"] = line["other"] or at
            if body.get("until_us") and not body.get("since_name") and (body.get("words") or "").strip():
                line["pauses"].setdefault(body["until_us"], at)
    out = []
    for name, line in lines.items():
        if not line["open"] or line["other"] is None or line["end"] is None:
            continue
        before = [(us, at) for us, at in line["pauses"].items() if at < line["other"]]
        one = {"line": name, "at": line["end"], "group": "no pause", "kept": None, "quiet": None, "answered": None, "cut": None}
        if before:
            us, told_at = max(before)
            own = min(wall(us, told_at), line["end"])
            answers = [(at, said) for at, said in line["answers"][us] if said != "asked"]
            real = [(at, said) for at, said in answers if said != "not_known"]
            on = next((at for at in line["sounds"] if at > told_at), None)
            cut = next((at for at in line["cut"] if at >= own), None)
            one |= {"at": own, "kept": line["end"] - own, "quiet": on and on - own, "answered": answers[0][0] - own if answers else None, "cut": cut and cut - own}
            one["group"] = ("cut out" if cut else "not said" if not real else "quick" if on and on < real[0][0] else "held open" if real[-1][1] == "no" else "not ended")
            by_name = next((at for at in names if line["start"] - 2_000 <= at <= line["end"] + 500), None)
            called = min(at for at in (by_name, line["called"]) if at is not None)
            one["called"], one["named"] = called - own, by_name and by_name - own
            if called - own > CALLED_MS and line["why"] == "name":
                one["group"] = "called later"
            if one["group"] == "cut out":
                asked, theirs = [at for at in line["whose"] if at >= cut - 1_000], next((at for at in line["theirs"] if at >= cut), None)
                named = any(line["start"] - 2_000 <= at <= cut for at in names)
                one |= {"way": "late" if theirs else "no answer" if asked else "not asked" if named else "no name", "why": line["why"], "asked": len(asked),
                        "theirs": theirs and theirs - cut, "after": theirs and line["end"] - theirs}
        out.append(one)
    return sorted(out, key=lambda one: one["at"])


def tell(some):
    s = lambda ms: "-" if ms is None else f"{ms / 1000:.1f}"
    known = [one for one in some if one["kept"] is not None]
    long_ = [one for one in known if one["kept"] > KEPT_MS]
    out = [f"{len(some)} lines for the lamp with another voice in them; no pause of theirs told before it: {len(some) - len(known)}; kept over 1 s: {len(long_)}", "",
           "| | lines | kept over 1 s | kept: middle, s | the longest | quiet: middle | first answer: middle | cut out after: middle |", "|---|---:|---:|---:|---:|---:|---:|---:|"]
    for group in GROUPS:
        these = [one for one in known if one["group"] == group]
        mid = lambda what: s(slow.middle([one[what] for one in these if one[what] is not None])) if any(one[what] is not None for one in these) else "-"
        out.append(f"| {group} | {len(these)} | {sum(one in long_ for one in these)} | {mid('kept')} | {s(max((one['kept'] for one in these), default=None))} | {mid('quiet')} | {mid('answered')} | {mid('cut')} |")
    group, most = collections.Counter(one["group"] for one in long_).most_common(1)[0] if long_ else ("", 0)
    out += ["", f"too few: {len(long_)} kept over 1 s, {ENOUGH} wanted; read them one by one" if len(long_) < ENOUGH else
            f"the cause: {group}, {most} of {len(long_)}" if 2 * most >= len(long_) else f"no one cause: the largest is {group}, {most} of {len(long_)}", ""]
    for one in sorted(long_, key=lambda one: -one["kept"]):
        out.append(f"  {slow.clock(one['at'])}  kept {s(one['kept'])}  {one['group']}: quiet {s(one['quiet'])}, first answer {s(one['answered'])}, cut out {s(one['cut'])}, called {s(one['called'])}, its name heard {s(one['named'])}   {one['line'][-14:]}")
    knew = [one for one in long_ if one["group"] == "cut out"]
    out += ["", f"## the lamp knew, and the line went on: {len(knew)}", "", "| | lines | called by |", "|---|---:|---|"]
    for way in WAYS:
        these = [one for one in knew if one["way"] == way]
        out.append(f"| {way} | {len(these)} | {', '.join(f'{why} {n}' for why, n in collections.Counter(one['why'] for one in these).most_common())} |")
    out.append("")
    for one in sorted(knew, key=lambda one: -one["kept"]):
        out.append(f"  {slow.clock(one['at'])}  kept {s(one['kept'])}  {one['way']}, called by {one['why']}: asked whose words {one['asked']} times, theirs {s(one['theirs'])} after it knew, the line {s(one['after'])} after that   {one['line'][-14:]}")
    return "\n".join(out)


def main(argv):
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args(argv)
    told = [row for run in args.runs for row in slow.rows(run) if args.begins <= slow.clock(row[0])[:5] < args.ends]
    print(f"`name/heard` in the record: {sum(topic == 'name/heard' for _, topic, _ in told)} (with none, `no name` says nothing)\n")
    print(tell(lay_out(told)))


def test():
    base = 1_798_000_000_000
    us = lambda ms: ms * 1000
    row = lambda at, topic, **body: (base + at, topic, body)

    def line(name, t, answers, on, other=True, open_=True, extra=()):
        """Asks from t to t + 2,000, told at 2,300; others from `on` to t + 9,000, known at 5,000 as a question of whose words they are."""
        told = [*([row(t + 2_600, "call/verdict", line=name, settled=False, called={"open": True}, at_us=us(t + 2_600))] if name != "m" else []),
                row(t + 2_300, "hearing/line", line=name, final=False, start_us=us(t), words="w", until_us=us(t + 2_000)),
                *[row(t + at, "call/pause", line=name, until_us=us(t + 2_000), finished=said, at_us=us(t + at)) for at, said in answers],
                *[row(at, "hearing/turn", line=name, state="speaking") for at in range(t + on, t + 9_000, 100)],
                row(t + 9_500, "hearing/line", line=name, final=True, start_us=us(t), words="w", sound={"for_ms": 9_000}),
                row(t + 9_700, "call/verdict", line=name, settled=True, called={"open": open_}, at_us=us(t + 9_700)), *extra]
        if other:
            told.append(row(t + 5_000, "hearing/line", line=name, final=False, start_us=us(t), words="w w", until_us=us(t + 4_900), since_name=True, another_voice=True))
        return told

    cases = {
        "cut out": line("a", 10_000, [(2_400, "asked"), (2_900, "no")], 4_000, extra=[row(16_000, "call/pause", line="a", until_us=us(14_900), finished="yes", theirs=[0, 1], at_us=us(16_000))]),
        "quick": line("b", 30_000, [(2_400, "asked"), (2_900, "yes")], 2_600),
        "held open": line("c", 50_000, [(2_900, "no")], 4_000),
        "not said": line("d", 70_000, [(2_400, "asked"), (2_900, "not_known")], 4_000),
        "not ended": line("e", 90_000, [(2_700, "no"), (3_500, "yes")], 4_000),
    }
    # Not for the lamp; nobody else in it; and one whose own pause was never told.
    beside = line("f", 110_000, [], 4_000, open_=False) + line("g", 130_000, [], 4_000, other=False) + [one for one in line("h", 150_000, [], 4_000) if one[2].get("until_us") != us(152_000)]
    said = lay_out([one for told in cases.values() for one in told] + beside)
    assert [one["group"] for one in said] == [*cases, "no pause"], said
    assert all(round(one["kept"]) == 7_000 for one in said[:-1]) and [round(one["quiet"]) for one in said[:-1]] == [2_000, 600, 2_000, 2_000, 2_000], said
    assert round(said[0]["cut"]) == 4_000 and round(said[1]["answered"]) == 900
    assert "too few: 5" in tell(said) and "w w" not in tell(said)
    # What became of it: each of the four, known at 2,900 by the words.
    follows = lambda name, t: row(t + 2_900, "call/pause", line=name, until_us=us(t + 2_000), finished="no", others_follow=True, at_us=us(t + 2_900))
    heard = lambda t: row(t + 700, "name/heard", hearing=1, score=0.95, ago_ms=200)
    theirs = lambda name, t: row(t + 5_600, "call/pause", line=name, until_us=us(t + 4_900), finished="yes", theirs=[0, 1], at_us=us(t + 5_600))
    knew = lay_out(line("i", 10_000, [], 4_000, other=False, extra=[follows("i", 10_000)]) + line("j", 30_000, [], 4_000, other=False, extra=[follows("j", 30_000), heard(30_000)])
                   + line("k", 50_000, [], 4_000, extra=[follows("k", 50_000), heard(50_000)]) + line("l", 70_000, [], 4_000, extra=[follows("l", 70_000), heard(70_000), theirs("l", 70_000)]))
    assert [one["way"] for one in knew] == list(WAYS), knew
    assert (round(knew[3]["theirs"]), round(knew[3]["after"])) == (2_700, 3_400), knew[3]
    # Called only at the end of it: the pause was somebody else's.
    by_its_name = row(19_800, "call/verdict", line="m", settled=True, called={"open": True, "why": "name"}, at_us=us(19_800))
    late = lay_out([one for one in line("m", 10_000, [], 4_000, extra=[by_its_name, follows("m", 10_000), row(17_000, "name/heard", hearing=1, score=0.95, ago_ms=200)])])
    assert (late[0]["group"], round(late[0]["named"])) == ("called later", 4_800), late
    many = lambda *groups: tell([dict(said[0], group=group, way="late", line=f"{n}") for n, group in enumerate(groups)])
    assert "the cause: quick, 5 of 10" in many(*["quick"] * 5, *["held open"] * 3, *["cut out"] * 2)
    assert "no one cause: the largest is quick, 4 of 10" in many(*["quick"] * 4, *["held open"] * 3, *["cut out"] * 3)
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
