"""What another lamp may do to a voice: its microphone, its room and the talker's distance, its AGC, and the noise
around (heylamp-7, 30 Nov 2026). heylamp-4 and heylamp-5 learned a lamp's audio from lamp-dbda alone, and lamp-52e6
heard far calls they missed; this stage puts every example (calls and not-calls alike, so that no channel is a cue)
through one of many channels at random. `heylamp.py inputs ... --augment RIRS.npz` turns it on.

With probability `share` (0.75 by default) an example goes through the stage, the rest as before. Then:

- Room (clean clips 70 %, lamp copies 30 %): a response from an image-source bank (lamp-channel-1128's
  work/tools/rir_bank.py: shoebox rooms, RT60 0.06 to 1.2 s, a talker 0.3 to 4 m from a microphone on a desk or near
  a wall; each response's direct sound is 1.0). The farther the talker, the lower the level: -20 log10(d / 0.6 m),
  -16 to +4 dB, so the room's share of the sound rises with distance as it does in a room. Lamp copies, which carry
  their own room, take only responses under 0.5 s RT60 and 1.5 m.
- Microphone (80 %; lamp copies at half the gains): a high-pass at 60 to 500 Hz (70 %), a low-pass at 3 to 7.5 kHz
  (60 %), a low shelf at 100 to 400 Hz of -12 to +6 dB (50 %), a high shelf at 2 to 6 kHz of -15 to +6 dB (50 %), and
  one to three peaks or notches at 300 Hz to 5 kHz of -12 to +8 dB, Q 0.7 to 4 (80 %). lamp-dbda's own response,
  from its paired copies (30 Nov), has notches of 9 to 11 dB at 0.8 and 1.3 to 1.6 kHz and falls 6 to 9 dB by
  5 to 6.4 kHz: inside these ranges.
- Noise: a stretch of the noise store (MUSAN's files under CC0, public domain or CC BY only), 5 to 30 dB under the
  sound (40 %, when a store is given); and a room's floor, pink or brown, at -75 to -50 dBFS (50 %).
- AGC (30 %): the sound brought to an active level of -20 to -12 dBFS, its floor with it.

All on the 16-bit scale (FULL), with the example's own random generator, so a part's inputs are made the same
every time.
"""

from __future__ import annotations

import numpy as np
from scipy.signal import butter, fftconvolve, lfilter, sosfilt

from mix import FULL, RATE, active_level, gain_for


def shelf(freq: float, gain_db: float, high: bool) -> tuple[np.ndarray, np.ndarray]:
    """A shelving filter (RBJ cookbook, slope 1) as (b, a)."""
    a_gain = 10 ** (gain_db / 40)
    w0 = 2 * np.pi * freq / RATE
    alpha = np.sin(w0) / 2 * np.sqrt(2)
    cos, sq = np.cos(w0), 2 * np.sqrt(a_gain) * alpha
    if high:
        b = [a_gain * ((a_gain + 1) + (a_gain - 1) * cos + sq), -2 * a_gain * ((a_gain - 1) + (a_gain + 1) * cos),
             a_gain * ((a_gain + 1) + (a_gain - 1) * cos - sq)]
        a = [(a_gain + 1) - (a_gain - 1) * cos + sq, 2 * ((a_gain - 1) - (a_gain + 1) * cos), (a_gain + 1) - (a_gain - 1) * cos - sq]
    else:
        b = [a_gain * ((a_gain + 1) - (a_gain - 1) * cos + sq), 2 * a_gain * ((a_gain - 1) - (a_gain + 1) * cos),
             a_gain * ((a_gain + 1) - (a_gain - 1) * cos - sq)]
        a = [(a_gain + 1) + (a_gain - 1) * cos + sq, -2 * ((a_gain - 1) + (a_gain + 1) * cos), (a_gain + 1) + (a_gain - 1) * cos - sq]
    return np.array(b) / a[0], np.array(a) / a[0]


def peak(freq: float, gain_db: float, q: float) -> tuple[np.ndarray, np.ndarray]:
    """A peaking filter (RBJ cookbook) as (b, a)."""
    a_gain = 10 ** (gain_db / 40)
    w0 = 2 * np.pi * freq / RATE
    alpha = np.sin(w0) / (2 * q)
    b = np.array([1 + alpha * a_gain, -2 * np.cos(w0), 1 - alpha * a_gain])
    a = np.array([1 + alpha / a_gain, -2 * np.cos(w0), 1 - alpha / a_gain])
    return b / a[0], a / a[0]


def coloured(rng: np.random.Generator, n: int, brown: bool) -> np.ndarray:
    spectrum = np.fft.rfft(rng.standard_normal(n))
    f = np.fft.rfftfreq(n, 1 / RATE)
    f[0] = f[1]
    spectrum /= f if brown else np.sqrt(f)
    y = np.fft.irfft(spectrum, n)
    return y / (np.sqrt(np.mean(y ** 2)) + 1e-12)


class LampChannel:
    def __init__(self, rirs: str, noise=None, share: float = 0.75):
        z = np.load(rirs)
        lead = int(z["lead"])
        # Each key of an .npz is read (and decompressed) again at every access: read the bank once.
        bank, lengths = z["rir"], z["length"]
        self.rir = [np.array(bank[i, lead: int(lengths[i])], np.float32) for i in range(len(lengths))]
        del bank
        self.distance = np.asarray(z["distance"], np.float64)
        rt60 = np.asarray(z["rt60"], np.float64)
        self.near = np.flatnonzero((rt60 < 0.5) & (self.distance < 1.5))
        self.noise = noise
        self.share = share

    def person(self, x: np.ndarray, rng: np.random.Generator, lamp: bool) -> tuple[np.ndarray, float, bool, bool]:
        """The person's voice through a room at a distance: (voice, level offset in dB, roomed, staged). `staged`
        says whether this example goes through the stage at all (mic() takes it, so both halves agree)."""
        if rng.random() >= self.share:
            return x, 0.0, False, False
        if rng.random() < (0.3 if lamp else 0.7):
            i = int(rng.choice(self.near)) if lamp else int(rng.integers(len(self.rir)))
            y = fftconvolve(x, self.rir[i])[: len(x)].astype(np.float32)
            offset = float(np.clip(-20 * np.log10(self.distance[i] / 0.6), -16.0, 4.0))
            return y, offset, True, True
        return x, 0.0, False, True

    def mic(self, sound: np.ndarray, rng: np.random.Generator, lamp: bool, staged: bool) -> np.ndarray:
        """The microphone's response, the noise around and the room's floor, and an AGC, on the whole sound."""
        if not staged:
            return sound
        y = np.asarray(sound, np.float64)
        n = len(y)
        if self.noise is not None and len(self.noise) and rng.random() < 0.4:
            clip = self.noise.audio(int(rng.integers(len(self.noise))))
            if len(clip) < n:
                clip = np.tile(clip, n // max(1, len(clip)) + 1)
            at = int(rng.integers(0, len(clip) - n + 1))
            piece = np.asarray(clip[at: at + n], np.float64)
            if active_level(piece) > -100:
                y = y + piece * gain_for(active_level(piece), active_level(y) - rng.uniform(5, 30))
        if rng.random() < 0.5:
            y = y + coloured(rng, n, rng.random() < 0.5) * FULL * 10 ** (rng.uniform(-75, -50) / 20)
        if rng.random() < 0.8:
            scale = 0.5 if lamp else 1.0
            if rng.random() < 0.7:
                y = sosfilt(butter(2, rng.uniform(60, 500), "highpass", fs=RATE, output="sos"), y)
            if rng.random() < 0.6:
                y = sosfilt(butter(4, rng.uniform(3000, 7500), "lowpass", fs=RATE, output="sos"), y)
            if rng.random() < 0.5:
                b, a = shelf(rng.uniform(100, 400), scale * rng.uniform(-12, 6), high=False)
                y = lfilter(b, a, y)
            if rng.random() < 0.5:
                b, a = shelf(rng.uniform(2000, 6000), scale * rng.uniform(-15, 6), high=True)
                y = lfilter(b, a, y)
            if rng.random() < 0.8:
                for _ in range(int(rng.integers(1, 4))):
                    freq = float(np.exp(rng.uniform(np.log(300), np.log(5000))))
                    b, a = peak(freq, scale * rng.uniform(-12, 8), rng.uniform(0.7, 4.0))
                    y = lfilter(b, a, y)
        if rng.random() < 0.3:
            now = active_level(y)
            if now > -100:
                y = y * min(gain_for(now, rng.uniform(-20, -12)), 10 ** (30 / 20))
        return np.clip(y, -FULL, FULL - 1).astype(np.float32)
