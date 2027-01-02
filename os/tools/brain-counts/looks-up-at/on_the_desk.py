#!/usr/bin/env python3
"""`at_it.py` held on its bar (print 4790: 0 of 42 missed, 5 of 62 taken for one), on clear lines. Of 35 real looks at which nobody would look up it took 13 for one. So: how often does it say "stopped" over what the lamp really wrote at the quiet desk, and how many thoughts are left then?

    URL=... KEY=... python3 -B on_the_desk.py --desk RECORD "2027-01-02 04:05" "2027-01-02 04:45" --began "2027-01-02 04:05:12" --events EVENTS.json [--words FILE]
    python3 -B on_the_desk.py --desk ... --began ... --events ... --check      # asks nobody
    python3 -B on_the_desk.py --test

The files are those of `desk_alone.py` (Brain Loop), and it reads them by that script. Asked is at each find of what somebody does that began a thought on S+B, two rounds. **It gets the newest line of a look that the recorded thought nearest to it was told, and up to three other lines that thoughts before it were told,** each with how long ago. It prints numbers and seconds of the film alone; the words go into `--words`, which stays on that Mac.

**Then the thoughts are replayed** (`a_find_waits.py`, Moves), with what always begins one at once, twelve that wait beginning one, and a find at which both rounds say "stopped" beginning one as well.
**Bars, set before any run:** at most 60 thoughts an hour (S+B 128, without the question 43) · of the moments in `UP` at which a find was asked about within 20 s, at most one missed by both rounds. Fewer than 30 finds asked about, or more than 5 calls failed: no verdict.
`UP` are those of Quiet 2's seven (8299459619 on #13470) that nothing else begins a thought by: the smile has `face.rs`, the word is heard, the sheets of paper are a new thing. One person's judgement of one film."""
import argparse
import concurrent.futures
import pathlib
import sys

import at_it

QWEN = pathlib.Path(__file__).resolve().parent.parent / "qwen"
sys.path.insert(0, str(QWEN))
import one_small_thing as O

D = O.D
UP = {"turns away to the door": 1821, "leans far over": 1967, "sits up after being bent low": 2085, "gets half up": 2210}
WITHIN_S, MOST_AN_HOUR, FEW, FAILED = 20, 60, 30, 5


def told(thoughts):
    """[(when, the newest line of a look that this thought was told)]"""
    lines = [(at_s, O.FOUND.findall(messages[-1]["content"])) for at_s, messages, _ in thoughts]
    return sorted((at_s, found[-1]) for at_s, found in lines if found)


def rows(film, lines, began_s):
    """[(the find, how far the thought lies from it, the row to ask)], in order."""
    out = []
    for find in film["finds"]:
        if find["kind"] != "doing" or not find.get("began", True):
            continue
        at_s = began_s + find["at"]
        when, now = min(lines, key=lambda one: abs(one[0] - at_s))
        before = []
        for earlier, line in reversed([one for one in lines if one[0] < when]):
            if line != now and line not in [what for _, what in before]:
                before.insert(0, [round(when - earlier), line])
            if len(before) == 3:
                break
        out.append((find, abs(when - at_s), {"id": str(len(out)), "before": before, "now": now}))
    return out


def replayed(film, stopped):
    begun, _ = D.F.replay(film, lambda find: D.F.by_kind(D.NOW)(find) or id(find) in stopped, D.F.ways(film)["as said before"], D.FULL)
    edges = [0, *begun, film["seconds"]]
    return len(begun), max(b - a for a, b in zip(edges, edges[1:]))


def clock(seconds):
    return f"{int(seconds) // 60}:{int(seconds) % 60:02}"


def verdict(film, asked, says):
    """`says`: for each row what the two rounds said, True, False or None."""
    failed = sum(one is None for both in says for one in both)
    stopped = {id(find) for (find, _, _), both in zip(asked, says) if all(both)}
    hours = film["seconds"] / 3_600
    print(f"Asked at {len(asked)} finds: \"stopped\" in the first round {sum(both[0] is True for both in says)}, in the second {sum(both[1] is True for both in says)}, in both {len(stopped)}; no answer {failed}.\nAt, in the film, both: " + " ".join(clock(find["at"]) for find, _, _ in asked if id(find) in stopped) + "\n\n| | thoughts | an hour | longest without one |\n|---|---:|---:|---:|")
    for name, which in (("all that somebody does waits", set()), ("\"stopped\" begins one", stopped), ("all that somebody does begins one", {id(find) for find, _, _ in asked})):
        number, longest = replayed(film, which)
        print(f"| {name} | {number} | {number / hours:.0f} | {clock(longest)} |")
        if which is stopped:
            an_hour = number / hours
    missed = 0
    print("\n| to look up for | finds asked about within 20 s | \"stopped\" in both |\n|---|---:|---:|")
    for name, at in UP.items():
        near = [id(find) in stopped for find, _, _ in asked if 0 <= find["at"] - at <= WITHIN_S]
        missed += bool(near) and not any(near)
        print(f"| {clock(at)} {name} | {len(near)} | {sum(near)} |")
    if len(asked) < FEW or failed > FAILED:
        result = "no verdict"
    else:
        result = "HELD" if an_hour <= MOST_AN_HOUR and missed <= 1 else "MISSED"
    print("\n" + result)
    return result


def run(asked, ask):
    def one(job):
        try:
            return at_it.word(ask(at_it.asked(None, job[2]))[1])
        except at_it.first.waits_for.FAULTS:
            return None
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        return list(zip(*(list(four.map(one, asked)) for _ in range(2))))


def test():
    import contextlib
    import io
    film = {"seconds": 2_280, "thoughts": [{"at": 28.0 * n, "long": 1.3, "again_min": 10} for n in range(80)],
            "finds": [{"at": 10.0 * n, "kind": "doing" if n % 4 else "place", "began": n % 4 == 1} for n in range(228)]}
    moment = 'You have the time to yourself: they are busy.\nthis is different there now: "old {n}"\nthis is different there now: "line {n}"'
    thoughts = [(1_000 + one["at"], [{"role": "user", "content": moment.replace("{n}", str(n // 2))}], "") for n, one in enumerate(film["thoughts"])]
    lines = told(thoughts)
    assert len(lines) == 80 and lines[3] == (1_084, "line 1")
    asked = rows(film, lines, 1_000)
    assert len(asked) == 57 and max(far for _, far, _ in asked) < 60 and asked[0][2]["before"] == [] and len(asked[20][2]["before"]) == 3
    its = asked[20][2]
    assert its["now"] not in [what for _, what in its["before"]] and [ago for ago, _ in its["before"]] == sorted((ago for ago, _ in its["before"]), reverse=True) and its["now"] in at_it.asked(None, its)[0]["content"]
    near = lambda find: any(0 <= find["at"] - at <= WITHIN_S for at in UP.values())
    with contextlib.redirect_stdout(io.StringIO()) as shown:
        assert verdict(film, asked, [(near(find), near(find)) for find, _, _ in asked]) == "HELD"
        assert verdict(film, asked, [(False, False)] * 57) == "MISSED" and verdict(film, asked, [(True, True)] * 57) == "MISSED"
        assert verdict(film, asked[:20], [(True, True)] * 20) == "no verdict" == verdict(film, asked, [(None, True)] * 57)
        assert run(asked[:5], lambda _: (1, "stopped")) == [(True, True)] * 5
    assert "line " not in shown.getvalue()
    print("on_the_desk: ok")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("--desk", nargs=3, metavar=("RECORD", "SINCE", "UNTIL"))
    for name in ("began", "events", "words"):
        given.add_argument(f"--{name}")
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    film, thoughts, began_s = D.given_by(given)
    lines = told(thoughts)
    asked = rows(film, lines, began_s)
    far = sorted(one[1] for one in asked)
    print(f"{len(thoughts)} thoughts in the record, {len(lines)} of them told a look's line; {len(asked)} finds to ask about. The thought whose line stands for one lies {far[len(far) // 2]:.0f} s off in the middle, {far[-1]:.0f} at most; {len(asked) - len({row['now'] for _, _, row in asked})} share their line with another.\n")
    if given.check:
        return None
    says = run(asked, lambda messages: at_it.first.waits_for.call(messages, 0, 5))
    verdict(film, asked, says)
    if given.words:
        pathlib.Path(given.words).write_text("\n\n".join(f"{clock(find['at'])} {both}\n{at_it.first.earlier(row)}\nNow: {row['now']}" for (find, _, row), both in zip(asked, says)), encoding="utf-8")
    return None


if __name__ == "__main__":
    main()
