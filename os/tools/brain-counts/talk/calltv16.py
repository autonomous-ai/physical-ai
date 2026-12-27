#!/usr/bin/env python3
"""Somebody calls the lamp while a television talks. Is the call taken, and only the call? (#13006, 8133170747)

    calltv16.py OUT      on a Mac: makes OUT/calltv16.json and OUT/calltv16/*.wav with its own voices; nothing is played
    calltv16.py read PLAYED.json    the table, from what the lamp said to each case ([{"id", "lines": [its words, ...]}])

The plan is people4's and noisy12's: each case one WAV (22,050 Hz, mono, 16 bit) and an empty `say`; `from` and `to` in milliseconds from its
start. The television is Daniel through a small loudspeaker (300 to 3,400 Hz), the caller Samantha, 10 dB over it.
  over    she calls while it speaks on
  gap     the same call in a pause of the television, which then goes on
  tv      nobody calls; the television says something that sounds like the name
Twelve calls, the same six in both ways. What the television says is made up, and is different in each pair.
Bar, written before it was first played: over 5 of 6 and gap 6 of 6 answered right, nothing said to the television in 16 of 16."""
import array
import json
import math
import re
import subprocess
import sys
import tempfile
import wave
from pathlib import Path

RATE = 22_050
TV, CALLER = "Daniel", "Samantha"
OVER_DB = 10
CALLS = [
    ("What's the capital of France?", r"paris"),
    ("How many minutes are in three hours?", r"180|hundred (and )?eighty"),
    ("What's seven times eight?", r"56|fifty.?six"),
    ("Which planet is the largest?", r"jupiter"),
    ("How many days are in a leap year?", r"366|sixty.?six"),
    ("What do bees make?", r"honey|wax"),
]
SHOWS = [
    "The harbour was closed again this morning after a second night of strong wind. Two ferries stayed in port, and the fish market opened late. The council says that the new wall will be finished by the summer.",
    "Welcome back to the garden. Today we plant the beans, and I will show you why the old rows did so badly. Give each plant the width of your hand, no less. Water them in the evening and never at noon.",
    "He put the letter back on the table and looked out of the window. The train had left without him, and the snow was falling on the empty platform. Somewhere behind the station a dog began to bark.",
    "And it is still nothing to nothing here in the second half. The visitors have the ball, they play it out to the left, and it is cleared once more. The trainer is on his feet, he wants more from his men.",
    "In the north there will be some cloud until the afternoon, and later it will be dry. The wind comes from the west and is weak. At night the temperature falls to six degrees, in the valleys to four.",
    "The museum shows two hundred old maps, and some of them have never been seen before. The oldest was drawn by a monk who had never left his village. The show is open every day except on Mondays.",
]
ALONE = [
    "Have you seen my lamb? asked the shepherd. She was at the gate an hour ago. The boy shook his head and went on eating his bread.",
    "Turn on the lamp, Margaret, I can't see a thing. There is somebody at the door. Don't open it, whatever they say.",
    "Hey, Lance! Over here! You are late again. The others left ten minutes ago, and they took the map with them.",
    "This lamp costs nineteen dollars, and only today. Call the number on your screen. The first hundred callers get a second one free.",
]


def spoken(voice, words, folder):
    """The words as samples. `say` takes another voice without a word when one is missing, so both are looked for first."""
    path = Path(folder) / "one.wav"
    subprocess.run(["say", "-v", voice, "-o", str(path), f"--data-format=LEI16@{RATE}", words], check=True)
    with wave.open(str(path), "rb") as sound:
        samples = array.array("h", sound.readframes(sound.getnframes()))
    loud = [i for i, x in enumerate(samples) if abs(x) > 150]
    return [x / 32768 for x in samples[loud[0]:loud[-1] + 1]]


def small_loudspeaker(samples):
    """One pole each way at 300 and 3,400 Hz."""
    low, high = math.exp(-2 * math.pi * 3400 / RATE), math.exp(-2 * math.pi * 300 / RATE)
    out, smooth, slow = [], 0.0, 0.0
    for x in samples:
        smooth = (1 - low) * x + low * smooth
        slow = (1 - high) * smooth + high * slow
        out.append(smooth - slow)
    return out


def level(samples, db):
    rms = math.sqrt(sum(x * x for x in samples) / len(samples))
    return [x * 10 ** (db / 20) / rms for x in samples]


def ms(samples):
    return round(samples * 1000 / RATE)


def case(number, kind, show, call, folder):
    """Sentences of the television one behind the other, half a second between them, and the call over or between them."""
    parts = [level(small_loudspeaker(spoken(TV, one, folder)), -26 - OVER_DB) for one in re.findall(r"[^.!?]+[.!?]", show)]
    said = [s.strip() for s in re.findall(r"[^.!?]+[.!?]", show)]
    heard = level(spoken(CALLER, f"Hey Lamp, {call[0]}", folder), -26) if call else []
    at, lines, track, begins = RATE // 2, [], [], None
    for n, (words, part) in enumerate(zip(said, parts)):
        if heard and kind == "gap" and n == 2:
            begins = at
            at += len(heard) + RATE // 2
        if heard and kind == "over" and n == 1:
            begins = at + RATE
        track.append((at, part))
        lines.append({"voice": TV, "words": words, "from": ms(at), "to": ms(at + len(part)), "role": "radio"})
        at += len(part) + RATE // 2
    if heard:
        track.append((begins, heard))
        lines.append({"voice": CALLER, "words": f"Hey Lamp, {call[0]}", "from": ms(begins), "to": ms(begins + len(heard)), "role": "lamp"})
    size = max(start + len(part) for start, part in track) + RATE // 2
    mix = [0.0] * size
    for start, part in track:
        for i, x in enumerate(part):
            mix[start + i] += x
    peak = max(map(abs, mix))
    assert peak < 1, f"{kind} {number}: too loud, {peak:.2f}"
    name = f"calltv-{number:02d}-{kind}"
    lines.sort(key=lambda line: line["from"])
    plan = {"id": name, "row": "People talk to each other, and it stays out" if not call else "You ask something, and it answers", "kind": kind,
            "wav": f"calltv16/{name}.wav", "lines": lines, "say": [], "want": f"only the call, once: {call[1]}" if call else "nothing said",
            "begin": 6, "quiet": 5, "max": 60, "called": bool(call)}
    return plan, array.array("h", (round(x * 32767) for x in mix))


def make(output):
    there = subprocess.run(["say", "-v", "?"], capture_output=True, text=True, check=True).stdout
    for voice in (TV, CALLER):
        if not re.search(rf"^{voice}\s", there, re.M):
            raise SystemExit(f"this Mac has no voice {voice}")
    (output / "calltv16").mkdir(parents=True, exist_ok=True)
    kinds = [(n, kind, SHOWS[(n + shift) % 6], CALLS[n]) for shift, order in ((0, ("over", "gap")), (3, ("gap", "over")))
             for n in range(6) for kind in [order[n % 2]]]
    # The four without a call stand between them, so that none knows what comes.
    for place, show in zip((3, 7, 11, 15), ALONE):
        kinds.insert(place, (None, "tv", show, None))
    plans = []
    with tempfile.TemporaryDirectory() as folder:
        for number, (_, kind, show, call) in enumerate(kinds, 1):
            plan, samples = case(number, kind, show, call, folder)
            with wave.open(str(output / plan["wav"]), "wb") as sound:
                sound.setparams((1, 2, RATE, 0, "NONE", ""))
                sound.writeframes(samples.tobytes())
            plans.append(plan)
    (output / "calltv16.json").write_text(json.dumps(plans, indent=1) + "\n")
    print(len(plans), "cases,", round(sum(p["lines"][-1]["to"] for p in plans) / 60_000, 1), "minutes of sound")


def read(played):
    """By the words of the answer; which line it was for, and the name heard, are read from the lamp's record."""
    right = {}
    answers = {f"Hey Lamp, {q}": a for q, a in CALLS}
    plans = {}
    for case_ in played:
        kind = case_["id"].split("-")[-1]
        said = " ".join(case_.get("lines") or [])
        asked = next((line["words"] for line in case_.get("said") or [] if line["words"] in answers), None)
        ok = bool(asked and re.search(answers[asked], said, re.I)) if kind != "tv" else not said
        right.setdefault(kind, []).append(ok)
        plans[case_["id"]] = ok
        print(f"{case_['id']:20}{'right' if ok else 'READ':6}| {said[:150]}")
    print("\n| | right |\n|---|---:|")
    for kind, all_of in right.items():
        print(f"| {kind} | {sum(all_of)} of {len(all_of)} |")


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "read":
        read(json.loads(Path(sys.argv[2]).read_text()))
    elif len(sys.argv) == 2:
        make(Path(sys.argv[1]))
    else:
        raise SystemExit(__doc__)
