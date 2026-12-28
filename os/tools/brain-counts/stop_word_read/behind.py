#!/usr/bin/env python3
"""The lamp's voice taken out of a piece of its microphone that is over already. `behind.py --test` (numpy, scipy)

The canceller on the lamp cleans as the sound comes: each 10 ms at once, from what was before. A piece that is over can be looked at both ways, and what the speaker was given in it is known to
the sample. Three steps:

1. Where the echo lies. Microphone 2 runs on a clock of its own and jumps by whole blocks of 256 samples at 48 kHz, 5.33 ms (`places`: whitened correlation each 0.1 s, one path through it;
   `instants`: each jump's own moment, where the reckoned echo of before and of after leave the least together).
2. The room, for each moment from 0.6 s before and behind it: seven frames of what was played, 64 ms each, fitted to the microphone in every frequency by least squares, twice; the second time
   less by the frames where somebody else is loud (`near_fit`).
3. What a linear fit can't have, a loudspeaker's distortion: as much as is usually left there, taken off by loudness (`clean`)."""
import sys
import numpy as np
from scipy.ndimage import maximum_filter1d
from scipy.signal import istft, stft

RATE, STEP = 16_000, 256 / 3
WIN, HOP, PAST, AHEAD, HALF_S, EARLY = 1024, 256, 5, 1, 0.6, 32


def places(mic, ref, low=1000, high=2400, hop=1600, wide=6400, dear=14.0):
    """Samples from what was played to its echo, each 0.1 s, within 62 to 150 ms."""
    size, blocks = 1 << 14, len(mic) // hop
    tones = np.fft.rfftfreq(size, 1 / RATE)
    fits = np.zeros((blocks, high - low))
    for k in range(blocks):
        a = max(0, k * hop + hop // 2 - wide // 2)
        heard = mic[a : a + wide]
        since = a - high
        played = np.zeros(len(heard) + high)
        first = max(0, since)
        played[first - since :] = ref[first : a + len(heard)][: len(played) - (first - since)]
        if (played**2).mean() < 1e-6:
            continue
        cross = np.fft.rfft(np.r_[np.zeros(high), heard], size) * np.fft.rfft(played, size).conj()
        cross = np.where((tones > 200) & (tones < 4000), cross / (np.abs(cross) + 1e-12), 0)
        there = np.abs(np.fft.irfft(cross, size)[low:high])
        fits[k] = there / (there.std() + 1e-12)
    best, ways = fits[0].copy(), []
    for k in range(1, blocks):
        top, near = best.argmax(), maximum_filter1d(best, 5)
        stays = near >= best[top] - dear
        ways.append((stays, top))
        best = fits[k] + np.where(stays, near, best[top] - dear)
    path = [int(best.argmax())]
    for k in range(blocks - 1, 0, -1):
        stays, top = ways[k - 1]
        at = path[-1]
        a = max(0, at - 2)
        path.append(a + int(fits[k - 1][a : at + 3].argmax()) if stays[at] else int(top))
    return np.array(path[::-1]) + low


def steps(mic, ref):
    """For each sample how many steps the echo lies from its usual place, and that place."""
    path = places(mic, ref)
    base = np.median(path)
    step = np.round((path - base) / STEP)
    usual = np.median(path - step * STEP)
    at = 0
    while at < len(step):
        end = at
        while end < len(step) and step[end] == step[at]:
            end += 1
        if end - at < 3 and at > 0:  # for 0.2 s and less: no place, a wrong fit
            step[at:end] = step[at - 1]
        at = end
    each = np.repeat(step, 1600)
    return np.r_[each, np.full(max(0, len(mic) - len(each)), each[-1])][: len(mic)], usual


def laid(ref, delay):
    """What was played, `delay` samples later, between two samples too."""
    n = len(ref)
    at = np.arange(n) - delay
    i = np.floor(at).astype(int)
    part = at - i
    return np.where((i >= 0) & (i < n - 1), ref[np.clip(i, 0, n - 1)] * (1 - part) + ref[np.clip(i + 1, 0, n - 1)] * part, 0.0)


def near_fit(mic, played, every=8):
    """The microphone, and how much of it is what was played: both in frames."""
    frames = lambda x: stft(x, RATE, nperseg=WIN, noverlap=WIN - HOP)[2]
    heard, given = frames(mic), frames(played)
    long, taps = heard.shape[1], PAST + AHEAD + 1
    beside = np.zeros(heard.shape + (taps,), complex)
    for a, k in enumerate(range(-AHEAD, PAST + 1)):
        beside[:, max(k, 0) : long + min(k, 0), a] = given[:, max(-k, 0) : long - max(k, 0)]
    pairs, right = beside.conj()[..., :, None] * beside[..., None, :], beside.conj() * heard[..., None]
    weight, half, echo = np.ones(heard.shape), HALF_S * RATE / HOP, np.zeros_like(heard)
    for _ in range(2):
        sums = [np.cumsum(np.concatenate([np.zeros_like(x[:, :1]), x * weight.reshape(weight.shape + (1,) * (x.ndim - 2))], 1), 1) for x in (pairs, right)]
        for t in range(0, long, every):
            a, b = int(max(0, min(t + every / 2 - half, long - 2 * half))), int(min(long, max(t + every / 2 + half, 2 * half)))
            left, side = sums[0][:, b] - sums[0][:, a], sums[1][:, b] - sums[1][:, a]
            size = np.trace(left, axis1=1, axis2=2).real / taps
            room = np.linalg.solve(left + (1e-3 * size + 1e-9)[:, None, None] * np.eye(taps), side[..., None])[..., 0]
            echo[:, t : t + every] = np.einsum("fta,fa->ft", beside[:, t : t + every], room)
        rest = np.abs(heard - echo) ** 2
        weight = 1 / (rest + np.median(rest, 1, keepdims=True) + 1e-10)
    return heard, echo


def sound(frames, n):
    x = istft(frames, RATE, nperseg=WIN, noverlap=WIN - HOP)[1]
    return np.r_[x, np.zeros(max(0, n - len(x)))][:n]


def moved(x, by):
    return np.r_[np.zeros(by), x][: len(x)] if by >= 0 else np.r_[x[-by:], np.zeros(-by)]


def instants(mic, ref, step, usual):
    """`step`, with each jump put where the reckoned echo fits best before and behind it."""
    n = len(mic)
    echo, out = sound(near_fit(mic, laid(ref, usual - EARLY + step * STEP))[1], n), step.copy()
    for j in np.flatnonzero(np.diff(step)) + 1:
        a, b, by = max(0, j - 4000), min(n, j + 4000), int(round((step[j] - step[j - 1]) * STEP))
        before, after = echo.copy(), echo.copy()
        before[j:], after[:j] = moved(echo, -by)[j:], moved(echo, by)[:j]
        left = np.cumsum((mic[a:b] - before[a:b]) ** 2) + np.cumsum(((mic[a:b] - after[a:b]) ** 2)[::-1])[::-1]
        c = a + int(left.argmin())
        out[min(c, j) : max(c, j)] = step[j - 1] if c > j else step[j]
    return out


def clean(mic, ref):
    """`mic`, `ref`: the microphone and what was played over the same time, 16 kHz, -1 to 1. Four seconds that end with the piece are enough. The microphone without what was played."""
    step, usual = steps(mic, ref)
    for _ in range(2):
        step = instants(mic, ref, step, usual)
    heard, echo = near_fit(mic, laid(ref, usual - EARLY + step * STEP))
    rest, much = heard - echo, np.abs(echo) ** 2
    stays = np.median(np.abs(rest) ** 2 / (much + 1e-9), 1, keepdims=True)
    return sound(rest * np.sqrt(np.clip(1 - stays * much / (np.abs(rest) ** 2 + 1e-10), 0.05, 1)), len(mic))


def test():
    """A room of its own making, an echo that jumps twice, and somebody 12 dB under it for a third of a second."""
    chance = np.random.default_rng(1)
    n = 4 * RATE
    ref = chance.normal(size=n) * np.repeat(chance.uniform(0.02, 0.2, 40), n // 40)
    room = chance.normal(size=800) * np.exp(-np.arange(800) / 150)
    room /= np.sqrt((room**2).sum())
    step = np.where(np.arange(n) < 25_000, 0, np.where(np.arange(n) < 47_000, 1, -1))
    echo = np.convolve(laid(ref, 1700 + step * STEP), room)[:n]
    them = np.zeros(n)
    at = slice(52_000, 57_000)
    them[at] = np.sin(np.arange(5000) * 2 * np.pi * 210 / RATE) * np.hanning(5000)
    them *= 10 ** (-12 / 20) * np.sqrt((echo[at] ** 2).mean() / (them[at] ** 2).mean())
    left = clean(echo + them, ref)
    alone = slice(8_000, 50_000)
    out = 10 * np.log10((echo[alone] ** 2).mean() / (left[alone] ** 2).mean())
    same = np.corrcoef(left[at], them[at])[0, 1]
    assert out > 15, out
    assert same > 0.8 > np.corrcoef((echo + them)[at], them[at])[0, 1], same
    print(f"OK: {out:.0f} dB of the echo out, and what is left where somebody spoke is theirs, {same:.2f}")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else sys.exit(__doc__)
