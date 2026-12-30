#!/usr/bin/env python3
"""A voice begins while the lamp answers. Today the answer stands still at each, until it's known whom the voice meant. Whose may it be taken for, till something says otherwise?

    python3 -B -I a_voice_begins_into_it.py [--from HH:MM] [--to HH:MM] RUN...

RUN as voice_among_people.py reads it, with act/progress, call/verdict, hearing/line, hearing/turn, mind/decision, speaker/played, voice/saying, world/state. hear-m2, Builder 4 and the PM on
#13270 (30 December, 23:07 to 23:17): among people who go on talking, 20 of 29 answers came in pieces, and that a line is others' is known only as it ends.

Lines that began after an answer's first sound and before its last, not the asker's own. Four facts, each as it was told when the line began and by nothing told later:

  the line before     the newest line before it, one whose words were known, was settled as "not for the lamp"
  a person's before   the newest such line that isn't the asker's own was settled as said to a person (`said_to`), and was over at most 30 s before (as long as the world holds a verdict):
                      at the first voice into an answer the line before is always the asker's (Stage)
  each other          `world/state`'s `talking_to` said `each_other`
  busy                `world/state`'s `room` said `busy`

Of each fact, had such a line been taken for others':

  saved   of the seconds the answers stood still (holes of a tenth of a second and more): those in which every line that was open or not judged yet was such a line
  harm    of such lines: how many the mind judged in the end to be for the lamp, and how long it took until that was known. By the mind's verdict: where that was wrong, this is too

Bars, set before any run: at least half of the seconds saved; of at least 40 such lines at most 1 in 20 for the lamp; at most one of those known only after more than 2 s. Clocks and seconds only:
no word, no name."""
import argparse, bisect, datetime, importlib.util, os

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("holes", os.path.join(HERE, "holes.py"))
H = importlib.util.module_from_spec(spec)
spec.loader.exec_module(H)
V = H.V
V.TOPICS += ("world/state",)
LEAST, HARM, KNOWN_S = 40, 20, 2.0
HOLDS_MS = 30_000
FACTS = "the line before", "a person's before", "each other", "busy"


def lines(of):
    """Of each line: when it was first told, the last told of its state, when it was over, when it was first told to have words, and each verdict on it."""
    out = {}
    for at, body in of["hearing/turn"]:
        one = out.setdefault(body["line"], {"began": at, "states": [], "over": None, "worded": None, "verdicts": []})
        one["states"].append((at, body["state"]))
        one["worded"] = at if one["worded"] is None and body.get("words") is True else one["worded"]
        one["over"] = at if body["state"] == "ended" else None
    for at, body in of["call/verdict"]:
        if body.get("line") in out:
            out[body["line"]]["verdicts"].append((at, bool(body.get("settled")), body["called"]["open"], body.get("said_to")))
    return out


def open_at(line, at):
    """It may be for the lamp at `at`: somebody still speaks, or nothing settled is known of it."""
    told = [one for one in line["states"] if one[0] <= at]
    if not told:
        return False
    when, state = told[-1]
    if state != "ended":
        return at - when <= H.LASTS_MS
    return at - when < 20_000 and not any(settled and judged <= at for judged, settled, *_ in line["verdicts"])


def newest_before(name, all_lines, but=()):
    """The newest line whose words were known as this one began, and what was settled of it by then."""
    began = all_lines[name]["began"]
    before = [(one["began"], other) for other, one in all_lines.items() if other != name and other not in but and one["began"] < began and one["worded"] is not None and one["worded"] <= began]
    if not before:
        return None, None
    _, newest = max(before)
    known = [(opened, to) for at, settled, opened, to in all_lines[newest]["verdicts"] if settled and at <= began]
    return newest, known[-1] if known else None


def behind_a_no(name, all_lines, asked):
    newest, known = newest_before(name, all_lines)
    return newest not in asked and known is not None and not known[0]


def behind_a_persons(name, all_lines, asked):
    newest, known = newest_before(name, all_lines, asked)
    if known is None or known != (False, "person"):
        return False
    began = all_lines[name]["began"]
    ended = [at for at, state in all_lines[newest]["states"] if state == "ended" and at <= began]
    return bool(ended) and began - ended[-1] <= HOLDS_MS


def looked(told):
    says, holes = H.holes(told)
    _, _, _, _, of = V.read(told)
    clocks = sorted((body["at_us"], at * 1000 - body["at_us"]) for at, body in of["act/progress"] if body.get("at_us"))
    wall = lambda us: (us + (min(clocks, key=lambda clock: abs(clock[0] - us))[1] if clocks else 0)) / 1000
    worlds = [at for at, _ in of["world/state"]]

    def world(at, name):
        here = bisect.bisect(worlds, at)
        return of["world/state"][here - 1][1].get(name) if here else None

    all_lines, answers, into, stood, saved = lines(of), 0, {}, 0.0, dict.fromkeys(FACTS, 0.0)
    for one in says:
        if one["kind"] != "an answer":
            continue
        answers += 1
        begins, ends, asked = wall(one["begins"]), wall(one["ends"]), set(one["answers"])
        mine = {}
        for name, line in all_lines.items():
            if begins < line["began"] < ends and name not in asked:
                told_so = behind_a_no(name, all_lines, asked), behind_a_persons(name, all_lines, asked), world(line["began"], "talking_to") == "each_other", world(line["began"], "room") == "busy"
                mine[name] = {fact for fact, so in zip(FACTS, told_so) if so}
                settled = [opened for _, is_settled, opened, _ in line["verdicts"] if is_settled]
                known = min((at for at, _, opened, _ in line["verdicts"] if opened), default=line["began"])
                into[name] = {"at": line["began"], "facts": mine[name], "for_lamp": settled[-1] if settled else None, "known": (known - line["began"]) / 1000}
        for hole in holes:
            if hole["kind"] != "an answer" or not begins <= hole["at"] <= ends:
                continue
            stood += hole["gap"]
            # Looked at every tenth of a second, as one line may make way for the next within it.
            steps = max(1, round(hole["gap"] * 10))
            for step in range(steps):
                there = [name for name, line in all_lines.items() if name not in asked and open_at(line, hole["at"] + step * 100)]
                for fact in FACTS:
                    saved[fact] += hole["gap"] / steps if there and all(fact in mine.get(name, ()) for name in there) else 0
    return answers, list(into.values()), stood, saved, bool(worlds)


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    clock = lambda at, form="%H:%M": datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime(form)
    answers, into, stood, saved, no_world = 0, [], 0.0, dict.fromkeys(FACTS, 0.0), 0
    # Each run by itself: two lists may use the same ids.
    for run in args.runs:
        count, some, still, spared, world = looked([row for row in V.rows(run) if args.begins <= clock(row[0]) < args.ends])
        answers, into, stood, no_world = answers + count, into + some, stood + still, no_world + (not world)
        saved = {fact: saved[fact] + spared[fact] for fact in FACTS}
    print(f"answers begun: {answers}; they stood still for {stood:.1f} s together")
    if no_world:
        print(f"without world/state in the record: {no_world} of {len(args.runs)}; there two of the four facts aren't told")
    for_it = lambda some: [one for one in some if one["for_lamp"]]
    never = sum(one["for_lamp"] is None for one in into)
    print(f"voices that began into one: {len(into)}; for the lamp {len(for_it(into))}, not for it {len(into) - len(for_it(into)) - never}, never judged {never}")
    for fact in FACTS:
        some = [one for one in into if fact in one["facts"]]
        judged, harm = [one for one in some if one["for_lamp"] is not None], for_it(some)
        late = [one for one in harm if one["known"] > KNOWN_S]
        print(f"\n{fact}: {len(some)} such voices, judged {len(judged)}")
        print(f"  saved {saved[fact]:.1f} s" + (f", {100 * saved[fact] / stood:.0f}%: {'held' if 2 * saved[fact] >= stood else 'MISSED'} (bar: half)" if stood else ""))
        few = "too few for the bar" if len(judged) < LEAST else "held" if len(harm) * HARM <= len(judged) else "MISSED"
        print(f"  for the lamp in the end {len(harm)}: {few} (bar: 1 in {HARM} of at least {LEAST}); known only after more than {KNOWN_S:.0f} s {len(late)}: {'held' if len(late) <= 1 else 'MISSED'} (bar: one)")
        for one in sorted(harm, key=lambda one: one["at"]):
            print(f"    {clock(one['at'], '%H:%M:%S')}, known after {one['known']:.1f} s")


if __name__ == "__main__":
    main()
