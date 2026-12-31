#!/usr/bin/env python3
"""Fewer questions "where a thing is", with nothing lost (the PM's measure, 8247088539 on #13331, 31 December): of the answers that the new rule leaves out in an hour, how many held something new? It must be 0. No model is asked, and no word of anybody's is printed.

    where_loses_nothing.py RECORD --bus FILE... --from "2026-12-31 13:30" --to "2026-12-31 14:30"      mind/state thought/step body/joint_states body/gaze_command
    where_loses_nothing.py --test

**The rule** (`brain-loop/where-tonight`): asked once a thought names another thing, or the same by other words; from where the lamp stands now, asked again only once a look has said that something came, went or lies elsewhere. Has the lamp turned:
- **a:** the joints say how much further over it lies, and nobody is asked, unless the arm has gone up or down
- **b:** it is asked, as today
**New** is a place that lies 5 % of the picture and more from where the last one would be now (`why_it_asks_where.py`; no record knows how large the thing is, and most are larger). Had a look said "moved" since its place was last found as it was, or does the next one within ten seconds, the rule asks as well: not
left out, and how much later stands beside it. An answer of which nobody knows how the lamp stood counts as new. How far each lay off stands behind its time: 5 to 10 % may be the answer that wavers, as a thing is about as wide.
The program believes a look only if its picture is newer than the one asked in and taken from the same stand; the script goes by when it answered. So each new one that only a look's word saves is printed with its time as well (Mirror PM, 8247278847): **a 0 is one only if they all stand.**
**What it can't see:** an answer "it isn't there" and a failed one leave no trace on the bus."""
import json
import pathlib
import re
import sys
import tempfile

sys.path[:0] = [str(pathlib.Path(__file__).resolve().parents[1] / name) for name in ("restless", "with-me", "qwen")]
import why_it_asks_where as why  # noqa: E402
import with_me  # noqa: E402

SOON = 10_000
MOVES = re.compile(r"(new|gone|moved)\b", re.I)


def line(text, label):
    found = re.findall(rf"^\W*{label}\W*?:[ \t]*(.*)$", text, re.M | re.I)
    return found[-1].strip(' "*') if found else None


def looks(folder):
    """When a look had answered that a thing came, went or lies elsewhere, or didn't say of what kind the change is."""
    out = []
    for row in with_me.rows(folder):
        text = with_me.of(row, "words", "text") if row.get("what") == "answered" and with_me.of(row, "facts", "ended") == "whole" else None
        if text and (line(text, "changed") or "").lower().startswith("yes"):
            thing = line(text, "thing")
            if thing is None or MOVES.match(thing):
                out.append(row["at_ms"])
    return sorted(out)


def judged(answers, moved, by_joints):
    """[("asked" | "later" | "left out", whether it held something new, how much later in ms, when, whether only a look's word has it asked, how far off)]"""
    out = []
    for one in answers:
        asks = one["why"] in (why.ANOTHER, why.OTHER_WORDS, why.FIRST) or one["why"] == why.TURNED and not (by_joints and one["arm_stands"])
        said = [at for at in moved if (one["since"] or 0) < at <= one["at"] + SOON]
        new = one["new"] is not False
        if asks or any(at <= one["at"] for at in said):
            out.append(("asked", new, 0, one["at"], not asks, one.get("off")))
        elif said:
            out.append(("later", new, said[0] - one["at"], one["at"], True, one.get("off")))
        else:
            out.append(("left out", new, None, one["at"], False, one.get("off")))
    return out


def tell(answers, moved):
    if not answers:
        return "NOT COUNTED: no answer in that time"
    verdicts = []
    print(f"{len(answers)} answers with a place, {len(moved)} looks that had something moved\n\n| | asked | later | left out | **of these new** |\n|---|---:|---:|---:|---:|")
    for name, by_joints in (("a, turned: by the joints", True), ("b, turned: asked", False)):
        each = judged(answers, moved, by_joints)
        many = {what: [one for one in each if one[0] == what] for what in ("asked", "later", "left out")}
        lost = [one for one in many["left out"] if one[1]]
        print(f"| {name} | {len(many['asked'])} | {len(many['later'])} | {len(many['left out'])} | **{len(lost)}** |")
        verdicts.append((name, lost, max((one[2] for one in many["later"] if one[1]), default=0), len(many["left out"]), [one for one in each if one[1] and one[4]]))
    for name, lost, late, out, by_look in verdicts:
        verdict = "NO VERDICT, nothing left out" if not out else "HELD" if not lost else "MISSED"
        print(f"\n**{name}: {verdict}**; the latest that was new comes {late / 1_000:.1f} s later" + "".join(f"\n- new and left out: {time_of(one[3])}, {far(one[5])}" for one in lost) + "".join(f"\n- new, and asked only by a look's word, to be looked up: {time_of(one[3])}, {far(one[5])}" for one in by_look))
    return [(len(lost), out) for _, lost, _, out, _ in verdicts]


def far(off):
    return "nobody knows how far off" if off is None else f"{100 * off:.0f} % of the picture off"


def time_of(at_ms):
    return why.time.strftime("%H:%M:%S", why.time.gmtime(at_ms / 1_000 + 7 * 3_600))


def test():
    def one(what, new=False, arm=True, at=100_000, since=50_000):
        return {"why": what, "new": new, "arm_stands": arm, "at": at, "since": since}
    kinds = lambda answers, moved, joints: [row[:3] for row in judged(answers, moved, joints)]  # noqa: E731
    assert kinds([one(why.ANOTHER, None), one(why.OTHER_WORDS), one(why.FIRST, None)], [], True) == [("asked", True, 0), ("asked", False, 0), ("asked", True, 0)]
    assert kinds([one(why.TURNED, True), one(why.TURNED, True, arm=False)], [], True) == [("left out", True, None), ("asked", True, 0)]
    assert kinds([one(why.TURNED, True)], [], False) == [("asked", True, 0)]
    different = [one(why.DIFFERENT), one(why.DIFFERENT, True), one(why.DIFFERENT, None)]
    assert kinds(different, [], True) == [("left out", False, None), ("left out", True, None), ("left out", True, None)]
    assert kinds(different[1:2], [60_000], True) == [("asked", True, 0)] and kinds(different[1:2], [104_000], True) == [("later", True, 4_000)]
    # Before its place was last found as it was that is settled; and behind ten seconds nobody knows that it is the same.
    assert kinds(different[1:2], [40_000, 111_000], True) == [("left out", True, None)]
    assert tell(different[:1], []) == [(0, 1), (0, 1)] and tell(different, []) == [(2, 3), (2, 3)] and tell([one(why.TURNED, True)], []) == [(1, 1), (0, 0)] and tell([], []).startswith("NOT")
    def state(at, place, seen_s, yaw=0):
        return [(seen_s * 1_000, "body/joint_states", {"name": list(why.NAMES), "position": [yaw, 0, 0, 0, 0]}), (at, "mind/state", {"at_us": at * 1_000, "attends": {"step": "s-1", "to": "thing", "at": {"x": place, "y": 0.5}, "seen_at_us": seen_s * 1_000_000}})]
    # Found, said again of a newer picture, and then elsewhere: what a look said before that newer one is settled.
    rows = [(9_000, "thought/step", {"id": "s-1", "attends": {"to": "thing", "what": "the mug"}}), *state(10_000, 0.4, 9), *state(20_000, 0.4, 19), *state(30_000, 0.7, 29)]
    answers = why.count(rows)[0]
    assert [(one["why"], one["new"], one["since"]) for one in answers] == [(why.FIRST, None, None), (why.DIFFERENT, True, 20_000)], answers
    assert kinds(answers, [15_000], True)[1] == ("left out", True, None) and kinds(answers, [25_000], True)[1] == ("asked", True, 0)
    with tempfile.TemporaryDirectory() as folder:
        texts = ["changed: yes\nthing: moved, the mug\nseen: x", "changed: yes\nthing: no\nseen: x", "changed: no", "changed: yes\nseen: x", "changed: yes\nthing: changed, the lamp\nseen: x", "seeing: a desk\nattending: thing, the mug", "changed: yes\nthing: new, a cup\nseen: x"]
        rows = [{"what": "answered", "at_ms": n, "facts": {"ended": "whole"}, "words": {"text": text}} for n, text in enumerate(texts)] + [{"what": "answered", "at_ms": 9, "facts": {"ended": "failed"}, "words": {"text": texts[0]}}]
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
        assert looks(folder) == [0, 3, 6]


def main():
    if "--test" in sys.argv:
        why.test()
        test()
        return print("\ntest: green")
    if len(sys.argv) < 4 or "--bus" not in sys.argv:
        sys.exit(__doc__)
    ms = lambda text: (why.calendar.timegm(why.time.strptime(text, "%Y-%m-%d %H:%M")) - 7 * 3_600) * 1_000  # noqa: E731
    since, until = (ms(sys.argv[sys.argv.index(name) + 1]) for name in ("--from", "--to"))
    files = []
    for name in sys.argv[sys.argv.index("--bus") + 1:]:
        if name.startswith("--"):
            break
        files.append(name)
    answers, _, seen = why.count(why.read(files), lambda at: since <= at < until)
    if missing := [topic for topic in why.TOPICS if not seen[topic]]:
        sys.exit("NOT COUNTED: not in this recording: " + " ".join(missing))
    moved = [at for at in looks(sys.argv[1]) if since - 600_000 <= at < until + SOON]
    found = tell(answers, moved)
    if isinstance(found, str):
        sys.exit(found)


if __name__ == "__main__":
    main()
