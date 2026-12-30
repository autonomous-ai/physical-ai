"""Each hand on the head: was the lamp awake or asleep, how long did the hand lie there, and what did the lamp do of it?

    python3 -B -I what_it_did.py FILE... [--from HH:MM[:SS]] [--to HH:MM[:SS]] [--times]
    python3 -B -I what_it_did.py --test

FILE as for `nobody.py`, with `controls/touch` and `gate/senses` (and `controls/touch_state`, `controls/pet` if they're there). No model is asked, nothing
is started. It prints counts and seconds: no word, no name.

- **A hand** is one contact of the pads, from its beginning to when the pads last had it (`controls/touch_state`): `controls/touch` tells it at the start, at
  1 s and at 3 s, and often no end, so by that alone every hand lay there for just 1.00 or 3.00 s.
- **Awake or asleep** by `gate/senses`: `put_to_sleep` is asleep, also while its ears are open for a moment (`touched`, `like_its_name`).
- **What's right,** by the pages of `pai-controls` and `pai-gate`:

  | the lamp was | the hand lay there | right |
  |---|---|---|
  | awake | 3 s and longer | it's asleep |
  | awake | shorter | it's still awake: a short hand puts nobody to sleep |
  | asleep | 1 s and longer | it's awake, and the same hand doesn't put it back |
  | asleep | shorter | it sleeps on, its ears may open |

  A stroke (`controls/pet`) of 3 s that leaves it awake is as built and set aside. One that woke before the hand had lain there for its second was woken by something else, and is set aside too. A hand that ended within EDGE of a bound could be either and is set aside. What somebody *meant* nobody knows; judged is what the lamp promises.
- **Occasions:** hands with less than a minute between them are one sitting.

**Bar, set before any run (30 Dec 2026):** 9 of 10 in each of the four, of ten at least."""
import argparse, collections, json, os, statistics, sys, tempfile  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import nobody  # noqa: E402

SLEEPS_S, WAKES_S, EDGE, AFTER_S, ENOUGH, SITTING_S = 3.0, 1.0, 0.1, 1.0, 10, 60
KINDS = ("awake, held: asleep", "awake, short: still awake", "asleep, held: awake", "asleep, short: sleeps on")


class Hand:
    def __init__(self, at):
        self.at, self.began, self.long, self.over, self.pet, self.said = at, None, 0.0, False, False, 0.0


def read(files, first=None, last=None):
    hands, states, topics = {}, [], collections.Counter()
    for at, topic, body in nobody.rows(files, first, last):
        if topic is None or not isinstance(body, dict):
            continue
        topics[topic] += 1
        if topic == nobody.TOUCH and body["source"] == "head":
            hand = hands.setdefault((body["session_id"], body["contact_id"]), Hand(at))
            if hand.began is None:
                hand.began = at - (body["stamp"]["at_us"] - body["began_us"]) / 1e6  # On the clock of the record.
            hand.long = max(hand.long, ((body.get("released_us") or body["observed_us"]) - body["began_us"]) / 1e6)
            hand.over |= body.get("released_us") is not None
            hand.said = max(hand.said, (body["observed_us"] - body["began_us"]) / 1e6 if body["gesture"] == "hold" else 0.0)  # Told as a hold, it lay there for its 3 s.
        elif topic == nobody.STATE:
            for one in body["sources"]:
                hand = hands.get((body["session_id"], one.get("contact_id"))) if one["source"] == "head" and one.get("active_mask") else None
                if hand and hand.began is not None:  # `controls/touch` often tells no end: the pads' own state goes on ten times a second.
                    hand.long = max(hand.long, at - hand.began)
        elif topic == nobody.PET:
            hands.setdefault((body["session_id"], body["contact_id"]), Hand(at)).pet = True
        elif topic == nobody.SENSES:
            why = body.get("why")
            if why == "gate_stopping":
                continue
            asleep = why == "put_to_sleep" and not body["open"] or body["open"] and why in ("touched", "like_its_name")
            state = "asleep" if asleep else "awake" if body["open"] else str(why)
            if not states or states[-1][1] != state:
                states.append((at, state))
    return sorted((h for h in hands.values() if h.began is not None), key=lambda h: h.began), states, topics


def judge(hands, states):
    """(kind or why it's aside, right, seconds until it changed, hand)"""
    state = lambda at: next((s for when, s in reversed(states) if when <= at), None)  # noqa: E731
    for n, hand in enumerate(hands):
        before, until = state(hand.began), hand.began + hand.long + AFTER_S
        if n + 1 < len(hands):
            until = min(until, hands[n + 1].began)
        after = state(until)
        changed = next((when - hand.began for when, s in states if hand.began < when <= until and s != before), None)
        if before not in ("asleep", "awake"):
            yield f"aside: it was {before}", None, None, hand
            continue
        bound = SLEEPS_S if before == "awake" else WAKES_S
        if not (hand.said >= SLEEPS_S - 0.02 and before == "awake") and abs(hand.long - bound) < EDGE:
            yield f"aside: {before}, and let go just at {bound:.0f} s", None, changed, hand
            continue
        held = hand.long > bound or before == "awake" and hand.said >= SLEEPS_S - 0.02
        if before == "asleep" and after == "awake" and changed is not None and changed < WAKES_S - EDGE:
            yield "aside: asleep, and awake before the hand can have done it", None, changed, hand
            continue
        if hand.pet and held and before == "awake" and after == "awake":
            yield "aside: awake, stroked for 3 s and longer, and still awake, as built", None, None, hand
            continue
        kind = KINDS[(0 if held else 1) if before == "awake" else (2 if held else 3)]
        yield kind, after == {0: "asleep", 1: "awake", 2: "awake", 3: "asleep"}[KINDS.index(kind)], changed, hand


def show(hands, states, topics, times=False):
    if not hands:
        print("no hand on the head in it" + ("" if topics[nobody.TOUCH] else "; controls/touch says nothing in it") + ("" if topics[nobody.SENSES] else "; gate/senses isn't in it"))
        return {}
    print(f"{nobody.clock(hands[0].began)} to {nobody.clock(hands[-1].began + hands[-1].long)}, {len(hands)} hands on the head, "
          f"{1 + sum(b.began - a.began - a.long >= SITTING_S for a, b in zip(hands, hands[1:]))} sittings; no end told of {sum(not h.over for h in hands)}")
    by = collections.defaultdict(list)
    for kind, right, changed, hand in judge(hands, states):
        by[kind].append((right, changed, hand))
    print("\n| the lamp was, the hand | right | of | s until it changed, middle and most | bar 9 of 10 |\n|---|---:|---:|---|---|")
    for kind in KINDS:
        rows = by[kind]
        right, took = sum(r[0] for r in rows), sorted(r[1] for r in rows if r[0] and r[1] is not None and kind.endswith((": asleep", ": awake")) and "held" in kind)
        print(f"| {kind} | {right} | {len(rows)} | {f'{statistics.median(took):.2f}, {took[-1]:.2f}' if took else '–'} | {'too few' if len(rows) < ENOUGH else 'held' if right >= 0.9 * len(rows) else 'MISSED'} |")
    for kind, rows in by.items():
        if kind not in KINDS:
            print(f"- {kind}: {len(rows)}")
    if times or any(r[0] is False for rows in by.values() for r in rows):
        for kind, rows in by.items():
            for right, changed, hand in rows:
                if times or right is False:
                    print(f"    {nobody.clock(hand.began)} {hand.long:.2f} s, {kind}: {'right' if right else 'aside' if right is None else 'WRONG'}" + (f", changed after {changed:.2f} s" if changed is not None else ""))
    return {kind: (sum(bool(r[0]) for r in rows), len(rows)) for kind, rows in by.items()}


def test():
    base, rows = 1_798_474_000.0, []
    say = lambda s, topic, body: rows.append((base + s, topic, body))  # noqa: E731
    say(-1, nobody.STATE, {"session_id": "s", "enabled": True, "sources": []})
    asleep = lambda s: 13 <= s < 21 or 41 <= s < 60 or 73 <= s < 78 or 83 <= s < 100.5  # noqa: E731
    for n in range(260):
        s = n / 2
        ears = 50 <= s < 52
        say(s, nobody.SENSES, {"open": True, "why": "touched"} if ears else {"open": False, "why": "put_to_sleep"} if asleep(s) else {"open": True})
    # Held awake for 4 s: asleep after 3. Held asleep for 5: awake after 1, and stays so. Two short ones awake, the second puts it to sleep, wrong. A short one asleep:
    # only its ears. One of 2.95 s: aside.
    for contact, (began, long) in enumerate([(10, 4.0), (20, 5.0), (30, 0.4), (40.5, 0.6), (49.5, 0.5), (62, 4.0), (70, 2.95), (80, 3.0), (100, 1.6)]):
        for part, over in ((0.02, False), (long, True)):
            us = lambda t: round(t * 1e6) + 5_000_000  # noqa: E731
            if contact == 7 and over:  # Told as a hold, and no end told; the pads have it for longer.
                say(began + 3.6, nobody.STATE, {"session_id": "s", "enabled": True, "sources": [{"source": "head", "contact_id": 7, "active_mask": 1, "ready": True}]})
            say(began + part + 0.01, nobody.TOUCH, {"session_id": "s", "source": "head", "contact_id": contact, "gesture": "hold" if contact == 7 and over else "touch", "began_us": us(began), "observed_us": us(began + part),
                                                   **({"released_us": us(began + part)} if over and contact != 7 else {}), "stamp": {"at_us": us(began + part + 0.01), "sequence": contact * 2 + over}})
    say(63, nobody.PET, {"session_id": "s", "contact_id": 5, "began_us": 0, "observed_us": 0})
    with tempfile.TemporaryDirectory() as folder:
        with open(os.path.join(folder, "bus.jsonl"), "w") as out:
            for at, topic, body in sorted(rows, key=lambda r: r[0]):
                print(json.dumps({"t": topic, "at": round(at * 1000), "b": body}), file=out)
        got = show(*read([folder]), True)
    assert got == {KINDS[0]: (2, 2), KINDS[2]: (1, 1), KINDS[1]: (1, 2), KINDS[3]: (1, 1), "aside: awake, and let go just at 3 s": (0, 1), "aside: awake, stroked for 3 s and longer, and still awake, as built": (0, 1), "aside: asleep, and awake before the hand can have done it": (0, 1)}, got
    assert show([], [], collections.Counter()) == {}
    print("ok")


if __name__ == "__main__":
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("files", nargs="*")
    ask.add_argument("--from", dest="first")
    ask.add_argument("--to", dest="last")
    ask.add_argument("--times", action="store_true")
    ask.add_argument("--test", action="store_true")
    said = ask.parse_args()
    if said.test:
        sys.exit(test())
    show(*read(said.files, said.first, said.last), said.times)
