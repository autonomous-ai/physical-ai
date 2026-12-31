#!/usr/bin/env python3
"""Does the judge hear the same by `world/state` as from the hearing and the voice themselves? From `pai-mind`'s journal, for the train in which both ways stand (contract 0.604).

    python3 -B two_ways.py JOURNAL...
    python3 -B two_ways.py --test

Every ten minutes the judge says how many messages came the same by both ways, how many not, and how much later the world was. Each that didn't is named on a line of its own, twenty
between two such words at the most, so those lines are the kinds and the summary is the count. It prints topics, names of fields, counts and times: no word anybody said.
The bar: 0 not the same. An hour in which `pai-world` or `pai-mind` began anew stands apart, as what fell between has one way alone."""
import collections
import re
import sys

SUM = re.compile(r"pai-call: two ways: (\d+) the same, (\d+) not; by the world (-?[\d.]+) ms later in the middle, (-?[\d.]+) at the most")
ONE = re.compile(r"pai-call: two ways: (\w+/\w+) (differs in .*|came by the world alone|never came by the world.*?)\s*$")
ANEW = re.compile(r"Start(?:ed|ing) .*pai-(?:world|mind)\b")


def read(lines):
    sums, kinds, anew, since = [], collections.Counter(), 0, False
    for line in lines:
        if ANEW.search(line):
            anew, since = anew + 1, True
        elif said := SUM.search(line):
            sums.append((int(said[1]), int(said[2]), float(said[3]), float(said[4]), since))
            since = False
        elif said := ONE.search(line):
            kinds[said[1], re.sub(r", with .*", "", said[2])] += 1
    return sums, kinds, anew


def show(sums, kinds, anew):
    if not sums:
        return ["the judge says nothing of two ways in here: is it the train that has both, and did it run ten minutes?"]
    out = []
    for name, some in (("all", sums), ("without a start in it", [one for one in sums if not one[4]])):
        if some:
            same, other = sum(one[0] for one in some), sum(one[1] for one in some)
            middles = sorted(one[2] for one in some)
            out.append(f"{name}: {len(some)} times ten minutes, {same} the same, {other} not; by the world {middles[len(middles) // 2]:.1f} ms later in the middle, {max(one[3] for one in some):.1f} at the most")
    out.append(f"starts of pai-world or pai-mind seen: {anew}")
    out += [f"{count:6d}  {topic} {how}" for (topic, how), count in kinds.most_common()]
    return out + ([] if kinds else ["none that differs is named"])


def test():
    lines = ["a pai-mind[1]: pai-call: two ways: 100 the same, 0 not; by the world 4.1 ms later in the middle, 90.0 at the most",
             "a systemd[1]: Started pai-world.service", "a pai-mind[1]: pai-call: two ways: hearing/line never came by the world, with line, words",
             "a pai-mind[1]: pai-call: two ways: hearing/turn differs in state", "a pai-mind[1]: pai-call: two ways: voice/state came by the world alone",
             "a pai-mind[1]: pai-call: two ways: 50 the same, 3 not; by the world -1.0 ms later in the middle, 120.5 at the most", "a pai-mind[1]: pai-call: something else"]
    sums, kinds, anew = read(lines)
    assert [one[:2] for one in sums] == [(100, 0), (50, 3)] and [one[4] for one in sums] == [False, True] and anew == 1
    assert kinds == {("hearing/line", "never came by the world"): 1, ("hearing/turn", "differs in state"): 1, ("voice/state", "came by the world alone"): 1}
    told = show(sums, kinds, anew)
    assert "150 the same, 3 not" in told[0] and "120.5 at the most" in told[0] and "100 the same, 0 not" in told[1]
    assert "says nothing" in show(*read(["x"]))[0]
    print("right")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:]:
        print("\n".join(show(*read(line for path in sys.argv[1:] for line in open(path, errors="replace")))))
    else:
        sys.exit(__doc__)
