#!/usr/bin/env python3
"""What it said by itself twice within two minutes: why did nothing hold the second?

    python3 -B -I said_twice.py [--from HH:MM] [--to HH:MM] [--journal PAI-MIND.txt] RUN...

RUN as voice_among_people.py reads it, with `world/state` beside; the journal with a clock before each line, as `journalctl` writes it.
It prints clocks, counts, codes and the program's own fixed sentences: no word that was said, no name, no id.

For each pair, by Mood 2's three cases (#13122, 29 December, 15:34):
  asked, a yes     the mind asked whether there is a reason to say the very same words once more, and the model found one
  asked, no answer it asked, and none came
  never asked      no such line: to the lamp the first time was somebody else's visit, or the words weren't the very same
Beside it whether they were the very same, whether the visit is the same (`here.since_us`), who of those in view was there the first time too (by the face's number), and what
happened in between, by its kind. Often nobody is in view just as it speaks, so the faces of the two whole visits are laid beside each other too, as far as the record goes."""
import argparse, collections, datetime, importlib.util, os, re

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("voice", os.path.join(HERE, "voice_among_people.py"))
V = importlib.util.module_from_spec(spec)
spec.loader.exec_module(V)
V.TOPICS += ("world/state",)
WITHIN = 120 * V.S
# What the mind writes of a repeat: fixed sentences, with a time, a count or yes and no in them.
OF_A_REPEAT = re.compile(r"pai-mind: ((?:it said just these words|it wishes to bring up what it said|what it wishes to bring up is about none|it has brought this up before|somebody may be hurt|whether it brought this up before).*)")
BEFORE_S = 12


def pairs(says):
    """As voice_among_people.py finds them, of what nobody asked for."""
    for at, one in enumerate(says):
        for before in reversed(says[:at]):
            if one["begins"] - before["ends"] > WITHIN:
                break
            if len(one["words"]) >= 3 and one["kind"] == before["kind"] == "by itself" and V.alike(one["words"], before["words"]):
                yield before, one
                break


def journal(text, clock):
    """What it wrote of a repeat in the seconds before `clock`."""
    seconds = lambda hms: sum(int(part) * by for part, by in zip(hms.split(":"), (3600, 60, 1)))
    out = []
    for line in text.splitlines():
        said, when = OF_A_REPEAT.search(line), re.search(r"\b(\d\d:\d\d:\d\d)\b", line)
        if said and when and 0 <= seconds(clock) - seconds(when[1]) <= BEFORE_S:
            out.append((when[1], said[1]))
    return out


def case(lines):
    asked = [text for _, text in lines if text.startswith("it said just these words")]
    if not asked:
        return "never asked"
    return "asked, a yes" if 'Some("yes")' in asked[-1] else "asked, a no" if 'Some("no")' in asked[-1] else "asked, no answer"


def faces(world):
    return {one["face"]["n"] for one in world.get("people") or [] if (one.get("face") or {}).get("n") is not None}


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("--journal")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, V.ZONE)
    told = [row for run in args.runs for row in V.rows(run) if args.begins <= clock(row[0]).strftime("%H:%M") < args.ends]
    says, _, _, _, of = V.read(told)
    text = None
    if args.journal:
        with open(args.journal, encoding="utf-8", errors="replace") as file:
            text = file.read()
    worlds = [(clock(at).strftime("%H:%M:%S"), body) for at, body in of["world/state"]]
    found = list(pairs(says))
    print(f"by itself it spoke {sum(one['kind'] == 'by itself' for one in says)} times; most of the same words within two minutes: {len(found)}")
    for before, one in found:
        print(f"\n{before['clock']} and {one['clock']}: {len(before['words'])} and {len(one['words'])} words, {'the very same' if before['words'] == one['words'] else 'NOT the very same'}")
        first, then = (next((body for at, body in reversed(worlds) if at <= each["clock"]), None) for each in (before, one))
        if first and then:
            since = [(body.get("here") or {}).get("since_us") for body in (first, then)]
            print(f"  the visit: {'not told' if None in since else 'the same' if since[0] == since[1] else 'another'}; people in view {first.get('people_in_view')}, then {then.get('people_in_view')}; faces with a number {len(faces(first))}, then {len(faces(then))}, there both times {len(faces(first) & faces(then))}")
            if None not in since and since[0] != since[1]:
                visits = [set().union(*(faces(body) for at, body in worlds if (body.get("here") or {}).get("since_us") == visit)) for visit in since]
                print(f"  faces with a number in the whole of each visit: {len(visits[0])}, then {len(visits[1])}, the same in both {len(visits[0] & visits[1])}")
            between = {entry["n"]: entry["kind"] for at, body in worlds if before["clock"] <= at <= one["clock"] for entry in (body.get("happened") or {}).get("entries") or [] if before["ends"] < entry["at_us"] <= one["begins"]}
            print("  happened in between: " + (", ".join(f"{kind} {count}" for kind, count in collections.Counter(between.values()).most_common()) or "nothing"))
        else:
            print("  world/state isn't in the record")
        if text is not None:
            lines = journal(text, one["clock"])
            print(f"  the journal, {BEFORE_S} s before the second: {case(lines)}")
            for when, said in lines:
                print(f"    {when}  {said}")
    if text is not None:
        print(f"\nin the whole journal it wrote of a repeat {len(OF_A_REPEAT.findall(text))} times")


if __name__ == "__main__":
    main()
