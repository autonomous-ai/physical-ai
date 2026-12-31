#!/usr/bin/env python3
"""The ear judges whether somebody spoke by a sound turned up. With the same sound as it is beside it (`Most::sure`, `ears/src/somebody.rs`): are low, short answers lost, and are noises nobody's (eighth, #13331, 8246996389, 1)?

    python3 -I off_the_lamp.py PROGRAM MODEL.onnx VOICE_DATA SCRATCH        numpy, scipy; four at a time, about a minute; numbers alone printed
PROGRAM: the example `somebody_in` of pai-ears, built with --release. VOICE_DATA: the folder with person-sounds/ (real people, AMI) and sounds-ears/esc (ESC-50). Nothing leaves this Mac.
  real      151 real people's "yeah", from meetings
  made      "Yes." "No." "Okay." "Stop." "Not now." "Nine." in eight of the Mac's voices
  noise     15 kinds of sound without a voice, ten clips each, 1.5 s around the loudest place
Each at five loudnesses of its loudest tenth of a second, under full scale, with a steady hiss at -78 dBFS under it, as quiet as the lamp's microphone in an empty room. From across a room somebody is at -65 or so.
Lost: `sure` of 50 and more turned up alone, and under it with both; only then may the judge say "nobody".
Bars, set before the run: of the short answers at most 1 in 200 lost at -54 and louder, and at most 1 in 50 at -60 and -66. Of the noises at least three in four of those that are somebody's today are nobody's with both.
A clip isn't a line on the lamp: no echo of the room, no canceller. What it says of a loudness holds for clips; the lamp has the last word."""
import collections, csv, os, subprocess, sys

import numpy as np
from scipy.signal import resample_poly

RATE, LEVELS, HISS = 16_000, (-48, -54, -60, -66, -72), -78
KINDS = ("door_wood_knock mouse_click keyboard_typing door_wood_creaks can_opening washing_machine vacuum_cleaner clock_tick glass_breaking footsteps pouring_water engine wind rain drinking_sipping").split()
VOICES = ("Samantha", "Daniel", "Karen", "Moira", "Rishi", "Tessa", "Kathy", "Fred")
WORDS = ("Yes.", "No.", "Okay.", "Stop.", "Not now.", "Nine.")


def wav(path):
    """One channel, 16-bit or float, at 16 kHz, as numbers from -1 to 1."""
    data = open(path, "rb").read()
    at, kind, sound = 12, None, None
    while at + 8 <= len(data):
        name, size = data[at : at + 4], int.from_bytes(data[at + 4 : at + 8], "little")
        body = data[at + 8 : at + 8 + size]
        if name == b"fmt ":
            kind = (int.from_bytes(body[:2], "little"), int.from_bytes(body[2:4], "little"), int.from_bytes(body[4:8], "little"), int.from_bytes(body[14:16], "little"))
        elif name == b"data":
            sound = body
        at += 8 + size + size % 2
    code, channels, rate, bits = kind
    if channels != 1 or bits not in (16, 32):
        raise ValueError(f"{os.path.basename(path)}: {kind}")
    if bits == 32:
        out = np.frombuffer(sound[: len(sound) // 4 * 4], "<f4").astype(float)
    else:
        out = np.frombuffer(sound[: len(sound) // 2 * 2], "<i2") / 32768
    return out if rate == RATE else resample_poly(out, RATE, rate)


def loudest(sound):
    size = RATE // 10
    power = np.convolve(sound**2, np.ones(size) / size, "valid") if len(sound) > size else np.array([np.mean(sound**2)])
    return int(np.argmax(power)), float(np.sqrt(power.max()))


def clips(data, scratch):
    folder = os.path.join(data, "person-sounds")
    for name in sorted(os.listdir(folder)):
        if name.startswith("yeah-"):
            yield "real", name, wav(os.path.join(folder, name))
    for voice in VOICES:
        for n, words in enumerate(WORDS):
            path = os.path.join(scratch, f"say-{voice}-{n}.wav")
            subprocess.run(["say", "-v", voice, "-o", path, "--data-format=LEI16@16000", words], check=True)
            yield "made", f"{voice}-{n}", wav(path)
    many = collections.Counter()
    esc = os.path.join(data, "sounds-ears", "esc")
    for row in csv.DictReader(open(os.path.join(esc, "esc50.csv"))):
        path = next((path for path in (os.path.join(esc, row["filename"]), os.path.join(esc, "audio", row["filename"])) if os.path.exists(path)), None)
        if row["category"] in KINDS and path and many[row["category"]] < 10:
            sound = wav(path)
            if not sound.any():
                continue
            many[row["category"]] += 1
            at = max(0, loudest(sound)[0] - RATE // 2)
            yield "noise", f"{row['category']}-{many[row['category']]}", sound[at : at + RATE * 3 // 2]


def main():
    if len(sys.argv) != 5:
        sys.exit(__doc__)
    program, model, data, scratch = sys.argv[1:]
    os.makedirs(scratch, exist_ok=True)
    chance, files = np.random.default_rng(31), {}
    for group, name, sound in clips(data, scratch):
        for level in LEVELS:
            laid = sound * (10 ** (level / 20) / loudest(sound)[1])
            laid = laid + chance.normal(0, 10 ** (HISS / 20), len(laid))
            path = os.path.join(scratch, f"{group}_{name}_{level}.raw")
            np.clip(np.round(laid * 32768), -32768, 32767).astype("<i2").tofile(path)
            files[path] = (group, name, level)
    paths = list(files)
    runs = [subprocess.Popen([program, model, *paths[n::4]], stdout=subprocess.PIPE, text=True) for n in range(4)]
    heard = {}
    for run in runs:
        for line in run.communicate()[0].splitlines():
            path, *numbers = line.split("\t")
            heard[path] = [float(number) for number in numbers]
        if run.returncode:
            sys.exit("the program failed: NOT COUNTED")
    assert len(heard) == len(paths)
    print("| | dBFS | clips | somebody's turned up alone | with both | lost |\n|---|---:|---:|---:|---:|---:|")
    gone, all_ = collections.Counter(), collections.Counter()
    for group in ("real", "made", "noise"):
        for level in LEVELS:
            its = [heard[path] for path in paths if files[path][0] == group and files[path][2] == level]
            today, both = sum(one[0] >= 0.5 for one in its), sum(one[2] >= 0.5 for one in its)
            lost = sum(one[0] >= 0.5 > one[2] for one in its)
            gone[group, level], all_[group, level] = lost, today
            print(f"| {group} | {level} | {len(its)} | {today} | {both} | {lost} |")
    people = lambda levels: (sum(gone[group, level] for group in ("real", "made") for level in levels), sum(all_[group, level] for group in ("real", "made") for level in levels))
    near, far = people((-48, -54)), people((-60, -66))
    noise = (sum(gone["noise", level] for level in LEVELS), sum(all_["noise", level] for level in LEVELS))
    for name, (lost, of), held in (("short answers at -54 and louder lost", near, near[0] * 200 <= near[1]), ("at -60 and -66", far, far[0] * 50 <= far[1]), ("noises that were somebody's, nobody's now", noise, noise[0] * 4 >= 3 * noise[1])):
        print(f"\n{name}: {lost} of {of}, **{'held' if held else 'MISSED'}**")


if __name__ == "__main__":
    main()
