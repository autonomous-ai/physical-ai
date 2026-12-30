#!/usr/bin/env python3
"""`pai-world` begins anew while somebody is there. It begins empty: whose visit it is has another name then, and "the lamp has said nothing yet". Does the lamp say hello once more?

    after_a_restart.py BUS*.jsonl.gz [--day 2026-12-30 --from 19:00 --to 20:00]
    after_a_restart.py --test

Reads `world/state` alone, whole. A new start is told by the program's own mark on each message (`boot`) where the record has it, and else by its `seq`, which begins at one again: *behind a long gap that one may be past the old already, and then nothing shows it.* For each: how long nothing was said, whether somebody was there before and after,
whether the lamp had spoken to them, and how often it spoke unasked in the two minutes before and behind it, by `happened`'s `said` that answers no line. Counts alone, no word.
**What it can't tell:** what was said. A remark on something else counts as well as a hello, so the two minutes before stand beside it. And **"nothing said" is only worth something where the two minutes lie in the record whole:** how many do stands in the last column (Learn on #13270).
How many starts there ought to be, only whoever made them knows: is one missing here, it isn't known, and not "nothing lost".
"""
import collections, sys

import why_anew

SPAN = 120_000  # ms, before and behind
HOLE = 10_000  # ms: the world speaks each second; a longer silence in the two minutes is a hole in the record


class Starts:
    def __init__(self):
        self.last, self.boot, self.starts = None, None, []
        self.said = {}  # an entry's number -> when, in the lamp's ms
        self.seen = []  # (when, how many in view, how many of them it had spoken to)

    def take(self, world, boot=None):
        at, seq = world.get("at_ms"), world.get("seq")
        if not at or seq is None:
            return
        people = world.get("people") or []
        spoken = sum((one.get("visit") or {}).get("spoken") is True for one in people)
        anew = boot != self.boot if boot and self.boot else bool(self.last) and seq < self.last[1]
        self.boot = boot or self.boot
        if self.last and anew:
            if at < self.last[0]:
                self.said, self.seen, self.starts = {}, [], self.starts  # the lamp itself began anew, and its clock
            else:
                self.starts.append({"at": at, "gap": at - self.last[0], "before": self.near(self.last[0]), "said": self.said, "seen": self.seen})
        self.last = at, seq
        self.seen.append((at, len(people), spoken))
        for one in (world.get("happened") or {}).get("entries") or []:
            if one.get("kind") == "said" and not (one.get("said") or {}).get("answers"):
                self.said.setdefault(one["n"], one["at_us"] / 1000)

    def near(self, at):
        """How many were in view in the ten seconds up to `at`, and to how many of them it had spoken: at most."""
        some = [one for one in self.seen[-200:] if at - 10_000 <= one[0] <= at]
        return max((one[1] for one in some), default=0), max((one[2] for one in some), default=0)

    def whole(self, one):
        """Whether the two minutes behind a start are in the record, without a hole. The next start's own silence is one only if it's as long."""
        times = [one["at"]] + [seen[0] for seen in one["seen"] if one["at"] <= seen[0] < one["at"] + SPAN] + [one["at"] + SPAN]
        return all(b - a <= HOLE for a, b in zip(times, times[1:]))

    def told(self):
        rows = collections.Counter()
        gaps = []
        for one in self.starts:
            at = one["at"]
            behind = [seen for seen in one["seen"] if at <= seen[0] < at + 10_000]
            after = max((seen[1] for seen in behind), default=0)
            kind = "somebody there before and after" if one["before"][0] and after else "nobody there, or only on one side"
            rows[kind, "starts"] += 1
            rows[kind, "had spoken to them"] += bool(one["before"][1])
            times = one["said"].values()
            earlier = sum(at - SPAN <= said <= at - one["gap"] for said in times)
            rows[kind, "unasked before"] += earlier
            rows[kind, "spoke before"] += earlier > 0
            spoke = sum(at <= said < at + SPAN for said in times)
            rows[kind, "unasked behind"] += spoke
            rows[kind, "spoke behind"] += spoke > 0
            rows[kind, "whole behind"] += self.whole(one)
            gaps.append(one["gap"] / 1000)
        what = ("starts", "had spoken to them", "unasked before", "spoke before", "unasked behind", "spoke behind", "whole behind")
        out = ["| `pai-world` began anew | times | of these the lamp had spoken in their visit | said unasked in the 2 min before | times with any before | said unasked in the 2 min behind | times with any behind | **the 2 min behind whole in the record** |", "|---|" + "---:|" * 7]
        for kind in ("somebody there before and after", "nobody there, or only on one side"):
            out.append(f"| {kind} | " + " | ".join(str(rows[kind, one]) for one in what) + " |")
        if gaps:
            out.append(f"\nWith no word of the world: {sorted(gaps)[len(gaps) // 2]:.1f} s in the middle, {max(gaps):.1f} s at most")
        close = sum(b["at"] - a["at"] < SPAN for a, b in zip(self.starts, self.starts[1:]))
        if close:
            out.append(f"\n**{close} of them began less than two minutes behind the one before:** a word between the two counts for both, so read those by themselves")
        return "\n".join(out)


def test():
    starts = Starts()
    seq, n = 0, 100
    for s in range(1, 600):
        if s in (200, 201, 202, 400):  # three seconds without it, somebody there; later once with nobody
            seq = 0
            if s != 400:
                continue
        seq += 1
        here = s < 350
        entries = []
        if s == 150:
            entries = [{"n": 1, "kind": "said", "at_us": 1_150_000_000, "said": {}}]
        if s == 220:
            entries = [{"n": 2, "kind": "said", "at_us": 1_220_000_000, "said": {}}, {"n": 3, "kind": "said", "at_us": 1_219_000_000, "said": {"answers": "l-1"}}]
        starts.take({"at_ms": 1_000_000 + s * 1000, "seq": seq, "people": [{"visit": {"id": f"visit-{s // 200}", "spoken": 150 <= s < 200 or s >= 220}}] if here else [],
                     "happened": {"n": n, "entries": entries}})
    told = starts.told()
    assert "| somebody there before and after | 1 | 1 | 1 | 1 | 1 | 1 | 1 |" in told, told
    assert "| nobody there, or only on one side | 1 | 0 | 0 | 0 | 0 | 0 | 1 |" in told, told
    assert "2.5 s in the middle" in told or "4.0 s at most" in told, told
    assert "less than two minutes" not in told, told
    starts.starts.append({**starts.starts[-1], "at": starts.starts[-1]["at"] + 60_000})
    assert "**1 of them began less than two minutes" in starts.told()
    # Learn's: behind a gap the new `seq` is past the old one, and two starts each begin at one: the program's mark tells both. And a record that breaks off isn't a silence.
    world = lambda s, seq: {"at_ms": 1_000_000 + s * 1000, "seq": seq, "people": [{}], "happened": {"entries": []}}
    for boots, many in (("a", "b", "c"), 2), ((None, None, None), 0):
        starts = Starts()
        for s in range(100):
            starts.take(world(s, s + 1), boots[0])
        starts.take(world(400, 150), boots[1])
        for s in range(401, 407):
            starts.take(world(s, 1 + s if s > 401 else 151), boots[2])
        assert len(starts.starts) == many, (boots, starts.starts)
        if many:
            assert "| somebody there before and after | 2 | 0 | 0 | 0 | 0 | 0 | 0 |" in starts.told(), starts.told()
    print("ok")


def main():
    testing, paths, span = why_anew.asked(__doc__)
    if testing:
        return test()
    starts = Starts()
    for _, world, boot in why_anew.read(paths, ("world/state",), *span, boot=True):
        starts.take(world, boot)
    if not starts.last:
        sys.exit("NOTHING READ: no world/state in that stretch")
    print(starts.told())


if __name__ == "__main__":
    main()
