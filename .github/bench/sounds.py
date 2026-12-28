"""96 calls, 48 near-names and a long stretch without the name, synthetic:
the lines of models/training/name/phrases.py in Piper's en_US-libritts-high,
by speakers the name model was not trained on. Nobody's recording."""
import random, sys, wave
from pathlib import Path

import numpy as np
from piper import PiperVoice, SynthesisConfig
from scipy.signal import resample_poly

sys.path.insert(0, "models/training/name")
from phrases import CALLS, ENDINGS, NEAR, QUESTIONS, REPLIES

out = Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
voice = PiperVoice.load(sys.argv[1])
rng = random.Random(1228)
speakers = [s for s in range(904) if s % 8 == 7]


def say(text, speaker):
    config = SynthesisConfig(speaker_id=speaker, length_scale=rng.uniform(0.8, 1.3),
                             noise_scale=rng.uniform(0.33, 0.8), noise_w_scale=rng.uniform(0.33, 0.9))
    audio = np.concatenate([c.audio_int16_array for c in voice.synthesize(text, syn_config=config)])
    return resample_poly(audio.astype(np.float32), 320, 441)


def quiet(seconds):
    return np.zeros(int(16000 * seconds), np.float32)


def save(name, parts):
    audio = np.clip(np.concatenate(parts), -32768, 32767).astype("<i2")
    with wave.open(str(out / name), "wb") as f:
        f.setnchannels(1)
        f.setsampwidth(2)
        f.setframerate(16000)
        f.writeframes(audio.tobytes())
    return len(audio) / 16000


def line(start):
    speaker = rng.choice(speakers)
    if rng.random() < 0.5:
        return [quiet(0.5), say(start + rng.choice(ENDINGS), speaker), quiet(1.0)]
    return [quiet(0.5), say(start + ",", speaker), quiet(rng.uniform(0.05, 0.3)),
            say(rng.choice(QUESTIONS), speaker), quiet(1.0)]


short = "--short" in sys.argv
for way, spellings in ({} if short else CALLS).items():
    for i in range(32):
        save(f"call-{way}-{i:02d}.wav", line(spellings[i % len(spellings)]))
kinds = list(NEAR)
for i in range(0 if short else 48):
    words = NEAR[kinds[i % len(kinds)]]
    save(f"near-{i:02d}.wav", line(words[(i // len(kinds)) % len(words)]))
others = [t for t in QUESTIONS + REPLIES if "lamp" not in t.lower()]
parts, seconds = [], 0.0
while seconds < (150 if short else 900):
    clip = say(rng.choice(others), rng.choice(speakers))
    pause = quiet(rng.uniform(0.2, 2.5))
    parts += [clip, pause]
    seconds += (len(clip) + len(pause)) / 16000
print(f"long stretch {save('long.wav', parts):.0f} s")
