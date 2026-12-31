#!/usr/bin/env python3
"""Somebody comes to the lamp: is nobody greeted twice, and nobody not at all? From a real lamp's record, no model, no word printed.

    met_once.py [--from HH:MM --to HH:MM] BUS...
    met_once.py --test

BUS is a record (`bus.jsonl` or `.jsonl.gz`), rows `<arrival in ms> {header}{body}` or `{"t", "at", "b"}`. Read are `world/events`, `voice/line`, `act/request` and `act/progress`.

A sitting runs from `arrived` (somebody at a desk that was empty) to `left`; one under 20 s passes by and is left out. Of each: how long until somebody turned to the
lamp, how soon behind that it did or said anything of its own, and how many hellos it said by itself. A hello is a line of its own, asked for by its thinking, that opens
with "hi", "hello", "hey", "good morning" and the like or has "welcome back" in it. An answer to somebody is none, and a skill's line isn't either.

**Bars, set before any run (30 Dec 2026), from ten sittings on; under that nothing is held or missed:**
  greeted twice   0     two hellos of its own within ten minutes in one sitting. Two people may each have had one: such are shown by themselves, with a second face told
  … over a `left`  shown, no bar     two within ten minutes with nobody there in between: whoever is away for a minute and comes back is just who would be greeted twice, and it
                         may have been somebody else (Stage on #13196, 30 Dec)
  not at all      1 in 10 at most     somebody turned to it, and it neither said nor did anything of its own, nor answered, within 10 s
  begun anew      shown, no bar     `arrived` with nobody having left: `pai-world` had begun anew, as with each new build, and whoever sat there "arrives" once more. The sitting
                         before ends there (tests-9674 on #13196, 30 Dec: three of seven hours lay over each other)
How well it greets, and whether a nod was enough, no script can say. A person who comes while another is there is no sitting of their own: `arrived` isn't said of them."""
import argparse, gzip, json, lzma, re, time  # noqa: E401

TOPICS = ("world/events", "voice/line", "act/request", "act/progress")
HELLO = re.compile(r"^\W*(hi|hello|hey|good (morning|afternoon|evening)|morning)\b|\bwelcome back\b", re.I)
PASSES_S, SOON_S, AGAIN_S, FEW = 20, 10, 600, 10
OWN = "mind"  # pai_mind::acts::SAY_SKILL: what the thinking asked its voice to say


def opened(path):
    """`path`'s lines, however it is packed, told by what is in it and not by its name. One packed in a way that isn't known here is said: read as plain
    text it would be an empty hour, and an empty hour looks like a lamp that did nothing."""
    with open(path, "rb") as plain:
        first = plain.read(6)
    way = gzip.open if first[:2] == b"\x1f\x8b" else lzma.open if first == b"\xfd7zXZ\x00" else open
    if way is open and first and first[:1] not in b"{[ \t\r\n":
        raise ValueError(f"{path}: packed in a way this doesn't know; unpack it first")
    return way(path, "rt", encoding="utf-8", errors="replace")


def rows(path):
    """(arrival in seconds, topic, body)."""
    read, marks = json.JSONDecoder(), [f'"{topic}"' for topic in TOPICS]
    with opened(path) as lines:
        for line in lines:
            if not any(mark in line[:900] for mark in marks):
                continue
            try:
                if line.startswith("{"):
                    row = json.loads(line)
                    at, topic, body = row["at"], row["t"], row["b"]
                else:
                    at, _, rest = line.partition(" ")
                    header, end = read.raw_decode(rest.lstrip())
                    topic, body = header.get("topic"), read.raw_decode(rest.lstrip()[end:].lstrip())[0]
                if topic in TOPICS and isinstance(body, dict):
                    yield int(at) / 1000, topic, body
            except (ValueError, AttributeError, KeyError, TypeError):
                continue


def sittings(told):
    """Each: began, ended (None: the record's end), when they first turned, what it did behind that, its hellos, whether a second face was told."""
    out, now, last, its = [], None, None, set()
    for at, topic, body in told:
        last = at
        kind = body.get("kind")
        if topic == "act/request" and body.get("from") == "thought" and (body.get("action") or {}).get("kind") != "talk":
            its.add(body.get("id"))  # A talk is told as it's said, by `voice/line`.
        if topic == "world/events" and kind == "arrived":
            if now:
                out.append(now | {"ended": at})
            now = {"began": at, "ended": None, "turned": None, "did": None, "hellos": [], "faces": 0, "anew": bool(now)}
        elif not now:
            continue
        elif topic == "world/events" and kind == "left":
            now["ended"] = at
            out.append(now)
            now = None
        elif topic == "world/events" and kind == "facing":
            now["turned"] = now["turned"] or at
        elif topic == "world/events" and kind == "face_came":
            now["faces"] += 1
        elif topic == "voice/line":
            own = (body.get("app") == OWN or body.get("by") == "lamp") and not body.get("answers")
            if own and HELLO.search(body.get("text") or ""):
                now["hellos"].append(at)
            now["did"] = now["did"] or (at if now["turned"] else None)
            now["spoke"] = now.get("spoke") or at
        elif topic == "act/progress" and body.get("id") in its and body.get("status") == "started":
            now["did"] = now["did"] or (at if now["turned"] else None)
    if now:
        out.append(now)
    return [one | {"ended": one["ended"] or last} for one in out]


def long_ones(all_of):
    return [one for one in all_of if one["ended"] - one["began"] >= PASSES_S]


def twice(one):
    return any(b - a <= AGAIN_S for a, b in zip(one["hellos"], one["hellos"][1:]))


def over_a_left(all_of):
    """The hellos that came within ten minutes of the last one of the sitting before, short ones and all: (when, how long after the other, how long nobody was there)."""
    out = []
    for was, one in zip(all_of, all_of[1:]):
        if was["hellos"] and one["hellos"] and one["hellos"][0] - was["hellos"][-1] <= AGAIN_S:
            out.append((one["hellos"][0], one["hellos"][0] - was["hellos"][-1], one["began"] - was["ended"]))
    return out


def missed(one):
    """Somebody turned to it and got nothing. One it had greeted before they turned isn't missed."""
    if one["turned"] is None or one["hellos"] and one["hellos"][0] <= one["turned"]:
        return False
    return one["did"] is None or one["did"] - one["turned"] > SOON_S


def show(every):
    all_of = long_ones(every)
    clock = lambda at: time.strftime("%H:%M:%S", time.localtime(at))  # noqa: E731
    for one in all_of:
        turned = f"turned after {one['turned'] - one['began']:.0f} s" if one["turned"] else "never turned"
        did = f"it answered that after {one['did'] - one['turned']:.1f} s" if one["did"] and one["turned"] else "nothing behind that" if one["turned"] else ""
        marks = ", ".join(mark for mark, so in (("TWICE", twice(one)), ("NOT AT ALL", missed(one)), ("(begun anew)", one["anew"])) if so)
        print(f"{clock(one['began'])}  {(one['ended'] - one['began']) / 60:5.1f} min  {turned}; {did or '-'}; hellos {len(one['hellos'])}; faces told {one['faces']}  {marks}")
    anew = [one for one in all_of if one["anew"]]
    all_of = [one for one in all_of if not one["anew"]]
    print(f"begun anew, nobody had left: {len(anew)}, no bar; turned in {sum(bool(one['turned']) for one in anew)}, nothing within {SOON_S} s in {sum(map(missed, anew))}, twice {sum(map(twice, anew))}")
    turned = [one for one in all_of if one["turned"]]
    two, none = sum(map(twice, all_of)), sum(map(missed, turned))
    alone = sum(twice(one) and one["faces"] <= 1 for one in all_of)
    print(f"{len(all_of)} sittings of {PASSES_S} s and more, in {len(turned)} somebody turned to it")
    held = lambda ok, of: "few" if of < FEW else "held" if ok else "MISSED"  # noqa: E731
    print(f"greeted twice within ten minutes: {two}, of them {alone} with no second face told (bar 0: {held(two == 0, len(all_of))})")
    again = over_a_left(every)
    print(f"greeted again within ten minutes of a hello, with nobody there in between: {len(again)}, no bar" + "".join(
        f"\n  {clock(at)}  {after:.0f} s after the other, {away:.0f} s with nobody there" for at, after, away in again))
    print(f"turned to it, and nothing within {SOON_S} s: {none} of {len(turned)} (bar 1 in 10: {held(none * 10 <= len(turned), len(turned))})")


def test():
    event = lambda at, kind: (at, "world/events", {"kind": kind})  # noqa: E731
    line = lambda at, text, **more: (at, "voice/line", {"text": text, "app": OWN} | more)  # noqa: E731
    asks = lambda at, by="thought": (at, "act/request", {"id": f"{by}-{at}", "from": by, "action": {"kind": "act", "what": "nod"}})  # noqa: E731
    act = lambda at, of: (at, "act/progress", {"id": of, "status": "started"})  # noqa: E731
    day = [event(0, "arrived"), event(4, "facing"), line(5, "Hello there!"), line(100, "Hi again!"), event(300, "left"),  # twice
           event(400, "arrived"), event(410, "facing"), event(600, "left"),  # not at all
           event(700, "arrived"), event(710, "facing"), asks(711), act(712, "thought-711"), event(900, "left"),  # a nod
           event(910, "arrived"), event(912, "facing"), asks(913, "attention"), act(914, "attention-913"), event(940, "left"),  # another part's glance is none
           event(950, "arrived"), event(960, "left"),  # passes by
           event(1000, "arrived"), event(1005, "facing"), line(1007, "Hey, ten past two.", answers="l-1"), line(1300, "Welcome back!"), event(1400, "left"),  # an answer is no hello
           event(2000, "arrived"), line(2003, "Good morning."), event(2030, "facing"), event(2100, "left")]  # greeted before they turned
    got = long_ones(sittings(day))
    assert [(twice(one), missed(one), len(one["hellos"])) for one in got] == [(True, False, 2), (False, True, 0), (False, False, 0), (False, True, 0), (False, False, 1), (False, False, 1)], got
    assert not sittings([line(1, "Hello!")]) and not over_a_left(sittings(day))
    # Away for twenty seconds and greeted again (Stage); and one greeted anew after a quarter of an hour.
    back = [event(0, "arrived"), line(4, "Hello!"), event(300, "left"), event(320, "arrived"), line(324, "Hi!"), event(400, "left"), event(1300, "arrived"), line(1304, "Hello again!")]
    assert over_a_left(sittings(back)) == [(324, 320, 20)] and not any(map(twice, sittings(back)))
    # The world begins anew beside somebody who sits there: the sitting before ends, and the new one is told apart.
    anew = sittings([event(0, "arrived"), event(4, "facing"), event(500, "arrived"), event(501, "facing"), event(900, "left"), event(950, "arrived"), event(990, "left")])
    assert [(one["began"], one["ended"], one["anew"]) for one in anew] == [(0, 500, False), (500, 900, True), (950, 990, False)], anew
    print("ok")


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("--from", dest="begin", default="00:00")
    args.add_argument("--to", dest="end", default="24:00")
    args.add_argument("--test", action="store_true")
    args.add_argument("bus", nargs="*")
    args = args.parse_args()
    if args.test:
        return test()
    if not args.bus:
        raise SystemExit("met_once.py: which record?")
    clock = lambda at: time.strftime("%H:%M", time.localtime(at))  # noqa: E731
    told = sorted((row for path in args.bus for row in rows(path) if args.begin <= clock(row[0]) < args.end), key=lambda row: row[0])
    show(sittings(told))


if __name__ == "__main__":
    main()
