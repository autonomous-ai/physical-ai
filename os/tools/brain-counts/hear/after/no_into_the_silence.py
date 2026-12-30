"""no_into_the_silence.py RUN…: a line for the lamp stays open though nobody speaks any more: what was said of it, one after the other, and had it been "another" first?

    python3 -B no_into_the_silence.py [--over SECONDS] RUN…      the folder of a list or a day, with hearing/line hearing/turn call/pause call/verdict
    python3 -B no_into_the_silence.py --test

A question that is judged "another" (somebody else spoke on behind whoever called) counts in `call.rs` as "middle". With no pause of the caller's own before it, the next question says "You said middle a moment ago" and doesn't
know "another" any more, so it can only wait, ask or be done. Counted are lines that were the lamp's in the end, from the last sound in them to their end, over 2 s unless said otherwise. What was said in that silence, in its order:
  asked   the question is out      no       they are in the middle      others  no, and somebody else has spoken on (`others_follow`)
  cut?    whose words they are is asked (`since_name`)      theirs  the caller's words, with others behind them      all     all of them the caller's
  yes     they have finished       unknown  nobody could say
and before it whether "others" had been said of the line at all, and the sound since (`before`).
Set before any run: of the lines whose silence is mostly "no", with "others" said before or in it in more than half, at three and more, it is that. Less than a third: it is the plain "middle". Times and counts, no word of anybody's."""
import collections, itertools, json, os, sys, tempfile

from bare_greeting import find
from lines import messages


def word(body):
    if body.get("others_follow"):
        return "others"
    if body["finished"] == "yes" and body.get("theirs"):
        return "theirs"
    return {"yes": "yes", "no": "no", "asked": "asked"}.get(body["finished"], "unknown")


def silences(run, over):
    turns, said, held = collections.defaultdict(list), collections.defaultdict(list), {}
    for at, topic, body in messages(find(run), ("hearing/turn", "hearing/line", "call/pause", "call/verdict")):
        line = body.get("line")
        if not line:
            continue
        if topic == "hearing/turn":
            turns[line].append((at, body))
        elif topic == "hearing/line" and body.get("since_name"):
            said[line].append((at, "cut?", len((body.get("words") or "").split())))
        elif topic == "call/pause":
            if body.get("leaves"):
                continue
            what = word(body)
            if what == "theirs":
                # Up to the last word that was asked about: nobody is behind them.
                words = next((many for _, one, many in reversed(said[line]) if one == "cut?"), None)
                what = "all" if body["theirs"][1] == words else what
            said[line].append((at, what, 0))
        elif topic == "call/verdict" and body.get("settled"):
            held[line] = bool(body["called"].get("open"))
    for line, told in turns.items():
        end = next((at for at, body in told if body["state"] == "ended"), None)
        quiet = [at for at, body in told if body["state"] == "pausing"]
        heard = [at for at, body in told if body["state"] in ("speaking", "resumed", "goes_on") and (end is None or at <= end)]
        if not held.get(line) or not end or not quiet:
            continue
        # The pause is told again and again: the silence begins with the first of them behind the last sound.
        since = next((at for at in quiet if at >= max(heard, default=0)), None)
        if since is None or end - since < over * 1000:
            continue
        before = [what for at, what, _ in said[line] if at < since]
        inside = [what for at, what, _ in said[line] if since <= at <= end]
        yield {"line": line, "ms": end - since, "before": before, "inside": inside, "others": "others" in before + inside, "no": sum(what in ("no", "others") for what in inside) * 2 > sum(what not in ("asked", "cut?") for what in inside)}


def tell(run, over):
    its = list(silences(run, over))
    print(f"\n{os.path.basename(run.rstrip('/'))}: {len(its)} lines for the lamp that stood open {over:g} s and more in silence")
    row = lambda all_: ", ".join(what if many == 1 else f"{what} × {many}" for what, many in ((what, len(list(some))) for what, some in itertools.groupby(all_))) or "nothing"
    for one in its:
        print(f"  -{one['line'].rsplit('-', 1)[-1]}  {one['ms'] / 1000:.1f} s: {row(one['inside'])}   | before: {row(one['before'])}")
    return its


def verdict(its):
    noes = [one for one in its if one["no"]]
    others = sum(one["others"] for one in noes)
    says = "FEW, no verdict" if len(noes) < 3 else "IT IS 'ANOTHER'" if others * 2 > len(noes) else "IT IS THE PLAIN 'MIDDLE'" if others * 3 < len(noes) else "BOTH"
    print(f"\nall together: {len(its)} silences, mostly \"no\" in {len(noes)}, \"others\" said in {others} of these: {says}")
    return says


def test():
    clock = 1_798_000_000_000
    with tempfile.TemporaryDirectory() as run:
        bus = []

        def line(n, answers, end=4.0, open_=True):
            t, name = n * 60, f"run-line-{n}"
            tell_ = lambda at, topic, body: bus.append({"at": clock + round((t + at) * 1000), "t": topic, "b": {"line": name, **body}})
            tell_(0, "hearing/turn", {"state": "speaking", "since_us": 1})
            tell_(1, "hearing/turn", {"state": "pausing", "since_us": 2})
            tell_(2, "hearing/turn", {"state": "pausing", "since_us": 2})
            for at, body in answers:
                tell_(1 + at, *(("hearing/line", body) if "since_name" in body else ("call/pause", {"until_us": 2, **body})))
            tell_(1 + end, "hearing/turn", {"state": "ended", "since_us": 3})
            tell_(1.2 + end, "call/verdict", {"settled": True, "called": {"open": open_}})
        no, yes, others = {"finished": "no"}, {"finished": "yes"}, {"finished": "no", "others_follow": True}
        line(1, [(0.1, {"finished": "asked"}), (0.5, others), (1, no), (2, no), (4, yes)])
        line(2, [(0.5, no), (1, no)])
        line(3, [(0.5, no)], end=0.8)
        line(4, [(0.5, no)], open_=False)
        line(5, [(0.2, others), (0.4, {"since_name": {"word": 0}, "words": "a secret word"}), (0.6, {"finished": "yes", "theirs": [0, 3]}), (1.2, no), (2, no)])
        with open(run + "/cases.jsonl", "w"), open(run + "/bus.jsonl", "w") as told:
            told.writelines(json.dumps(one) + "\n" for one in sorted(bus, key=lambda one: one["at"]))
        got = tell(run, 2)
        assert [(one["line"][-1], one["ms"], one["others"]) for one in got] == [("1", 4_000, True), ("2", 4_000, False), ("5", 4_000, True)], got
        assert got[0]["inside"] == ["asked", "others", "no", "no", "yes"] and got[2]["inside"] == ["others", "cut?", "all", "no", "no"], got
        assert verdict(got) == "IT IS 'ANOTHER'" and verdict(got[:2]).startswith("FEW") and verdict([got[1]] * 3).startswith("IT IS THE PLAIN") and verdict([got[1], got[1], got[0]]) == "BOTH"
    print("ok")


if __name__ == "__main__":
    given = sys.argv[1:]
    if "--test" in given:
        test()
    else:
        over = float(given.pop(given.index("--over") + 1)) if "--over" in given else 2.0
        verdict([one for run in given if run != "--over" for one in tell(run, over)])
