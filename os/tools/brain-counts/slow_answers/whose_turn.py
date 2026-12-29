#!/usr/bin/env python3
"""It was asked, its answer is ready, and somebody else talks. What does it wait for, and was that right?

    python3 -B whose_turn.py RUN...
    python3 -B whose_turn.py --test

RUN is what slow.py reads. For each answer whose voice waited while a line that isn't its own was open: how long, how old that line was, what was known of
it and when, what had just happened as the answer began at last, and whom that line turned out to be for. It prints counts, times and the ends of line
ids: no word anybody said, no name, no place.

  freed by  the newest thing said of such a line in the second before the first sound: `ended`, `others` (`to_others`, contract 0.389), `goes_on`,
            `not for it` (its settled verdict), else `-`
  pauses    how often that line had paused before the answer began: only at a pause is anybody asked whom it is for
  at        for each answer that was held, all that was told of the other lines while it was: ms since the answer was ready
  for it    the settled verdict: a line that was for the lamp is one it rightly waited for
At the end, over all: what each way to decide would have cost."""
import bisect
import collections
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import slow

slow.WANTED += ("call/pause",)
SECOND = 1_000
# `hearing/turn` is said again every 100 ms while a line is open; one that nobody renews for this long is over (its `LASTS`).
RENEWED = 500


def lines(told):
    """Each line's life by its id: its states, whom it was said to be for and when, and how that ended."""
    known = collections.defaultdict(lambda: {"states": [], "others": [], "seems": None, "verdict": None, "voice": None, "news": [], "last": 0})
    for at, topic, body in told:
        line = known[body.get("line")]
        if topic == "hearing/turn":
            if line["last"] and at - line["last"] > RENEWED and line["states"][-1][1] != "ended":
                line["states"].append((line["last"] + RENEWED, "ended"))
                line["news"].append((line["last"] + RENEWED, "turn: not renewed"))
            line["last"] = at
            state = body["state"] + {True: ", has words", False: ", no words", None: ""}[body.get("words")]
            if not line["states"] or line["states"][-1][1] != body["state"]:
                line["states"].append((at, body["state"]))
            if state != line.get("told"):
                line["news"].append((at, "turn: " + state))
                line["told"] = state
        elif topic == "call/pause":
            if body.get("to_others") is not None:
                line["others"].append((at, body["to_others"]))
            more = [name for name in ("to_others", "others_follow", "leaves", "theirs") if body.get(name) not in (None, False)] + ["to_others: false"] * (body.get("to_others") is False)
            line["news"].append((at, " ".join(["pause:", str(body.get("finished")), *more])))
        elif topic == "hearing/line":
            line["news"].append((at, f"line: {'final' if body.get('final') else 'so far'}, {len((body.get('words') or '').split())} words"))
            if body.get("final") and not any(state == "ended" for _, state in line["states"]):
                line["states"].append((at, "ended"))
            if (body.get("sound") or {}).get("voice") is not None:
                line["voice"] = body["sound"]["voice"]
            # A later line puts right whose an older one was.
            for one in body.get("voices", []):
                known[one["of"]]["voice"] = one.get("voice")
        elif topic == "call/verdict":
            if body.get("seems_for_it") and line["seems"] is None:
                line["seems"] = at
            if body["called"]["open"] and line["seems"] is None:
                line["seems"] = at
            line["news"].append((at, f"verdict: {'for it' if body['called']['open'] else 'not for it'}{', settled' if body.get('settled') else ''}{', seems for it' if body.get('seems_for_it') else ''}"))
            if body.get("settled"):
                line["verdict"] = (at, body["called"]["open"])
    for line in known.values():
        if line["states"] and line["last"] and line["states"][-1][1] != "ended":
            line["states"].append((line["last"] + RENEWED, "ended"))
    # A line that was only told of once it was over never held anybody.
    return {name: line for name, line in known.items() if name and line["last"]}


def waited_for(answer, known):
    """The other lines that were open while the voice waited with this answer."""
    sound = answer["at"] + answer["all"]
    ready = sound - answer["waits"] - answer["maker"]
    out = []
    for name, line in known.items():
        began = line["states"][0][0]
        ended = next((at for at, state in line["states"] if state == "ended"), None)
        if name == answer["line"] or began > sound or (ended is not None and ended < ready):
            continue
        news = [(at, "ended") for at in [ended] if at] + [(at, "others") for at, is_so in line["others"] if is_so]
        news += [(at, "goes_on") for at, state in line["states"] if state == "goes_on"]
        if line["verdict"] and not line["verdict"][1]:
            news.append((line["verdict"][0], "not for it"))
        last = max((one for one in news if sound - SECOND <= one[0] <= sound), default=(0, "-"))
        out.append({
            "line": name, "older": ready - began, "after": max(0, (ended or sound) - ready), "freed": last,
            "pauses": sum(state == "pausing" and at <= sound for at, state in line["states"]),
            "others": next((at - began for at, is_so in line["others"] if is_so), None),
            "seems": line["seems"] is not None and line["seems"] <= sound,
            "went_on": next((at - began for at, state in line["states"] if state == "goes_on"), None),
            "voices": (known.get(answer["line"], {}).get("voice"), line["voice"]),
            "for_it": line["verdict"][1] if line["verdict"] else None})
    return ready, sound, out


def tell(told):
    told = sorted(told, key=lambda one: one[0])
    known = lines(told)
    answers = slow.answers(told, {}, [])
    count, rows, late = collections.Counter(), [], collections.Counter()
    for answer in answers:
        ready, sound, others = waited_for(answer, known)
        if not others:
            continue
        waited = sound - ready
        count["answers"] += 1
        # The first sound is told half a second after it is asked for where nothing holds it.
        held = waited > SECOND
        count["held"] += held
        freed = max((one["freed"] for one in others))[1]
        if held:
            late[freed] += 1
        rows.append(f"  {slow.clock(answer['at'])}  waited {waited / 1000:.1f} s{' HELD' if held else ''}, freed by {freed}   {answer['line'][-14:]}")
        for one in others:
            count["lines"] += 1
            count[{True: "for it", False: "not for it", None: "never judged"}[one["for_it"]]] += 1
            if one["for_it"]:
                count["for it, and seemed so in time"] += one["seems"]
            elif held:
                count["held, by a line not for it"] += 1
                count["held, by a line not for it that nobody was asked about"] += one["pauses"] == 0
                count["held, by a line not for it that had seemed for it"] += one["seems"]
                count["held, by a line not for it, both with a number"] += None not in one["voices"]
                count["held, by a line not for it, with another number than the asker"] += None not in one["voices"] and one["voices"][0] != one["voices"][1]
                count["held, by a line not for it that was told as another voice's"] += one["went_on"] is not None
            at = [f"{at - ready:+.0f} {what}" for at, what in known[one["line"]]["news"] if held and ready - 2 * SECOND <= at <= sound + SECOND]
            told_so = "never" if one["others"] is None else f"{one['others'] / 1000:.1f} s after it began"
            voice = "never" if one["went_on"] is None else f"{one['went_on'] / 1000:.1f} s after it began"
            same = "not known" if None in one["voices"] else "the same" if one["voices"][0] == one["voices"][1] else "another"
            rows.append(f"      {one['line'][-14:]}: begun {one['older'] / 1000:+.1f} s before it was ready, open {one['after'] / 1000:.1f} s more, {one['pauses']} pauses, for others: {told_so}, another's voice: {voice} (its number at the end: {same}), "
                        f"seemed for it: {'yes' if one['seems'] else 'no'}, was for it: {one['for_it']}")
            if at:
                rows.append("          at " + " | ".join(at))
    print(f"{len(answers)} answers aloud; {count['answers']} beside another open line, {count['held']} of them held over a second")
    print("held ones, freed by: " + (", ".join(f"{name} {n}" for name, n in late.most_common()) or "none"))
    for name in ("lines", "for it", "for it, and seemed so in time", "not for it", "never judged", "held, by a line not for it",
                 "held, by a line not for it that nobody was asked about", "held, by a line not for it that had seemed for it", "held, by a line not for it, both with a number",
                 "held, by a line not for it, with another number than the asker", "held, by a line not for it that was told as another voice's"):
        print(f"{name}: {count[name]}")
    print("\n".join(rows))
    return count


def test():
    """One answer, held 7 s by somebody who never pauses, freed as they end; and one line that was for the lamp."""
    us = 1_000
    told = [
        (0, "call/verdict", {"line": "x", "at_us": 0, "called": {"open": False}}),
        (1_000, "hearing/turn", {"line": "a", "state": "speaking"}),
        (3_000, "hearing/turn", {"line": "a", "state": "ended"}),
        (3_000, "hearing/line", {"line": "a", "final": True, "start_us": 1_000 * us, "sound": {"for_ms": 1_500, "voice": 1}}),
        (3_100, "call/verdict", {"line": "a", "at_us": 3_100 * us, "settled": True, "called": {"open": True}}),
        (3_100, "mind/decision", {"id": "d", "cause": "line", "cause_id": "a"}),
        (3_500, "hearing/turn", {"line": "b", "state": "speaking"}),
        *[(at, "hearing/turn", {"line": "b", "state": "pausing" if 6_000 <= at < 7_000 else "resumed"}) for at in range(3_600, 11_000, 100)],
        (11_000, "hearing/turn", {"line": "b", "state": "ended"}),
        (3_200, "hearing/turn", {"line": "z", "state": "speaking"}),
        (11_020, "hearing/line", {"line": "b", "final": True, "start_us": 3_500 * us, "sound": {"for_ms": 7_400, "voice": 1}}),
        (11_050, "call/verdict", {"line": "b", "at_us": 11_050 * us, "settled": True, "called": {"open": False}}),
        (11_400, "act/progress", {"kind": "speech", "status": "started", "cause": "d", "at_us": 11_400 * us, "took_ms": 7_400}),
        (12_000, "hearing/turn", {"line": "c", "state": "speaking"}),
        (13_000, "hearing/line", {"line": "c", "start_us": 12_000 * us, "voices": [{"of": "b", "voice": 2}]}),
    ]
    count = tell(told)
    assert count["held"] == 1 and count["held, by a line not for it that nobody was asked about"] == 0 and count["lines"] == 1, count
    assert count["held, by a line not for it, with another number than the asker"] == 1, count
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:]:
        for run in sys.argv[1:]:
            print(f"## {os.path.basename(os.path.normpath(run))}")
            tell(list(slow.rows(run)))
    else:
        sys.exit(__doc__)
