#!/usr/bin/env python3
"""Two people do 76 steps in front of a lamp (`steps.json`), a page on a phone says each and writes when it began. What did the lamp's eyes and ears say in each? A first number from a real lamp for nine of the models (the PM's 8209290166).

    python3 -B two_people.py --steps BEGAN.jsonl --apart MS [--mirrored] FILE...
    python3 -B two_people.py --test

`BEGAN.jsonl`: {"step": "look-lamp-1", "at_ms": 1767080000000} a line. `--apart`: what to add to the page's clock to have the record's; 0 only if it's the same clock. FILE: the bus's record of
`humans/faces/tracked`, `humans/bodies/tracked`, `humans/gestures`, `humans/doing_now`, `ears/classes`. Told are counts alone: no picture, sound, word, name, number of a face, or time of day.

**The truth is the step on the screen.** People need a moment to read it, so the first seconds of each don't count. B sits at A's right hand, so A is on the right in the picture until they change seats; `--mirrored` if the camera's picture is.
The script checks that by who turns away, and stops where it doesn't fit.

**Bars, set on 30 Dec before anybody sat down.** *Six to twelve times each, two people, one place, one light: "x of y on a real lamp", never "works for everybody".*

| row | counted | bar |
|---|---|---|
| YuNet | nobody there: looks with a face · both sit: looks with both faces · turned away and back: found again · and known as the same | 1 of 100 at most · 90 of 100 · 11 of 12 · 9 of 10 of the lost |
| XGaze (with Face Mesh) | A looks at the lamp, or 70 cm beside it: what most looks of the step say | 10 of 12 right, 1 wrong at most |
| Light-ASD | a turn's seconds, judged as the world does (`speaker.rs`): who speaks · the quiet one chews | 9 of 12 right, 1 wrong at most · never the one who chews |
| Hands | an open hand · a scratched head | 8 of 10 · 1 of 5 at most |
| SFace | back in the picture under a new number: told as who they are · whoever moves over to the other's seat: told as the other | 7 of 8 right, none wrong · none |
| MoveNet | nobody there: seconds with somebody · the back: the same · the side: seconds with any body | none · 8 of 10 each |
| PE-Core | what they do, by the reads that hold nothing older | more than half right in each of the three |
| YAMNet (ten's bars) | 0.5 or more: speech, and music · laughter, and footsteps · knocks · still and clapping | 8 of 10 windows each · 3 windows each · 2 of 3 · none of the five; and music, laughter, door and footsteps in no other block |

Where a model said nothing at all the row says "nothing said", which is neither held nor missed.
"""
import argparse
import base64
import collections
import gzip
import json
import pathlib
import statistics

FACES, BODIES, HANDS, DOING, SOUNDS = TOPICS = ("humans/faces/tracked", "humans/bodies/tracked", "humans/gestures", "humans/doing_now", "ears/classes")
S, SAID_IT, AHEAD = 1000, -0.75, 0.75      # the last two: speaker.rs
CLASSES = ("speech", "music", "laughter", "door", "footsteps")
DOES = {"do-drink": "drinking", "do-read": "reading", "do-write": "working"}
HELD, MISSED, NOTHING = "held", "MISSED", "nothing said"
STEPS = json.loads((pathlib.Path(__file__).resolve().parent / "steps.json").read_text())


def messages(name):
    """(when it was written down, in ms; topic; body)"""
    with open(name, "rb") as plain:
        packed = plain.read(2) == b"\x1f\x8b"
    with (gzip.open if packed else open)(name, "rt", errors="replace") as lines:
        try:
            for text in lines:
                if not any(topic in text for topic in TOPICS):
                    continue
                try:
                    one = json.loads(text)
                    if "payload_b64" in one:
                        yield one["header"]["at_unix_ms"], one["header"].get("topic") or one.get("topic"), json.loads(base64.b64decode(one["payload_b64"]))
                    elif "b" in one:
                        yield one["at"], one["t"], one["b"]
                except (ValueError, KeyError):
                    continue
        except EOFError:        # one still being written
            pass


def other(who):
    return "B" if who == "A" else "A"


class Sitting:
    def __init__(self, began, rows, mirrored=False):
        self.at = {}
        order = sorted(began, key=lambda one: one[1])
        long = {one["step"]: one["seconds"] * S for one in STEPS}
        for (step, at), after in zip(order, [at for _, at in order[1:]] + [None]):
            if step not in long:
                raise SystemExit(f"no such step: {step}")
            self.at[step] = (at, min(after or at + long[step], at + long[step]))
        self.missing = [one["step"] for one in STEPS if one["step"] not in self.at]
        self.said = {topic: sorted(((at, body) for at, name, body in rows if name == topic), key=lambda one: one[0]) for topic in TOPICS}
        self.right = "B" if mirrored else "A"
        self.looks = [(at, [one for one in body.get("faces") or [] if one["confidence"] >= 0.7 or one["ymax"] - one["ymin"] >= 0.1], body) for at, body in self.said[FACES]]
        self.people = self.who_is_who()

    def steps(self, start):
        return [step for step in (one["step"] for one in STEPS) if step.startswith(start) and step in self.at]

    def within(self, topic, step, skip=0.0, end=0.0):
        """What was said in a step, from `skip` s after its begin until `end` s after its end."""
        since, until = self.at[step]
        return [one for one in (self.looks if topic == FACES else self.said[topic]) if since + skip * S <= one[0] < until + end * S]

    def who_is_who(self):
        """{number of a face: A or B}, by where most of the looks with just two faces have it."""
        votes, right = collections.defaultdict(collections.Counter), self.right
        for step in (one["step"] for one in STEPS):
            if step not in self.at or step.split("-")[0] not in ("sit", "look", "speak", "turn", "hand", "back"):
                continue
            swap, back = step.startswith("back-swap"), step.startswith("back")
            right = other(right) if swap else right
            length = (self.at[step][1] - self.at[step][0]) / S
            for _, faces, _ in self.within(FACES, step, length - 5 if back else 10 if step == "sit" else 0, 1 if back else 0):
                if len(faces) == 2:
                    left, far = sorted(faces, key=lambda one: one["xmin"] + one["xmax"])
                    votes[far["id"]][right] += 1
                    votes[left["id"]][other(right)] += 1
        return {number: count.most_common(1)[0][0] for number, count in votes.items()}

    def face_of(self, who, faces):
        return next((one for one in faces if self.people.get(one["id"]) == who), None)

    def turned(self):
        """{True: looks in which whoever was asked to turn away did, False: in which the other one did}"""
        away = collections.Counter()
        for step in self.steps("turn-"):
            for _, faces, _ in self.within(FACES, step, 2, -3):
                for who in "AB":
                    one = self.face_of(who, faces)
                    away[who == step.split("-")[1]] += one is None or one.get("facing") is False
        return away


def share(part, whole):
    return f"{part} of {whole}"


def verdict(whole, good):
    return NOTHING if not whole else HELD if good else MISSED


def nobody_there(day):
    looks = day.within(FACES, "out", 10, -35)
    some = sum(bool(faces) for _, faces, _ in looks)
    bodies = seconds_with(day, "out", 10, -35)
    return [("YuNet", "nobody there: looks with a face", share(some, len(looks)), verdict(len(looks), some * 100 <= len(looks))),
            ("MoveNet", "nobody there: seconds with somebody", share(*bodies), verdict(len(day.said[BODIES]), not bodies[0])),
            ("MoveNet", "nobody there: seconds with any body, to hold the side against", share(*seconds_with(day, "out", 10, -35, True)), "no bar" if day.said[BODIES] else NOTHING)]


def seconds_with(day, step, skip, end, sideways=False):
    """(seconds with somebody as `Body::shows_somebody` has it, seconds in all). It wants the shoulders apart, which they never are from the side: `sideways`, any body that is told counts. The eyes needn't look for a body when they think that nobody is there, so a silent second is one without."""
    since, until = day.at[step][0] + skip * S, day.at[step][1] + end * S
    shown = set()
    for at, body in day.within(BODIES, step, skip, end):
        for one in body.get("bodies") or []:
            left, right = one["keypoints"][5:7]
            if sideways or min(left["score"], right["score"]) >= 0.3 and abs(left["x"] - right["x"]) >= 0.15:
                shown.add(int((at - since) // S))
    return len(shown), int((until - since) // S)


def both_there(day):
    looks = [faces for step in day.steps("look-") for _, faces, _ in day.within(FACES, step)]
    both = sum(len(faces) >= 2 for faces in looks)
    return [("YuNet", "both sit there: looks with both faces", share(both, len(looks)), verdict(len(looks), both * 10 >= len(looks) * 9))]


def where_they_look(day):
    right = wrong = silent = 0
    for step in day.steps("look-"):
        lamp = step.startswith("look-lamp")
        said = [one["looking"] for _, faces, _ in day.within(FACES, step, 3, -3 if lamp else 0) if (one := day.face_of("A", faces)) and one.get("looking") is not None]
        yes = sum(said)
        if not said or yes * 2 == len(said):
            silent += 1
        elif (yes * 2 > len(said)) == lamp:
            right += 1
        else:
            wrong += 1
    return [("XGaze (with Face Mesh)", "A looks at the lamp, or beside it", f"{share(right, right + wrong + silent)} right, {wrong} wrong, {silent} not told", verdict(right + wrong, right >= 10 and wrong <= 1))]


def lips_of(day):
    """{number of a face: {a second's end by the wall clock: fit}}. The lamp's own clock is laid to the wall's by the read that was told soonest after its second."""
    first = {}
    for at, faces, _ in day.looks:
        for one in faces:
            lips = (one.get("speaking") or {}).get("lips")
            if lips:
                first.setdefault((one["id"], lips["end_us"]), (at, lips["fit"]))
    if not first:
        return {}
    apart = min(at - end_us / S for (_, end_us), (at, _) in first.items())
    found = collections.defaultdict(dict)
    for (number, end_us), (_, fit) in first.items():
        found[number][end_us / S + apart] = fit
    return found


def who_speaks(day):
    lips, came, chewed = lips_of(day), collections.Counter(), collections.Counter()
    for step in day.steps("speak-"):
        speaker, turn = step.split("-")[1:]
        since, until = day.at[step][0] + 2 * S, day.at[step][1]
        fits = {who: [fit for number, seconds in lips.items() if day.people.get(number) == who for end, fit in seconds.items() if since <= end - S and end <= until] for who in "AB"}
        named = None
        if all(fits.values()):
            mean = {who: statistics.fmean(all_) for who, all_ in fits.items()}
            best = max(mean, key=mean.get)
            named = best if mean[best] >= SAID_IT and mean[best] - mean[other(best)] >= AHEAD else None
        what = "not known" if named is None else "right" if named == speaker else "wrong"
        came[what] += 1
        if int(turn) > 4:
            chewed[what] += 1
    told = lambda count: f"{share(count['right'], sum(count.values()))} right, {count['wrong']} wrong, {count['not known']} not known"  # noqa: E731
    return [("Light-ASD", "who speaks", told(came), verdict(len(lips), came["right"] >= 9 and came["wrong"] <= 1)),
            ("Light-ASD", "the same, where the quiet one chews", told(chewed), verdict(len(lips), not chewed["wrong"]))]


def known_as(day, who, numbers, since, until, came_by=None):
    """How a face that is `who`, and none of `numbers`, was told to be somebody the lamp had: right, wrong, nothing said; None if no new one came (by `came_by`; it may be told of until `until`)."""
    new, told = set(), set()
    for at, faces, body in day.looks:
        if since <= at < until:
            for one in faces:
                if day.people.get(one["id"]) == who and one["id"] not in numbers and (one["id"] in new or at < (came_by or until)):
                    new.add(one["id"])
                    told |= {day.people.get(was) for was in (one.get("follows"), (body.get("again") or {}).get(one["id"])) if was}
    if not new:
        return None
    return "wrong" if other(who) in told else "right" if who in told else "nothing said"


def turned_away(day):
    lost = back = same = 0
    steps = day.steps("turn-")
    for step in steps:
        who, (since, until) = step.split("-")[1], day.at[step]
        there = [(at, one["id"]) for at, faces, _ in day.looks if since <= at < until + 10 * S and (one := day.face_of(who, faces))]
        looks = [at for at, _, _ in day.looks if since <= at < until]
        seen = {at for at, _ in there}
        gone = [at for at in looks if at not in seen]
        if len(gone) < 2:
            back += bool(there)
            continue
        lost += 1
        after = {number for at, number in there if at > gone[0]}
        if not after:
            continue
        back += 1
        had = {one["id"] for at, faces, _ in day.looks if at < gone[0] for one in faces if day.people.get(one["id"]) == who}
        same += known_as(day, who, had, gone[0], until + 10 * S) in (None, "right")
    return [("YuNet", "head turned away and back: found again", share(back, len(steps)), verdict(len(steps) if day.looks else 0, back >= 11)),
            ("YuNet", "of those lost by it, known as the same", share(same, lost), "none lost" if not lost else HELD if same * 10 >= lost * 9 else MISSED)]


def hands(day):
    got = {}
    for kind in ("raise", "scratch"):
        steps = day.steps(f"hand-{kind}")
        got[kind] = sum(any(body.get("kind") == "raised_hand" for _, body in day.within(HANDS, step, 1, 1)) for step in steps), len(steps)
    any_ = len(day.said[HANDS])
    return [("Hands", "an open hand beside the head", share(*got["raise"]), verdict(any_, got["raise"][0] >= 8)),
            ("Hands", "a scratched head, taken for one", share(*got["scratch"]), verdict(any_, got["scratch"][0] <= 1))]


def came_back(day):
    came = collections.Counter()
    steps = day.steps("back-")
    for step in steps:
        who, (since, until) = step.split("-")[2], day.at[step]
        had = {one["id"] for at, faces, _ in day.looks if at < since + 2 * S for one in faces}
        after = [day.at[later][0] for later in steps if later.split("-")[2] == who and day.at[later][0] > since]
        came[known_as(day, who, had, since + 2 * S, min(after + [until + 20 * S]), until + S) or "no new number"] += 1
    whole = sum(came.values())
    moved = collections.Counter()
    for step in (step for step in steps if step.startswith("back-swap")):
        since, until = day.at[step]
        had = {one["id"] for at, faces, _ in day.looks if at < since + 2 * S for one in faces}
        moved[known_as(day, other(step.split("-")[2]), had, since + 2 * S, until) or "kept their number"] += 1
    swaps = sum(moved.values())
    return [("SFace", "back in the picture: told as who they are", f"{share(came['right'], whole)} right, {came['wrong']} wrong, {came['nothing said']} nothing said, {came['no new number']} without a new number",
             verdict(came["right"] + came["wrong"] + came["nothing said"], came["right"] >= 7 and not came["wrong"])),
            ("SFace", "moved over to the other's seat: told as the other", f"{share(moved['wrong'], swaps)}, {moved['kept their number']} kept their number, {moved['nothing said']} nothing said", verdict(swaps if day.looks else 0, not moved["wrong"]))]


def bodies(day):
    rows = []
    for step, how in (("body-back", "their back to the lamp"), ("body-side", "sideways, any body")):
        if step in day.at:
            some, whole = seconds_with(day, step, 7, -5, step == "body-side")
            rows.append(("MoveNet", f"{how}: seconds with somebody", share(some, whole), verdict(len(day.said[BODIES]), some * 10 >= whole * 8)))
    return rows


def what_they_do(day):
    each = {}
    for step, what in DOES.items():
        if step in day.at:
            said = [body.get("doing") for _, body in day.within(DOING, step, 25, 1)]
            each[what] = sum(one == what for one in said), len(said)
    right, whole = (sum(one[at] for one in each.values()) for at in (0, 1))
    good = all(part * 2 > of for part, of in each.values())
    return [("PE-Core", "what they do", f"{share(right, whole)} (" + ", ".join(f"{what} {share(*one)}" for what, one in each.items()) + ")", verdict(whole, good))]


def sounds(day):
    heard, silent = {}, 0
    for step in day.steps("sound-"):
        rows = [(at, body) for at, body in day.within(SOUNDS, step, 2, -2)]
        silent += sum(body.get("status") != "scored" for _, body in rows)
        heard[step[6:]] = [(at, {name for name in CLASSES if (body.get("scores") or {}).get(name, 0) >= 0.5}) for at, body in rows if body.get("status") == "scored"]
    count = lambda block, name: sum(name in names for _, names in heard.get(block, []))  # noqa: E731
    size = lambda block: len(heard.get(block, []))  # noqa: E731
    rows = [("YAMNet", f"{name}, where it is", share(count(block, name), size(block)), verdict(size(block), count(block, name) * 10 >= size(block) * 8)) for block, name in (("talk", "speech"), ("music", "music"))]
    rows += [("YAMNet", f"{name}, where it is", share(count(block, name), size(block)), verdict(size(block), count(block, name) >= 3)) for block, name in (("laugh", "laughter"), ("walk", "footsteps"))]
    knocks, last = 0, None
    for at, names in heard.get("knock", []):
        if "door" in names:
            knocks, last = knocks + (last is None or at - last > 2 * S), at
    rows.append(("YAMNet", "knocks heard as a door", share(min(knocks, 3), 3), verdict(size("knock"), knocks >= 2)))
    quiet = [names for block in ("still-1", "still-2", "clap") for _, names in heard.get(block, [])]
    rows.append(("YAMNet", "still, and clapping: windows with any of the five", share(sum(map(bool, quiet)), len(quiet)), verdict(len(quiet), not any(quiet))))
    own = {"music": "music", "laugh": "laughter", "knock": "door", "walk": "footsteps"}
    elsewhere = [names - {"speech", own.get(block)} for block, all_ in heard.items() if block in ("talk", *own) for _, names in all_]
    rows.append(("YAMNet", "music, laughter, door or footsteps in another's block", share(sum(map(bool, elsewhere)), len(elsewhere)), verdict(len(elsewhere), not any(elsewhere))))
    return rows + ([("YAMNet", "windows without an answer, not counted", str(silent), "")] if silent else [])


def count(began, rows, mirrored=False):
    day = Sitting(began, rows, mirrored)
    turned = day.turned()
    if turned[True] < turned[False]:
        raise SystemExit("whoever was asked to turn away isn't the one who did: B sat at A's left hand, or the picture is mirrored. Again with --mirrored turned round")
    parts = ((nobody_there, "out"), (both_there, "look-"), (where_they_look, "look-"), (who_speaks, "speak-"), (turned_away, "turn-"), (hands, "hand-"), (came_back, "back-"), (bodies, "body-"), (what_they_do, "do-"), (sounds, "sound-"))
    seats = ("the seats", "looks where the one asked to turn away did, and where the other one did", f"{turned[True]}, {turned[False]}", "they fit" if turned[True] > turned[False] else "NOT CHECKED: who is A and who is B isn't sure")
    return day, [seats] + [row for part, start in parts if day.steps(start) for row in part(day)]


def main(args):
    with open(args.steps) as lines:
        began = [(one["step"], one["at_ms"] + args.apart) for one in map(json.loads, filter(str.strip, lines))]
    since, until = min(at for _, at in began), max(at for _, at in began) + 60 * S
    day, rows = count(began, [one for name in args.files for one in messages(name) if since <= one[0] <= until], args.mirrored)
    print(f"{len(day.at)} of {len(STEPS)} steps; " + ", ".join(f"{topic} {len(day.said[topic])}" for topic in TOPICS))
    if day.missing:
        print("steps that weren't done: " + ", ".join(day.missing))
    print("| row | what | how many | bar |\n|---|---|---|---|")
    for row in rows:
        print("| " + " | ".join(row) + " |")


if __name__ == "__main__":
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--test", action="store_true")
    asks.add_argument("--steps")
    asks.add_argument("--apart", type=float)
    asks.add_argument("--mirrored", action="store_true")
    asks.add_argument("files", nargs="*")
    args = asks.parse_args()
    if args.test:
        import two_people_test
        two_people_test.test()
    elif not args.steps or args.apart is None or not args.files:
        asks.error("--steps, --apart and at least one FILE")
    else:
        main(args)
