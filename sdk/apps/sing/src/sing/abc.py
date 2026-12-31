"""A song from ABC notation (https://abcnotation.com/wiki/abc:standard:v2.1) with its words under the tune (`w:`
lines), as the Open Hymnal Project writes its hymns: the first voice (the melody, the top line of the first staff), the
first verse (the first `w:` line after each line of music), one syllable a note (`*` and `_` hold the word over a
note, `-` joins a word's syllables, `~` joins words). Ties make one note; chords give their top note; repeats are sung
once through. Standard library only.

`song_of(text, title)` returns the catalogue's form ({title, bpm, lines: [{notes}]}) or None."""

import re

from sing import wiki

STEPS = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}
SHARPS, FLATS = "FCGDAEB", "BEADGCF"
MAJOR = {"C": 0, "G": 1, "D": 2, "A": 3, "E": 4, "B": 5, "F#": 6, "C#": 7,
         "F": -1, "Bb": -2, "Eb": -3, "Ab": -4, "Db": -5, "Gb": -6, "Cb": -7}
MODES = {"maj": 0, "ion": 0, "min": -3, "m": -3, "aeo": -3, "mix": -1, "dor": -2, "phr": -4, "lyd": 1, "loc": -5}
TOKEN = re.compile(
    r"(?P<chord>\[(?:[\^_=]*[A-Ga-g][,']*[\d/]*)+\])(?P<clen>\d*/*\d*)"
    r"|(?P<acc>\^\^|\^|__|_|=)?(?P<note>[A-Ga-g])(?P<oct>[,']*)(?P<len>\d*/*\d*)"
    r"|(?P<rest>[zxZX])(?P<rlen>\d*/*\d*)"
    r"|(?P<tuplet>\(\d(?::\d*){0,2})"
    r"|(?P<bar>\|\]|\|\||\[\||:\||\|:|::|\||\[\d)"
    r"|(?P<tie>-)"
    r"|(?P<broken>[<>]+)")
TUPLET_TIME = {2: 3, 3: 2, 4: 3, 5: 2, 6: 2, 7: 2, 8: 3, 9: 2}


def key_of(field: str) -> dict:
    """The key signature a `K:` field names, as {letter: +1 or -1}."""
    m = re.match(r"\s*([A-G])([#b]?)\s*([A-Za-z]*)", field)
    if not m or field.strip().lower().startswith("none"):
        return {}
    mode = m.group(3).lower()
    count = MAJOR.get(m.group(1) + m.group(2), 0) + MODES.get(mode if mode == "m" else mode[:3], 0)
    if count >= 0:
        return {letter: 1 for letter in SHARPS[:count]}
    return {letter: -1 for letter in FLATS[:-count]}


def fraction(text: str, default: float) -> float:
    m = re.match(r"\s*(\d+)\s*/\s*(\d+)", text or "")
    return int(m.group(1)) / int(m.group(2)) if m else default


def length(text: str) -> float:
    """A note's length as a multiple of the unit `L:` names: `3`, `3/2`, `/` (a half), `//` (a quarter), `3/`."""
    m = re.match(r"(\d*)(/*)(\d*)", text or "")
    top = int(m.group(1)) if m.group(1) else 1
    if not m.group(2):
        return float(top)
    return top / (int(m.group(3)) if m.group(3) else 2 ** len(m.group(2)))


def lyric_syllables(line: str, joined: bool = False) -> tuple[list, bool]:
    """A `w:` line's items, one a note: (syllable, starts a word), or None for a note the word is held over (`*`,
    `_`, a hyphen more). `joined`: the line before ended within a word. Returns the items and whether this line ends
    within a word. A verse number before the first word ("1.~Si-") is left out."""
    line = re.sub(r"^\s*\d+\.\s*~?", "", line).replace("\\-", "")
    items = []
    for group in re.findall(r"[^\s\-*_|]+-*|\*|_|-+|\|", line):
        if group == "|":
            continue
        if group in ("*", "_"):
            items.append(None)
            continue
        syllable = group.rstrip("-")
        hyphens = len(group) - len(syllable)
        if syllable:
            items.append((syllable, not joined))
            joined = False
        joined = joined or hyphens > 0
        items.extend(None for _ in range(max(0, hyphens - 1)))  # each extra hyphen holds the word a note
    return items, joined


def words_of(items: list) -> list[tuple[str, bool]]:
    """`wiki.syllables`' form from syllables: (the whole word, starts it) a note, ("_", False) for a held note."""
    out, word = [], "la"
    for at, item in enumerate(items):
        if item is None:
            out.append(("_", False))
            continue
        if item[1]:  # a word is all its syllables together, in plain letters
            parts, j = [item[0]], at + 1
            while j < len(items) and (items[j] is None or not items[j][1]):
                if items[j] is not None:
                    parts.append(items[j][0])
                j += 1
            word = re.sub(r"[^A-Za-z' ]", "", "".join(parts).replace("~", " ")).strip() or "la"
        out.append((word, item[1]))
    return out


def song_of(text: str, title: str = "") -> dict | None:
    """The tune and first verse of the first tune in `text` (an ABC file), or None."""
    tune = re.split(r"\n(?=X:)", "\n" + text)
    tune = next((t for t in tune if t.lstrip().startswith("X:")), text)
    key_at = re.search(r"^K:[^\n]*$", tune, re.M)
    head, body = (tune[: key_at.start()], tune[key_at.end():]) if key_at else (tune, "")
    fields = dict(re.findall(r"^([A-Za-z]):\s*(.*?)\s*(?:%.*)?$", head, re.M)[::-1])
    key = key_of(key_at.group(0)[2:].split("%")[0] if key_at else "C")
    meter = fraction(fields.get("M", "4/4").replace("C|", "2/2").replace("C", "4/4"), 1.0)
    unit = fraction(fields.get("L", ""), 1 / 8 if meter >= 0.75 else 1 / 16)
    title = title or fields.get("T", "a song")
    staves = re.search(r"^%%(?:staves|score)\s+(.*)$", head, re.M)
    voices = re.findall(r"^V:\s*(\S+)", head, re.M)
    first = re.search(r"[\w.]+", staves.group(1)).group(0) if staves else (voices[0] if voices else None)

    bpm, notes, words, joined = 100, [], [], False
    voice, line_notes, pending_lyrics = first, None, False
    for raw in body.split("\n"):
        line = raw.split("%")[0].rstrip() if not raw.startswith("%%") else ""
        if not line.strip():
            continue
        m = re.match(r"\s*V:\s*(\S+)", line)
        if m:
            voice = m.group(1)
            continue
        if re.match(r"\s*w:", line):
            if pending_lyrics and line_notes is not None:
                items, joined = lyric_syllables(line.split(":", 1)[1], joined)
                sung = sum(n[0] is not None for n in line_notes)
                words.extend((items + [None] * sung)[:sung])
                pending_lyrics = False
            continue
        if re.match(r"\s*[A-Za-z]:", line):  # another field: W: verses after the tune, T:, Q:, K: ...
            q = re.match(r"\s*Q:\s*(.*)", line)
            if q:
                bpm = tempo_of(q.group(1), unit) or bpm
            continue
        m = re.match(r"\s*\[V:\s*([^\]\s]+)[^\]]*\]", line)
        if m:
            voice, line = m.group(1), line[m.end():]
        if first is not None and voice != first:
            continue
        for q in re.findall(r"\[Q:([^\]]*)\]", line):
            bpm = tempo_of(q, unit) or bpm
        if line_notes is not None and pending_lyrics:  # the music line before had no words: held over
            words.extend(None for n in line_notes if n[0] is not None)
        line_notes = music(line, key, unit)
        if line_notes:
            line_notes[-1][5] = True  # a line of the score ends a sung line
        notes.extend(line_notes)
        pending_lyrics = True
    if line_notes is not None and pending_lyrics:
        words.extend(None for n in line_notes if n[0] is not None)
    words = words_of(words)
    if not wiki.english([w for w in words if w[0] != "_"]):
        return None
    return wiki.build(notes, words, bpm, title, found="openhymnal")


def tempo_of(field: str, unit: float) -> int | None:
    """Quarter notes a minute from a `Q:` field: `1/4=60`, `3/8=50`, or a count of the unit alone."""
    m = re.search(r"(\d+)\s*/\s*(\d+)\s*=\s*(\d+)", field)
    if m:
        return round(int(m.group(3)) * int(m.group(1)) / int(m.group(2)) * 4)
    m = re.match(r"\s*(\d+)\s*$", field)
    return round(int(m.group(1)) * unit * 4) if m else None


def music(line: str, key: dict, unit: float) -> list:
    """The notes of one line of ABC music in `wiki.melody`'s form ([midi or None, beats, tied, False, False,
    break]), ties joined into one note."""
    line = re.sub(r'"[^"]*"|![^!]*!|\+[^+\s]*\+|\{[^}]*\}|\[[A-Za-z]:[^\]]*\]', " ", line)
    out, bar_accidentals, tie, broken, tuplet = [], {}, False, 1.0, (0, 1.0)

    def pitch(acc: str, letter: str, octave: str) -> int:
        upper = letter.upper()
        octave_n = (4 if letter.isupper() else 5) + octave.count("'") - octave.count(",")
        place = (upper, octave_n)
        if acc:
            bar_accidentals[place] = {"^": 1, "^^": 2, "_": -1, "__": -2, "=": 0}[acc]
        shift = bar_accidentals.get(place, key.get(upper, 0))
        return 12 * (octave_n + 1) + STEPS[upper] + shift

    def add(midi: int | None, beats: float) -> None:
        nonlocal tie, broken, tuplet
        beats *= broken
        broken = 1.0
        if tuplet[0] > 0:
            beats *= tuplet[1]
            tuplet = (tuplet[0] - 1, tuplet[1])
        if tie and out and midi is not None and out[-1][0] == midi:
            out[-1][1] += beats
        else:
            out.append([midi, beats, False, False, False, False])
        tie = False

    for m in TOKEN.finditer(line):
        if m.group("chord"):
            inner = [(pitch(a, n, o), length(l)) for a, n, o, l in
                     re.findall(r"(\^\^|\^|__|_|=)?([A-Ga-g])([,']*)(\d*/*\d*)", m.group("chord"))]
            top = max(inner)
            add(top[0], top[1] * length(m.group("clen")) * unit * 4)
        elif m.group("note"):
            add(pitch(m.group("acc") or "", m.group("note"), m.group("oct")), length(m.group("len")) * unit * 4)
        elif m.group("rest"):
            add(None, length(m.group("rlen")) * unit * 4)
        elif m.group("tuplet"):
            n = int(m.group("tuplet")[1])
            tuplet = (n, TUPLET_TIME.get(n, 2) / n)
        elif m.group("bar"):
            bar_accidentals.clear()
        elif m.group("tie"):
            tie = True
        elif m.group("broken") and out:
            dots = len(m.group("broken"))
            cut = 0.5 ** dots
            if m.group("broken")[0] == ">":
                out[-1][1] *= 2 - cut
                broken = cut
            else:
                out[-1][1] *= cut
                broken = 2 - cut
    return out
