#!/usr/bin/env python3
"""If a pause's words waited for how it sounded and for whether a person spoke, how long would they wait? By the journal of the laptop team's measuring build. No model, no word.

    python3 -B pause_numbers.py [--from HH:MM] [--to HH:MM] [--bus BUS]... FILE...      BUS: the record of the same time, with hearing/turn, as changed.py; FILE: `journalctl -o short-unix` of pai-hear and pai-ears, also .gz, also in pieces that overlap
    python3 -B pause_numbers.py --test

It reads the `pausenum` rows of `eighth/pause-numbers-log` (never to be joined): `told` as a pause's words go out, `sound` and `dropped` as the one number comes or is given up, `person` and `nobody` as
the other comes or doesn't, `ears` with the time the model took. Of a pause told more than once the first row counts: by that one the mind asks.

The wait would be the later of the two. 0 where the number stood there, where too little was said to ask, or where the ear knew by then that it can't say. A number given up ends the wait: they spoke on, or the line was over.
The journal says so of the asking for the sound alone. With `--bus` it ends as the line is said to go on or to be over, also where only the person's number was out; without, those waits can only look too long (Pipeline, #13165 8205993250).
*No end in the journal* counts as over the limit, so that a slow ear can't look quick. *Not asked yet* is a pause told before the ear had asked and never asked about: nothing would be waited for there.

**Bars, the PM's (#13165 8200890457): over 0.1 s in the middle, or more than one in ten over 0.25 s, and the other way is taken.** Reckoned over every pause told, and over those alone that would wait at all. Held is what
holds in both. Under 200 pauses there is no verdict."""
import argparse, collections, datetime, re, sys
import changed, finished

TOLD = re.compile(r"pausenum told (\S+) (\d+) at=(\d+) sound=([01]) person=([01]) judge=(\w+)")
SOUND = re.compile(r"pausenum (sound|dropped) (\d+) at=(\d+)(?: ok=([01]))?")
PERSON = re.compile(r"pausenum (person|nobody) (\S+) (\d+) at=(\d+)")
EARS = re.compile(r"pausenum ears \S+ at=\d+ runs=(\d+) us=(\d+) again=(\d+) again_us=(\d+)")
MIDDLE_MS, MOST_MS, ENOUGH = 100, 250, 200
NO_END = float("inf")


def lay_out(told, turns=()):
    pauses, sounds, persons, ears = {}, collections.defaultdict(list), collections.defaultdict(list), []
    over = collections.defaultdict(list)
    for at, _, body in turns:
        if body.get("state") in ("resumed", "ended"):
            over[body.get("line")].append(at)
    for wall, text in told:
        if found := TOLD.search(text):
            line, until, at, sound, person, judge = found.groups()
            key, one = (line, int(until)), {"at": int(at), "wall": wall, "sound": sound == "1", "person": person == "1", "judge": judge}
            if key not in pauses or one["at"] < pauses[key]["at"]:
                pauses[key] = one
        elif found := SOUND.search(text):
            sounds[int(found[2])].append((int(found[3]), "given up" if found[1] == "dropped" else "came" if found[4] == "1" else "can't say"))
        elif found := PERSON.search(text):
            persons[found[2], int(found[3])].append((int(found[4]), "came" if found[1] == "person" else "can't say"))
        elif found := EARS.search(text):
            ears.append(tuple(map(int, found.groups())))
    out = []
    for (line, until), one in pauses.items():
        after = lambda ends: min((end for end in ends if end[0] >= one["at"]), default=None)
        if one["sound"]:
            sound = (0, "there")
        elif one["judge"] in ("tooshort", "cannot", "gone"):
            sound = (0, {"tooshort": "too little said", "cannot": "can't say", "gone": "they had gone on"}[one["judge"]])
        elif end := after(sounds[until]):
            sound = ((end[0] - one["at"]) / 1000, end[1])
        else:
            sound = (0, "not asked yet") if one["judge"] == "notyet" else (NO_END, "no end")
        known = [end for end in persons[line, until] if end[0] < one["at"]]
        if one["person"]:
            person = (0, "there")
        elif end := after(persons[line, until]):
            person = ((end[0] - one["at"]) / 1000, end[1])
        elif known:
            person = (0, "can't say")
        else:
            person = (0, "they had gone on") if one["judge"] == "gone" else (NO_END, "no end")
        # Once they speak on, or the line is over, nobody waits for the other number either.
        waits = sound[0] if sound[1] == "given up" else max(sound[0], person[0])
        waits = min([waits] + [end - one["wall"] for end in over[line] if end >= one["wall"]])
        out.append({"sound": sound, "person": person, "waits": waits})
    return out, ears


def shown(ms):
    return "no end" if ms == NO_END else f"{ms:.0f}"


def bars(waits):
    return finished.at(waits, .5) <= MIDDLE_MS, 10 * sum(ms > MOST_MS for ms in waits) <= len(waits)


def tell(some, ears):
    out = [f"{len(some)} pauses told\n", "| the number | " + " | ".join(ENDS) + " |", "|---|" + "---:|" * len(ENDS)]
    for name in ("sound", "person"):
        out.append(f"| {'how it sounded' if name == 'sound' else 'whether a person spoke'} | " + " | ".join(str(sum(one[name][1] == end for one in some)) for end in ENDS) + " |")
    out += ["", "| the wait, ms | pauses | the middle | nine in ten | the longest | over 250 | bars |", "|---|---:|---:|---:|---:|---:|---|"]
    both = []
    for name, waits in (("for how it sounded alone", [one["sound"][0] for one in some]), ("for the person alone", [one["person"][0] for one in some]),
                        ("**for both, every pause**", [one["waits"] for one in some]), ("**for both, those that would wait**", [one["waits"] for one in some if one["waits"]])):
        held = bars(waits) if waits else (True, True)
        both += [all(held)] * name.startswith("**")
        out.append(f"| {name} | {len(waits)} | {shown(finished.at(waits, .5))} | {shown(finished.at(waits, .9))} | {shown(max(waits, default=0))} | {sum(ms > MOST_MS for ms in waits)} | {'the middle ' + ('held' if held[0] else 'missed') + ', one in ten ' + ('held' if held[1] else 'missed')} |")
    if ears:
        again = [us / 1000 for _, _, n, us in ears if n]
        out += ["", f"The ears, {len(ears)} answers: the model took {finished.at([us / 1000 for _, us, _, _ in ears], .5):.0f} ms in the middle, {finished.at([us / 1000 for _, us, _, _ in ears], .9):.0f} at nine in ten"
                + (f"; the second hearing, in {len(again)} of them, {finished.at(again, .5):.0f} and {finished.at(again, .9):.0f} more. It is in the person's waits above already." if again else "; no second hearing.")]
    word = f"no verdict, {len(some)} pauses and {ENOUGH} are wanted" if len(some) < ENOUGH else "held" if all(both) else "held over every pause, missed among those that would wait" if both[0] else "missed"
    return "\n".join(out + ["", f"**{word}**"]), word


ENDS = ("there", "came", "can't say", "given up", "too little said", "they had gone on", "not asked yet", "no end")


def test():
    def rows(kinds):
        """One pause each: (what is told, what follows), at its own second."""
        out = []
        for n, (sound, person, judge, follows) in enumerate(kinds):
            until, at = n * 1_000_000 + 1, n * 1_000_000 + 370_000
            out.append((at, f"9.1 lamp pai-hear[3]: pai-hear: pausenum told l-{n} {until} at={at} sound={sound} person={person} judge={judge}\n"))
            out.append((at + 9, f"9.1 lamp pai-hear[3]: pai-hear: pausenum told l-{n} {until} at={at + 90_000} sound=1 person=1 judge=heard\n"))
            for what, ms in follows:
                name = {"sound": f"sound {until}", "cannot": f"sound {until}", "dropped": f"dropped {until}", "person": f"person l-{n} {until}", "nobody": f"nobody l-{n} {until}"}[what]
                out.append((at + ms * 1000, f"9.1 lamp pai-hear[3]: pai-hear: pausenum {name} at={at + ms * 1000}{' ok=1' if what == 'sound' else ' ok=0' if what == 'cannot' else ''}\n"))
        return out
    got, _ = lay_out(rows([(1, 1, "heard", []), (0, 1, "asked", [("sound", 40)]), (0, 0, "asked", [("sound", 40), ("person", 90)]), (0, 1, "asked", [("dropped", 700)]), (0, 1, "asked", []), (0, 0, "tooshort", [("nobody", 60)]), (0, 0, "cannot", [("nobody", -20)]),
                           (0, 1, "notyet", []), (0, 1, "notyet", [("cannot", 30)]), (0, 0, "asked", [("dropped", 50), ("person", 400)]), (1, 0, "heard", [])]))
    assert [(one["sound"], one["person"], one["waits"]) for one in got] == [((0, "there"), (0, "there"), 0), ((40, "came"), (0, "there"), 40), ((40, "came"), (90, "came"), 90), ((700, "given up"), (0, "there"), 700), ((NO_END, "no end"), (0, "there"), NO_END),
        ((0, "too little said"), (60, "can't say"), 60), ((0, "can't say"), (0, "can't say"), 0), ((0, "not asked yet"), (0, "there"), 0), ((30, "can't say"), (0, "there"), 30), ((50, "given up"), (400, "came"), 50), ((0, "there"), (NO_END, "no end"), NO_END)], got
    # Told, and the line goes on 200 ms later by the record: the person's number, still out, is waited for no longer.
    went_on = lambda ms, state="resumed", line="l-0": (370_000 + ms, "hearing/turn", {"line": line, "state": state})
    for turns, want in (([went_on(200)], 200), ([went_on(200, "ended")], 200), ([went_on(200, "speaking")], NO_END), ([went_on(200, line="l-9")], NO_END), ([went_on(-50)], NO_END)):
        (one,), _ = lay_out(rows([(1, 0, "heard", [])]), turns)
        assert one["waits"] == want, (one, turns)
    (one,), _ = lay_out(rows([(0, 0, "gone", [])]))
    assert one["waits"] == 0, one
    there, soon, late, lost, long = (1, 1, "heard", []), (0, 1, "asked", [("sound", 50)]), (0, 1, "asked", [("sound", 180)]), (0, 1, "asked", []), (0, 1, "asked", [("dropped", 600)])
    for kinds, want in (([there] * 100 + [soon] * 100, "held"), ([soon] * 199, "no verdict, 199 pauses and 200 are wanted"), ([soon] * 90 + [late] * 110, "missed"), ([soon] * 180 + [lost] * 21, "missed"), ([soon] * 180 + [long] * 21, "missed"),
                        # The number is mostly there: over every pause it holds, and whoever waits, waits long.
                        ([there] * 150 + [late] * 60, "held over every pause, missed among those that would wait")):
        text, word = tell(*lay_out(rows(kinds)))
        assert word == want, (word, want, text)
    text, _ = tell(*lay_out(rows([soon] * 3) + [(5, "9.1 lamp pai-ears[4]: pai-ears: pausenum ears l-1-2 at=77 runs=3 us=24000 again=3 again_us=23000\n"), (6, "9.1 lamp pai-ears[4]: pai-ears: pausenum ears l-1-3 at=78 runs=3 us=24000 again=0 again_us=0\n")]))
    assert "2 answers: the model took 24 ms in the middle, 24 at nine in ten; the second hearing, in 1 of them, 23 and 23 more" in text, text
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("--bus", action="append", default=[])
    asks.add_argument("files", nargs="+")
    args = asks.parse_args()
    clock = lambda ms: datetime.datetime.fromtimestamp(ms / 1000, finished.ZONE).strftime("%H:%M")
    changed.WANTED = ("hearing/turn",)
    some, ears = lay_out([row for row in finished.rows(args.files) if args.begins <= clock(row[0]) < args.ends], [row for run in args.bus for row in changed.rows(run)])
    if not some:
        sys.exit("no `pausenum told` in it: not the measuring build, or not pai-hear's journal")
    print(tell(some, ears)[0] + ("" if args.bus else "\nWithout the record: where they spoke on and only the person's number was out, the wait looks longer than it was."))


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
