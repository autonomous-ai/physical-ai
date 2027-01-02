#!/usr/bin/env python3
"""Any day's record, and no sheet: each hand on the lamp, what the lamp was doing just then, what followed, and whether that was right.
For rows 1 and 8 of Wednesday's page (#13392, 8278302899): do hands do what they should, and is the lamp quiet when touched?

    python3 -B -I any_day.py FILE_OR_FOLDER... [--day YYYY-MM-DD --from HH:MM --to HH:MM] [--count] [--who]
    python3 -B -I any_day.py --test

It reads and judges as `touches.py` beside it does; only, what the hand was isn't asked of a sheet but taken from how long it lay there and whether it moved.
So it can't say that a hand wasn't FELT, or was felt and nobody was there: that is what the sheet is for. `--who` says of each hand whether the lamp knew of
anybody in the room (`world/state`), which finds the ones to look at; it reads the record a second time.
**Not counted,** with why: a hole in the record, an end that wasn't told, a hand that came just as the voice had ended by itself, and what nobody has written down an answer for.
**Beside the hands:** each time the lamp woke or its mute went with no hand, no slide, no name and no line for it behind it. That may be the app, and is read by eye.

Times are printed for whoever reads on this computer. With `--count` there are none, only kinds and numbers: that is what may go into a post. No word is read."""
import argparse, collections, datetime, json, os, re, sys  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import touches  # noqa: E402

MORE = ("voice/state", "act/now", "call/verdict", "robot/shutdown_request", "gate/mute")
SHORT_S, HOLD_S, OFF_S, NEAR_S = 1.0, 3.0, 5.0, 0.25     # `os/docs/controls.md`; so near a border either answer is right
OWN = ("look", "aim", "glance", "turn away", "stand", "fold", "shift")     # the body's own moves (`BodyMoveRequest::is_own`): no act, and a hand ends none
BEHIND_S = 15         # a name or a line may wake it so long after it began


def clock(at):
    return f"{datetime.datetime.fromtimestamp(at, touches.ZONE):%d.%m. %H:%M:%S}"


class Day(touches.Lamp):
    def __init__(self, rows):
        super().__init__(rows)
        self.voice, self.acts, self.lines, self.offs = [], [], [], []
        self.tells_ends = any(topic == "controls/touch_ended" for _, topic, _ in rows)
        for at, topic, body in rows:
            if topic == "voice/state":
                self.voice.append((at, body.get("state") == "speaking"))
            elif topic == "act/now":
                held = (body.get("head") or {}).get("now")
                # What a hand may end: what somebody or a program set going, and not its own breath, its turn to who came or its answer to a hand.
                # As `pai_msgs::Acting::told_to` has it.
                told = held and held.get("what") and not held["what"].startswith(OWN) and (held.get("from") in ("talk", "app", "computer", "skill", "agent") or held.get("asked_by") and held.get("from") != "expression")
                self.acts.append((at, held["id"] if told else None))
            elif topic == "call/verdict":
                self.lines.append(at)
            elif topic == "robot/shutdown_request":
                self.offs.append(at)

    def doing(self, at):
        now = touches.was(self, at)
        if now == "muted" and (self.as_of(self.senses, at) or (None, None))[1] == "slide" or now == "asleep" and self.as_of(self.senses, at)[1] == "slide":
            return "slide shut"
        if now != "quiet":
            return now
        if self.as_of(self.voice, at):
            return "talking"
        return "acting" if self.as_of(self.acts, at) else "quiet"


def what(hand):
    """What the hand was by its length and whether it moved, and what else it may be called so near a border."""
    lasts, near = hand["to"] - hand["at"], lambda border: abs(hand["to"] - hand["at"] - border) < NEAR_S
    words = {word for one in hand["parts"] for word in one["words"]}
    if hand["source"] == "primary":
        return "press_off" if lasts >= OFF_S else "press_long" if lasts >= 2 - NEAR_S and "hold" in words else "press"
    if any(one["pets"] for one in hand["parts"]):
        return "pet"
    if "hold" in words:      # a tap right behind it makes no pat of it
        return "hold"
    if len(hand["parts"]) > 1:
        return "pat"
    if lasts > HOLD_S + NEAR_S:
        return "hold"
    return "tap" if lasts < SHORT_S and not near(SHORT_S) or near(SHORT_S) and "stroke" not in words else "rest"


def verdict(day, hand):
    """(what it was doing, what the hand was, right?, why not or why not counted)"""
    at, to = hand["at"], hand["to"]
    if hand["source"] == "slide":
        now = "shut" if hand["shut"] else "open"
        if day.hole(at, at + touches.COMES_S):
            return now, "slide", None, "a hole in the record"
        if any(at < one["at"] <= at + touches.COMES_S for one in day.hands if one["source"] == "slide"):
            return now, "slide", None, "moved back at once"
        if hand["shut"]:
            wrong = touches.done_wrong(day, hand, {"hand": "slide_shut"})
            return now, "slide", wrong is None, wrong
        mute = day.as_of(day.muted, at + touches.COMES_S)
        return now, "slide", mute != "asleep", "it slept on" if mute == "asleep" else None
    doing, kind = day.doing(at), what(hand)
    if doing is None or day.hole(at, to + touches.COMES_S):
        return doing or "not known", kind, None, "a hole in the record"
    # A lamp from before contract 0.572, and the virtual one, tell no hand's end: then it's the last word of it.
    if day.tells_ends and any(len(one["ends"]) != 1 for one in hand["parts"]):
        return doing, kind, None, "its end wasn't told once"
    if any(end[2] for one in hand["parts"] for end in one["ends"]):
        return doing, kind, None, "the pads were lost in the middle"
    stops = [when for when, by in day.stops if at <= when <= to + touches.COMES_S and by == "touch"]
    now = day.as_of(day.muted, to + touches.COMES_S)
    if kind == "press_off":
        gone = any(at <= when <= to + touches.COMES_S for when in day.offs)
        return doing, kind, gone or to - at > 15, None if gone or to - at > 15 else "it wasn't asked to turn off"
    if doing == "talking":
        told = min(one["told"][0] for one in hand["parts"] if one["told"])
        its = {of for _, _, of in day.sounded(at - 3, at + 0.05)}
        if not stops and hand["source"] == "head" and not any(b > told for _, b, of in day.sounds if of in its):
            return doing, kind, None, "it had just ended by itself"
        if hand["source"] == "head" and len(stops) != 1:
            return doing, kind, False, f"stopped {len(stops)} times"
        asked = to if hand["source"] == "primary" else at
        late = [a for a, _, of in day.sounded(asked + touches.SOON_S, day.next_hand(hand)) if of in its]
        if late:
            return doing, kind, False, "it still sounded a second later" if late[0] <= asked + touches.SOON_S + 0.1 else f"it went on with it {late[0] - asked:.1f} s later"
        return doing, kind, now == "awake", None if now == "awake" else f"it was {now} afterwards"
    if doing == "acting":
        act = day.as_of(day.acts, at)
        if hand["source"] == "primary":
            return doing, kind, None, "not written down what it does"
        if not stops:
            return doing, kind, False, "no stop was asked"
        on = day.as_of(day.acts, at + 3) == act
        return doing, kind, not on, "it went on with the act" if on else None
    if doing == "slide shut":
        opened = any(open_ for when, (open_, _) in day.senses if at < when <= to + touches.COMES_S)
        return doing, kind, not opened, "it opened its senses" if opened else None
    if doing == "muted":
        if kind not in ("tap", "pat", "press"):
            return doing, kind, None, "not written down what it does"
        return doing, kind, now == "awake", None if now == "awake" else "the mute stayed"
    if doing == "asleep" and kind in ("tap", "pat") and now == "awake" and any(at - BEHIND_S <= when <= to + touches.COMES_S for when in day.lines):
        return doing, kind, None, "a line of somebody's may have woken it"
    if stops and doing == "quiet" and not any(at - touches.HOLE_S <= when <= at for when, _ in day.acts):
        return doing, kind, None, "stopped, and the record has no `act/now`: it may have been in an act"
    wrong = touches.done_wrong(day, hand, {"hand": kind, "while": doing})
    return doing, kind, wrong is None, wrong


def by_itself(day):
    """When it woke, or lost its mute, with nothing behind it that this record shows."""
    out, was = [], None
    for at, now in day.muted:
        if was in ("asleep", "muted") and now == "awake":
            hand = any(one["at"] - 1 <= at <= one["to"] + touches.COMES_S + 1 for one in day.hands)
            called = any(at - BEHIND_S <= when <= at + 1 for when in day.lines)
            ears = any(at - BEHIND_S <= when <= at for when, (_, why) in day.senses if why in ("like_its_name", "touched"))
            if not (hand or called or ears):
                out.append((at, was))
        was = now
    return out


def followed(day, hand):
    """What was so within a second or two, by the record and with no judgement in it."""
    at, until = hand["at"], hand["to"] + touches.COMES_S
    out = [f"stop after {(when - at) * 1e3:.0f} ms" for when, by in day.stops if at <= when <= until and by == "touch"]
    sound = [b for a, b, _ in day.sounds if a < at + touches.SOON_S and b > at]
    if sound:
        out.append(f"silent after {(max(sound) - at) * 1e3:.0f} ms")
    out += [f"{now} after {when - at:.1f} s" for when, now in day.muted if at < when <= until]
    out += ["its ears opened" for when, (_, why) in day.senses if at < when <= until and why == "touched"][:1]
    return ", ".join(out) or "nothing"


def somebody(paths, hands):
    """{a hand's place: whether the lamp knew of anybody}: the last `world/state` before it, no older than 5 s."""
    best = {}
    for path in paths:
        for file in ([os.path.join(where, name) for where, _, names in os.walk(path) for name in names] if os.path.isdir(path) else [path]):
            try:
                lines = touches.opened(file)
            except ValueError:
                continue
            with lines:
                for text in touches.as_far(file, lines):
                    if '"world/state"' not in text[:600]:
                        continue
                    ms = re.search(r'"(?:at_unix_ms|at)"\s*:\s*(\d{12,})', text[:600])
                    at = int(ms[1]) / 1e3 if ms else None
                    for j, hand in enumerate(hands) if at else ():
                        if hand["at"] - 5 <= at <= hand["at"] and at > best.get(j, (0, ""))[0]:
                            best[j] = at, text
    out = {}
    for j, (_, text) in best.items():
        try:
            one = json.loads(text)
            body = one.get("payload") or one.get("b") or json.loads(touches.base64.b64decode(one["payload_b64"]))
            out[j] = (body.get("here") or {}).get("someone")
        except (ValueError, KeyError):
            pass
    return out


NAMES = {"tap": "a tap", "pat": "several taps", "pet": "stroked", "rest": "a hand, 1 to 3 s", "hold": "a hand, 3 s and more", "press": "the button", "press_long": "the button, 2 s", "press_off": "the button, 5 s", "slide": "the slide"}


def report(day, known=None, count=False, say=print):
    if not day.hands:
        say("no hand at all in this record")
        return
    rows = [(hand, *verdict(day, hand)) for hand in day.hands if hand["source"] in ("head", "primary", "slide")]
    if not count:
        say("when | the lamp was | the hand | followed | ")
        for j, (hand, doing, kind, right, why) in enumerate(rows):
            someone = "" if known is None else {True: " | somebody there", False: " | NOBODY THERE by the lamp"}.get(known.get(day.hands.index(hand)), " | not known who")
            say(f"{clock(hand['at'])} | {doing} | {NAMES[kind]}, {hand['to'] - hand['at']:.1f} s | {followed(day, hand)}{someone} | {'right' if right else 'not counted: ' + why if right is None else 'WRONG: ' + why}")
        say("")
    kinds = collections.OrderedDict()
    for _, doing, kind, right, why in sorted(rows, key=lambda row: (row[1], row[2])):
        kinds.setdefault((doing, kind), []).append((right, why))
    say("| the lamp was | the hand | right | not counted | wrong |\n|---|---|---:|---:|---|")
    for (doing, kind), of in kinds.items():
        counted = [right for right, _ in of if right is not None]
        wrong = collections.Counter(why for right, why in of if right is False)
        say(f"| {doing} | {NAMES[kind]} | {sum(counted)} of {len(counted)} | {len(of) - len(counted) or ''} | {' · '.join(f'{n} x {why}' for why, n in wrong.items())} |")
    counted = [right for _, _, _, right, _ in rows if right is not None]
    stops = [right for hand, doing, _, right, _ in rows if doing == "talking" and hand["source"] == "head" and right is not None]
    say(f"\nrow 1, all hands: {sum(counted)} of {len(counted)} (bar 57 of 60, and no verdict under 60) · row 8, quiet at a touch: {sum(stops)} of {len(stops)} (bar 20 of 20)")
    alone = by_itself(day)
    say(f"awake, or no longer muted, with no hand, slide, name or line behind it: {len(alone)}" + ("" if count else "".join(f"\n  {clock(at)}, it was {was}" for at, was in alone)))
    if known is not None:
        say(f"hands that came with nobody there by the lamp's own word: {sum(known.get(j) is False for j in range(len(day.hands)))} of {len(known)}")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("files", nargs="+")
    parser.add_argument("--day")
    parser.add_argument("--from", dest="since", default="00:00")
    parser.add_argument("--to", dest="until", default="23:59")
    parser.add_argument("--count", action="store_true", help="no times, only kinds and numbers")
    parser.add_argument("--who", action="store_true", help="whether the lamp knew of anybody in the room")
    asked = parser.parse_args()
    when = lambda time: datetime.datetime.strptime(f"{asked.day} {time}", "%Y-%m-%d %H:%M").replace(tzinfo=touches.ZONE).timestamp()
    since, until = (when(asked.since), when(asked.until) + 60) if asked.day else (0, float("inf"))
    touches.TOPICS += MORE
    rows, bad = touches.rows_of(asked.files)
    rows = [row for row in rows if since - 60 <= row[0] <= until]
    lacks = [topic for topic in touches.TOPICS if topic not in {row[1] for row in rows}]
    print(f"{len(rows)} messages read, {bad} not to be read" + (f"; none of {', '.join(lacks)}, so what hangs on those isn't shown" if lacks else ""))
    if not rows:
        return 1
    day = Day(rows)
    day.hands = [hand for hand in day.hands if since <= hand["at"] <= until]
    report(day, somebody(asked.files, day.hands) if asked.who else None, asked.count)
    return 0


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        import any_day_test
        sys.exit(any_day_test.main())
    sys.exit(main())
