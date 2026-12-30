#!/usr/bin/env python3
"""over20: somebody asks the lamp something while one other person talks over them, and goes on talking. No list had that: in `among-30` the others begin behind the question, in `loud12-many` four talk at once.

    make.py FOLDER     on the Mac that plays (it wants `say`): writes the three lists and the talker's two sound files. Half a minute
    make.py --test     what has to be so in the lists; needs no Mac

| list | cases | plays beside it, from before the first case to behind the last (ten minutes long, more than the ten cases can take) |
|---|---:|---|
| over20-loud.json | 10 | talker-loud.wav |
| over20-half.json | 10 | talker-half.wav |
| over20-alone.json | 4 | nothing |

- As `loud12-many` and its murmur are played, but **from the same loudspeaker and at the same volume as the calls**: how loud the talker is lies in the files. "loud" is as loud as the callers are in the middle, "half" 6 dB under that
- 24 of `among-30`'s questions, each by its name, in four voices; the talker is a fifth and says nothing to the lamp
- In ten of the twenty they go STRAIGHT ON behind "Hey Lamp", in ten they rest as usual. In five they stop to think in mid-sentence, for 0.8 to 1.5 s: else only the easy ending is measured
- With nothing said a case ends after `begin`, 32 s, so that a late answer falls into its own case
- What it can't have: two people in two corners of a room, and one who raises their voice over another

Read by `over.py` beside this file, which has the bars."""
import array
import importlib.util
import json
import math
import os
import pathlib
import subprocess
import sys
import tempfile
import wave

HERE = pathlib.Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location("among_talkers_make", HERE.parent / "among_talkers" / "make.py")
among = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(among)

CALLS, TALKER, RATE = ("Samantha", "Daniel", "Karen", "Rishi"), "Moira", 16_000
# Where they stop to think, by the question's number: behind which words, and for how many ms.
THINK = {3: ("the opposite", 1_100), 6: ("what language", 800), 9: ("how many minutes", 1_500), 13: ("what is frozen", 1_000), 18: ("which planet", 1_300)}
LISTS = {"loud": range(0, 10), "half": range(10, 20), "alone": range(20, 24)}


def asked(at):
    words = among.ASKED[at]
    if at in THINK:
        behind, ms = THINK[at]
        assert behind in words
        words = words.replace(behind, f"{behind} [[slnc {ms}]]", 1)
    return ("Hey Lamp " if straight(at) else "Hey Lamp, ") + words


def straight(at):
    return at % 2 == 0


def plan(only=None):
    """Every case, in the order of `among.ASKED`, by which `right.py` knows the answers."""
    for name, those in LISTS.items():
        if only not in (None, name):
            continue
        for at in those:
            kind = ["nobody else talks" if name == "alone" else f"another talks over them, {'as loud' if name == 'loud' else 'half as loud'}", "straight on" if straight(at) else "with a rest"]
            yield {"id": f"over20-{name}-{at + 1:02}", "row": "It answers without a wait", "kind": ", ".join(kind + ["stops to think"] * (at in THINK)), "want": "an answer to the question, and to nothing else",
                   "say": [[12.0, asked(at)]], "voices": [CALLS[(at + at // 4) % 4]], "max": 45, "quiet": 3, "begin": 32, "rest": True}


def said(voice, words):
    with tempfile.TemporaryDirectory() as folder:
        file = os.path.join(folder, "one.wav")
        subprocess.run(["say", "-v", voice, "--file-format=WAVE", f"--data-format=LEI16@{RATE}", "-o", file, words], check=True)
        with wave.open(file) as sound:
            return samples(sound.readframes(sound.getnframes()))


def samples(raw):
    out = array.array("h")
    out.frombytes(raw)
    if sys.byteorder == "big":
        out.byteswap()
    return out


def level(sound):
    """How loud somebody is while they speak: their rests don't count."""
    parts = [sum(one * one for one in sound[at:at + 320]) / 320 for at in range(0, len(sound) - 319, 320)]
    speaks = [one for one in parts if one > max(parts) / 1_000]
    return math.sqrt(sum(speaks) / len(speaks))


def louder(sound, by):
    return array.array("h", (max(-32_768, min(32_767, round(one * by))) for one in sound))


def for_all_cases(sound):
    """The talker goes on until the last case is over, however long each takes."""
    longest = max(sum(one["max"] + one["say"][0][0] for one in plan(name)) for name in ("loud", "half"))
    return sound * math.ceil(longest * RATE / len(sound))


def written(path, sound):
    with wave.open(str(path), "wb") as out:
        out.setnchannels(1), out.setsampwidth(2), out.setframerate(RATE)
        out.writeframes((sound if sys.byteorder == "little" else array.array("h", sound)).tobytes())


def main(folder):
    folder = pathlib.Path(folder)
    for name in LISTS:
        (folder / f"over20-{name}.json").write_text("[\n" + ",\n".join(json.dumps(one) for one in plan(name)) + "\n]\n")
    callers = sorted(level(said(voice, asked(at))) for at, voice in enumerate(CALLS))
    talk = said(TALKER, " ".join(line for lines in among.BEHIND for line in lines))
    as_loud = (callers[1] + callers[2]) / 2 / level(talk)
    for name, by in (("loud", as_loud), ("half", as_loud / 2)):
        one = louder(talk, by)
        cut = sum(abs(sample) >= 32_767 for sample in one)
        written(folder / f"talker-{name}.wav", for_all_cases(one))
        print(f"talker-{name}.wav: {len(for_all_cases(one)) / RATE:.0f} s, {20 * math.log10(level(one) / callers[1]):+.1f} dB against the second softest caller, {cut} samples cut off")
    print("callers, dB against the softest: " + " ".join(f"{20 * math.log10(one / callers[0]):.1f}" for one in callers))


def test():
    each = list(plan())
    assert len(each) == 24 and len({one["id"] for one in each}) == 24
    over = [one for one in each if "over them" in one["kind"]]
    count = lambda *all_of: sum(all(word in one["kind"] for word in all_of) for one in over)
    assert len(over) == 20 and count("as loud") == 20 and count(", as loud") == 10 and count("half") == 10
    assert count("straight") == count("rest") == 10 and count(", as loud", "straight") == count("half", "straight") == 5
    assert [count("think", loud, how) for loud in (", as loud", "half") for how in ("straight", "rest")] == [1, 2, 1, 1]
    assert all({one["voices"][0] for one in over if how in one["kind"]} == set(CALLS) for how in ("straight", "rest", ", as loud", "half")), "no kind hangs on one voice"
    assert all(800 <= ms <= 1_500 for _, ms in THINK.values())
    for at, one in enumerate(each):
        words = one["say"][0][1]
        assert words.startswith("Hey Lamp") and words.startswith("Hey Lamp,") != straight(at)
        assert TALKER not in one["voices"] and len(one["say"]) == len(one["voices"]) == 1
    talk = " ".join(line for lines in among.BEHIND for line in lines).lower()
    assert not any(word in talk for word in ("lamp", "stop", "wait", "light"))
    tone = array.array("h", (round(8_000 * math.sin(at / 5)) for at in range(RATE)))
    assert abs(level(louder(tone, 0.5)) / level(tone) - 0.5) < 0.001
    assert len(for_all_cases(tone)) / RATE >= 10 * (45 + 12)
    assert abs(level(tone + array.array("h", bytes(2 * RATE))) / level(tone) - 1) < 0.01, "a rest makes nobody softer"
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) == 2 and not sys.argv[1].startswith("-"):
        main(sys.argv[1])
    else:
        sys.exit(__doc__)
