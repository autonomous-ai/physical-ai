#!/usr/bin/env python3
"""Two judges of the same answers, case by case: `by_kind.py` (Sounds) and `../sound-and-stops/whole_by_length.py` (Reviewer 1). Where do they part, and what was to be heard there?

    python3 -B -I two_judges.py FOLDER...        a played list, with its bus.jsonl[.gz] and cases.jsonl[.gz]; topics as for by_kind.py

Reviewer 1's rules are written down here once more, word for word, as that file runs as it is read: each ask by itself, whoever it was for; its length from its first piece to its last by the wall's clock;
wrong if a piece came 5 to 100 ms late, or if a line that nobody was played for opened while it sounded. How it ended isn't asked.

A row is one answer. Beside the two verdicts stands what a listener had of it, by the lamp's own record: all silences between two pieces of its sound, in ms (from 5 on, those between two of its parts apart),
how many lines opened over it, with words or without, played or not, and how it ended. By this alone, set down before it saw a list, a listener would have complained:
  "stopped"      its longest silence within a part is over 0.3 s, and over it no line with words was open and none was played
  "stuttered"    a piece came 5 to 100 ms late, which is heard as a click or a drag
  "waited"       over 1 s between two of its parts, and nobody spoke in it
  "broke off"    it ended before its end, and no line that was played and none for the lamp was over it
  "nothing"      none of these. A late first sound is by_kind's alone, and is told apart
0.3 s: people leave 0.1 to 0.25 s between two phrases. No model, no sound; prints clocks, counts and codes, no word."""
import collections, gzip, importlib.util, json, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("kinds", os.path.join(HERE, "by_kind.py"))
K = importlib.util.module_from_spec(spec)
spec.loader.exec_module(K)
V = K.V
STOPPED_MS, WAITED_MS = 300, 1_000


def clips(folder):
    path = os.path.join(folder, "cases.jsonl")
    with open(path) if os.path.exists(path) else gzip.open(path + ".gz", "rt") as rows:
        return [(one["from"], one["to"], case.get("id")) for case in map(json.loads, filter(str.strip, rows)) for one in case.get("said") or [] if one.get("from") and one.get("to")]


def by_ask(told, played):
    """Reviewer 1's: of each ask how long it was, in seconds, and why it isn't whole."""
    asks, line, out = {}, {}, {}
    for at, topic, body in told:
        if topic == "speaker/played" and body.get("of"):
            asks.setdefault(body["of"], []).append((at, body))
        elif topic == "hearing/turn":
            line.setdefault(body["line"], at)
    for of, some in asks.items():
        some.sort(key=lambda one: one[1]["start_us"])
        if max(body["level"] for _, body in some) <= 0.02:
            continue
        why = []
        if any(5_000 < after["start_us"] - part["end_us"] < 100_000 and part["to"] == after["from"] for (_, part), (_, after) in zip(some, some[1:])):
            why.append("a hole")
        for t in line.values():
            before = [n for n, (at, _) in enumerate(some) if at <= t + 30]
            if not before or t > some[-1][0]:
                continue
            n = before[-1]
            if t - some[n][0] > 200 or some[n][1]["level"] <= 0 and n == 0 or any(since - 200 <= t <= to + 1_500 for since, to, _ in played):
                continue
            why.append("a line of nobody's")
            break
        out[of] = ((some[-1][0] - some[0][0]) / 1000, why)
    return out


def rows(told, played):
    told = sorted(told, key=lambda one: one[0])
    says, _, words_of, verdicts, of = V.read(told)
    began, over = K.began_over(of["hearing/turn"])
    came = {}
    for at, body in of["hearing/turn"]:
        came.setdefault(body["line"], at)
    is_played = lambda line: any(since - 200 <= came[line] <= to + 1_500 for since, to, _ in played)
    cause_of = {body["id"]: body.get("cause") or body["id"] for _, body in of["act/progress"] if body["kind"] == "speech"}
    asks = collections.defaultdict(list)
    his = by_ask(told, played)
    for ask in his:
        asks[cause_of.get(ask, ask)].append(ask)
    answers, out = [one for one in says if one["kind"] == "an answer"], []
    cases = list(K.cases(told))
    assert [one["clock"] for one in answers] == [one["clock"] for one in cases], "the two read other answers"
    for one, hers in zip(answers, cases):
        mine = asks.pop(one.get("cause") or one["id"], [])
        into = [line for line, since in began.items() if line not in one["answers"] and one["begins"] < since < one["ends"] + 150_000]
        speaks = [line for line in into if words_of.get(line) or is_played(line)]
        busy = lambda since, to: any(began[line] < to and over.get(line, float("inf")) > since - 500_000 for line in speaks)
        within, between = [], []
        for parts in one["asks"]:
            for part, after in zip(parts, parts[1:]):
                gap = after["start_us"] - part["end_us"]
                if gap > 5_000 and after["from"] == part["to"]:
                    within.append((gap // 1_000, busy(part["end_us"], after["start_us"])))
        for last, first in zip(one["asks"], one["asks"][1:]):
            gap = first[0]["start_us"] - last[-1]["end_us"]
            if gap > 5_000:
                between.append((gap // 1_000, busy(last[-1]["end_us"], first[0]["start_us"])))
        end = one["act"] or {}
        whole = one["ended"] in (None, "whole") and not (end and end["status"] != "done")
        heard = []
        if any(gap > STOPPED_MS and not somebody for gap, somebody in within):
            heard.append("stopped")
        if any(gap < 100 for gap, _ in within):
            heard.append("stuttered")
        if any(gap > WAITED_MS and not somebody for gap, somebody in between):
            heard.append("waited")
        if not whole and end.get("why") not in ("stopped", "touched") and not any(is_played(line) or verdicts.get(line) for line in into):
            heard.append("broke off")
        out.append(dict(clock=one["clock"], case=next((case for since, to, case in reversed(played) if since <= min(at for at, body in of["speaker/played"] if body.get("of") == one["id"])), None),
                        hers=hers, his=[his[ask] for ask in mine], heard=heard, within=[gap for gap, _ in within], between=[gap for gap, _ in between],
                        lines=(sum(bool(words_of.get(line)) for line in into), sum(not words_of.get(line) for line in into), sum(is_played(line) for line in into)), end="whole" if whole else end.get("why") or str(one["ended"])))
    return out, [his[ask] for some in asks.values() for ask in some]


def main(folders):
    all_, rest = [], []
    for folder in folders:
        some, others = rows(list(V.rows(folder)), clips(folder))
        all_ += [(os.path.basename(os.path.normpath(folder)), one) for one in some]
        rest += others
    late = lambda one: [why for why in one["hers"]["wrong"] if why not in ("late", "its first sound isn't told")]
    case = lambda one: one["hers"]["kind"] in K.KINDS
    his_wrong = lambda one: [why for _, whys in one["his"] for why in whys]
    long = lambda one: one["hers"]["seconds"] >= 10
    his_long = lambda one: any(seconds >= 10 for seconds, _ in one["his"])
    print(f"{len(all_)} answers; and {len(rest)} asks that Reviewer 1 counts and that answer nobody, {sum(seconds >= 10 for seconds, _ in rest)} of them long")
    print(f"long ones: by_kind {sum(long(one) for _, one in all_)}, of them {sum(long(one) and one['hers']['kind'] == 'a long story' for _, one in all_)} as a long story; Reviewer 1 {sum(his_long(one) for _, one in all_)}")
    print("\n| what a listener had, a late first sound apart | answers | by_kind: right | wrong | no case | Reviewer 1: whole | not whole |\n|---|---:|---:|---:|---:|---:|---:|")
    for name in ("nothing", "stopped", "stuttered", "waited", "broke off"):
        some = [one for _, one in all_ if (name in one["heard"] if name != "nothing" else not one["heard"])]
        print(f"| {name} | {len(some)} | {sum(case(one) and not late(one) for one in some)} | {sum(case(one) and bool(late(one)) for one in some)} | {sum(not case(one) for one in some)} | {sum(not his_wrong(one) for one in some)} | {sum(bool(his_wrong(one)) for one in some)} |")
    print("\nEach that differs, between the two or from what a listener had:")
    print("| list | when | behind case | s | by_kind | Reviewer 1 | a listener | silences within, ms | between its parts | lines with words, without, played | ended |\n|---|---|---|---:|---|---|---|---|---|---|---|")
    for name, one in all_:
        verdicts = {bool(his_wrong(one)), bool(one["heard"])} | ({bool(late(one))} if case(one) else set())
        if len(verdicts) > 1:
            hers = f"{one['hers']['kind']}: " + ("; ".join(one["hers"]["wrong"]) or "right") if case(one) else one["hers"]["kind"]
            show = lambda gaps: " ".join(map(str, sorted(gaps, reverse=True)[:5])) or "–"
            print(f"| {name} | {one['clock']} | {one['case']} | {one['hers']['seconds']:.1f} | {hers} | {', '.join(his_wrong(one)) or 'whole'} | {', '.join(one['heard']) or 'nothing'} | {show(one['within'])} | {show(one['between'])} | {', '.join(map(str, one['lines']))} | {one['end']} |")
    return all_


if __name__ == "__main__":
    main(sys.argv[1:])
