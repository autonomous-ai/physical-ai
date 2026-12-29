#!/usr/bin/env python3
"""A sound without a word stops the lamp's voice. Is it the lamp's own motors?

    python3 -B -I its_own_motors.py [--from HH:MM] [--to HH:MM] RUN...

RUN as voice_among_people.py reads it, with body/joint_states, hearing/line, hearing/turn, speaker/played, act/progress, call/verdict, mind/decision, voice/saying. The lamp moves as it speaks,
and to what hears a line begin its motors sound like speech. If that is what stops it, the lamp has the fact already: it knows how it moves.

Of each line that began over its voice (`until_a_word.py`): how fast its fastest joint turned from 0.3 s before the line began to 0.1 s after, and the place of that among all the other moments of
the same answer, 0 the slowest and 1 the fastest. By chance the mean place is 0.5. Lines with words are the control: people don't wait for its joints. Beside it, of the lines without a word: how
sure the ears were that a person is in it, and how many had a line with words begin within a second after, so were the beginning of somebody's sentence. It prints numbers and clocks, no word.

The bars, written before any run, for 20 lines without a word and more:
  its motors      mean place 0.65 and more, and at least 0.1 above that of the lines with words
  not its motors  mean place 0.55 and less
  between         not to be said"""
import argparse, bisect, datetime, importlib.util, os, statistics

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("until", os.path.join(HERE, "until_a_word.py"))
U = importlib.util.module_from_spec(spec)
spec.loader.exec_module(U)
spec = importlib.util.spec_from_file_location("kinds", os.path.join(HERE, "by_kind.py"))
K = importlib.util.module_from_spec(spec)
spec.loader.exec_module(K)
V = U.V
V.TOPICS = (*V.TOPICS, "body/joint_states")
BEFORE, AFTER, STEP, APART = 300, 100, 100, 700          # ms


def speeds(told):
    """(times, how fast the fastest joint turned up to each), radians a second, from where the joints were. The message has no time of its own, so it's the record's."""
    times, fast, last = [], [], None
    for at, topic, body in sorted((row for row in told if row[1] == "body/joint_states"), key=lambda row: row[0]):
        # Two that came at once say nothing of a speed, and over a gap nobody knows how it moved.
        if last and 5 <= at - last[0] <= 500 and len(body["position"]) == len(last[1]):
            times.append(at)
            fast.append(max(abs(new - old) for new, old in zip(body["position"], last[1])) * 1000 / (at - last[0]))
        if not last or at - last[0] >= 5:
            last = at, body["position"]
    return times, fast


def fastest(moves, at):
    times, fast = moves
    here = fast[bisect.bisect_left(times, at - BEFORE):bisect.bisect_right(times, at + AFTER)]
    return max(here) if here else None


def places(told):
    says, found = U.over_its_voice(told)
    moves = speeds(told)
    sure = {body["line"]: body.get("person_sure") for _, topic, body in told if topic == "hearing/line" and body.get("final")}
    # Every line with words, also those that began once the voice stood still: the lines over its voice alone would never show one right behind the sound that stopped it.
    began, _ = K.began_over([(at, body) for at, topic, body in told if topic == "hearing/turn"])
    worded = {body["line"] for _, topic, body in told if topic == "hearing/line" and body.get("final") and body.get("words")}
    out = []
    for clock, line, words, _, _, _, _, _, since, wall in found:
        near = wall - since / 1000
        spans = next((spans for one in says if (spans := [(part["start_us"] / 1000 + near, part["end_us"] / 1000 + near) for part in one["parts"]])
                      and any(start <= wall <= end + 150 for start, end in spans)), [])
        here = fastest(moves, wall)
        other = []
        # One moment each tenth of a second in which it sounded, however short its blocks are.
        for tenth in sorted({int(start // STEP) for start, _ in spans}):
            at = tenth * STEP
            if abs(at - wall) >= APART and (speed := fastest(moves, at)) is not None:
                other.append(speed)
        # Under ten other moments an answer is too short to have a slow and a fast one.
        place = (sum(speed < here for speed in other) + sum(speed == here for speed in other) / 2) / len(other) if here is not None and len(other) >= 10 else None
        behind = any(0 < begins - since <= V.S for more, begins in began.items() if more != line and more in worded)
        out.append({"clock": clock, "words": words, "place": place, "speed": here, "sure": sure.get(line), "behind": behind})
    return out


def verdict(scraps, spoke):
    if len(scraps) < 20:
        return "NOT TO BE SAID: under 20"
    mean = statistics.mean(scraps)
    if mean <= 0.55:
        return "NOT ITS MOTORS"
    if mean >= 0.65 and spoke and mean - statistics.mean(spoke) >= 0.1:
        return "ITS MOTORS"
    return "BETWEEN: not to be said"


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime("%H:%M")
    # Each run by itself: two lists may use the same line id.
    found = [one for run in args.runs for one in places([row for row in V.rows(run) if args.begins <= clock(row[0]) < args.ends])]
    print("| lines over its voice | how many | with a place | mean place | in the fastest fifth | how fast, middle, degrees a second |\n|---|---:|---:|---:|---:|---:|")
    of = {}
    for name, words in (("without a word", False), ("with words", True)):
        some = [one for one in found if one["words"] is words]
        of[words] = [one["place"] for one in some if one["place"] is not None]
        fast = [one["speed"] * 57.2958 for one in some if one["speed"] is not None]
        print(f"| {name} | {len(some)} | {len(of[words])} | {f'{statistics.mean(of[words]):.2f}' if of[words] else '–'} | {sum(place >= 0.8 for place in of[words])} | {f'{V.middle(fast):.0f}' if fast else '–'} |")
    print(verdict(of[False], of[True]))
    scraps = [one for one in found if not one["words"]]
    said = sorted(one["sure"] for one in scraps if one["sure"] is not None)
    print(f"without a word: a person in it by the ears, of a hundred: 50 and more {sum(sure >= 50 for sure in said)}, less {sum(sure < 50 for sure in said)}, not said {len(scraps) - len(said)}  {said}")
    print(f"without a word, and a line with words began within a second after it: {sum(one['behind'] for one in scraps)} of {len(scraps)}")


if __name__ == "__main__":
    main()
