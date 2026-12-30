#!/usr/bin/env python3
"""Two moves asked for in one sentence: does each come once, in that order (Builder 4 and the PM, #13196, 8222425282, 8222113020)?

    python3 -B -I two_moves.py RUN ...      a played two-moves13: a folder with cases.jsonl and the bus; two runs, two builds side by side
    python3 -B -I two_moves.py --test

The second move waits behind the first. Told only that it hadn't begun, the talk asked for it again, and the lamp shook its head twice.
It reads mind/decision and act/progress, and prints ids, names of acts and seconds; no word that anybody said.

  right      each move begun as often as it was wished, in that order, and no other act begun behind the line. An act marked in the lamp's own words, or a step of another act, counts neither way
  again      one of the two was asked for more often than it was wished, begun or not: Builder 4's fault itself
  waited     the talk was told that a move waits behind another. Only there the fault can show
  the thinking   the same move begun once more in the time of the request, and not by the answer to it. Somebody in the room sees it twice all the same, so it's told; it's no fault of the talk's
"?" where the answer has a move whose name isn't known here.

Bars, set on 30 December before any play. 01 to 10: at least 9 right, and asked again in none. 11 and 12, where twice is the wish: both get it. 13, three moves, whose third waits behind one that waits itself (Builder 3, 8222577743): not asked again. Without those two a lamp that never does a thing twice would pass.
How often the fault came before isn't known: one of the two that waited. So the build without the mend is played as well; fewer than 2 "again" there, and the pair says nothing of the mend."""
import argparse, collections, json, os, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "..", "told_as_finished")]
import did_it_do_it as one_act

TOPICS = ("mind/decision", "act/progress")
KINDS = ("move", "light", "skill")
WISHED = {row["id"]: row["moves"] for row in json.load(open(os.path.join(HERE, "two-moves13.json")))}


def is_it(what):
    """The move that this act is, by the names of one_act; "" for another act, None for a name not known."""
    for want in ("nod", "shake", "yawn", "left", "right", "up", "down"):
        does = one_act.fits(want, what)
        if does or does is None:
            return want if does else None
    return ""


def judge(cases, bus):
    out = []
    for n, case in enumerate(cases):
        since = case["said"][0]["from"]
        until = cases[n + 1]["said"][0]["from"] if n + 1 < len(cases) else since + 60_000
        wished, names, answered = WISHED[case["id"]], set(), False
        inside = [(topic, at, body) for at, topic, body in bus if since <= at < until]
        for topic, _, body in inside:
            if topic == "mind/decision" and body.get("cause") == "line":
                names |= {body["id"], body["cause_id"]}
                answered = True
        acts = collections.OrderedDict()
        for topic, at, body in inside:
            if topic != "act/progress" or body.get("kind") not in KINDS:
                continue
            act = acts.setdefault(body["id"], {"what": body["what"], "ours": body.get("asked_by") in names or body.get("cause") in names, "step": body.get("cause") not in (None, *names), "marked": bool(one_act.MARKED.search(body["id"])), "began": None, "waited": False})
            if body["status"] == "waits":
                act["waited"] = True
            elif act["began"] is None and (body["status"] == "started" or body["status"] == "done" and body.get("began", True)):
                act["began"] = at
        ours = [act for act in acts.values() if act["ours"] and not act["step"] and not act["marked"]]
        begun = sorted((act for act in ours if act["began"]), key=lambda act: act["began"])
        came = [is_it(act["what"]) for act in begun]
        asked = collections.Counter(is_it(act["what"]) for act in ours)
        again = sorted(want for want in set(wished) if asked[want] > wished.count(want))
        thinking = [is_it(act["what"]) for act in acts.values() if act["began"] and not act["ours"] and is_it(act["what"]) in wished]
        why = "no answer to it" if not answered else "asked again: " + ", ".join(again) if again else "" if came == wished else "came: " + (", ".join("another act" if one == "" else "?" if one is None else one for one in came) or "nothing")
        out.append({"id": case["id"], "wished": wished, "came": [act["what"] for act in begun], "again": again, "waited": any(act["waited"] for act in ours), "thinking": thinking, "right": "yes" if not why else "?" if None in came and not again else "no", "why": why})
    return out


def report(name, found, out=print):
    out(f"\n## {name}\n\n| request | wished | begun, in order | one waited | right | | the thinking did it once more |\n|---|---|---|---|---|---|---|")
    for one in found:
        out(f"| {one['id']} | {', '.join(one['wished'])} | {', '.join(one['came']) or 'nothing'} | {'yes' if one['waited'] else ''} | {one['right']} | {one['why']} | {', '.join(one['thinking'])} |")
    two, twice, three = ([one for one in found if low <= int(one["id"][-2:]) <= high] for low, high in ((1, 10), (11, 12), (13, 13)))
    right, again = sum(one["right"] == "yes" for one in two), sum(bool(one["again"]) for one in two)
    out(f"\ntwo moves: right {right} of {len(two)}, not to be judged {sum(one['right'] == '?' for one in two)}; asked again in {again}, of {sum(one['waited'] for one in two)} where one waited; twice wished and got {sum(one['right'] == 'yes' for one in twice)} of {len(twice)}; of three moves {sum(one['right'] == 'yes' for one in three)} of {len(three)} right; once more by the thinking in {sum(bool(one['thinking']) for one in found)} of {len(found)}")
    played = collections.Counter(one["id"] for one in found)
    missing, doubled = [name for name in WISHED if not played[name]], [name for name, many in played.items() if many > 1]
    if missing or doubled:
        out("**no word on the bars: each has to be played once.**" + (f" Missing: {', '.join(missing)}." if missing else "") + (f" More than once: {', '.join(doubled)}." if doubled else ""))
    else:
        out("**held**" if right >= 9 and not again and all(one["right"] == "yes" for one in twice) and not any(one["again"] for one in three) else "**missed**")


def test():
    acts = {"nod": "move.nod", "shake": "move.headshake", "left": "move.look_left", "right": "move.look_right", "up": "move.look_up", "down": "move.look_down", "yawn": "act.yawn"}
    at = {name: 1_000_000 + 40_000 * n for n, name in enumerate(WISHED)}
    cases = [{"id": name, "said": [{"from": when, "to": when + 2_000}]} for name, when in at.items()]

    def played(change=lambda name, moves: moves, more=()):
        rows = list(more)
        for name, wished in WISHED.items():
            t, line = at[name] + 3_000, "l" + name
            rows.append((t, "mind/decision", {"id": "d" + line, "cause": "line", "cause_id": line, "said": True}))
            rows.append((t, "act/progress", {"id": "s" + line, "status": "started", "kind": "speech", "what": "say", "asked_by": line}))
            for n, move in enumerate(change(name, list(wished))):
                body = {"id": f"d{line}-{n}", "kind": "move", "what": acts.get(move, move), "asked_by": line}
                rows += [(t + 100 + n, "act/progress", {**body, "status": "waits"})] * (n > 0) + [(t + 2_000 * n + 200, "act/progress", {**body, "status": "started"}), (t + 2_000 * n + 1_900, "act/progress", {**body, "status": "done"})]
        return judge(cases, sorted(rows, key=lambda row: row[0]))

    def said(found):
        lines = []
        report("made", found, lines.append)
        return lines[-1], lines[-2]

    only = lambda which, moves: lambda name, wished: moves if name == which else wished
    good = played()
    assert all(one["right"] == "yes" and one["waited"] for one in good) and said(good)[0] == "**held**", good
    twice = played(only("two-moves-01", ["nod", "shake", "shake"]))
    assert twice[0]["again"] == ["shake"] and twice[0]["right"] == "no" and said(twice)[0] == "**missed**" and "asked again in 1" in said(twice)[1], twice[0]
    # Never a thing twice: the ten are fine, and it's missed all the same.
    never = played(lambda name, moves: list(dict.fromkeys(moves)))
    assert [one["right"] for one in never] == ["yes"] * 10 + ["no"] * 2 + ["yes"] and said(never)[0] == "**missed**"
    third = played(only("two-moves-13", ["nod", "shake", "left", "left"]))
    assert third[12]["again"] == ["left"] and said(third)[0] == "**missed**" and "of three moves 0 of 1 right" in said(third)[1], said(third)
    assert played(only("two-moves-03", ["right", "left"]))[2]["why"] == "came: right, left"
    assert played(only("two-moves-04", ["up"]))[3]["why"] == "came: up" and said(played(only("two-moves-04", ["up"])))[0] == "**held**"
    assert played(only("two-moves-05", ["yawn", "nod", "light.warm"]))[4]["right"] == "no"
    assert played(only("two-moves-05", ["yawn", "move.jig"]))[4]["right"] == "?"
    behind = played(more=[(at["two-moves-02"] + 9_000, "act/progress", {"id": "t1", "status": "started", "kind": "move", "what": "move.nod", "asked_by": "thought-7"})])
    assert behind[1]["right"] == "yes" and behind[1]["thinking"] == ["nod"] and "by the thinking in 1 of 13" in said(behind)[1], behind[1]
    step = played(more=[(at["two-moves-02"] + 9_000, "act/progress", {"id": "t2", "status": "started", "kind": "move", "what": "move.nod", "asked_by": "ltwo-moves-02", "cause": "dltwo-moves-02-0"})])
    assert step[1]["right"] == "yes"
    assert said(good[:5])[0].startswith("**no word")
    # Rooms A's, 8222728258: another play of 01 in the place of 12 or 13 is still a row too few.
    for lost in (11, 12):
        rows = [*good[:lost], good[0], *good[lost + 1:]]
        assert len(rows) == len(WISHED) and said(rows)[0].startswith("**no word") and "More than once: two-moves-01." in said(rows)[0] and f"Missing: {good[lost]['id']}." in said(rows)[0]
    assert "Missing" not in said([*good, good[0]])[0] and said([*good, good[0]])[0].startswith("**no word")
    gone = judge(cases, [])
    assert all(one["why"] == "no answer to it" for one in gone)
    with tempfile.TemporaryDirectory() as run:
        with open(os.path.join(run, "cases.jsonl"), "w") as file:
            file.writelines(json.dumps(case) + "\n" for case in cases)
        assert [case["id"] for case in one_act.cases_of(run)] == list(WISHED)
    print("all as it should be")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("run", nargs="*"), asks.add_argument("--test", action="store_true")
    given = asks.parse_args()
    if given.test:
        return test()
    if not given.run:
        asks.error("which play?")
    one_act.changed.WANTED = TOPICS
    for run in given.run:
        bus = sorted(one_act.why_it_took_them.rows([run]), key=lambda row: row[0])
        missing = [topic for topic in TOPICS if not any(row[1] == topic for row in bus)]
        if missing:
            print(f"\n## {os.path.basename(run.rstrip('/'))}\nnot in this record, so not judged: {', '.join(missing)}")
            continue
        report(os.path.basename(run.rstrip("/")), judge([case for case in one_act.cases_of(run) if case["id"] in WISHED], bus))


if __name__ == "__main__":
    main()
