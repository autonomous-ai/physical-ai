#!/usr/bin/env python3
"""Somebody says something to the lamp: what of it moves for them, by whose wish, and what would be left if the thinking's own moves were gone? No model is asked, nothing is written.

    python3 -B -I alive_in_a_talk.py [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] FILE_OR_FOLDER...
    python3 -B -I alive_in_a_talk.py --test

Asked by Brain Loop on #13122 (29 December): in an open talk the thinking may stop to move by itself; does the lamp then stand dead before somebody who talks with it? FILE: as for `where_it_looked.py`. It prints
counts: no word, no id, no time.

- **A line:** for the lamp by the settled verdict. Its two parts: *while they speak,* from their first sound to their last; and *after it,* 15 s or until their next line for it.
- **A move:** `how_big.py`'s, of 1 cm or more at the lamp's front: that's seen by whoever sits before it, not from the next desk. It counts for a part if it went on in it.
- **By whose wish:** its answer's, or what they asked of it; the head after a face or a thing, by `pai-attention`, or untold by the bus; the thinking's own; anything else, as a call's look or a reflex.
- **Only the thinking's:** nothing else moved in that part. *Those are the lines that would have nothing.* What would come in its place, no record can say: so it's the most it can cost.

It says how much moves, not whether that looks alive: that is for people to say, before two films. The light isn't counted.

**Bar, written before any run:** after a line for the lamp, at most 1 in 5 would be left without any move. More: then the piece needs something in its place before it's built. Fewer than 20 lines say nothing."""
import argparse, bisect, collections, datetime, importlib.util, os, pathlib, sys  # noqa: E401

found = importlib.util.spec_from_file_location("where_it_looked", pathlib.Path(__file__).resolve().parent / "where_it_looked.py")
where_it_looked = importlib.util.module_from_spec(found)
found.loader.exec_module(where_it_looked)
how_big, restless, idle = where_it_looked.how_big, where_it_looked.restless, where_it_looked.idle
LINE, VERDICT, FOCUS = where_it_looked.LINE, where_it_looked.VERDICT, where_it_looked.FOCUS
NEAR_CM, AFTER_S, FEW = 1, 15, 20
SPEAKS, AFTER = "while they speak", "after it"
ANSWERS, HEAD, THINKS, ELSE = WHOSE = ("its answer, or what they asked", "the head after a face or a thing", "the thinking's own", "anything else")


def whose(by):
    return {restless.ANSWER: ANSWERS, restless.PERSON: ANSWERS, "attention": HEAD, how_big.UNTOLD: HEAD, "thought": THINKS}.get(by, ELSE)


def parts(rows):
    """Of one run of the lamp: [(which part, {whose moves went on in it}, s until the first move, s until the first that wasn't the thinking's)]; a part whose joints aren't there is left out."""
    lines, verdicts, told = {}, {}, []
    for at, topic, body in rows:
        if topic == LINE and body.get("final") and body.get("start_us"):
            lines.setdefault(body["line"], (body["start_us"], (body.get("sound") or {}).get("for_ms"), at / 1000))
        elif topic == VERDICT and body.get("settled"):
            verdicts[body["line"]] = bool((body.get("called") or {}).get("open"))
        elif topic == FOCUS and body.get("at_us"):
            told.append((body["at_us"], at))
    told.sort()

    def clock(own_us):
        """The record's seconds for the lamp's own time, by the time told nearest to it."""
        us, at = min(told[max(bisect.bisect(told, (own_us, 0)) - 1, 0):][:2], key=lambda one: abs(one[0] - own_us))
        return at / 1000 + (own_us - us) / 1e6

    if not told:
        if lines:
            sys.exit("no attention/focus: the lines' own clock can't be laid on the record's")
        return []
    moves = [(start, start + took, whose(by)) for start, by, _, size, _, _, took in how_big.measure(rows)[0] if size >= NEAR_CM]
    spans = [(start, start + (len(path) - 1) / idle.HZ) for start, path in idle.even(how_big.joints(rows))]
    mine = sorted((clock(start), told_at if long is None else clock(start) + long / 1000) for name, (start, long, told_at) in lines.items() if verdicts.get(name))
    out = []
    for n, (began, ended) in enumerate(mine):
        until = min([ended + AFTER_S] + [start for start, _ in mine[n + 1:n + 2]])
        for part, a, b in ((SPEAKS, began, ended), (AFTER, ended, until)):
            if b > a and any(start <= a and b <= end for start, end in spans):
                its = [(max(start - a, 0), by) for start, end, by in moves if start < b and end > a]
                out.append((part, {by for _, by in its}, min((s for s, _ in its), default=None), min((s for s, by in its if by != THINKS), default=None)))
    return out


def show(found):
    print("| of the lines for the lamp | " + " | ".join((SPEAKS, AFTER)) + " |\n|---|---:|---:|")
    both = [[one for one in found if one[0] == part] for part in (SPEAKS, AFTER)]
    tell = lambda name, count: print(f"| {name} | " + " | ".join(str(count(its)) for its in both) + " |")
    tell("with joints for it", len)
    tell("something moved", lambda its: sum(bool(one[1]) for one in its))
    for by in WHOSE:
        tell(f"- {by}", lambda its: sum(by in one[1] for one in its))
    tell("**only the thinking's**", lambda its: sum(one[1] == {THINKS} for one in its))
    tell("nothing moved", lambda its: sum(not one[1] for one in its))
    middle = lambda its, which: (lambda all_: f"{how_big.share(all_, .5):.1f} s" if all_ else "-")([one[which] for one in its if one[which] is not None])
    tell("to the first move, the middle", lambda its: middle(its, 2))
    tell("the same without the thinking's", lambda its: middle(its, 3))
    after = both[1]
    without = sum(not one[1] - {THINKS} for one in after)
    print(f"\n- After a line, left without any move if the thinking's were gone, at most 1 in 5: {without} of {len(after)}, " + ("too few to say" if len(after) < FEW else "held" if without * 5 <= len(after) else "**missed**")
          + f". *Today, with them: {sum(not one[1] for one in after)}.*")


def test():
    stand = [{"base_yaw": 0, "shoulder": 609, "elbow": 554, "head_roll": 0, "head_pitch": -276}[name] for name in idle.JOINTS]
    # Lines at 100, 200, 300 and 400 s, 3 s each. The base turns: 2 s after the first ends, for its answer; after the second, the thinking's; as the third is said, nobody told; after the fourth nothing.
    turns = ((105_000, "answer"), (205_000, "thought"), (300_000, None))
    turned = lambda at: 512 * sum((-1) ** n * min(max((at - since) / 2_000, 0), 1) for n, (since, _) in enumerate(turns))
    rows = [(at, how_big.JOINTS, {"name": list(idle.JOINTS), "position": [(count + (turned(at) if name == "base_yaw" else 0)) / idle.COUNTS_A_RADIAN for name, count in zip(idle.JOINTS, stand)]}) for at in range(0, 430_000, 80)]
    rows += [(at, FOCUS, {"at_us": at * 1000 + 1}) for at in range(0, 430_000, 1_000)]
    for since, by in turns:
        if by:
            name = f"i-{since}"
            action = {"kind": "body", "what": "move.look_right", **({"answers": "l"} if by == "answer" else {})}
            rows += [(since, "act/request", {"id": name, "from": "talk" if by == "answer" else by, "action": action}), (since, "act/progress", {"id": name, "kind": "move", "what": "move.look_right", "status": "started"}),
                     (since + 2_000, "act/progress", {"id": name, "kind": "move", "what": "move.look_right", "status": "done"})]
    for n, at in enumerate((100_000, 200_000, 300_000, 400_000, 420_000)):
        rows += [(at + 3_700, LINE, {"line": f"l{n}", "final": True, "start_us": at * 1000, "sound": {"for_ms": 3_000}}), (at + 3_600, VERDICT, {"line": f"l{n}", "settled": True, "called": {"open": n < 4}})]
    seen = parts(sorted(rows, key=lambda row: row[0]))
    assert [(part, its) for part, its, *_ in seen] == [(SPEAKS, set()), (AFTER, {ANSWERS}), (SPEAKS, set()), (AFTER, {THINKS}), (SPEAKS, {HEAD}), (AFTER, set()),
                                                      (SPEAKS, set()), (AFTER, set())], seen
    assert whose(restless.ANSWER) == ANSWERS and ANSWERS == whose(restless.PERSON) and whose(restless.CALL) == ELSE and 1 < seen[1][2] < 2.3 and seen[3][3] is None, seen
    show(seen)
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default=datetime.datetime.now(restless.ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    restless.TOPICS = ("act/request", "act/progress", "mind/decision", LINE, VERDICT, FOCUS, how_big.JOINTS)
    files = [os.path.join(one, name) for one in given.files if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name] + [one for one in given.files if os.path.isfile(one)]
    if not files:
        sys.exit("no file")
    begin, end = (int(datetime.datetime.fromisoformat(f"{given.day}T{time}").replace(tzinfo=restless.ZONE).timestamp() * 1000) for time in (given.begin, given.to))
    end += 86_400_000 * (end < begin)     # past midnight
    rows = sorted((row for file in files for row in restless.rows(file) if begin <= row[0] < end), key=lambda row: row[0])
    show([one for run in where_it_looked.runs_of(rows) for one in parts(run)])


if __name__ == "__main__":
    main()
