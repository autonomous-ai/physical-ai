"""The lamp's own part beside music it hears: vocables ("la", "doo", "mm") on its own short motif, in the music's key
and on its beat.

Nothing of the music it hears comes in here but two facts: its key and its tempo. Neither is anybody's work. No note,
line, rhythm or word of the music playing is ever read, kept or followed, so what the lamp sings can't be a copy of
it: the motif is made here, from a seed, out of the key's five-note scale, the same way `sing.compose` makes a tune
for words. Words are sung only for a song of the lamp's own public-domain catalog (see app.py), never here."""

import random

NAMES = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"]
FLATS = {"Db": "C#", "D#": "Eb", "Gb": "F#", "G#": "Ab", "A#": "Bb", "Cb": "B", "E#": "F", "Fb": "E", "B#": "C"}
# Five-note scales: any two of their notes sound well together, and over the music's own chords.
PENTATONIC = {"major": (0, 2, 4, 7, 9), "minor": (0, 3, 5, 7, 10)}
# Where the sung voice sits: the octave G3 to F#4 (MIDI 55 to 66), so every key has its tonic in it. The sing app's
# notes as written (C4 to A4) were too high for this voice, heard at the test lamp on 30 Dec (sing/app.py,
# TRANSPOSE). A range of the voice, not a judgment; to be checked by ear on the lamp.
LOW, HIGH = 55, 66
VOCABLES = ("la", "da", "doo", "mm", "oo")


def parse_key(text: str) -> tuple[int, str] | None:
    """A key as said or published ("A minor", "F#m", "Bb", "e minor", "C major") as (tonic pitch class, mode), or
    None when it can't be read."""
    words = str(text or "").replace("-", " ").split()
    if not words:
        return None
    head, rest = words[0], " ".join(words[1:]).lower()
    mode = "major"
    if head.endswith("m") and len(head) > 1 and head[:-1].capitalize() in NAMES + list(FLATS):
        head, mode = head[:-1], "minor"
    if rest.startswith("min"):
        mode = "minor"
    elif rest and not rest.startswith("maj"):
        return None
    name = head[:1].upper() + head[1:].lower().replace("♯", "#").replace("♭", "b")
    name = FLATS.get(name, name)
    if name not in NAMES:
        return None
    return NAMES.index(name), mode


def pitch_name(midi: int) -> str:
    return f"{NAMES[midi % 12]}{midi // 12 - 1}"


def tones(tonic: int, mode: str) -> list[int]:
    """The key's five-note scale within the voice's range, low to high, as MIDI numbers."""
    steps = PENTATONIC[mode]
    return [m for m in range(LOW, HIGH + 1) if (m - tonic) % 12 in steps]


def home(tonic: int) -> int:
    """The tonic within the voice's range: where a phrase ends."""
    return next(m for m in range(LOW, HIGH + 1) if m % 12 == tonic)


def phrases(key: str, count: int, bars: int = 2, beats_per_bar: int = 4, seed: str = "") -> list:
    """`count` phrases of `bars` bars each, as the sing app's score lines (`{"notes": [{word, pitch, beats}]}`): one
    motif made from `seed`, sung again with small changes, each phrase ending on the tonic held two beats, so each
    line is exactly its bars long and the next starts on a downbeat.
    Raises ValueError for a key it can't read."""
    parsed = parse_key(key)
    if parsed is None:
        raise ValueError(f"no key in {key!r}")
    tonic, mode = parsed
    scale, end = tones(tonic, mode), home(tonic)
    rng = random.Random(f"{seed}|{tonic}|{mode}")
    whole = bars * beats_per_bar
    # The motif: its rhythm in beats (crotchets and quavers), filling all but the last two beats.
    rhythm, left = [], whole - 2
    while left > 0:
        beat = min(left, rng.choice([1, 1, 0.5, 2]))
        if beat == 0.5:
            rhythm += [0.5, 0.5]
            left -= 1
        else:
            rhythm.append(beat)
            left -= beat
    contour = [rng.randrange(len(scale)) for _ in rhythm]
    word = rng.choice(VOCABLES)
    lines = []
    for n in range(count):
        notes = []
        for i, (beats, step) in enumerate(zip(rhythm, contour)):
            if n and rng.random() < 0.25:  # sung again, a note here and there a step aside
                step = max(0, min(len(scale) - 1, step + rng.choice([-1, 1])))
            notes.append({"word": word, "pitch": pitch_name(scale[step]), "beats": beats})
        notes.append({"word": "mm" if word != "mm" else "oo", "pitch": pitch_name(end), "beats": 2})
        lines.append({"notes": notes})
    return lines
