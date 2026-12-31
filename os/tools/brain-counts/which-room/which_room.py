#!/usr/bin/env python3
"""`calls_mixed.py` (hear-m2, #13270) lays computer voices into a made-up room, and how often the ear is sure hangs on its echo (Hear 2, 8240835011). Which made-up room is nearest to the real one?

    which_room.py REPLAY MODELS RECORDING...      numpy, soundfile and `say` into files on a Mac; nothing is played, nothing sent, numbers alone

REPLAY: `pai-name`'s example `name_replay`. MODELS: melspectrogram.onnx, embedding_model.onnx, name.onnx, as on the lamp.
RECORDING: a folder with mic2_audio.flac, played.flac (the lamp's own voice) and lines.csv (voice, words, from_s, to_s): the same voices played once in a real room at a real lamp, 27 December. It stays on its Mac.
For each voice the best score from its first sound to 0.8 s behind its last, in the recording and in five rooms: calls_mixed.py's echo of 0.4 s, 0, 4, 8 and 12 dB below the voice, and none; eight throws of each echo.
Nearest is the room whose five means lie nearest to the recording's, summed. Calls over the lamp's own voice stand by themselves and don't count for that."""
import collections, concurrent.futures, csv, os, subprocess, sys, tempfile, wave

import numpy as np, soundfile as sf

RATE, LEVEL = 16_000, -15.8


def scores(replay, models, path):
    told = subprocess.run([replay, models, "--bars", "0.9", "--scores", path], capture_output=True, text=True, check=True).stdout
    steps = [row.split("\t") for row in told.splitlines()]
    return np.array([(float(step[2]), float(step[3])) for step in steps if len(step) > 3 and step[1] == "step"])


def best(steps, places):
    by = collections.defaultdict(list)
    for voice, since, until in places:
        by[voice].append(float(steps[(steps[:, 0] >= since) & (steps[:, 0] <= until + 0.8), 1].max()))
    return by


def level(sound):
    tenths = np.sqrt((sound[: len(sound) // 1600 * 1600].reshape(-1, 1600) ** 2).mean(1))
    return 20 * np.log10(np.sqrt((tenths[tenths > tenths.max() * 0.05] ** 2).mean()) + 1e-9) - 90.3


def made(voices, below, path):
    places, pieces, at = [], [], 0
    for seed in range(8):
        throw, n = np.random.default_rng(seed), int(0.4 * RATE)
        for voice, sound in voices.items():
            if below is not None:
                if voice == next(iter(voices)):
                    echo = throw.standard_normal(n) * 10 ** (-3 * np.arange(n) / n)
                    echo[:32] = 0
                    echo *= 10 ** (-below / 20) / np.sqrt((echo**2).sum())
                    echo[0] = 1.0
                sound = np.convolve(np.pad(sound, (0, 4000)), echo)[: len(sound) + 4000]
            sound = sound * 10 ** ((LEVEL - level(sound)) / 20)
            pieces += [throw.standard_normal(4 * RATE) * 8, sound + throw.standard_normal(len(sound)) * 8]
            places.append((voice, (at + 4 * RATE) / RATE, (at + 4 * RATE + len(sound)) / RATE))
            at += 4 * RATE + len(sound)
    np.clip(np.concatenate([*pieces, np.zeros(2 * RATE)]), -32768, 32767).astype("<i2").tofile(path)
    return places


def row(name, by):
    every = [score for its in by.values() for score in its]
    means = " · ".join(f"{np.mean(its):.2f}" for _, its in sorted(by.items()))
    return f"| {name} | {len(every)} | {sum(score >= 0.9 for score in every)} | {sum(score >= 0.5 for score in every)} | {means} |"


def main():
    replay, models, *recordings = sys.argv[1:]
    with tempfile.TemporaryDirectory() as hold, concurrent.futures.ThreadPoolExecutor(5) as pool:
        silent, spoken = collections.defaultdict(list), collections.defaultdict(list)
        for number, folder in enumerate(recordings):
            sound = sf.read(os.path.join(folder, "mic2_audio.flac"), dtype="int16")[0]
            own, rate = sf.read(os.path.join(folder, "played.flac"), dtype="int16")
            sound.tofile(os.path.join(hold, f"real{number}.raw"))
            lines = [(line["voice"], float(line["from_s"]), float(line["to_s"])) for line in csv.DictReader(open(os.path.join(folder, "lines.csv")))]
            speaks = lambda line: np.abs(own[int(line[1] * rate) : int(line[2] * rate)].astype(int)).max(initial=0) > 200
            steps = scores(replay, models, os.path.join(hold, f"real{number}.raw"))
            for kind, its in ((silent, [line for line in lines if not speaks(line)]), (spoken, [line for line in lines if speaks(line)])):
                for voice, found in best(steps, its).items():
                    kind[voice] += found
        voices = {}
        for voice in sorted(silent):
            path = os.path.join(hold, "say.wav")
            subprocess.run(["say", "-v", voice, "-o", path, "--data-format=LEI16@16000", "Hey Lamp."], check=True)
            with wave.open(path) as file:
                sound = np.frombuffer(file.readframes(10**9), "<i2").astype(np.float32)
            loud = np.flatnonzero(np.abs(sound) > 200)
            voices[voice] = sound[loud[0] : loud[-1] + 1]
        assert len({sound.tobytes() for sound in voices.values()}) == len(voices), "say fell back to one voice for two names"
        rooms = {f"echo {below} dB below" if below is not None else "no echo": below for below in (0, 4, 8, 12, None)}

        def room(name):
            path = os.path.join(hold, name.replace(" ", "") + ".raw")
            places = made(voices, rooms[name], path)
            return name, best(scores(replay, models, path), places)

        print(f"| | calls | sure, 0.9 | a sign, 0.5 | the mean by voice: {', '.join(sorted(silent))} |\n|---|---:|---:|---:|---|")
        print(row("**the real room, the lamp silent**", silent))
        if spoken:
            print(row("the real room, the lamp speaking", spoken))
        far = {}
        for name, by in pool.map(room, rooms):
            print(row(name, by))
            far[name] = sum(abs(np.mean(by[voice]) - np.mean(silent[voice])) for voice in silent)
        print("\nfrom the real room, nearest first: " + " · ".join(f"{name} {far[name]:.2f}" for name in sorted(far, key=far.get)))


if __name__ == "__main__":
    main() if len(sys.argv) > 3 else sys.exit(__doc__)
