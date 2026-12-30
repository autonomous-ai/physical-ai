#!/usr/bin/env python3
"""Is the lamp's name in a cut, to the name listener's ear? For a machine without cargo: needs numpy and onnxruntime.

    python3 -B -I name_in_cuts.py MODELS CLIPS.tsv      first_words.py's list: each line's two cuts of mic2/over_voice
    python3 -B -I name_in_cuts.py MODELS FILE.wav ...   16 kHz, one channel, 16 bits

MODELS holds melspectrogram.onnx and embedding_model.onnx (openWakeWord v0.5.1) and name.onnx (models/name/ here). Prints each
cut's highest score, nothing else; the lamp takes 0.9 for its name and 0.5 for a first sign. As `pai-name --step-ms 10` hears a file:
1.95 s of silence first, then eight grids 10 ms apart. It reads nothing but the sound and sends nothing anywhere."""
import os, sys, wave
import numpy as np, onnxruntime as ort

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
STEP, CHUNK, FRAMES, EVERY, CONTEXT, WINDOW = 1280, 1760, 76, 8, 16, 32480


def models(folder):
    options = ort.SessionOptions()
    options.intra_op_num_threads = 1
    return [ort.InferenceSession(os.path.join(folder, name), options, providers=["CPUExecutionProvider"])
            for name in ("melspectrogram.onnx", "embedding_model.onnx", "name.onnx")]


def ask(model, sound):
    return model.run(None, {model.get_inputs()[0].name: sound})[0]


def highest(three, pcm):
    mel, embedding, name = three
    samples = np.concatenate([np.zeros(WINDOW - STEP, np.float32), np.frombuffer(pcm, "<i2").astype(np.float32),
                              np.zeros(STEP, np.float32)])
    best = 0.0
    for offset in range(0, STEP, 160):
        heard = samples[offset:]
        frames = [ask(mel, heard[at:at + CHUNK][None]).reshape(EVERY, 32) / 10.0 + 2.0
                  for at in range(0, len(heard) - CHUNK + 1, STEP)]
        if not frames:
            continue
        frames = np.concatenate(frames).astype(np.float32)
        made = [ask(embedding, frames[at:at + FRAMES][None, :, :, None]).reshape(96)
                for at in range(0, len(frames) - FRAMES + 1, EVERY)]
        for end in range(CONTEXT, len(made) + 1):
            best = max(best, float(ask(name, np.stack(made[end - CONTEXT:end])[None]).reshape(-1)[0]))
    return best


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    three, given = models(sys.argv[1]), sys.argv[2:]
    if given[0].endswith(".wav"):
        for file in given:
            with wave.open(file) as sound:
                assert (sound.getframerate(), sound.getnchannels(), sound.getsampwidth()) == (16_000, 1, 2), file
                print(f"{os.path.basename(file)}\t{highest(three, sound.readframes(sound.getnframes())):.4f}")
        return
    from first_words import AFTER, BEFORE, cut, record
    print("| clip | from 0.3 s | from 2 s |\n|---|---:|---:|")
    with open(given[0]) as file:
        rows = [line.rstrip("\n").split("\t") for line in file if line.strip() and not line.startswith("#")]
    for name, path, _, _, *which in rows:
        sound, lines = record(path)
        line = lines.get(which[0]) if which else min(lines.values(), default=None)
        cuts = [cut(sound, line[0] - int(before * 1e6), line[1] + int(AFTER * 1e6)) if line else b"" for before in BEFORE]
        print(f"| {name} | {' | '.join(f'{highest(three, pcm):.2f}' if pcm else 'no sound' for pcm in cuts)} |")


if __name__ == "__main__":
    main()
