"""How loud each played word is against what is left of the lamp's voice, in each of the canceller's outputs.

    python3 levels.py REPLAY LINES CLIPS

REPLAY: a `pai-audio replay-aec ... --linear-output` folder (operations.jsonl, segment-001-<source>.wav).
LINES: `start_us<TAB>duration_us<TAB>clip.wav` a line, on the lamp's clock. CLIPS: the folder of the clips played (16 kHz).
The clip is known, so its share of the sound is found and not guessed: the filter of 32 ms that best makes the output out of the
clip, at the best place near the start. What the filter makes is the word; what it can't is the rest. Prints numbers only.
Needs numpy. Not for a word under about -12 dB: there the filter fits the rest."""
import json, sys, wave
import numpy as np

TAPS, NEAR = 512, 16000


def read(path):
    with wave.open(path) as w:
        assert w.getframerate() == 16000 and w.getnchannels() == 1, path
        return np.frombuffer(w.readframes(w.getnframes()), "<i2").astype(float)


def part(sound, clip, at):
    """(word's level, the rest's, both in dB of full scale, where it began in samples from `at`), or None past the end."""
    size = len(clip) + TAPS
    a, b = max(0, at - NEAR // 4), at + NEAR + size
    piece = sound[a:b]
    if len(piece) < size + 1000:
        return None
    n = 1 << (len(piece) + len(clip)).bit_length()
    like = np.fft.irfft(np.fft.rfft(piece, n) * np.conj(np.fft.rfft(clip, n)), n)[: len(piece) - size]
    begin = max(0, int(np.abs(like).argmax()) - TAPS // 4)
    y = piece[begin : begin + size]
    x = np.zeros((size, TAPS))
    for k in range(TAPS):
        x[k : k + len(clip), k] = clip
    gram = x.T @ x
    taps = np.linalg.solve(gram + np.eye(TAPS) * np.trace(gram) / TAPS * 1e-3, x.T @ y)
    word = x @ taps
    # The filter also takes TAPS / size of the rest with it; that much is given back.
    rest = np.mean((y - word) ** 2) / (1 - TAPS / size)
    said = max(np.mean(word**2) - rest * TAPS / size, 1e-3)
    db = lambda power: 10 * np.log10(power / 32768**2 + 1e-12)
    return db(said), db(rest), begin + a - at


def main(replay, lines, clips):
    clock = []
    for line in open(f"{replay}/operations.jsonl"):
        row = json.loads(line)
        if row.get("kind") == "capture_pair":
            clock.append((row["meta"]["first_read_started_at_us"], row["segment_capture_sample_offset"]))
    times = np.array(clock)
    print("line\tclip\t" + "\t".join(f"{s}: word less rest, dB (word, rest)" for s in ("microphone", "linear", "last")))
    sounds = []
    for source in ("pre_aec", "aec_linear", "aec_only"):
        try:
            sounds.append(read(f"{replay}/segment-001-{source}.wav"))
        except FileNotFoundError:
            sounds.append(None)
    for number, line in enumerate(open(lines), 1):
        row = line.rstrip("\n").split("\t")
        if not row[0].isdigit():
            continue
        clip = read(f"{clips}/{row[2]}")
        at = int(times[max(0, np.searchsorted(times[:, 0], int(row[0])) - 1), 1])
        found = [None if sound is None else part(sound, clip, at) for sound in sounds]
        print(f"{number}\t{row[2]}\t" + "\t".join("-" if f is None else f"{f[0] - f[1]:.1f} ({f[0]:.0f}, {f[1]:.0f})" for f in found))


main(*sys.argv[1:])
