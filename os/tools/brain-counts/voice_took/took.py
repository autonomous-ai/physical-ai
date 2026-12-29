#!/usr/bin/env python3
"""Where does the second go, when the voice begins late? Reads what pai-speak tells its journal of each sentence it asks for.

    journalctl -u pai-speak -o short-unix --since "2026-12-27 20:35" --no-pager | python3 -B -I took.py

Those lines hold no word that was said, only how many letters. From a request to its first sound there are three parts:
`connected` (a connection took the words: a new one has to be opened, a lost packet costs a second there), `answered` (the
relay and the voice's maker) and `first sound`. A late one is laid to the part that is furthest over its own middle.
"""
import collections, re, sys

LATE_MS = 900                      # from the request; to the ear some 0.1 s more, the lists' "a second"
AT_ONCE_MS = 20
SOON_MS = 200                      # the bar the board has for a voice's first sound
FRESH_MS = 40                      # a kept connection takes the words in under 1 ms, a new one opens in 70 or more
PARTS = ("connected", "answered", "first sound")
LINE = re.compile(r"^(?:(\d+\.\d+) )?.*?pai-speak: (\d+) letters from (\w+)(, nearer)?(, again)?(?:, ([^:]*))?: (.*); (\d+) ms in all")
TOOK = re.compile(r"(connected|answered|first sound|whole) (?:(\d+) ms|never)")


def read(lines):
    """Each request: its parts in ms (None: never over), when it began and how long nobody had asked before it."""
    asked = []
    for line in lines:
        found = LINE.match(line)
        if not found:
            continue
        at, letters, maker, nearer, again, ended, parts, all_ms = found.groups()
        one = {name: int(ms) if ms else None for name, ms in TOOK.findall(parts)}
        one.update(letters=int(letters), maker=maker, nearer=bool(nearer), again=bool(again), ended=ended, all=int(all_ms))
        one["over"] = float(at) if at else None
        one["began"] = one["over"] - one["all"] / 1000 if at else None
        heard = [one.get(part) for part in PARTS]
        one["to_first"] = None if None in heard else sum(heard)
        asked.append(one)
    asked.sort(key=lambda one: one["began"] or 0)
    until = None
    for one in asked:
        one["quiet_s"] = one["began"] - until if until is not None and one["began"] is not None else None
        until = max(until or 0, one["over"]) if one["over"] else until
    return asked


def middle(values):
    values = sorted(values)
    return values[len(values) // 2] if values else None


def laid_to(one, usual):
    return max(PARTS, key=lambda part: one[part] - usual[part])


def by_maker(asked):
    """Who made it, and how soon its first sound was here. Phonon writes no such line: where a sound came and none of these stands in the journal, it was Phonon or a kept one."""
    out = [f"| maker | asked | came | first sound within {SOON_MS} ms | the middle, ms | nine in ten | up to 40 letters | more |", "|---|---:|---:|---:|---:|---:|---:|---:|"]
    for maker, count in collections.Counter(one["maker"] for one in asked).most_common():
        came = [one for one in asked if one["maker"] == maker and one["to_first"] is not None]
        soon = lambda some: f"{sum(one['to_first'] <= SOON_MS for one in some)} of {len(some)}"
        took = sorted(one["to_first"] for one in came)
        out.append(f"| {maker} | {count} | {len(came)} | {soon(came)} | {middle(took) if took else '–'} | {took[len(took) * 9 // 10] if took else '–'} | "
                   f"{soon([one for one in came if one['letters'] <= 40])} | {soon([one for one in came if one['letters'] > 40])} |")
    return out


def where(came, late, usual):
    """What the late ones tell of the place: how much more than usual they took, and what else was asked and answered while they waited."""
    late = [one for one in late if laid_to(one, usual) == "answered"]
    if not late:
        return []
    more = collections.Counter((one["answered"] - usual["answered"]) // 100 / 10 for one in came if one["answered"] - usual["answered"] >= 150)
    out = ["what `answered` took more than its middle, in seconds: " + ", ".join(f"{s:.1f}: {n}" for s, n in sorted(more.items()))]
    # Asked and answered as usual, on another connection of the same lamp, while this one stood: then the way there was open.
    sent = lambda one: one["began"] + one["connected"] / 1000
    came_back = lambda one: sent(one) + one["answered"] / 1000
    timed = [one for one in late if one["began"] is not None]
    beside = [[other for other in came if other is not one and other["began"] is not None and other["nearer"] == one["nearer"]
               and sent(other) >= sent(one) and came_back(other) <= came_back(one)] for one in timed]
    out.append(f"  while it stood, another sentence was asked at the same door and answered: {sum(bool(others) for others in beside)} of {len(timed)}")
    both = sum(any(abs(sent(other) - sent(one)) < 0.05 for other in timed if other is not one) for one in timed)
    near = sum(any(0.05 <= abs(sent(other) - sent(one)) < 10 for other in timed if other is not one) for one in timed)
    out.append(f"  sent within 0.05 s of another late one: {both}; within 10 s of one: {near} of {len(timed)}")
    # Here in one piece: that says "made long before" only if the others of its length come in more pieces.
    for name, some in (("up to 15 letters", lambda one: one["letters"] <= 15), ("16 to 40", lambda one: 15 < one["letters"] <= 40), ("more than 40", lambda one: one["letters"] > 40)):
        at_once = lambda those: f"{sum(one['whole'] <= AT_ONCE_MS for one in those)} of {len(those)}"
        a, b = ([one for one in those if some(one) and one.get("whole") is not None] for those in (late, [one for one in came if one["to_first"] < LATE_MS]))
        if a:
            out.append(f"  {name}: all of it here within {AT_ONCE_MS} ms of its first sound: the late {at_once(a)}, the others {at_once(b)}")
    return out


def told(asked):
    came = [one for one in asked if one["to_first"] is not None]
    if not came:
        return ["no sentence whose first sound came"]
    late = [one for one in came if one["to_first"] >= LATE_MS]
    rest = [one for one in came if one["to_first"] < LATE_MS]
    usual = {part: middle([one[part] for one in rest or came]) for part in PARTS}
    out = [f"{len(asked)} sentences asked for, {len(came)} came: first sound after {middle([one['to_first'] for one in came])} ms in the middle, "
           f"late (from {LATE_MS} ms) {len(late)}"]
    never = collections.Counter(f"{one['ended'] or 'nothing told'}{', again' if one['again'] else ''}" for one in asked if one["to_first"] is None)
    if never:
        out.append("without a sound: " + ", ".join(f"{times} {why}" for why, times in never.most_common()))
    out.append("the others, middle: " + ", ".join(f"{part} {usual[part]}" for part in PARTS))
    whose = collections.Counter(laid_to(one, usual) for one in late)
    for part in PARTS:
        those = sorted(one[part] for one in late if laid_to(one, usual) == part)
        if those:
            out.append(f"  late by `{part}`: {whose[part]}, of it {those[0]} to {those[-1]} ms, middle {middle(those)}")

    def of(name, some):
        those = [one for one in came if some(one)]
        if those:
            out.append(f"  {name}: late {sum(one in late for one in those)} of {len(those)}")
    of("on a kept connection", lambda one: one["connected"] < FRESH_MS)
    of("on a new connection", lambda one: one["connected"] >= FRESH_MS)
    of("asked for within 1 s of another", lambda one: one["quiet_s"] is not None and one["quiet_s"] < 1)
    of("after 1 to 15 s with none", lambda one: one["quiet_s"] is not None and 1 <= one["quiet_s"] < 15)
    of("after 15 s or more with none", lambda one: one["quiet_s"] is not None and one["quiet_s"] >= 15)
    of("up to 15 letters", lambda one: one["letters"] <= 15)
    of("more than 15 letters", lambda one: one["letters"] > 15)
    of("asked for again", lambda one: one["again"])
    out += where(came, late, usual)
    # Whether a sentence could be made as loud as the others before it is heard: how long after its first sound it is all here.
    for name, some in (("up to 15 letters", lambda one: one["letters"] <= 15), ("more than 15 letters", lambda one: one["letters"] > 15)):
        rests = sorted(one["whole"] for one in came if some(one) and one.get("whole") is not None)
        if rests:
            out.append(f"  {name}: all of it is here {middle(rests)} ms after its first sound, nine of ten within {rests[len(rests) * 9 // 10]} ms, of {len(rests)}")
    return out


if __name__ == "__main__":
    asked = read(sys.stdin)
    print("\n".join([*told(asked), "", *by_maker(asked)]))
