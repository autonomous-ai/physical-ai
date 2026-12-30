#!/usr/bin/env python3
"""The lamp wrote of a picture that a hand is on it. Did the pads or the arm say so too, and which of them came first?

    python3 -B -I looks_say_hand.py BUS... [--from HH:MM[:SS]] [--to HH:MM[:SS]] [--times]
    python3 -B -I looks_say_hand.py --test

BUS as for `nobody.py`, with `thought/step`. No model is asked, nothing is started or written. It prints counts and seconds, **no word of what the lamp wrote and no
time of day** (`--times` for whoever sits at the record: a count from the first, in seconds).

- **A look** is the `seeing` of a step that was shown a picture (`seen_at_us`), and says a hand is on the lamp: "a hand on me", "strokes my head". Other lines of a
  step aren't read: they tell what it was told. Steps that say so within 30 s of each other are one occasion.
- **That's no second witness by itself.** A thought is *told* what the pads and the arm say, and the arm said "a hand" 92 times on 30 December with none on the pads. So
  each occasion goes into one of three, by what stood on `controls/touch`, `controls/touch_state` and `body/hand` before its first step was asked:
  - **told of the pads' hand**, in the minute up to it (`TOLD_S`), or still on: right, or an echo; the pads had it either way
  - **told only of the arm's:** the same with the arm alone. It proves nothing about the pads, as the arm's may be a false one
  - **told of none:** only the picture can have said so. **These alone may be what the pads missed,** or what the model made up; whoever sits at the record looks at the picture's time
- Beside each, what the pads and the arm said within 5 s of the picture, before or behind.

**What it can't say:** the camera sits in the head and doesn't see its own top, so a hand on the pads is mostly not in the picture, and one that is may be at the arm or in front of it.
So few looks don't mean few hands, and the pads' share of misses can't be had from it. The minute is a guess at how long a hand is still told of; every age is printed, so another can be read off.

**Bar, set before any run (30 Dec 2026):** under ten occasions told of none, no verdict on the pads. With ten and more, the pads or the arm must have had 8 of 10 within 5 s."""
import argparse, collections, os, re, sys  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import hands_seen  # noqa: E402
import nobody  # noqa: E402

STEP = "thought/step"
nobody.WANTED += (STEP,)
HANDS = r"(?:hands?|fingers?|palms?|fingertips?)"
MINE = r"(?:me|my (?:\w+ )?(?:head|arm|shade|body|neck|base|top|button|pads?))"
DOES = r"(?:touch\w*|strok\w+|pat(?:s|ted|ting)?|pet(?:s|ted|ting)?|tap(?:s|ped|ping)?|press\w*|push\w*|hold(?:s|ing)?|rest\w*|caress\w*|grab\w*)"
SAYS = re.compile(rf"\b{HANDS}\b(?:\W+\w+){{0,3}}?\W+(?:on|upon|over|against|around|at)\W+{MINE}\b|\b{DOES}\W+(?:(?:on|at|against)\W+)?{MINE}\b", re.I)
NOT = re.compile(rf"\b(?:no|without|not)\b(?:\W+\w+){{0,2}}?\W+(?:{HANDS}|{DOES})\b", re.I)
NEAR_S, TOLD_S, ONE_S, FEW = 5.0, 60.0, 30.0, 10
KINDS = ("told of the pads' hand", "told only of the arm's", "told of none")


def says(text):
    return bool(SAYS.search(text)) and not NOT.search(text)


class Looks(hands_seen.Seen):
    def __init__(self):
        super().__init__()
        self.steps = self.shown = 0
        self.saw = []  # [when the picture was taken, how many steps say so]
        self.arm_on, self.pads_on, self.since = [], [], {}
        self.offset = None  # Of the wall to the host's clock: the least that `controls/touch_state` took to arrive behind its stamp.

    def take(self, at, topic, body):
        if topic == STEP:
            self.topics[topic] += 1
            self.first, self.last = at if self.first is None else self.first, at
            self.steps += 1
            if body.get("seen_at_us") is None:
                return
            self.shown += 1
            if says((body.get("answers") or {}).get("seeing") or ""):
                # The step goes out some seconds behind its picture. What it was told goes by when it was asked, what was so by the picture.
                taken, asked = (self.wall(at, body, body[key]) for key in ("seen_at_us", "at_us"))
                if self.saw and taken - self.saw[-1][2] <= ONE_S:
                    self.saw[-1][1:3] = [self.saw[-1][1] + 1, taken]
                else:
                    self.saw.append([taken, 1, taken, asked])
            return
        if topic == nobody.HAND:
            self.lasts(self.arm_on, "arm", at, bool(body.get("pushed")))
        elif topic == nobody.STATE:
            if (body.get("stamp") or {}).get("at_us"):
                late = at - body["stamp"]["at_us"] / 1e6
                self.offset = late if self.offset is None else min(self.offset, late)
            self.lasts(self.pads_on, "pads", at, any(one.get("active_mask") for one in body["sources"]))
        elif topic == nobody.TOUCH:
            self.pads_on.append([at, at])
        super().take(at, topic, body)

    def wall(self, at, body, at_us):
        """`at_us` of the step that arrived at `at`, by the wall. Without a stamp of the pads to lay the clocks together, as if the step had arrived as it began."""
        return at - (body["at_us"] - at_us) / 1e6 if self.offset is None else min(at, at_us / 1e6 + self.offset)

    def lasts(self, spans, who, at, on):
        if on and who not in self.since:
            spans.append([at, at])
            self.since[who] = True
        elif on:
            spans[-1][1] = at
        elif self.since.pop(who, None):
            spans[-1][1] = at


def ago(spans, at):
    """How long before `at` the last of them ended, 0 while one is on; None without one."""
    before = [max(0.0, at - till) for since, till in spans if since <= at]
    return min(before, default=None)


def near(spans, at):
    return any(since - NEAR_S <= at <= till + NEAR_S for since, till in spans)


def show(looks, times=False):
    print(f"{(looks.last - looks.first) / 3600:.1f} hours; {looks.steps} steps, {looks.shown} of them shown a picture; the pads were read for {sum(z - a for a, z in looks.read) / 3600:.1f} hours")
    print(f"looks that say a hand is on it: {sum(one[1] for one in looks.saw)}, {len(looks.saw)} occasions\n")
    print("| | " + ("at, s | " if times else "") + "steps | the pads' last hand before it | the arm's | within 5 s, the pads | the arm | so |\n|---|" + ("---:|" if times else "") + "---:|---:|---:|---|---|---|")
    found = collections.defaultdict(list)
    age = lambda s: "none" if s is None else "on" if s == 0 else f"{s:.0f} s"  # noqa: E731
    for n, (at, steps, _, asked) in enumerate(looks.saw, 1):
        pads, arm = ago(looks.pads_on, asked), ago(looks.arm_on, asked)
        kind = KINDS[0] if pads is not None and pads <= TOLD_S else KINDS[1] if arm is not None and arm <= TOLD_S else KINDS[2]
        by_pads, by_arm = near(looks.pads_on, at), near(looks.arm_on, at)
        found[kind].append((by_pads, by_arm))
        print(f"| {n} | " + (f"{at - looks.first:.0f} | " if times else "") + f"{steps} | {age(pads)} | {age(arm)} | {'a hand' if by_pads else 'nothing'} | {'a hand' if by_arm else 'nothing'} | {kind} |")
    print("\n| | occasions | the pads within 5 s | the arm within 5 s | neither |\n|---|---:|---:|---:|---:|")
    for kind in KINDS:
        of = found[kind]
        print(f"| {kind} | {len(of)} | {sum(p for p, _ in of)} | {sum(a for _, a in of)} | {sum(not p and not a for p, a in of)} |")
    of = found[KINDS[2]]
    had = sum(p or a for p, a in of)
    verdict = "too few for a verdict" if len(of) < FEW else "held" if had * 10 >= len(of) * 8 else "MISSED"
    print(f"\ntold of none: {had} of {len(of)} had by the pads or the arm within 5 s, {verdict}")
    return {kind: found[kind] for kind in KINDS}


def test():
    for text in ("a hand on my head", "A hand stroked my head.", "their fingers rest on my shade", "somebody pats me", "a hand pushes my head"):
        assert says(text), text
    for text in ("a hand on the desk", "they hold a cup", "nobody near, no hand on me", "a hand on a mouse, they look at me", "they moved to my left"):
        assert not says(text), text
    began, told = 1_798_600_000.0, []

    def step(at, seeing, seen=True):
        us = int((at - began) * 1e6) + 7_000_000
        told.append((at, STEP, {"at_us": us - 1_000_000, "seen_at_us": us - 2_000_000 if seen else None, "answers": {"seeing": seeing, "awareness": "a hand on my head"}}))

    def state(at, on):
        told.append((at, nobody.STATE, {"stamp": {"sequence": 1, "at_us": int((at - began) * 1e6) + 7_000_000}, "session_id": "s", "enabled": True, "sources": [{"source": "head", "ready": True, "active_mask": int(on), "contact_id": 1 if on else None, "began_us": 1}]}))

    for n in range(1000):
        state(began + n, 100 <= n < 103)
    told += [(began + 300, nobody.HAND, {"pushed": True}), (began + 303, nobody.HAND, {"pushed": False}), (began + 602, nobody.HAND, {"pushed": True}), (began + 604, nobody.HAND, {"pushed": False})]
    step(began + 112, "a hand on my head"), step(began + 117, "a hand on my head"), step(began + 330, "a hand pushes my head")
    step(began + 601, "a hand strokes my head"), step(began + 800, "a hand on my head"), step(began + 900, "a cup"), step(began + 950, "a hand on my head", seen=False)
    looks = Looks()
    for at, topic, body in sorted(told, key=lambda row: row[0]):
        looks.take(at, topic, body)
    # The pads' and its echo are one; the arm's; one that the arm says only behind it; one that nobody else had.
    assert abs(looks.saw[0][0] - began - 110) < 0.01 and abs(looks.saw[0][3] - began - 111) < 0.01, looks.saw
    assert show(looks) == {KINDS[0]: [(False, False)], KINDS[1]: [(False, False)], KINDS[2]: [(False, True), (False, False)]}
    print("ok")


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("files", nargs="*")
    args.add_argument("--from", dest="first")
    args.add_argument("--to", dest="last")
    args.add_argument("--times", action="store_true")
    args.add_argument("--test", action="store_true")
    said = args.parse_args()
    if said.test:
        return test()
    if not said.files:
        args.error("BUS, please")
    looks = Looks()
    for at, topic, body in nobody.rows(said.files, said.first, said.last):
        if topic is not None:
            looks.take(at, topic, body)
    if not looks.steps:
        return "no thought/step in it"
    show(looks, said.times)


if __name__ == "__main__":
    sys.exit(main())
