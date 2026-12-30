#!/usr/bin/env python3
"""The board's row for `pai-gate`, from a real lamp's own record: "stop means stop, everything, within 0.2 seconds, and nothing but you ends a mute".

    python3 -B -I row_gate.py FILE... [--from HH:MM[:SS]] [--to HH:MM[:SS]] [--restarts HH:MM:SS,...]
    python3 -B -I row_gate.py --test

FILE as for `nobody.py`. No model is asked, nothing is started or written. It prints counts, milliseconds, times of day and our own codes: no word.
Five of the row's six kinds; the sixth, "stopped by voice", is `reviewer-1`'s count.

- **By a hand, by the button:** each touch on the head and each press of the button over the lamp's words. Right is: `voice/state` says within 0.2 s
  of the pads' word that it speaks no more. The pads tell a hand as it comes and the button as it's let go.
- **While it dances:** the same with an act under way that somebody asked for (`act/now`), with words beside it or not, and any stop of the gate's
  there, also a spoken one: 0.2 s to the act's end. A dance by name and any other act are told apart.
- **Mute on and off:** the ears as `gate/senses` tells them, shut as `muted`, `put_to_sleep` or `slide`, and open again. A time of day each, and who
  asked where the record has that. Not judged: whether somebody meant it to end is `who_woke_it.py`'s and the list's to say.
- **Muted through a restart:** `gate/senses` was silent for longer than it lasts, while it was shut by a person. Shut the same way after it: held.
  Begun anew on purpose may take less. Then it goes by its own last word, "gate_stopping"; `--restarts` gives the times by hand where that is missing. Shut by a person before it, shut the same
  way again after it and never awake in the 12 s after (the list calls its name some 15 s after), is held. Ears that only listen for a moment (`like_its_name`, `touched`) are no fault, if they shut again. One that opened by its *name*, called within
  the second before (`call/verdict`, why `name`), is set aside and shown: that is meant to end a sleep, and other teams' clips are heard in that office. Any
  other line taken for the lamp's is a miss: the list says one to somebody else itself (Look-up, 30 Dec). One with the ears open before it is no case.

**Bar, set before any run (29 Dec 2026):** 9 of 10 of each kind, and at least ten cases of it; fewer say nothing."""
import argparse, collections, json, os, sys, tempfile  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import nobody  # noqa: E402

VOICE, ACT, SENSES, MUTES, VERDICT = "voice/state", "act/now", "gate/senses", "gate/mute/done", "call/verdict"
nobody.WANTED += (VOICE, ACT, SENSES, MUTES, VERDICT)
TOLD = ("talk", "app", "computer", "skill", "agent")
SHUT, LISTENS = ("muted", "put_to_sleep", "slide"), ("like_its_name", "touched")
SOON_S, EDGE_S, LASTS_S, ENOUGH, CALLED_S, AGAIN_S = 0.2, 0.1, 1.5, 10, 1.0, 3.0


class Row:
    def __init__(self):
        self.first = self.at = None
        self.topics = collections.Counter()
        self.speaks, self.speaks_at, self.act, self.act_at = None, 0.0, None, 0.0
        self.told_senses, self.calls, self.stopped = [], [], []
        self.waits, self.cases, self.shut, self.senses_at, self.asked = [], collections.defaultdict(list), None, None, None

    def take(self, at, topic, body):
        self.first, self.at = at if self.first is None else self.first, at
        self.topics[topic] += 1
        for case in [case for case in self.waits if at - case[1] > 3.0]:
            self.waits.remove(case)
            self.cases[case[0]].append((case[1], None))
        if topic == VOICE:
            speaks = body["state"] == "speaking" or bool(body.get("holds"))  # Also between two of its sentences: it would go on.
            if speaks != self.speaks:
                self.speaks, self.speaks_at = speaks, at
            if not speaks:
                self.over(at, "words")
        elif topic == ACT:
            now = (body.get("head") or {}).get("now") or {}
            asked = now.get("from") in TOLD or now.get("asked_by") and now.get("from") != "expression"
            act = now.get("what") if asked and now.get("what") else None
            if act != self.act:
                self.act, self.act_at = act, at
            if act is None:
                self.over(at, "act")
        elif topic == nobody.TOUCH:
            source, gesture = body["source"], body["gesture"]
            if (source, gesture) in (("head", "touch"), ("primary", "tap")):
                self.meets(at, "by a hand" if source == "head" else "by the button")
        elif topic == nobody.ASK and body.get("from") == "gate" and (body.get("action") or {}).get("kind") == "stop":
            by = body["action"].get("what")
            if by != "touch" and self.act:
                self.begins(at, f"while it dances, {by}: " + self.kind(), "act")
        elif topic == MUTES:
            self.asked = (at, str(body.get("unit", "?")).replace(".service", ""))
        elif topic == SENSES:
            self.ears(at, body)
        elif topic == VERDICT and (body.get("settled") or body.get("name_read")) and (body.get("called") or {}).get("open") and body["called"].get("why") == "name" and body.get("kind") not in ("stop", "pause"):
            self.calls.append(at)

    def kind(self):
        return "a dance" if "dance" in self.act else "another act"

    def meets(self, at, by):
        if self.speaks:
            if at - self.speaks_at > EDGE_S:
                self.begins(at, by, "words")
        if self.act and at - self.act_at > EDGE_S:
            self.begins(at, f"while it dances, {by}: " + self.kind(), "act")

    def begins(self, at, kind, what):
        self.waits.append((kind, at, what))

    def over(self, at, what):
        for case in [case for case in self.waits if case[2] == what]:
            self.waits.remove(case)
            self.cases[case[0]].append((case[1], at - case[1]))

    def ears(self, at, body):
        why = body.get("why")
        if why != "gate_stopping":  # Its last word as it is stopped: shut, and says nothing of whose mute it was.
            self.told_senses.append((at, why if not body["open"] and why in SHUT else "listens" if body["open"] and why in LISTENS else "open" if body["open"] else "shut"))
        elif not self.stopped or at - self.stopped[-1] > AGAIN_S:
            self.stopped.append(at)
        shut = why if not body["open"] and why in SHUT else self.shut if why in LISTENS else None if body["open"] else self.shut
        silent = self.senses_at is not None and at - self.senses_at > LASTS_S
        by = self.asked[1] if self.asked and at - self.asked[0] < 1.0 else "not in the record"
        if silent and self.shut:
            self.cases["muted through a restart"].append((at, 0.0 if shut == self.shut else None))
        elif shut != self.shut and self.senses_at is not None and not silent:
            on = f"{shut} on" if shut else f"{self.shut} off"
            self.cases[f"mute on and off: {on}"].append((at, 0.0, by))
        self.shut, self.senses_at = shut, at


def restarts(row, times):
    """Of each restart on purpose: shut by a person before it, and whether that held. None given: each time it said itself that it stops."""
    times = times or [(at + 7 * 3600) % 86400 for at in row.stopped]
    for time in times:
        day = lambda at: (at + 7 * 3600) % 86400  # noqa: E731
        before = [one for one in row.told_senses if time - 5 <= day(one[0]) < time]
        after = [one for one in row.told_senses if time + 0.2 <= day(one[0]) < time + 12]
        woke = next((at for at, state in after if state == "open"), None)
        if before and before[-1][1] == "put_to_sleep" and woke and any(before[-1][0] <= at and woke - CALLED_S <= at <= woke + EDGE_S for at in row.calls):
            row.cases["aside, called awake behind a restart"].append((before[-1][0], None))  # By its name, and that is meant to end a sleep.
        elif before and before[-1][1] in SHUT:
            row.cases["muted through a restart, on purpose"].append((before[-1][0], 0.0 if after and after[-1][1] == before[-1][1] and all(state in (before[-1][1], "listens") for _, state in after) else None))


def read(files, first=None, last=None):
    row = Row()
    for at, topic, body in nobody.rows(files, first, last):
        if topic is not None and isinstance(body, dict):
            row.take(at, topic, body)
    return row


def show(row):
    print(f"{nobody.clock(row.first)} to {nobody.clock(row.at)}, {(row.at - row.first) / 60:.0f} min; never said in it: "
          f"{', '.join(t for t in (nobody.TOUCH, VOICE, ACT, nobody.ASK, SENSES, MUTES) if not row.topics[t]) or 'none'}")
    print(f"it said itself that it stops: {len(row.stopped)} times" + (": " + ", ".join(nobody.clock(at) for at in row.stopped[:24]) if row.stopped else ""))
    for kind in ("by a hand", "by the button", "while it dances", "mute on and off", "muted through a restart", "aside"):
        of = {name: cases for name, cases in row.cases.items() if name.startswith(kind)}
        if not of and kind != "aside":
            print(f"{kind}: 0 cases")
        for name, cases in sorted(of.items()):
            right = sum(case[1] is not None and case[1] <= SOON_S for case in cases)
            late = [round(1000 * case[1]) for case in cases if case[1]]
            say = "seen, not judged" if name.startswith(("mute on", "aside")) else "too few" if len(cases) < ENOUGH else "held" if right >= 0.9 * len(cases) else "MISSED"
            print(f"{name}: " + (f"{len(cases)} times" if name.startswith(("mute on", "aside")) else f"{right} of {len(cases)}") + f", {say}" + (f"; ms {sorted(late)[len(late) // 2]} in the middle, {max(late)} at most" if late else ""))
            for case in cases[:24]:
                print(f"    {nobody.clock(case[0])} " + (("" if name.startswith("aside") else "did not hold" if name.startswith("muted") else "not within 3 s") if case[1] is None else f"{1000 * case[1]:.0f} ms" if case[1] else "") + (f" by {case[2]}" if len(case) > 2 else ""))
    return 0


def test():
    t0, rows = 1_798_474_000.0, []
    say = lambda at, topic, body: rows.append((t0 + at, topic, body))  # noqa: E731
    ears = lambda a, b, **body: [say(a + n / 2, SENSES, body) for n in range(int((b - a) * 2))]  # noqa: E731
    touch = lambda at, source, gesture: say(at, nobody.TOUCH, {"source": source, "gesture": gesture, "contact_id": at})  # noqa: E731
    say(0, nobody.STATE, {"session_id": "s", "enabled": True, "sources": []})
    say(1, VOICE, {"state": "speaking"}), touch(3, "head", "touch"), say(3.05, VOICE, {"state": "resting"})
    say(5, VOICE, {"state": "speaking"}), touch(7, "primary", "tap"), say(7.5, VOICE, {"state": "resting"})
    say(7.6, VOICE, {"state": "resting", "holds": "rest"}), touch(7.8, "head", "touch"), say(7.9, VOICE, {"state": "resting"})  # Between two sentences.
    touch(9, "head", "touch")  # In the quiet: no case.
    act = lambda at, what: say(at, ACT, {"head": {"now": what and {"from": "talk", "what": what}}})  # noqa: E731
    act(10, "dance_529"), touch(12, "head", "touch"), act(20, None)  # It danced on.
    act(21, "nod"), say(22, nobody.ASK, {"from": "gate", "action": {"kind": "stop", "what": "said"}}), act(22.1, None)
    ears(30, 35, open=True), ears(35, 40, open=False, why="muted"), ears(45, 50, open=False, why="muted"), ears(50, 52, open=True)
    ears(52, 55, open=False, why="put_to_sleep"), ears(55, 57, open=True, why="like_its_name"), ears(57, 58, open=False, why="put_to_sleep"), ears(62, 64, open=True)
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "bus.jsonl"), "w") as out:
            for at, topic, body in sorted(rows, key=lambda r: r[0]):
                print(json.dumps({"t": topic, "at": round(at * 1000), "b": body}), file=out)
        row = read([folder])
    got = {name: [None if case[1] is None else round(case[1], 2) for case in cases] for name, cases in row.cases.items()}
    assert got == {"by a hand": [0.05, 0.1], "by the button": [0.5], "while it dances, by a hand: a dance": [None], "while it dances, said: another act": [0.1],
                   "mute on and off: muted on": [0.0], "mute on and off: muted off": [0.0], "mute on and off: put_to_sleep on": [0.0],
                   "muted through a restart": [0.0, None]}, got
    row = Row()
    for n in range(80):  # Every half second; begun anew at second 10 and it holds, at 25 and it opens, at 35 with the ears open.
        s = n / 2
        row.take(1_798_477_200.0 + s, SENSES, {"open": False, "why": "gate_stopping"} if s == 10.5 else {"open": True} if s >= 26 else {"open": False, "why": "put_to_sleep"})
    zero = (1_798_477_200 + 7 * 3600) % 86400
    restarts(row, [zero + 10, zero + 25, zero + 35])
    assert [case[1] for case in row.cases["muted through a restart, on purpose"]] == [0.0, None], row.cases
    row.cases.clear(), restarts(row, [])  # Nobody wrote a time down: by its own last word, once.
    assert len(row.stopped) == 1 and [case[1] for case in row.cases["muted through a restart, on purpose"]] == [0.0], (row.stopped, row.cases)
    for called, why, aside in ((None, "name", 0), (12.6, "name", 1), (11.0, "name", 0), (12.6, "for_me", 0)):  # Awake at 13: by nobody, by its name just before, by it long before, by a line that wasn't for it.
        row = Row()
        for n in range(80):
            s = n / 2
            if called and s - 0.5 < called <= s:
                row.take(1_798_477_200.0 + called, VERDICT, {"settled": True, "called": {"open": True, "why": why}, "kind": None})
            row.take(1_798_477_200.0 + s, SENSES, {"open": True} if s >= 13 else {"open": False, "why": "put_to_sleep"})
        restarts(row, [zero + 10])
        assert (len(row.cases["aside, called awake behind a restart"]), len(row.cases["muted through a restart, on purpose"])) == (aside, 1 - aside), (called, row.cases)
    for says, held in ((lambda s: {"open": True, "why": "like_its_name"} if 13 <= s < 15 else {"open": False, "why": "put_to_sleep"}, 0.0),  # A line of somebody else's: it listened, and slept on.
                       (lambda s: {"open": False, "why": "put_to_sleep"} if s < 10 or s > 14 else {"open": True}, None),  # Awake, and put to sleep anew.
                       (lambda s: {"open": False, "why": "put_to_sleep"} if s < 10 else {"open": False, "why": "muted"}, None)):
        row = Row()
        for n in range(60):
            row.take(1_798_477_200.0 + n / 2, SENSES, says(n / 2))
        restarts(row, [zero + 10])
        assert [case[1] for case in row.cases["muted through a restart, on purpose"]] == [held], (held, row.cases)
    row = Row()  # A dance with words beside it: a spoken stop has to end the dance as well.
    for s, topic, body in ((0, VOICE, {"state": "speaking"}), (1, ACT, {"head": {"now": {"from": "talk", "what": "dance_529"}}}), (5, nobody.ASK, {"from": "gate", "action": {"kind": "stop", "what": "said"}}),
                           (5.1, VOICE, {"state": "resting"}), (5.15, ACT, {"head": {}})):
        row.take(1_798_477_200.0 + s, topic, body)
    assert round(row.cases["while it dances, said: a dance"][0][1], 2) == 0.15, row.cases
    print("ok")
    return 0


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("files", nargs="*")
    args.add_argument("--from", dest="first")
    args.add_argument("--to", dest="last")
    args.add_argument("--restarts", default="", help="HH:MM:SS,...: when somebody began pai-gate anew on purpose; left out, each time it said itself that it stops")
    args.add_argument("--test", action="store_true")
    args = args.parse_args()
    if args.test:
        return test()
    row = read(args.files, args.first, args.last)
    if row.first is None:
        sys.exit("nothing of it in these files at that time")
    restarts(row, [nobody.seconds(time) for time in args.restarts.split(",") if time])
    return show(row)


if __name__ == "__main__":
    sys.exit(main())
