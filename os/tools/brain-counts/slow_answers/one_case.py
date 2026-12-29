#!/usr/bin/env python3
"""One question of a list, step by step: what was heard, decided and said, from its first word on. For a question with a pause in it: did the lamp answer the half, and when did it know of the rest?

    one_case.py CASE FOLDER...       CASE: the beginning of the list's own case ids, as `pause-`; each folder with `cases.jsonl` and `bus.jsonl`, or `.gz`
    one_case.py --lines ID,ID,... RUN     lines of a day by the ends of their ids, from a little before each began until its answer sounds; seconds from its last sound. For a question that others
                                          talk on behind: when did the lamp know which words were the caller's, and what kept it silent then?
    one_case.py --test

Seconds from the end of the question as it was played. It prints counts of words, clocks, states and codes; no word anybody said, no name, no place."""
import os
import sys
import tempfile
import json

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import as_played as P

S = P.A.slow
S.WANTED += ("act/request",)


def steps(told, begins, ends):
    """What happened from `begins` to 8 s behind `ends`: (ms, what)."""
    names, turns, out, decided = {}, {}, [], {}
    short = lambda line: names.setdefault(line, f"line {len(names) + 1}")
    for at, topic, body in told:
        if topic == "mind/decision" and body.get("cause") == "line":
            decided[body["id"]] = body["cause_id"]
        if not begins <= at <= ends + 8_000:
            continue
        if topic == "hearing/turn":
            if turns.get(body["line"]) != body["state"]:
                turns[body["line"]] = body["state"]
                out.append((at, f"{short(body['line'])}: {body['state']}"))
        elif topic == "hearing/line":
            marks = [name for name in ("another_voice", "again", "finished", "joins", "goes_on") if body.get(name)]
            told_too = "".join(f", {name} {body[name]}" if isinstance(body[name], (str, bool)) else f", {name}" for name in marks)
            words = len((body.get("words") or "").split())
            out.append((at, f"{short(body['line'])}: {words} words{', over' if body.get('final') else ''}{told_too}"))
        elif topic in ("call/verdict", "call/pause"):
            what = f"for the lamp: {body['called'].get('open')}, {body['called'].get('why')}" if topic == "call/verdict" and body.get("called") else at_a_pause(body, short)
            out.append((at, f"{short(body.get('line'))}: {topic}{', settled' if body.get('settled') else ''}; {what}"))
        elif topic == "mind/decision" and body.get("cause") == "line":
            out.append((at, f"{short(body['cause_id'])}: the answer is over: {body.get('over') or ('said' if body.get('said') else body.get('quiet'))}{', with ' + ' and '.join(map(short, body['also'])) if body.get('also') else ''}"))
        elif topic == "act/progress" and body.get("kind") == "speech":
            cause = decided.get(body.get("cause"), body.get("cause"))
            whose = names.get(cause, "none of these lines")
            why = f" ({body['why']})" if body.get("why") else ""
            since = f", asked {body['took_ms'] / 1000:.1f} s before" if body["status"] == "started" and body.get("took_ms") else ""
            out.append((at, f"speech for {whose}: {body['status']}{why}{since}"))
    return out


def at_a_pause(body, short):
    """What the mind told of a pause: whether they have finished, and of a line with others in it how many of its words are the caller's."""
    told = [f"finished {body['finished']}"] if body.get("finished") else []
    told += [f"{key} {value}" for key, value in body.items() if isinstance(value, bool)]
    if body.get("theirs"):
        told.append(f"the caller's words are {body['theirs'][0]} to {body['theirs'][1]}")
    if body.get("leaves"):
        told.append(f"leaves the answer to {short(body['leaves'])}")
    return ", ".join(told)


def by_line(ends, runs):
    for run in runs:
        told = sorted(S.rows(run), key=lambda one: one[0])
        for end in ends:
            of = [(at, topic, body) for at, topic, body in told if topic in ("hearing/turn", "hearing/line") and str(body.get("line", "")).endswith(end)]
            if not of:
                continue
            line, begins = of[0][2]["line"], of[0][0]
            over = next((at for at, topic, body in of if topic == "hearing/line" and body.get("final")), of[-1][0])
            causes = {line} | {body["id"] for _, topic, body in told if topic == "mind/decision" and line in (body.get("cause_id"), *(body.get("also") or []))}
            sounds = next((at for at, topic, body in told if at >= begins and topic == "act/progress" and body.get("kind") == "speech" and body.get("status") == "started" and body.get("cause") in causes), over)
            print(f"\n## {line[-14:]}, {S.clock(begins)}: open for {(over - begins) / 1000:.1f} s, its answer sounds {(sounds - over) / 1000:.1f} s behind its end")
            before = None
            for at, what in steps(told, begins - 1_000, max(over, sounds) - 7_900):
                if what != before:
                    print(f"  {(at - over) / 1000:+.1f}  {what}")
                before = what


def main(case, folders):
    for folder in folders:
        told = sorted(S.rows(folder), key=lambda one: one[0])
        for one in P.cases(folder):
            if not str(one.get("id")).startswith(case):
                continue
            begins, ends = one["said"][0]["from"], one["said"][-1]["to"]
            print(f"\n## {one['id']}, {(ends - begins) / 1000:.1f} s long, {S.clock(ends)}")
            before = None
            for at, what in steps(told, begins, ends):
                if what != before:
                    print(f"  {(at - ends) / 1000:+.1f}  {what}")
                before = what


def test():
    base = 1_798_000_000_000
    row = lambda at, topic, **body: json.dumps({"t": topic, "at": base + at, "b": body})
    told = [row(1_100, "hearing/turn", line="a", state="speaking"), row(1_200, "hearing/turn", line="a", state="speaking"), row(3_000, "hearing/line", line="a", final=True, words="who was it"),
            row(3_050, "call/verdict", line="a", settled=True, called={"open": True, "why": "name"}, at_us=1), row(5_500, "act/progress", id="s", status="started", kind="speech", what="say", cause="a", took_ms=2_000, at_us=1),
            row(20_000, "hearing/line", line="z", final=True, words="secret")]
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "bus.jsonl"), "w") as out:
            out.write("\n".join(told))
        got = steps(sorted(S.rows(folder), key=lambda one: one[0]), base + 1_000, base + 5_000)
    assert [what for _, what in got] == ["line 1: speaking", "line 1: 3 words, over", "line 1: call/verdict, settled; for the lamp: True, name", "speech for line 1: started, asked 2.0 s before"], got
    pause = {"line": "a", "finished": "yes", "others_follow": True, "theirs": [0, 5], "leaves": "b"}
    assert at_a_pause(pause, str.upper) == "finished yes, others_follow True, the caller's words are 0 to 5, leaves the answer to B"
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "bus.jsonl"), "w") as out:
            out.write("\n".join([*told, row(2_000, "call/pause", line="a", finished="not_known", others_follow=True, at_us=1)]))
        by_line(["a"], [folder])
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else by_line(sys.argv[2].split(","), sys.argv[3:]) if sys.argv[1:2] == ["--lines"] and len(sys.argv) > 3 else main(sys.argv[1], sys.argv[2:]) if len(sys.argv) > 2 else sys.exit(__doc__)
