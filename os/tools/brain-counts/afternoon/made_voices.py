#!/usr/bin/env python3
"""Somebody calls the lamp among others who talk on, with made voices and the real ear: how soon is it asked whose the words are?

    python3 -B made_voices.py make FOLDER                                 twelve rooms, by this Mac's own voices, into files; nothing is heard
    EAR_ROOMS=FOLDER python3 -B made_voices.py play                       with a reader that knows what is in them: no key, no service
    EAR_ROOMS=FOLDER EAR_SETTINGS=second.json EAR_KEY=FILE python3 -B made_voices.py play       with the readers of the settings

`EAR_WHOLE=played`: the live readers of the settings are the real ones, and whole recordings are read by the one that knows, in the time the real one was
measured to take. Nothing goes to the address for recordings then.
`EAR_TEST=FILE`: the test itself, built elsewhere, in place of cargo (`cargo test --no-run -p pai-hear --lib`). A room's `sound` is looked for beside
`rooms.json` too, so that the folder can be sent.

Nine rooms where others talk English for 5, 15 and 30 s before the call, and three where they talk Vietnamese alone, which the English reader hardly
writes. They are quiet while the call is said, and talk on right behind it for 25 s. All sentences are invented. `play` runs
`made_voices_in_a_room` of `crates/hear` (`cargo test`, in debug): the real `pai-hear` loop on a bus of its own; the hearing of the name and the mind, which is
right, are played. Four rooms at once, some three minutes, some 12 minutes of sound to the readers.
**asked**: with the whole call in it. Bar (Hearing on #13038, 28 Dec): within 5 s of the call's end in 3 of 4 of the nine; the three have no bar yet. `cut` is the line the call became, for a reader to judge."""
import array
import json
import os
import pathlib
import random
import re
import subprocess
import sys
import wave

RATE = 16_000
CALLERS = ("Daniel", "Karen", "Moira", "Samantha")
OTHERS = ("Karen", "Daniel", "Samantha", "Moira", "Rishi", "Tessa")
CALLS = ("Hey Lamp, what do bees make?", "Hey Lamp, set a timer for ten minutes.", "Hey Lamp, how many legs has a spider?", "Hey Lamp, turn your light down, please.")
ENGLISH = ("She said the train was late again, so we took the ferry instead.", "I left the blue one at home, next to the printer.",
           "And then the whole shelf came down, with all the plates on it.", "Did you ever hear back from the plumber?",
           "It was colder than last year, I think.", "My brother has the same bag, only in green.", "They close at six on Sundays, so we should go before lunch.",
           "The second half was much better than the first.", "Two tickets, and one for the dog.", "He plays the cello now, of all things.",
           "I'd rather sit by the window, if you don't mind.", "Nobody eats the green ones, they taste a bit like soap.")
VIETNAMESE = ("Hôm qua trời mưa to quá, tôi không đi chợ được.", "Chị ấy bảo chuyến tàu lại đến muộn.", "Cuối tuần này cả nhà mình đi biển nhé.",
              "Cái áo màu xanh để ở trên ghế đấy.", "Anh ăn cơm chưa, để tôi nấu thêm.", "Con mèo nhà bên lại trèo sang vườn mình rồi.")


def voices():
    listed = subprocess.run(["say", "-v", "?"], capture_output=True, text=True, check=True).stdout
    return set(re.findall(r"(?m)^(.+?)\s+[a-z]{2}_[A-Z0-9]+\s+#", listed))


def spoken(voice, text, folder, louder):
    """`text` by `voice`, as samples, without the quiet at its ends."""
    path = folder / "one.wav"
    subprocess.run(["say", "-v", voice, "-o", str(path), "--data-format=LEI16@16000", text], check=True)
    with wave.open(str(path)) as file:
        sound = array.array("h", file.readframes(file.getnframes()))
    path.unlink()
    loud = [n for n in range(0, len(sound), 160) if max(map(abs, sound[n:n + 160]), default=0) > 300]
    sound = sound[loud[0]:loud[-1] + 160] if loud else sound
    return array.array("h", (int(max(-32768, min(32767, one * louder))) for one in sound))


def make(folder):
    folder.mkdir(parents=True, exist_ok=True)
    there, rooms = voices(), []
    others, callers = [name for name in OTHERS if name in there], [name for name in CALLERS if name in there]
    if len(others) < 2 or not callers or "Linh" not in there:
        sys.exit(f"this Mac lacks the voices: {', '.join(sorted(set(OTHERS + CALLERS + ('Linh',)) - there))}")
    for number in range(12):
        draw = random.Random(number)
        foreign, before_s = number >= 9, (5, 15, 30)[number % 3]
        room, words = array.array("h"), []

        def says(voice, text, louder, read=True):
            sound = spoken(voice, text, folder, louder)
            began, long, each = len(room) / RATE, len(sound) / RATE, text.split()
            room.extend(sound)
            letters, at = sum(map(len, each)), began
            for word in each:
                until = at + long * len(word) / letters
                words.append([word, round(at, 3), round(until, 3), read])
                at = until
            return began, at

        def talk(until_s):
            lines, speakers = list(VIETNAMESE if foreign else ENGLISH), draw.sample(others, 2)
            draw.shuffle(lines)
            n = 0
            while len(room) / RATE < until_s:
                says("Linh" if foreign else speakers[n % 2], lines[n % len(lines)], 0.7, not foreign)
                room.extend([0] * int(RATE * draw.uniform(0.05, 0.25)))
                n += 1
        talk(before_s)
        call = CALLS[number % len(CALLS)]
        began, over = says(draw.choice(callers), call, 1.0)
        name = next(one[2] for one in words if one[1] >= began and one[0].startswith("Lamp"))
        talk(over + 25)
        noise = random.Random(-1 - number)
        room = array.array("h", (max(-32768, min(32767, one + noise.randint(-12, 12))) for one in room))
        path = folder / f"room-{number:02}.raw"
        path.write_bytes(room.tobytes())
        rooms.append({"name": f"{number:02}-{'vi' if foreign else 'en'}-{before_s}s", "sound": str(path.resolve()), "name_s": round(name, 2), "call_s": round(over, 2), "call": call, "words": words})
    (folder / "rooms.json").write_text(json.dumps(rooms, ensure_ascii=False))
    print(f"{len(rooms)} rooms, {sum(os.path.getsize(one['sound']) for one in rooms) / RATE / 2 / 60:.1f} min of sound, in {folder}")


def play():
    # The test runs in the crate's own folder.
    paths = {name: str(pathlib.Path(os.environ[name]).resolve()) for name in ("EAR_ROOMS", "EAR_SETTINGS", "EAR_KEY", "EAR_TEST") if os.environ.get(name)}
    missing = [path for path in paths.values() if not os.path.exists(path)]
    if missing:
        sys.exit(f"nothing was asked: not there: {', '.join(missing)}")
    test = [paths["EAR_TEST"]] if "EAR_TEST" in paths else ["cargo", "test", "-q", "-p", "pai-hear", "--lib", "--"]
    done = subprocess.run([*test, "made_voices_in_a_room", "--ignored", "--nocapture"], cwd=None if "EAR_TEST" in paths else pathlib.Path(__file__).resolve().parents[3], capture_output=True, text=True, env={**os.environ, **paths})
    rooms = sorted(re.findall(r"(?m)^.*?MADE (\S+) \| (\S+) \| (\S+) \| (.*)$", done.stdout))
    if os.environ.get("EAR_SETTINGS"):
        print("live readers: real; whole recordings: " + ("played" if os.environ.get("EAR_WHOLE") == "played" else "real"))
    if not rooms:
        sys.exit("no room was played:\n" + (done.stdout + done.stderr)[-1500:])
    print("| room | asked, s after the call | the call a line of its own | cut |\n|---|---:|---:|---|")
    for name, asked, parted, cut in rooms:
        print(f"| {name} | {asked} | {parted} | {cut} |")
    print()
    for of, talk in (("en", "English"), ("vi", "Vietnamese")):
        its = [asked for name, asked, _, _ in rooms if f"-{of}-" in name]
        print(f"among {talk}: asked within 5 s in {sum(asked != 'never' and float(asked) <= 5 for asked in its)} of {len(its)}")
    print(f"the reader of what follows was let go {done.stderr.count(chr(39) + 't heard')} time(s)")


if __name__ == "__main__":
    if sys.argv[1:2] == ["make"] and len(sys.argv) == 3:
        make(pathlib.Path(sys.argv[2]))
    elif sys.argv[1:] == ["play"] and os.environ.get("EAR_ROOMS"):
        play()
    else:
        sys.exit(__doc__)
