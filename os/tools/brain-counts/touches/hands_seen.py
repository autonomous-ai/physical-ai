#!/usr/bin/env python3
"""Two readers saw a hand at the lamp. What did the pads say? And which touch did the pads tell that nobody saw?

    python3 -B -I hands_seen.py --marks FILE [--marks FILE ...] BUS... [--from HH:MM[:SS]] [--to HH:MM[:SS]] [--near SECONDS]
    python3 -B -I hands_seen.py --test

BUS as for `nobody.py`. MARKS is the readers' list of what really happened, one a line, `<unix ms> <kind> <words>`, as the replay's `--found` takes it. No model
is asked, nothing is started or written. It prints counts, times of day and our own codes. **Of the readers' words none is printed,** only by which of them it
took the mark for a hand.

- **A hand** is a mark in whose kind or words somebody touches, taps, pats, strokes, presses, holds, turns, moves or grabs *the lamp* or its head, arm, shade,
  base or button; or whose kind itself says so. Every other mark is counted by its kind, so that one with a name nobody thought of is seen.
- **At each of them,** the contacts that began from 5 s before the mark to 5 s behind it (`--near`): what each was told as on `controls/touch`, how long it was,
  and whether the arm felt a hand (`body/hand`). "Seen by the pads, not told" is a contact on `controls/touch_state` that no word came of.
- **The other way:** contacts told with no such mark near.

**What it can't say:** the lamp's camera doesn't see its own head, so the readers miss most hands on it, and a touch with no mark is no fault. A hand they do see may have
turned the arm or taken the lamp by its base, where there is no pad: "no word of the pads" is a fault only where the head or the button was touched, and
that is said apart where the mark says it. What a hand was meant as, a pat or a tap, only the readers' word tells: it is shown and not judged.

**Bar, set before any run (30 Dec 2026):** of the marks that name the head or the button, 8 of 10 told. Under ten of them: no verdict."""
import argparse, collections, json, os, re, sys, tempfile  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import hands  # noqa: E402
import nobody  # noqa: E402

DOES = r"touch\w*|tap(?:s|ped|ping)?|pat(?:s|ted|ting)?|pet(?:s|ted|ting)?|strok\w+|caress\w*|press\w*|pok\w+|hold(?:s|ing)?|held|turn(?:s|ed|ing)?|mov(?:e|es|ed|ing)|grab\w*|push\w*|pull\w*|adjust\w*|lift\w*|hands? on"
LAMP = r"lamp(?:'s)?|its head|the head|its arm|its shade|its base|the button|its button"
HAND = re.compile(rf"\b({DOES})\b(?:\W+\w+){{0,3}}?\W+(?:{LAMP})\b", re.I)
KIND = re.compile(r"^(hands?|touch\w*|tap|pat|pet|stroke|press|button|push|hold)$", re.I)
PAD = re.compile(r"\b(head|button)\b", re.I)
NEAR_S, FEW = 5.0, 10


def marks_of(name):
    for text in open(name, encoding="utf-8"):
        at, _, rest = text.strip().partition(" ")
        if at.isdigit() and rest:
            kind, _, words = rest.partition(" ")
            yield int(at) / 1000, kind, words


def by_what(kind, words):
    """The word that makes it a hand at the lamp, or nothing."""
    if KIND.match(kind):
        return kind.lower()
    found = HAND.search(words)
    return found[1].lower() if found else None


def show(told, marks, first, last, near_s=NEAR_S):
    judged = [hand for hand, _ in told.judged()]
    marks = sorted(mark for mark in marks if (first is None or mark[0] >= first - near_s) and (last is None or mark[0] <= last + near_s))
    seen = [(at, by_what(kind, words), bool(PAD.search(f"{kind} {words}"))) for at, kind, words in marks if by_what(kind, words)]
    read = sum(till - since for since, till in told.read)
    print(f"{nobody.clock(told.first)} to {nobody.clock(told.last)}, {(told.last - told.first) / 60:.0f} min; the pads were read for {read / 60:.0f} of them")
    others = collections.Counter(kind.lower() for _, kind, words in marks if not by_what(kind, words))
    print(f"{len(marks)} marks, {len(seen)} of them a hand at the lamp. The others by kind: {', '.join(f'{kind} {n}' for kind, n in others.most_common()) or 'none'}\n")
    what = lambda hand: f"{hand.source} " + (f"told as {hand.taken}" if hand.told_us is not None else "seen by the pads, not told") + f", {hand.long_us / 1e6:.1f} s"  # noqa: E731
    print("| mark | by the word | names the head or the button | the pads | the arm |\n|---|---|---|---|---|")
    beside = set()
    good = collections.Counter()
    for at, word, pad in seen:
        near = [hand for hand in judged if abs(hand.at - at) <= near_s]
        beside.update(id(hand) for hand in near)
        said = any(hand.told_us is not None for hand in near)
        good[pad, said] += 1
        arm = any(abs(one - at) <= near_s for one in told.arm)
        print(f"| {nobody.clock(at)} | {word} | {'yes' if pad else 'no'} | {'; '.join(map(what, near)) or 'nothing'} | {'a hand' if arm else 'nothing'} |")
    alone = [hand for hand in judged if id(hand) not in beside]
    kinds = collections.Counter(f"{hand.source} {hand.taken}" for hand in alone if hand.told_us is not None)
    print(f"\ntold with no such mark near: {sum(kinds.values())} ({', '.join(f'{kind} {n}' for kind, n in kinds.most_common()) or 'none'}); "
          f"seen by the pads, never told: {sum(hand.told_us is None for hand in alone)}")
    for hand in alone[:40]:
        print(f"    {nobody.clock(hand.at)}  {what(hand)}")
    of, right = good[True, True] + good[True, False], good[True, True]
    verdict = "too few" if of < FEW else "held" if right * 10 >= of * 8 else "MISSED"
    print(f"\nhead or button named: {right} of {of} told, {verdict}; elsewhere or not said: {good[False, True]} of {good[False, True] + good[False, False]} with a word of the pads")
    return right, of, len(alone)


class Seen(hands.Hands):
    def __init__(self):
        super().__init__()
        self.arm, self.pushed, self.read, self.state_at = [], False, [], None

    def take(self, at, topic, body):
        if topic == nobody.HAND:
            if body.get("pushed") and not self.pushed:
                self.arm.append(at)
            self.pushed = body.get("pushed")
        if topic == nobody.STATE:
            ready = bool(body["sources"]) and all(one.get("ready", True) for one in body["sources"])
            if ready and self.state_at is not None and at - self.state_at <= nobody.GAP_S:
                self.read.append((self.state_at, at))
            self.state_at = at if ready else None
        super().take(at, topic, body)


def test():
    began = 1_798_600_000

    def state(at, on=None):
        head = {"source": "head", "ready": True, "active_mask": 1 if on else 0, "contact_id": on, "began_us": int(at * 1e6) if on else None}
        return at, nobody.STATE, {"session_id": "s", "enabled": True, "sources": [head]}

    def touch(at, contact, gesture, n):
        us = int(at * 1e6)
        return at, nobody.TOUCH, {"session_id": "s", "source": "head", "contact_id": contact, "gesture": gesture, "began_us": us - 20_000, "observed_us": us, "released_us": None,
                                  "stamp": {"sequence": n, "at_us": us}}

    told = Seen()
    rows = [state(began + n) for n in range(400) if n not in (100, 300)]
    rows += [state(began + 100, 1), touch(began + 100.02, 1, "touch", 1), touch(began + 101, 1, "stroke", 2), state(began + 300, 2)]
    rows += [touch(began + 350, 3, "touch", 3), (began + 200, nobody.HAND, {"pushed": True}), (began + 202, nobody.HAND, {"pushed": False})]
    for at, topic, body in sorted(rows, key=lambda row: row[0]):
        told.take(at, topic, body)
    with tempfile.TemporaryDirectory() as folder:
        name = os.path.join(folder, "marks")
        lines = [(102, "smile", "looks at the lamp and smiles"), (103, "hand", "strokes its head"), (198, "adjusts", "somebody turns the lamp a little"), (302, "taps", "taps the head of the lamp"),
                 (320, "works", "holds a cup and looks at the lamp"), (330, "talk", "moves a hand across the desk")]
        open(name, "w").write("".join(f"{int((began + at) * 1000)} {kind} {words}\n" for at, kind, words in lines) + "no mark\n")
        marks = list(marks_of(name))
    assert [by_what(kind, words) for _, kind, words in marks] == [None, "hand", "turns", "taps", None, None], [by_what(k, w) for _, k, w in marks]
    # The stroke was told; at the turned lamp the pads said nothing and the arm did; the tap was seen by the pads and not told; one was told with nobody seen.
    assert show(told, marks, None, None) == (1, 2, 1)
    print("ok")


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("files", nargs="*")
    args.add_argument("--marks", action="append", default=[])
    args.add_argument("--from", dest="first")
    args.add_argument("--to", dest="last")
    args.add_argument("--near", type=float, default=NEAR_S)
    args.add_argument("--test", action="store_true")
    said = args.parse_args()
    if said.test:
        return test()
    if not said.files or not said.marks:
        args.error("BUS and --marks, please")
    told = Seen()
    for at, topic, body in nobody.rows(said.files, said.first, said.last):
        if topic is not None:
            told.take(at, topic, body)
    if told.first is None:
        return "nothing to read in it"
    show(told, [mark for name in said.marks for mark in marks_of(name)], told.first, told.last, said.near)


if __name__ == "__main__":
    sys.exit(main())
