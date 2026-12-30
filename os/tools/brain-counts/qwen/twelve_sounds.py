#!/usr/bin/env python3
"""Twelve sounds in an empty, quiet room, two to three minutes apart: does each begin a thought, and one that hasn't been? For `pai-thought`'s kind "a sound" (the PM's list of 30 December, 8219789151 on #13196).

    twelve_sounds.py --try                      plays four, ten seconds apart, to set the volume by: 9, the softest as made; 10, a low one that a small loudspeaker swallows; 3, a high one that it gives loudest; 5, which knocks twice (Look-up, Arena, #13196). The lamp's journal has to say `sudden sound: peak=… floor=… … short` of
                                                all four, the peak at least 30 over the floor and over -40
    twelve_sounds.py --play PLAYED.json         plays all, some 31 minutes; nothing else may sound or move. Keeps when each was played
    twelve_sounds.py --count RECORD PLAYED.json BUS     RECORD: the folder with `day.*.jsonl`; BUS: a file with `world/events`, packed or not
    twelve_sounds.py --test

**The sounds are made here, and that is fair:** `ears/sudden` says how loud, out of what quiet and how long, never what it was. So what is counted is what it makes of "there was a sudden sound", and not whether it knows a cup from a door.
Ten are single, two are double knocks, which the world tells once. Each is under 150 ms, as it must be to be told at all.

**Whether it was told says the bus, `world/events`, and not a thought:** a thinking that never asks after a bang has it on no page, and by the pages alone that looked like a deaf ear, with no verdict (Reviewer 6, #13196).
Of each: whether it was told, how long after it the first thought that had it was asked, whether that one came whole, whether it spoke of a sound, and whether it was new against its last ten minutes (`what_it_sees.py`, as the row has it).
**Bars, set on 30 December before any play:** ten of twelve told, else the volume or the ear and no verdict on the thinking · nine of ten of those told have a thought asked within 5 s · of the whole ones nine of ten new, *the row's own bar*.
"Spoke of a sound" has no bar: it may have looked and seen nothing, which is an answer. The row itself is `new_by_kind.py` over the same time; ten occasions make the kind.
Between any two sounds stands a moment with none. What was told as sudden more than 10 s from a sound of ours is printed: over two, the room wasn't quiet, and it plays again. It prints no word of a thought."""
import base64
import bz2
import gzip
import json
import lzma
import math
import pathlib
import random
import re
import struct
import subprocess
import sys
import tempfile
import time
import wave

import new_by_kind as kinds
import what_it_sees as sees
from what_it_sees import with_me

RATE, SOON, TOLD = 44_100, 5_000, 10_000
# (its pitch in Hz, how fast it dies in ms, how much of it is noise, the second knock after so many ms or None, seconds until the next)
SOUNDS = [(180, 18, .3, None, 130), (900, 9, .8, None, 170), (2_600, 22, .2, None, 145), (120, 25, .4, None, 190), (320, 14, .3, 260, 155), (1_500, 12, .6, None, 135),
          (3_400, 16, .1, None, 180), (240, 22, .7, None, 150), (700, 10, .9, None, 165), (160, 20, .2, 300, 140), (2_000, 18, .4, None, 175), (420, 12, .5, None, 0)]
OF_A_SOUND = re.compile(r"\b(sounds?|noises?|bang\w*|knock\w*|thud\w*|clap\w*|click\w*|crash\w*|clatter\w*|heard|hear|loud|dropp\w*|fell|thump\w*|bump\w*)\b", re.I)


def made(n):
    """The samples of the `n`th, -1 to 1: a struck thing that dies away, under 150 ms."""
    pitch, dies, noise, again, _ = SOUNDS[n]
    draw = random.Random(n)
    knock = []
    for k in range(int(RATE * .12)):
        ms = 1_000 * k / RATE
        tone = math.sin(2 * math.pi * pitch * k / RATE) * .7 + math.sin(2 * math.pi * pitch * 2.7 * k / RATE) * .3
        knock.append(min(1, ms) * math.exp(-ms / dies) * ((1 - noise) * tone + noise * draw.uniform(-1, 1)))
    most = max(map(abs, knock))
    knock = [one / most * .95 for one in knock]
    return knock if again is None else knock + [0.0] * int(RATE * again / 1_000 - len(knock)) + knock


def wav(n, folder):
    path = str(pathlib.Path(folder, f"{n}.wav"))
    with wave.open(path, "wb") as out:
        out.setparams((1, 2, RATE, 0, "NONE", ""))
        # Silence first, or a player that wakes up cuts the beginning off.
        out.writeframes(b"".join(struct.pack("<h", int(32_000 * one)) for one in [0.0] * (RATE // 2) + made(n)))
    return path


def play(which, kept=None, apart=None):
    out = []
    with tempfile.TemporaryDirectory() as folder:
        files = [wav(n, folder) for n in which]
        begin = time.time()
        for k, (n, file) in enumerate(zip(which, files)):
            time.sleep(max(0, begin + (k * apart if apart else sum(one[4] for one in SOUNDS[:n])) - time.time()))
            out.append({"n": n, "at_ms": int(time.time() * 1_000) + 500})
            subprocess.run(["afplay", file], check=True)
            if kept:
                pathlib.Path(kept).write_text(json.dumps(out))
            print(f"sound {n + 1}, {k + 1} of {len(which)}", flush=True)


def thoughts_asked(folder):
    """{a thought's name: when it was asked}, whether it came whole or was cut. A side question ("has it happened?", "does a skill fit?") writes a page of facts too, and is no thought (Arena, #13196)."""
    return {row.get("id"): row["at_ms"] for row in with_me.rows(folder) if row.get("by") == "stream" and row.get("what") == "asked" and (row.get("facts") or {}).get("round") == 1 and row["facts"].get("cause") in ("clock", "change")}


def pages_of(folder, named):
    """[(when it was asked, the sudden sounds on its page)] of each thought."""
    asked, out = thoughts_asked(folder), []
    for row in with_me.rows(folder):
        if row.get("by") == "stream" and row.get("what") == "facts" and row.get("id") in asked:
            out.append((asked[row["id"]], of(with_me.of(row, "words", "world") or {}, named)))
    return out


def told(folder):
    """[(when it was, by the day's clock)] of each sudden sound any page had, and {its name: when}. A page's two clocks are one moment."""
    named, out = kinds.events(folder), {}
    for at_ms, at_us, world in kinds.pages(folder):
        for one in of(world, named):
            out.setdefault(one, at_ms - (at_us - one[1]) / 1_000)
    return out


def bus(path):
    """The ms at which `world/events` told each sudden sound. The lamp packs its files and calls them `.jsonl` all the same, so what is in it says how it's packed, not its name (Look-up, #13270).
    A file it can't read is said out loud: taken for an empty one, it'd be the ear's fault (Light, #13270)."""
    out, read = [], False
    with open(path, "rb") as file:
        first = file.read(6)
    opens = gzip.open if first[:2] == b"\x1f\x8b" else lzma.open if first == b"\xfd7zXZ\0" else open
    with opens(path, "rt", errors="replace") as rows:
        for row in rows:
            read = read or row.startswith("{")
            if "world/events" not in row[:600]:
                continue
            try:
                one = json.loads(row)
                topic, at, body = (one["header"]["topic"], one["header"]["at_unix_ms"], json.loads(base64.b64decode(one["payload_b64"]))) if "header" in one else (one["t"], one["at"], one["b"])
            except (ValueError, KeyError):
                continue
            if topic == "world/events" and body.get("kind") == "sudden_sound":
                out.append(at)
    if not read:
        sys.exit(f"{path}: not one row of a bus in it, or packed in a way I don't know. No verdict on anything")
    return out


def of(world, named):
    entries = [named.get(one["part"], {}) if "part" in one else one for one in with_me.of(world, "happened", "entries") or []]
    return {(one.get("n"), one["at_us"]) for one in entries if one.get("kind") == "sudden_sound" and one.get("at_us") is not None}


def count(folder, played, events):
    """`events`: the ms of each sudden sound the world told. [(told, ms until a thought that had it was asked, whole, of a sound, new)] of each played, and how many others were told as sudden."""
    named, heard = kinds.events(folder), told(folder)
    begin, end = played[0]["at_ms"] - sees.TEN_MIN, played[-1]["at_ms"] + kinds.MINUTE
    whole = [(at, of(world, named), sees.field(text, "thought")) for at, _, _, _, world, text, _ in sees.thoughts(folder, begin, end)]
    pages = pages_of(folder, named)
    out, ours = [], set()
    for one in played:
        near = sorted((at, name) for name, at in heard.items() if -2_000 <= at - one["at_ms"] <= TOLD)
        ours.update(name for _, name in near)
        if not near:
            # Told, and on no thought's page: nobody thought about it.
            out.append((any(-2_000 <= at - one["at_ms"] <= TOLD for at in events), None, False, False, False))
            continue
        name = near[0][1]
        asked = min((at for at, its in pages if name in its), default=None)
        first = next(((at, words) for at, its, words in whole if name in its and at - one["at_ms"] <= kinds.MINUTE), None)
        bag = sees.bag(first[1]) if first else ()
        # One without two words of its own is nothing to compare, as in the row's own count.
        new = len(bag) >= 2 and not any(sees.alike(bag, sees.bag(words)) for at, _, words in whole if first[0] - sees.TEN_MIN <= at < first[0] and len(sees.bag(words)) >= 2)
        # On the page of a side question alone: no thought was asked for it.
        out.append((True, None if asked is None else asked - one["at_ms"], first is not None, bool(first and OF_A_SOUND.search(first[1])), new))
    others = sum(played[0]["at_ms"] <= at <= end and not any(-2_000 <= at - one["at_ms"] <= TOLD for one in played) for at in events)
    return out, others


def tell(found, others):
    print("| sound | told | a thought asked after | came whole | spoke of a sound | new |\n|---|---|---:|---|---|---|")
    say = lambda yes: "yes" if yes else "no"  # noqa: E731
    for n, (was, after, whole, spoke, new) in enumerate(found, 1):
        print(f"| {n} | {say(was)} | {'-' if not was else 'never' if after is None else f'{after / 1_000:.1f} s'} | " + " | ".join(say(one) if was else "-" for one in (whole, spoke if whole else False, new if whole else False)) + " |")
    heard = [one for one in found if one[0]]
    soon, whole = sum(one[1] is not None and one[1] <= SOON for one in heard), [one for one in heard if one[2]]
    new = sum(one[4] for one in whole)
    print(f"\ntold {len(heard)} of {len(found)}; a thought within {SOON // 1_000} s {soon} of {len(heard)}; whole {len(whole)}; of a sound {sum(one[3] for one in whole)}; new {new} of {len(whole)}; told as sudden and none of ours: {others}")
    if others > 2:
        verdict = "NO VERDICT: the room wasn't quiet"
    elif len(heard) < 10:
        verdict = "NO VERDICT: under ten told, the volume or the ear"
    elif len(whole) < 10:
        verdict = "MISSED: under ten came whole, so the kind counts 0"
    else:
        verdict = "held" if 10 * soon >= 9 * len(heard) and 10 * new >= 9 * len(whole) else "MISSED"
    print(f"**{verdict}**")
    return verdict


def test():
    for n in range(len(SOUNDS)):
        one = made(n)
        first = one[:int(RATE * .12)]
        loud = [max(map(abs, first[k:k + RATE // 50])) for k in range(0, len(first), RATE // 50)]
        assert max(map(abs, one)) <= .96 and max(loud) > .9 and sum(level > max(loud) / 32 for level in loud) <= 7, (n, loud)
    # Two in the world's three seconds are told once, and all twelve have over two minutes to themselves.
    assert all(gap >= 130 for *_, gap in SOUNDS[:-1]) and sum(one[4] for one in SOUNDS) < 32 * 60
    start = 1_800_000_000_000
    played = [{"n": n, "at_ms": start + 1_000 * sum(one[4] for one in SOUNDS[:n])} for n in range(len(SOUNDS))]
    word = lambda n: f"q{chr(97 + n)}q w{chr(97 + n)}w"  # noqa: E731

    def day(deaf=(), late=(), same=(), cut=(), extra=0, never=(), beside=(), only=()):
        rows, entries = [], []
        sounds = [(one["at_ms"], n) for n, one in enumerate(played) if n not in deaf] + [(start + 60_000 + 1_000 * n * 170, 20 + n) for n in range(extra)]
        events = [at + 300 for at, _ in sounds]
        for at, n in sorted(sounds):
            if n in never:
                continue
            # The lamp's own clock began elsewhere.
            entries.append(json.dumps({"n": n, "kind": "sudden_sound", "at_us": (at + 300 - start + 10**7) * 1_000}))
            rows.append({"what": "part", "is": f"p{n}", "text": entries[-1]})
            asked = at + (8_000 if n in late else 1_000)
            if n in beside or n in only:
                aside = {"by": "stream", "id": f"b-{n}", "at_ms": at + 1_000}
                rows += [{**aside, "what": "facts", "at_us": (at + 1_000 - start + 10**7) * 1_000, "words": {"world": {"happened": {"entries": [{"part": f"p{json.loads(one)['n']}"} for one in entries]}}}},
                         {**aside, "what": "asked", "facts": {"round": 1, "cause": "once" if n % 2 else "skills"}}]
            if n in only:
                continue
            base = {"by": "stream", "id": f"s-{n}", "at_ms": asked}
            world = {"happened": {"entries": [{"part": f"p{json.loads(one)['n']}"} for one in entries]}}
            rows += [{**base, "what": "facts", "at_us": (asked - start + 10**7) * 1_000, "words": {"world": world}}, {**base, "what": "asked", "facts": {"round": 1, "cause": "change"}, "words": {"messages": [{"role": "user", "content": "now"}]}},
                     {**base, "at_ms": asked + 2_000, "what": "answered", "facts": {"ended": "let go" if n in cut else "whole"}, "words": {"text": f"thought: a bang, {'red cup' if n in same else word(n)}\nactions: none"}}]
        with tempfile.TemporaryDirectory() as folder:
            pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
            return count(folder, played, events)
    found, others = day()
    assert others == 0 and all(one == (True, 1_000, True, True, True) for one in found), found
    for want, given in (("held", {}), ("held", {"deaf": (3, 7)}), ("NO VERDICT: under ten told, the volume or the ear", {"deaf": (1, 3, 7)}), ("held", {"late": (2,)}), ("MISSED", {"late": (2, 5)}),
                        ("MISSED", {"same": range(12)}), ("MISSED: under ten came whole, so the kind counts 0", {"cut": (1, 2, 3)}), ("NO VERDICT: the room wasn't quiet", {"extra": 3}), ("MISSED", {"late": range(12), "beside": range(12)}), ("held", {"beside": range(12)}),
                        ("MISSED: under ten came whole, so the kind counts 0", {"only": range(12)}), ("held", {"only": (11,)}), ("MISSED", {"only": (10, 11)}),
                        ("MISSED: under ten came whole, so the kind counts 0", {"never": range(12)}), ("MISSED: under ten came whole, so the kind counts 0", {"never": (9, 10, 11)}), ("NO VERDICT: under ten told, the volume or the ear", {"deaf": (1, 3, 5), "never": (7,)})):
        assert tell(*day(**given)) == want, given
    with tempfile.TemporaryDirectory() as folder:
        event = lambda kind: base64.b64encode(json.dumps({"kind": kind}).encode()).decode()  # noqa: E731
        path = pathlib.Path(folder, "one.jsonl")
        path.write_text("\n".join([json.dumps({"t": "world/events", "at": 5, "b": {"kind": "sudden_sound"}}), json.dumps({"t": "world/events", "at": 6, "b": {"kind": "said"}}), "half a r",
                                   json.dumps({"header": {"topic": "world/events", "at_unix_ms": 7}, "payload_b64": event("sudden_sound")})]))
        assert bus(path) == [5, 7]
        plain = path.read_bytes()
        for name, pack in (("one.jsonl", gzip.compress), ("one.jsonl.gz", gzip.compress), ("one.jsonl.xz", lzma.compress), ("one.jsonl", lzma.compress)):
            packed = pathlib.Path(folder, name)
            packed.write_bytes(pack(plain))
            assert bus(packed) == [5, 7], (name, pack)
        for unread in (b"", bz2.compress(plain)):
            path.write_bytes(unread)
            try:
                bus(path)
            except SystemExit:
                continue
            raise AssertionError("a file it can't read passed for an empty one")
        # A bus on which no sound was told is no such file.
        path.write_text(json.dumps({"t": "world/events", "at": 6, "b": {"kind": "said"}}))
        assert bus(path) == []
    print("test: green")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    elif "--try" in sys.argv:
        play([8, 9, 2, 4], apart=10)
    elif "--play" in sys.argv:
        play(range(len(SOUNDS)), sys.argv[sys.argv.index("--play") + 1])
    elif "--count" in sys.argv:
        record, played, told_by = sys.argv[sys.argv.index("--count") + 1:][:3]
        tell(*count(record, json.loads(pathlib.Path(played).read_text()), bus(told_by)))
    else:
        sys.exit(__doc__)
