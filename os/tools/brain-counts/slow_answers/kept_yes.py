#!/usr/bin/env python3
"""Somebody asks the lamp, and others talk on in the same line. The mind had said of an earlier pause that they were done, and that was dropped as the line had gone on.
Were the asker's words over at the last such yes, and how much sooner would the line have been closed? (The PM's case of 18:00:53 on #13122, 29 Dec.)

  kept_yes.py --from 08:02 --to 14:53 DAY     needs hearing/line call/pause call/verdict act/progress
  kept_yes.py --test

No model; counts, clocks, seconds and the ends of line ids: no word anybody said.

Of every line that was the lamp's to the end and of which the mind said `others_follow`: the last pause before that one which had `finished: yes` by then. Closed there, as the mind
says that others follow, the line would be over that much sooner ("won": from then to the line's last sound).
Whether it's the right place: later the mind may say which words were the asker's (`theirs`, of the better reader's words). As many words as the line had at the yes, give or take
two: the same place. More: the asker had gone on, and the yes would have cut them short. Fewer: somebody had spoken before them.

**By their last pause** (Hearing's `fdfdd88106` on #13122, 8185119420): no old yes counts there. Once others follow, whoever asked is judged by the last pause before that one, anew. The same
question of place, asked of that pause: as many words as the asker's are later said to be, or were they cut short. Hearing's bar and mine: at most 1 in 10 cut short.

**What was known is let go** (Builder 4 on #13122, 8184469281): "others follow" is said once, and at the same words the mind then says "no, in the middle" again and again. How
many such noes a line had behind it with no word more, and how long it still lay open from the first of them. Set before the first run: worth keeping it where that is so in half
or more of the lines that lay open over 1 s after it was known.

Set before the first run: worth building where the yes is there in half of the lines that lay open over 1 s after the mind knew; and safe where at most 1 in 10 would be cut short,
ten at least with `theirs` told, else it says "too few", and the lines are read one by one."""
import argparse, collections, sys

import slow

slow.WANTED += ("call/pause",) if "call/pause" not in slow.WANTED else ()
SAME, OPEN_MS, ENOUGH = 2, 1_000, 10


def lay_out(told):
    told = sorted(told, key=lambda one: one[0])
    # The programs' clock begins anew with the lamp, and a day has several: each line's own is known by what was said of that very line.
    own = collections.defaultdict(list)
    for at, topic, body in told:
        if topic in ("call/verdict", "call/pause") and body.get("line") and body.get("at_us"):
            own[body["line"]].append(at * 1000 - body["at_us"])
    wall = lambda us, name: (us + sorted(own[name])[len(own[name]) // 2]) / 1000
    lines = collections.defaultdict(lambda: {"words": {}, "said": {}, "answers": [], "yes": [], "follow": None, "theirs": None, "end": None, "open": None})
    for at, topic, body in told:
        if topic not in ("hearing/line", "call/pause", "call/verdict") or not body.get("line"):
            continue
        line = lines[body["line"]]
        if topic == "call/verdict":
            line["open"] = body["called"]["open"] if body.get("settled") else line["open"]
        elif topic == "call/pause":
            line["answers"].append((at, body["until_us"], body["finished"], bool(body.get("others_follow")), bool(body.get("theirs"))))
            if body["finished"] == "yes" and not body.get("theirs"):
                line["yes"].append((body["until_us"], at))
            if body.get("others_follow") and line["follow"] is None:
                line["follow"] = (body["until_us"], at)
            if body.get("theirs") and line["theirs"] is None:
                line["theirs"] = (at, body["theirs"][1] - body["theirs"][0])
        elif body.get("final"):
            if line["end"] is None and body.get("sound"):
                line["end"] = wall(body["start_us"], body["line"]) + body["sound"]["for_ms"] if own[body["line"]] else None
        elif body.get("until_us") and not body.get("since_name"):
            line["words"][body["until_us"]] = len((body.get("words") or "").split())
            line["said"][body["until_us"]] = " ".join((body.get("words") or "").lower().split())
    out = []
    for name, line in lines.items():
        if not line["open"] or not line["follow"] or line["end"] is None:
            continue
        pause_us, knew = line["follow"]
        yes = max(((us, at) for us, at in line["yes"] if us < pause_us and at <= knew), default=None)
        words = yes and line["words"].get(yes[0])
        said = line["theirs"] and line["theirs"][1]
        where = lambda had: None if not (had and said) else "the same place" if abs(said - had) <= SAME else "cut short" if said > had else "others before them"
        place = where(words)
        last = max((us for us in line["words"] if us < pause_us and line["words"][us]), default=None)
        paused = last and line["words"][last]
        # The words of which others were last said to follow; a no to just these is one that has let go of it.
        of, noes = None, []
        for at, until_us, finished, others, cut in line["answers"]:
            if others:
                of = line["said"].get(until_us)
            elif finished == "no" and not cut and of and line["said"].get(until_us) == of:
                noes.append(at)
        out.append({"paused": paused, "by_pause": where(paused), "noes": len(noes), "after_no": line["end"] - noes[0] if noes else None, "line": name, "at": wall(yes[0] if yes else pause_us, name), "yes": bool(yes), "between": yes and (pause_us - yes[0]) / 1000, "won": line["end"] - knew, "words": words, "theirs": said, "place": place})
    return sorted(out, key=lambda one: one["at"])


def tell(some):
    open_ = [one for one in some if one["won"] > OPEN_MS]
    had = [one for one in open_ if one["yes"]]
    s = lambda ms: "-" if ms is None else f"{ms / 1000:.1f}"
    placed = collections.Counter(one["place"] for one in some if one["place"])
    out = [f"{len(some)} lines for the lamp in which others were said to follow; open over 1 s after that: {len(open_)}; with an earlier yes: {len(had)}", "",
           "| open over 1 s after it was known | lines | open after it: middle, s | all of them together, s |", "|---|---:|---:|---:|"]
    for name, these in (("with an earlier yes", had), ("without one", [one for one in open_ if not one["yes"]])):
        out.append(f"| {name} | {len(these)} | {s(slow.middle([one['won'] for one in these]))} | {s(sum(one['won'] for one in these))} |")
    of = sum(placed.values())
    let_go = [one for one in open_ if one["noes"]]
    out += ["", f"let go of again, a plain no to the same words behind it: {len(let_go)} of {len(open_)} open over 1 s, {sum(one['noes'] for one in let_go)} noes; open from the first of them: the middle {s(slow.middle([one['after_no'] for one in let_go]))} s, "
            f"all together {s(sum(one['after_no'] for one in let_go))} s"]
    out += ["", f"was it the right place, of {of} with `theirs` told: " + ", ".join(f"{name} {placed[name]}" for name in ("the same place", "cut short", "others before them")) + ("" if of >= ENOUGH else f" (too few, {ENOUGH} wanted)"), ""]
    by_pause = collections.Counter(one["by_pause"] for one in some if one["by_pause"])
    of = sum(by_pause.values())
    out += [f"by their last pause: {sum(bool(one['paused']) for one in open_)} of {len(open_)} open over 1 s had one before the others'; the right place, of {of} with `theirs` told: "
            + ", ".join(f"{name} {by_pause[name]}" for name in ("the same place", "cut short", "others before them")) + ("" if of >= ENOUGH else f" (too few, {ENOUGH} wanted)"), ""]
    for one in some:
        out.append(f"  {slow.clock(one['at'])}  open {s(one['won'])} after it was known; {'yes ' + s(one['between']) + ' s before that pause' if one['yes'] else 'no yes before'}; words at the yes {one['words'] or '-'}, at their last pause {one['paused'] or '-'}, theirs {one['theirs'] or '-'}{', ' + one['place'] if one['place'] else ''}; noes behind it {one['noes']}{', open ' + s(one['after_no']) + ' from the first' if one['noes'] else ''}   {one['line'][-14:]}")
    return "\n".join(out)


def main(argv):
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args(argv)
    print(tell(lay_out([row for run in args.runs for row in slow.rows(run) if args.begins <= slow.clock(row[0])[:5] < args.ends])))


def test():
    base = 1_798_000_000_000
    row = lambda at, topic, **body: (base + at, topic, body)

    def line(name, t, yes=True, theirs=None, open_=True):
        """The PM's case: done at 1,720, yes at 2,600, others' pause at 3,550, known at 4,600, over at 20,300."""
        return [row(t + 1_900, "hearing/line", line=name, final=False, start_us=t * 1000, words="a b c d e f g", until_us=(t + 1_720) * 1000),
                row(t + 2_600, "call/pause", line=name, until_us=(t + 1_720) * 1000, finished="yes" if yes else "no", at_us=(t + 2_600) * 1000),
                row(t + 3_700, "hearing/line", line=name, final=False, start_us=t * 1000, words="a b c d e f g h i j", until_us=(t + 3_550) * 1000),
                row(t + 4_600, "call/pause", line=name, until_us=(t + 3_550) * 1000, finished="no", others_follow=True, at_us=(t + 4_600) * 1000),
                *([row(t + 9_300, "call/pause", line=name, until_us=(t + 9_000) * 1000, finished="yes", theirs=[0, theirs], at_us=(t + 9_300) * 1000)] if theirs else []),
                row(t + 20_500, "hearing/line", line=name, final=True, start_us=t * 1000, words="a", sound={"for_ms": 20_300}),
                row(t + 20_600, "call/verdict", line=name, settled=True, called={"open": open_}, at_us=(t + 20_600) * 1000)]

    some = lay_out(line("a", 0, theirs=8) + line("b", 30_000, yes=False) + line("c", 60_000, theirs=12) + line("d", 90_000, open_=False))
    assert [(one["yes"], round(one["won"]), one["place"]) for one in some] == [(True, 15_700, "the same place"), (False, 15_700, None), (True, 15_700, "cut short")], some
    # The lamp was begun anew in between, and its programs' clock with it.
    anew = [(at + 500_000, topic, body) for at, topic, body in line("f", 0) + line("g", 30_000)]
    both = lay_out(line("a", 0) + line("b", 30_000) + anew)
    assert [round(one["won"]) for one in both] == [15_700] * 4, both
    # With no yes the last pause is there all the same; a pause of theirs after the yes is the later place.
    later = lay_out(line("e", 0, theirs=12) + [row(3_000, "hearing/line", line="e", final=False, start_us=0, words="a b c d e f g h i j k", until_us=2_900_000)])[0]
    assert (some[1]["paused"], some[1]["by_pause"]) == (7, None) and (later["place"], later["by_pause"]) == ("cut short", "the same place"), (some[1], later)
    assert "by their last pause: 1 of 1" in tell([later])
    assert round(some[0]["between"]) == 1_830 and "with an earlier yes: 2" in tell(some)
    assert tell([]).startswith("0 lines")
    # The same words, two noes behind it, and one to new words, which is none of them.
    no = lambda at, until: row(at, "call/pause", line="a", until_us=until * 1000, finished="no", at_us=at * 1000)
    more = [no(6_600, 3_550), row(7_000, "hearing/line", line="a", final=False, start_us=0, words="A b c d e f g h i  j", until_us=6_900_000), no(8_000, 6_900),
            row(9_000, "hearing/line", line="a", final=False, start_us=0, words="a b c d e f g h i j k", until_us=8_900_000), no(9_500, 8_900)]
    one, = lay_out(line("a", 0) + more)
    assert (one["noes"], round(one["after_no"])) == (2, 13_700), one
    assert "1 of 1 open over 1 s, 2 noes" in tell([one]), tell([one])
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
