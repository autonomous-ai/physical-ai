#!/usr/bin/env python3
"""The sixty touches (#13331, sheet 8237655847 on #13270) for somebody who has nothing to read and nothing to write: a loudspeaker tells them what to do. This makes its sound and says each second.

    python3 -B -I visit.py make FOLDER [--voice Samantha]     a.wav (lines A to D in one piece), f.wav and g.wav (what is said before the stories), visit.json: every second. Plays nothing. A Mac, for `say`
    python3 -B -I visit.py sheet FOLDER --a HH:MM:SS --f HH:MM:SS --g HH:MM:SS --end HH:MM:SS     behind the visit: when each file was begun; prints the `--lines` of `touches.py` and the `--sheet` of `hands.py`
    python3 -B -I visit.py --test

**A tone and no count.** A tap on the head is a call: for 8 s the lamp takes what it hears for a line said to it, without its name. "Two" from a loudspeaker would be answered, and so would a word said into its story end
that story. So words come only before a line, 10 s and more behind the last touch, and then a low soft tone: *as long as it sounds, the hand is there*. Nor is any word said that the lamp takes for its name, for a stop, a "wait"
or a "sleep" (`NEVER`).
**F and G begin by the keyboard,** with one of `STORIES` each, 22 s apart: called aloud it doesn't hear every call, and a story that doesn't begin is a round lost. The loudspeaker says nothing in them; the person begins when it talks."""
import argparse, array, json, math, os, re, subprocess, sys, tempfile, wave  # noqa: E401

RATE, PITCH_HZ, LOUD, EDGE_S = 22050, 392.0, 0.35, 0.03
CLEAR_S, BEFORE_S, ROUNDS, STORY_S = 10.0, 1.5, 10, 22.0
NEVER = re.compile(r"\b(lamp|lamb|lam|hey|hi|hello|stop\w*|enough|quiet|hush|shush|wait\w*|pause\w*|hold on|hang on|sleep\w*|asleep|wake\w*|awake|mute\w*)\b", re.I)
FIRST = ("Thank you for your help. In front of you is a small robot with a round head. You will touch it, again and again, for about twelve minutes. You can't do anything wrong. "
         "Please don't talk while we do this, and don't bend its arm. If the arm ever moves by itself, take your hands away, and step back. "
         "You will hear a tone, like this.", 1.0, "As long as the tone sounds, your hand is there. When it ends, take your hand away.")
# (line, what is said, the tones of one round: how long, and how long nothing behind it)
LINES = (("A", "First, a short tap on the top of the head, ten times. One tap for each tone.", ((0.3, 3.9),)),
         ("B", "Now, pet it. Leave your hand on top of the head, and rub to the left and to the right, to and fro, for as long as the tone sounds.", ((2.2, 4.0),)),
         ("C", "Now one slow stroke over the top of the head, just in one direction, for as long as the tone sounds.", ((2.0, 4.0),)),
         ("D", "Now lay your hand on top of the head, and don't move it, for as long as the tone sounds. There is a long tone, and then a shorter one. Your hand is there for both.", ((4.2, 3.0), (2.0, 4.0))))
SAID = {"F": "Now it will tell you stories. Each time, let it talk for a moment. Then lay your hand flat on top of its head, count to three without speaking, and take it away. "
             "After that, it begins another story by itself. We do this ten times. There is no tone now.",
        "G": "This is the last one. It tells you stories again. Each time, let it talk for a moment. Then press the button on the base, briefly, and let go. Ten times. There is no tone."}
STORIES = tuple(f"Tell me a long story about {what}." for what in ("a lighthouse", "a fox in the snow", "a ship without a captain", "the last train of the night", "a baker on the moon", "an old bridge",
                                                                  "a lost letter", "a garden on a roof", "two brothers and a well", "a clock that ran backwards"))


def spoken(text, voice, folder):
    name = os.path.join(folder, "said.wav")
    subprocess.run(["say", "-v", voice, "-r", "165", "-o", name, "--data-format=LEI16@%d" % RATE, text], check=True)
    with wave.open(name) as file:
        assert (file.getframerate(), file.getnchannels(), file.getsampwidth()) == (RATE, 1, 2)
        return array.array("h", file.readframes(file.getnframes()))


def tone(seconds):
    n, edge = round(seconds * RATE), EDGE_S * RATE
    return array.array("h", (round(32767 * LOUD * min(1, k / edge, (n - k) / edge) * math.sin(2 * math.pi * PITCH_HZ * k / RATE)) for k in range(n)))


class Sound:
    def __init__(self):
        self.of = array.array("h")

    def now(self):
        return len(self.of) / RATE

    def nothing(self, seconds):
        self.of.extend(array.array("h", bytes(2 * round(seconds * RATE))))

    def write(self, name):
        with wave.open(name, "wb") as file:
            file.setparams((1, 2, RATE, 0, "NONE", "none"))
            file.writeframes(self.of.tobytes())


def make(folder, say):
    """Writes the three and returns every second: {line: {"said", "begins", "tones"}}, the first four from the beginning of `a.wav`."""
    os.makedirs(folder, exist_ok=True)
    out, sound = {}, Sound()
    sound.nothing(1.0)
    sound.of.extend(say(FIRST[0]))
    sound.nothing(0.7)
    sound.of.extend(tone(FIRST[1]))
    sound.nothing(0.9)
    sound.of.extend(say(FIRST[2]))
    sound.nothing(2.0)
    for line, words, round_of in LINES:
        said = sound.now()
        sound.of.extend(say(words))
        sound.nothing(BEFORE_S)
        begins, tones = sound.now(), []
        for _ in range(ROUNDS):
            for lasts, rests in round_of:
                tones.append([round(sound.now(), 2), lasts])
                sound.of.extend(tone(lasts))
                sound.nothing(rests)
        out[line] = {"said": round(said, 2), "begins": round(begins, 2), "tones": tones}
        sound.nothing(CLEAR_S)
    sound.write(os.path.join(folder, "a.wav"))
    out["a.wav"] = round(sound.now(), 2)
    for line, words in SAID.items():
        sound = Sound()
        sound.nothing(0.5)
        sound.of.extend(say(words))
        sound.nothing(BEFORE_S)
        sound.write(os.path.join(folder, line.lower() + ".wav"))
        out[line] = {"said": 0.5, "begins": round(sound.now(), 2), "typed": [[round(sound.now() + k * STORY_S, 2), story] for k, story in enumerate(STORIES)]}
    with open(os.path.join(folder, "visit.json"), "w") as file:
        json.dump(out, file, indent=1)
    return out


def clock(text):
    hours, minutes, seconds = (float(part) for part in text.split(":"))
    return hours * 3600 + minutes * 60 + seconds


def written(at):
    at = int(at)
    return f"{at // 3600:02d}:{at % 3600 // 60:02d}:{at % 60:02d}"


def lines_of(times, a, f, g, end):
    """`A=…,B=…,…,end=…`: each line from a second before its first tone, or from its first story."""
    begins = {line: clock(a) + times[line]["begins"] - 1 for line in "ABCD"}
    begins["F"], begins["G"] = clock(f) + times["F"]["begins"], clock(g) + times["G"]["begins"]
    row = [(line, begins[line]) for line in "ABCDFG"] + [("end", clock(end))]
    if [at for _, at in row] != sorted(at for _, at in row):
        sys.exit("the times aren't in order: a, then f, then g, then end")
    return ",".join(f"{line}={written(at)}" for line, at in row)


def show(out):
    print("| second | line | what sounds |\n|---:|---|---|")
    print(f"| 1 | – | {FIRST[0]} *(tone, {FIRST[1]:.0f} s)* {FIRST[2]} |")
    for line, words, round_of in LINES:
        first = out[line]["tones"][:len(round_of) + 1]
        print(f"| {out[line]['said']:.0f} | {line} | {words} |")
        print(f"| {out[line]['begins']:.1f} | {line} | ten times: {', then '.join(f'a tone of {lasts} s, {rests:.0f} s nothing' for lasts, rests in round_of)}; at {', '.join(f'{at:.1f}' for at, _ in first)} … {out[line]['tones'][-1][0]:.1f} |")
    print(f"| {out['a.wav']:.0f} | – | a.wav is over |")
    for line, words in SAID.items():
        print(f"| 0 of {line.lower()}.wav | {line} | {words} |")
        print(f"| {out[line]['begins']:.1f} and each {STORY_S:.0f} s | {line} | *typed, nothing said:* {STORIES[0]} … |")


def test():
    said = [FIRST[0], FIRST[2], *(words for _, words, _ in LINES), *SAID.values()]
    assert not [NEVER.search(words)[0] for words in said if NEVER.search(words)]
    assert NEVER.search("Hold on a second") and NEVER.search("Stopping now") and NEVER.search("Hey") and not NEVER.search("this is the last one, the chip")
    silent = lambda words: array.array("h", bytes(2 * round(RATE * len(words) / 15)))  # noqa: E731
    with tempfile.TemporaryDirectory() as folder:
        out = make(folder, silent)
        with wave.open(os.path.join(folder, "a.wav")) as file:
            sound = array.array("h", file.readframes(file.getnframes()))
        last = None
        for line, _, round_of in LINES:
            tones = out[line]["tones"]
            assert len(tones) == ROUNDS * len(round_of), line
            # Each stands in the sound where it is said to, and nothing sounds right before and behind it.
            for at, lasts in tones:
                middle = sound[round((at + lasts / 2) * RATE):round((at + lasts / 2 + 0.05) * RATE)]
                assert max(middle) > 10_000 and not any(sound[round((at - 0.4) * RATE):round((at - 0.02) * RATE)]), (line, at)
                assert not any(sound[round((at + lasts + 0.02) * RATE):round((at + lasts + 2.5) * RATE)]), (line, at)
            # No word within the 8 s in which a touch opens its ears.
            assert last is None or out[line]["said"] - last >= 8.5, line
            last = tones[-1][0] + tones[-1][1]
        assert all(b[0] - a[0] - a[1] >= 2.9 for line in "ABCD" for a, b in zip(out[line]["tones"], out[line]["tones"][1:])), "three seconds with no hand"
        assert len(out["F"]["typed"]) == len(set(story for _, story in out["F"]["typed"])) == ROUNDS
        row = lines_of(out, "16:00:00", "16:09:00", "16:14:00", "16:19:00")
        assert re.fullmatch(r"A=16:00:\d\d,B=16:0\d:\d\d,C=16:0\d:\d\d,D=16:0\d:\d\d,F=16:09:\d\d,G=16:14:\d\d,end=16:19:00", row), row
        assert [part.split("=")[0] for part in row.split(",")] == ["A", "B", "C", "D", "F", "G", "end"]
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("what", choices=("make", "sheet"))
    args.add_argument("folder")
    args.add_argument("--voice", default="Samantha")
    for name in ("a", "f", "g", "end"):
        args.add_argument("--" + name)
    args = args.parse_args()
    if args.what == "make":
        with tempfile.TemporaryDirectory() as folder:
            return show(make(args.folder, lambda words: spoken(words, args.voice, folder)))
    if not (args.a and args.f and args.g and args.end):
        sys.exit("sheet wants --a, --f, --g and --end: when each of the three was begun, and when the last touch was over")
    with open(os.path.join(args.folder, "visit.json")) as file:
        print(lines_of(json.load(file), args.a, args.f, args.g, args.end))


if __name__ == "__main__":
    sys.exit(main())
