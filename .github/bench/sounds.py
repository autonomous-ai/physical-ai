"""Made sounds only: sums of sines, noise and decaying strikes written here, and
speech from Piper's en_US-libritts-high. Nobody's recording.

sounds.py OUT [VOICE.onnx]
"""
import random, sys, wave
from pathlib import Path

import numpy as np

RATE = 16000
out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
rng = np.random.default_rng(1228)
pick = random.Random(1228)


def t(seconds):
    return np.arange(int(RATE * seconds)) / RATE


def noise(seconds, colour):
    spectrum = np.fft.rfft(rng.standard_normal(int(RATE * seconds)))
    f = np.arange(len(spectrum)) + 1.0
    x = np.fft.irfft(spectrum / f ** (colour / 2))
    return x / np.abs(x).max()


def strike(freqs, decay, click=0.3, seconds=0.35):
    """A struck thing: a few ringing modes and the noise of the blow."""
    x = sum(np.sin(2 * np.pi * f * pick.uniform(0.95, 1.05) * t(seconds)) / (i + 1)
            for i, f in enumerate(freqs)) * np.exp(-t(seconds) / decay)
    x = x + click * noise(seconds, 0) * np.exp(-t(seconds) / 0.004)
    return x / np.abs(x).max()


def at(hits, seconds=4.0):
    x = np.zeros(int(RATE * seconds))
    for when, sound in hits:
        i = int(RATE * when)
        n = min(len(sound), len(x) - i)
        x[i:i + n] += sound[:n]
    return x


def save(name, x, db, floor_db=-75):
    """x scaled to a peak of db dBFS, over a faint room noise."""
    x = x / max(np.abs(x).max(), 1e-9) * 10 ** (db / 20)
    if floor_db is not None:
        x = x + noise(len(x) / RATE, 1) * 10 ** (floor_db / 20)
    pcm = np.clip(x * 32767, -32768, 32767).astype("<i2")
    with wave.open(str(out / f"{name}.wav"), "wb") as f:
        f.setnchannels(1)
        f.setsampwidth(2)
        f.setframerate(RATE)
        f.writeframes(pcm.tobytes())


knocks = {"wood": [180, 420, 910], "door": [95, 230, 560], "table": [260, 640, 1500],
          "glass": [1200, 2900, 5100]}
for name, freqs in knocks.items():
    hits = at([(w, strike(freqs, 0.05)) for w in (0.6, 0.85, 1.1, 2.6, 2.85)])
    for db in (-3, -12, -20, -26, -32, -38, -44, -50, -56):
        save(f"knock-{name}{db}", hits, db)
# Knocks the model itself hears as Knock: four short raps of band noise with
# ringing modes, in a room. Down to quiet ones, where the scores pass the bars.
def band(x, lo, hi):
    f = np.fft.rfftfreq(len(x), 1 / RATE)
    return np.fft.irfft(np.fft.rfft(x) * ((f >= lo) & (f <= hi)), len(x))


for i, (lo, hi, decay, ring, room, gap) in enumerate((
        (150, 800, 0.008, 0.5, 0.25, 0.18), (60, 800, 0.008, 0.5, 0.25, 0.3),
        (150, 2500, 0.02, 1.5, 0.25, 0.3), (60, 800, 0.02, 0.0, 0.25, 0.18))):
    s = t(0.4)
    rap = band(rng.standard_normal(len(s)), lo, hi) * np.exp(-s / decay)
    rap /= np.abs(rap).max()
    rap += ring * sum(np.sin(2 * np.pi * f * s) for f in (170, 390, 720)) / 3 * np.exp(-s / decay * 0.7)
    x = at([(0.8 + gap * k, rap) for k in range(4)], 3.0)
    tail = rng.standard_normal(int(RATE * room)) * np.exp(-t(room) / (room / 6)) * 0.15
    tail[0] = 1
    size = len(x) + len(tail)
    x = np.fft.irfft(np.fft.rfft(x, size) * np.fft.rfft(tail, size), size)[: len(x)]
    for db in (-6, -18, -30, -36, -42, -48, -52, -56, -60, -64):
        save(f"knock-rap{i}{db}", x, db)

kinds = {
    "slam": at([(1.0, strike([60, 130, 300], 0.18, 0.8, 1.0))]),
    "steps": at([(0.3 + 0.55 * i, strike([70, 150], 0.03, 0.5)) for i in range(7)]),
    "claps": at([(0.5 + 0.3 * i, noise(0.08, 0) * np.exp(-t(0.08) / 0.012)) for i in range(9)]),
    "clicks": at([(0.2 + 0.11 * i + pick.uniform(0, 0.05), strike([2400, 4100], 0.004, 1.0, 0.05))
                  for i in range(30)]),
    "doorbell": at([(0.5, strike([660, 1320], 0.6, 0.02, 1.5)), (1.3, strike([523, 1046], 0.8, 0.02, 2.0))]),
    "alarm": np.sin(2 * np.pi * 3100 * t(4)) * (np.sin(2 * np.pi * 2 * t(4)) > 0),
    "siren": np.sin(2 * np.pi * np.cumsum(900 + 400 * np.sin(2 * np.pi * 0.5 * t(6))) / RATE),
    "hum": sum(np.sin(2 * np.pi * 50 * k * t(5)) / k for k in (1, 2, 3, 5, 7)),
    "sweep": np.sin(2 * np.pi * np.cumsum(np.geomspace(60, 7600, int(RATE * 6))) / RATE),
    "tone440": np.sin(2 * np.pi * 440 * t(4)),
    "white": noise(4, 0),
    "pink": noise(4, 1),
    "brown": noise(4, 2),
    "rain": noise(5, 0.5) * (0.6 + 0.4 * noise(5, 1.5)),
    "wind": noise(6, 2) * (0.5 + 0.5 * np.sin(2 * np.pi * 0.3 * t(6))),
}


def note(midi, seconds, bright):
    f = 440 * 2 ** ((midi - 69) / 12)
    x = sum(np.sin(2 * np.pi * f * k * t(seconds)) / k ** bright for k in range(1, 8))
    return x * np.minimum(1, t(seconds) / 0.01) * np.exp(-t(seconds) / (seconds * 0.7))


for name, beat, bright in (("piano", 0.4, 1.6), ("organ", 0.6, 1.0), ("flute", 0.5, 3.0),
                           ("dance", 0.25, 1.2)):
    hits = []
    for i in range(int(12 / beat)):
        chord = (48, 53, 55, 45)[int(i * beat / 2) % 4]
        hits.append((i * beat, note(chord + pick.choice((12, 16, 19, 24)), beat * 1.5, bright)))
        if i % 4 == 0:
            hits += [(i * beat, 0.5 * note(chord + k, beat * 4, bright)) for k in (0, 4, 7)]
        if name == "dance" and i % 2 == 0:
            hits.append((i * beat, 3 * strike([55, 90], 0.08, 0.4)))
    kinds[name] = at(hits, 12)
for name, x in kinds.items():
    for db in (-3, -18, -30, -42):
        save(f"{name}{db}", x, db)
save("silence", np.zeros(RATE * 3), -90, None)
save("faint-room", noise(3, 1), -66, None)

if len(sys.argv) > 2:
    from piper import PiperVoice, SynthesisConfig
    from scipy.signal import resample_poly

    voice = PiperVoice.load(sys.argv[2])
    lines = ("Lamp, could you turn the light down a little?", "What a lovely morning it is.",
             "I left my keys on the table by the door.", "Ha ha ha! Oh, that is so funny, ha ha!",
             "Shhh, the baby is asleep.", "One, two, three, four, five.",
             "Did you hear somebody knock?", "No, I think it was only the wind.")
    for i in range(48):
        config = SynthesisConfig(speaker_id=pick.randrange(904), length_scale=pick.uniform(0.8, 1.3))
        chunks = voice.synthesize(lines[i % len(lines)], syn_config=config)
        x = resample_poly(np.concatenate([c.audio_int16_array for c in chunks]).astype(np.float64), 320, 441)
        x = np.concatenate([np.zeros(RATE // 2), x, np.zeros(RATE)])
        db = (-3, -18, -30, -42, -54, -60)[i // 8]
        save(f"speech-{i:02d}{db}", x, db)
    # Speech over music and a knock under speech: two kinds at once.
    for i, under in enumerate(("piano", "dance", "rain", "white")):
        chunks = voice.synthesize(lines[i], syn_config=SynthesisConfig(speaker_id=17 + i))
        x = resample_poly(np.concatenate([c.audio_int16_array for c in chunks]).astype(np.float64), 320, 441)
        bed = kinds[under][: RATE * 4]
        mix = bed / np.abs(bed).max() * 0.4
        x = x[: len(mix)] / np.abs(x).max()
        mix[: len(x)] += x
        for d in (-6, -30):
            save(f"over-{under}{d}", mix, d)
