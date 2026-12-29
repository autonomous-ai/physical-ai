#!/usr/bin/env python3
"""A folded lamp got up for a line taken for its own. Would the lamp's two listeners together have called that line nobody's? (Light on #13165, 30 Dec; the PM's find of 4:19: `ears/classes` hears speech by another model than the one behind a line's `person_sure`.)
No model is asked, no word is printed.

    up_by_both_ears.py --day YYYY-MM-DD --from HH:MM --to HH:MM FILE...      with world/state, call/verdict, hearing/line, ears/classes
    up_by_both_ears.py --test

*Got up behind a line*: as `why_it_stands_up.py` has it, the last line judged the lamp's in the 10 s before. *By its sound*: `person_sure` of that line's last message that has one. *By the classes*: the highest `scores.speech` of the windows that touch the line, of those told before it got up.
*Together*, just as the PM has it: the odds of the two multiplied, no number of ours; under 50 it is nobody's, the ear's own line today.

**Bar, set before the run:** in the hour alone of 30 Dec at least 3 of the 5 are nobody's by both, and today none is; in the played evening before it, where the lines are meant for the lamp, at most 1 of those that got it up is lost.
Held: the ear's piece also mends what gets it up at night, and by how much stands here. Missed in the hour: it's right for the notes and the judge, and the lamp gets up all the same.
"""
import argparse, bisect, datetime, pathlib, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import why_it_stands_up as up_  # noqa: E402

ot, WORLD, VERDICT, BEFORE = up_.ot, up_.WORLD, up_.VERDICT, up_.BEFORE
LINE, CLASSES = "hearing/line", "ears/classes"


def together(one, other):
    """Two witnesses of one sound: their odds multiplied. Two that are both certain and say the opposite say nothing: the first stands."""
    yes, no = one * other, (1 - one) * (1 - other)
    return yes / (yes + no) if yes + no else one


def count(rows):
    """[(ms it got up, by its sound or None, by the classes or None, together or None)]"""
    _, up, _ = up_.told(rows)
    called, lines, windows = [], {}, []
    for at, topic, body in rows:
        if topic == VERDICT and (body.get("called") or {}).get("open"):
            called.append((at, body.get("line")))
        elif topic == LINE:
            lines.setdefault(body.get("line"), []).append((at, body))
        elif topic == CLASSES and body.get("status") == "scored":
            window = body["window"]
            windows.append((at, window["start_us"], window["end_us"], body["scores"]["speech"]))
    times, out = [at for at, _ in called], []
    for at in up:
        n = bisect.bisect_right(times, at) - 1
        if n < 0 or at - times[n] > BEFORE * 1000:
            continue
        said = [body for when, body in lines.get(called[n][1], []) if when <= at]
        sure = next((body["person_sure"] / 100 for body in reversed(said) if body.get("person_sure") is not None), None)
        speech = None
        if said:
            begun = min(body["start_us"] for body in said)
            for_ms = max(((body.get("sound") or {}).get("for_ms") or body.get("for_ms") or 0 for body in said), default=0)
            speech = max((score for when, start, end, score in windows if when <= at and start <= begun + max(for_ms, 1) * 1000 and end >= begun), default=None)
        out.append((at, sure, speech, together(sure, speech) if sure is not None and speech is not None else None))
    return out


def show(found):
    say = lambda share: "not told" if share is None else f"{100 * share:.0f}"  # noqa: E731
    print("| got up behind a line at | a person by its sound | speech by the classes | together | |\n|---|---:|---:|---:|---|")
    for at, sure, speech, both in found:
        verdict = "can't be told" if both is None else "**nobody's**" if both < 0.5 else "a person's"
        print(f"| {datetime.datetime.fromtimestamp(at / 1000, ot.ZONE):%H:%M:%S} | {say(sure)} | {say(speech)} | {say(both)} | {verdict} |")
    known = [one for one in found if one[3] is not None]
    gone, today = sum(one[3] < 0.5 for one in known), sum(one[1] < 0.5 for one in known)
    print(f"\n- of {len(found)} it got up for, {len(known)} have both: nobody's by both {gone}, by its sound alone, as today, {today}")
    return gone, today, len(found)


def test():
    assert abs(together(0.8, 0.05) - 0.1739) < 0.001 and together(1.0, 0.02) == 1.0 and together(1.0, 0.0) == 1.0 and together(0.5, 0.3) == 0.3
    s = 1000
    say = lambda at, stand: (at * s, WORLD, {"self": {"posture": {"stand": stand}}})  # noqa: E731

    def day(sure, speech, late=False):
        rows = [say(at, "folded" if at < 100 else "rising" if at < 104 else "standing") for at in range(120)]
        rows += [(98 * s, LINE, {"line": "v-1", "start_us": 5_000_000, "sound": {"for_ms": 800}, "person_sure": sure}), (98_500, VERDICT, {"line": "v-1", "called": {"open": True}, "settled": True}), (90 * s, VERDICT, {"line": "v-0", "called": {"open": True}})]
        window = lambda start, score: {"status": "scored", "window": {"start_us": start, "end_us": start + 975_000}, "scores": {"speech": score}}  # noqa: E731
        rows += [((101 if late else 98) * s, CLASSES, window(5_200_000, speech)), (98 * s, CLASSES, window(9_000_000, 0.99)), (98 * s, CLASSES, {"status": "unavailable", "reason": "x"})]
        return count(sorted(rows, key=lambda row: row[0]))
    assert show(day(80, 0.05)) == (1, 0, 1) and show(day(99, 0.9)) == (0, 0, 1) and show(day(30, 0.4)) == (1, 1, 1)
    assert day(80, 0.05, late=True)[0][2:] == (None, None), "what comes after it got up is no help"
    print("test: green")


def main():
    if "--test" in sys.argv:
        return test()
    ask = argparse.ArgumentParser()
    ask.add_argument("--day", required=True)
    ask.add_argument("--from", dest="since", required=True)
    ask.add_argument("--to", required=True)
    ask.add_argument("files", nargs="+")
    args = ask.parse_args()
    since, until = (datetime.datetime.combine(datetime.date.fromisoformat(args.day), datetime.time.fromisoformat(at), ot.ZONE).timestamp() * 1000 for at in (args.since, args.to))
    until += 86_400_000 * (until < since)     # past midnight
    show(count(ot.need(sorted((one for name in args.files for one in ot.messages(name, (WORLD, VERDICT, LINE, CLASSES)) if since <= one[0] <= until), key=lambda one: one[0]), WORLD, VERDICT, LINE, CLASSES)))


if __name__ == "__main__":
    main()
