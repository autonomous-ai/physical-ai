"""Made lines with pauses for "is somebody speaking": pauses.py OUT_DIR

No person's recording: espeak-ng's voices and made noise, motor and knocks.
Writes NAME.raw (16 kHz, one channel, S16) and NAME.pauses (the sample each
pause is asked at, 200 ms into its quiet, as the hearing asks).
"""
import os, random, subprocess, sys, tempfile, wave
import numpy as np

RATE = 16000
out = sys.argv[1]
os.makedirs(out, exist_ok=True)
rng = np.random.default_rng(20261228)
pick = random.Random(20261228)
WORDS = ("can you tell me what the weather is like today", "stop", "yes please", "hold on a moment",
         "I put the keys on the table next to the door", "what was that", "no", "turn the light down a little",
         "we were talking about the trip to the coast next week", "lamp", "hmm", "okay then")
VOICES = ("en-us", "en-gb", "en-us+f3", "en-gb+m7", "en-us+whisper", "vi", "de")


def say(text, voice):
    with tempfile.NamedTemporaryFile(suffix=".wav") as f:
        subprocess.run(["espeak-ng", "-v", voice, "-s", str(pick.randint(120, 200)), "-w", f.name, text], check=True)
        w = wave.open(f.name)
        x = np.frombuffer(w.readframes(w.getnframes()), "<i2").astype(np.float64)
        n = int(len(x) * RATE / w.getframerate())
        return np.interp(np.linspace(0, len(x) - 1, n), np.arange(len(x)), x)


def motor(n):
    t = np.arange(n) / RATE
    f = 90 + 40 * np.sin(2 * np.pi * 0.7 * t)
    phase = 2 * np.pi * np.cumsum(f) / RATE
    return sum(np.sin(k * phase) / k for k in range(1, 8)) * 1200 + rng.normal(0, 150, n)


def knocks(n):
    x = rng.normal(0, 8, n)
    for at in range(RATE // 4, n - 2000, RATE // 2):
        t = np.arange(1200) / RATE
        x[at:at + 1200] += np.exp(-t * 90) * np.sin(2 * np.pi * 420 * t) * 9000
    return x


def quiet(seconds, level):
    return rng.normal(0, level, int(seconds * RATE))


def line(name, kind, seconds, rms, under):
    """A line of about `seconds`, its loudness brought to `rms`, `under` as noise below it."""
    parts, asked, at = [], [], 0
    while at < seconds * RATE:
        if kind == "speech" or (kind == "mixed" and pick.random() < 0.5):
            part = say(pick.choice(WORDS), pick.choice(VOICES))
        elif kind == "knocks":
            part = knocks(int(pick.uniform(0.3, 2.5) * RATE))
        else:
            part = motor(int(pick.uniform(0.3, 2.5) * RATE))
        gap = quiet(pick.uniform(0.25, 0.9), 4)
        parts += [part, gap]
        asked.append(at + len(part) + RATE // 5)
        at += len(part) + len(gap)
    x = np.concatenate(parts)
    loud = np.sqrt(np.mean(x ** 2))
    x = x * (rms / loud) + rng.normal(0, under, len(x))
    np.clip(x, -32768, 32767).astype("<i2").tofile(f"{out}/{name}.raw")
    with open(f"{out}/{name}.pauses", "w") as f:
        f.write("".join(f"{min(a, len(x))}\n" for a in asked))


n = 0
for kind in ("speech", "motor", "knocks", "mixed"):
    for seconds in (1, 4, 10, 30, 60, 120):
        # 1500: a voice at the desk; 200: across the room; 50 and 30: quiet enough to be lifted.
        for rms, under in ((1500, 3), (200, 3), (200, 60), (50, 3), (30, 8)):
            line(f"{kind}-{seconds:03}s-rms{rms}-under{under}", kind, seconds, rms, under)
            n += 1
print(n, "lines")
