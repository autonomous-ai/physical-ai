"""A song not among its own, found on English Wikipedia: many articles on old songs carry the tune and its words as a
LilyPond `<score>` (`\\relative c' { ... } \\addlyrics { ... }`). Only a song the article shows to be free to sing is
taken (`free`): the latest year the article gives it (its infobox's dates, a category such as "1893 songs") before
1930, or, when it gives no year, a sign of age: a category of traditional or nursery songs or of the public
domain, one of a century before the 20th, or MusicBrainz's writers' years before 1930 (`names.py`, `known_free`).
Anything else (a song still under copyright) is not fetched for its words or tune.

`find(name)` returns a song in the catalogue's form ({title, bpm, lines: [{notes}]}) or None and why."""

import difflib
import json
import re
import time
import urllib.parse
import urllib.request

API = "https://en.wikipedia.org/w/api.php"
AGENT = "lamp-sing/0.1 (Autonomous lamp; singing a public-domain song; +https://github.com/autonomous-ai/physical-ai)"
# Categories that are a sign of a song's age, matched against the whole category name: traditional songs, ballads
# or children's songs, nursery rhymes, the Child Ballads, sea shanties and spirituals of a people (`PEOPLES`), and
# the two public-domain song categories. A genre that merely carries such a word ("Traditional pop songs", "Folk rock
# songs"), a housekeeping category ("Articles incorporating text from public domain works") and what a song is
# about or who it is for ("Songs about loneliness", children's songs, hymns, carols, lullabies, anthems) are no
# sign: such songs are still written.
# A people or a nation before "sea shanties" or "spirituals" ("African-American spirituals"); any other first word
# ("Contemporary sea shanties") tells no age. Folk songs of a people ("American folk songs", a German "Volkslied")
# are no sign alone: such songs were still written after 1930. Their year (the page's, or MusicBrainz's writers')
# decides, or "traditional folk songs".
PEOPLES = (r"traditional|english|scottish|irish|welsh|british|american|african-american|german|french|dutch|russian|"
           r"spanish|italian|australian|canadian|jewish|yiddish")
FREE_CATEGORIES = re.compile(
    r"(?:[\w'-]+ )?traditional (?:songs|ballads|folk songs|children's songs)"
    rf"|(?:(?:{PEOPLES}) )?(?:sea shanties|spirituals)|(?:[\w'-]+ )?nursery rhymes|child ballads"
    r"|songs in the public domain|public domain music", re.I)
# A category that dates the song ("1893 songs", "1985 singles"), and one of a century before the 20th.
YEAR_CATEGORY = re.compile(r"^(1[0-9]{3}|20[0-9]{2}) (?:songs|singles|compositions|hymns|poems)\b", re.I)
OLD_CENTURY = re.compile(r"^1[0-9]th-century\b", re.I)
YEAR_FIELDS = re.compile(r"\|\s*(published|written|composed|released|recorded|created|first_published|date)\s*=\s*([^\n|]*)", re.I)
FREE_BEFORE = 1930
NOTE = re.compile(r"^([a-gr])((?:is|es|s)*)([',]*)(\d+)?(\.*)(~)?$")
STEPS = {"c": 0, "d": 2, "e": 4, "f": 5, "g": 7, "a": 9, "b": 11}
NAMES = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"]


def get(params: dict, timeout: float) -> dict:
    url = API + "?" + urllib.parse.urlencode({**params, "format": "json", "formatversion": 2})
    with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": AGENT}), timeout=timeout) as r:
        return json.load(r)


def years_of(wikitext: str, categories: list[str]) -> list[int]:
    """The years a page gives a song: its infoboxes' dates and its year categories. A recording's dates leave out
    only where the song's own are on the page too: an `Infobox single` when an `Infobox song` with a year is there (as "Oh My
    Darling, Clementine"'s, of 1884, has Bobby Darin's single of 1960 below it), and a "<year> singles" category when
    a "<year> songs" one is ("Amazing Grace", a song of 1772, is in "1970 singles"). A page with no infobox, or one
    whose braces don't close: the dates in its first 6000 signs, as before."""
    text = re.sub(r"<!--.*?-->|<nowiki>.*?</nowiki>", "", wikitext, flags=re.S | re.I)
    boxes, whole = [], True
    for start in re.finditer(r"\{\{\s*infobox\s*([^|\n}]*)", text, re.I):
        inside, end = braced(text, start.start())
        whole &= end < len(text)
        boxes.append((start.group(1).strip().lower(), inside))
    # A single's box is put aside only when the song's own box gives the song a year.
    has_song = any(kind == "song" and re.search(r"\b(?:1[0-9]{3}|20[0-9]{2})\b", " ".join(
        value for _, value in YEAR_FIELDS.findall(inside))) for kind, inside in boxes)
    scanned = ([inside for kind, inside in boxes if not (has_song and kind == "single")]
               if boxes and whole else [text[:6000]])
    years = [int(y) for own in scanned for _, value in YEAR_FIELDS.findall(own)
             for y in re.findall(r"\b(1[0-9]{3}|20[0-9]{2})\b", value)]
    dated = [(int(m.group(1)), m.group(0).lower()) for c in categories
             if (m := YEAR_CATEGORY.match(c.replace("_", " ")))]
    has_songs = any(kind.endswith("songs") for _, kind in dated)
    return years + [year for year, kind in dated if not (has_songs and kind.endswith("singles"))]


def free(wikitext: str, categories: list[str], known_free: bool = False) -> bool:
    """Whether the page shows the song is free to sing. The latest year it gives decides (a tune of 1893 with words
    of 1955 is protected): before 1930 is free, later is not, whatever else says so. With no year on the page, a
    sign of age is needed: a category of traditional or nursery songs or of the public domain, one of a
    century before the 20th, or `known_free` (MusicBrainz dates the writers before 1930, or the caller's own sign)."""
    years = years_of(wikitext, categories)
    if years:
        return max(years) < FREE_BEFORE
    names = [c.replace("_", " ") for c in categories]
    return known_free or any(FREE_CATEGORIES.fullmatch(c.strip()) or OLD_CENTURY.match(c) for c in names)


LETTERS = "cdefgab"


def pitch_of(letter: str, accidentals: str, octave_marks: int, previous: int | None) -> tuple[int, int]:
    """A note's (MIDI number, diatonic step). In relative mode (`previous`, the last note's diatonic step) its octave
    is the one that puts it within a fourth of the last note, by letters, then moved by its ' and , marks; in
    absolute mode c is C3 and each ' an octave up. A diatonic step is octave * 7 + the letter's place."""
    place = LETTERS.index(letter)
    if previous is None:
        step = 3 * 7 + place + 7 * octave_marks  # c = C3
    else:
        step = min((previous - 7 + place - previous % 7 + 7 * k for k in range(4)), key=lambda n: abs(n - previous))
        step += 7 * octave_marks
    sharp = accidentals.count("is") - accidentals.count("es") - (accidentals == "s")
    octave, place = divmod(step, 7)
    return 12 * (octave + 1) + STEPS[LETTERS[place]] + sharp, step


def melody(music: str) -> tuple[list, int, float]:
    """The notes of the first voice of a LilyPond block: [(midi or None for a rest, beats, tied, slur_start,
    slur_end, break_after)], its tempo (quarter notes a minute, 100 if none) and its anacrusis is ignored."""
    music = re.sub(r"%.*", "", music)
    if re.search(r'\\language\s+"deutsch"', music):  # h is B, b is B flat
        music = re.sub(r"(?<![a-z\\])b(?=[',\d\s.~(){}|])", "bes", music)
        music = re.sub(r"(?<![a-z\\])h(?=(?:is|es)*[',\d\s.~(){}|])", "b", music)
    music = re.sub(r"([a-g](?:is|es|s)*[',]*\d*\.*)\\rest", lambda m: "r" + re.sub(r"^[a-g](?:is|es|s)*[',]*", "", m.group(1)), music)
    relative = re.search(r"\\relative\s+([a-g])((?:is|es)*)([',]*)", music)
    previous = pitch_of(relative.group(1), relative.group(2), relative.group(3).count("'") - relative.group(3).count(","), None)[1] if relative else None
    if relative:
        music = music[relative.end():]
    tempo = re.search(r"\\tempo[^=]*?(\d+)\s*=\s*(\d+)", music)
    bpm = 100
    if tempo:
        unit, count = int(tempo.group(1)), int(tempo.group(2))
        bpm = round(count * 4 / unit)
    # leave out what isn't notes: commands with their arguments, strings, chords' names
    music = re.sub(r"\\(key\s+\S+\s+\\\w+|time\s+\S+|tempo[^\n}]*?\d+\s*=\s*\d+|tempo\s+\"[^\"]*\"|clef\s+\S+|bar\s+\"[^\"]*\"|partial\s+\S+|set\s+\S+\s*=\s*\S+|override\s+\S+\s*=\s*\S+|mark\s+\S+|autoBeamOff|autoBeamOn|repeat\s+\w+\s+\d+)", " ", music)
    music = music.replace("\\break", " BREAK ")
    # a \\relative inside the tune starts again from its own note
    music = re.sub(r"\\relative\s+([a-g](?:is|es)*[',]*)", r" RELATIVE_\1 ", music)
    music = re.sub(r"\"[^\"]*\"", " ", music)
    # a length alone (`b'4 4 a`) repeats the note before it (LilyPond 2.20 on)
    tokens = re.findall(r"BREAK|RELATIVE_\S+|[a-gr](?:is|es|s)*[',]*\d*\.*~?|(?<![\w\\/=.#'])\d+\.*~?(?![\w/])|\(|\)|"
                        r"\\addlyrics|\\lyricmode|\\new|\\\w+|[{}<>|]", music)
    notes, duration, slur, depth, last = [], 1.0, False, 0, None
    for token in tokens:
        if token in ("\\addlyrics", "\\lyricmode"):
            break
        if token.startswith("RELATIVE_"):
            m = re.match(r"RELATIVE_([a-g])((?:is|es)*)([',]*)", token)
            previous = pitch_of(m.group(1), m.group(2), m.group(3).count("'") - m.group(3).count(","), None)[1]
            continue
        if token == "BREAK":
            if notes:
                notes[-1][5] = True
            continue
        if token == "(":
            slur = True
            if notes:
                notes[-1][3] = True
            continue
        if token == ")":
            slur = False
            if notes:
                notes[-1][4] = True
            continue
        if token[0].isdigit():
            if last is None:
                continue
            token = last + token
        m = NOTE.match(token)
        if not m:
            continue
        letter, acc, marks, length, dots, tie = m.groups()
        if length:
            duration = 4 / int(length)
            for i in range(len(dots)):
                duration += 4 / int(length) / 2 ** (i + 1)
        if letter == "r":
            notes.append([None, duration, False, False, False, False])
            continue
        last = letter + acc  # a length alone repeats this pitch: no octave marks, so the same note in relative mode
        if previous is None:
            last += marks
        pitch, step = pitch_of(letter, acc, marks.count("'") - marks.count(","), previous)
        if previous is not None:
            previous = step
        notes.append([pitch, duration, bool(tie), False, False, False])
    return notes, bpm, 0.0


def syllables(lyrics: str) -> list[tuple[str, bool]]:
    """The lyrics' syllables in order: (the word it belongs to, whether it starts that word); `_` is a melisma (the
    word goes on), `--` joins syllables, `__` extends."""
    lyrics = re.sub(r"%.*", "", lyrics)
    # settings with their values (`\set stanza = #"1. "`) and Scheme values are not words
    lyrics = re.sub(r"\\(?:set|override)\s+[\w.]+(?:\s*\.\s*[\w-]+)*\s*=\s*(?:#?\"[^\"]*\"|#'?\S+|\S+)", " ", lyrics)
    lyrics = re.sub(r"#\"[^\"]*\"|##\w+|#'\S+", " ", lyrics)
    lyrics = re.sub(r"\\\w+(\s*=\s*\S+)?|\{|\}|\"", " ", lyrics)
    tokens = lyrics.split()
    out, word_parts = [], []
    i = 0
    while i < len(tokens):
        t = tokens[i]
        if t in ("__",):
            i += 1
            continue
        if t == "_":
            out.append(("_", False))
            i += 1
            continue
        if t == "-":  # a hyphen alone (written for `--` by some pages) holds the note
            out.append(("_", False))
            i += 1
            continue
        parts = [t]
        # syllables joined by `--`, or (as some pages write them) by a hyphen on either side: `Yan -kee`, `a -ri- ding`
        while i + 1 < len(tokens) and (tokens[i + 1] == "--" and i + 2 < len(tokens)
                                       or (re.match(r"-\w", tokens[i + 1]) or parts[-1].endswith("-"))
                                       and tokens[i + 1] not in ("--", "_", "__", "-")):
            if tokens[i + 1] == "--":
                i += 1
            parts.append(tokens[i + 1])
            i += 1
        whole = "".join(re.sub(r"[^A-Za-z']", "", p) for p in parts)
        for n, _ in enumerate(parts):
            out.append((whole, n == 0))
        i += 1
    return [(w, s) for w, s in out if w]


def name(n: int) -> str:
    return f"{NAMES[n % 12]}{n // 12 - 1}"


def braced(text: str, start: int) -> tuple[str, int]:
    """The text inside the braces that open at or after `start`, balanced, and where it ends."""
    open_at = text.index("{", start)
    depth = 0
    for at in range(open_at, len(text)):
        depth += {"{": 1, "}": -1}.get(text[at], 0)
        if depth == 0:
            return text[open_at + 1: at], at
    return text[open_at + 1:], len(text)


COMMON = {"the", "and", "you", "i", "a", "my", "of", "to", "in", "is", "me", "we", "your", "all", "on", "it", "be"}


def english(words: list) -> bool:
    """Words that read as English: plain letters, and a few of its commonest words among them."""
    plain = [w.lower() for w, starts in words if starts and w != "_"]
    # three of its commonest words, or two in a short song ("London Bridge is falling down ... my fair lady")
    want = min(3, max(2, len(plain) // 8))
    return bool(plain) and all(c.isascii() for w in plain for c in w) and sum(w in COMMON for w in plain) >= want


def song_of(block: str, title: str) -> dict | None:
    """A catalogue song from one `<score>` block with English words under its tune, or None. The tune is the first
    `\\relative` block, or with none (absolute pitches) the braced block before the words with the most notes."""
    relative = re.search(r"\\relative\s+[a-h](?:is|es)*[',]*\s*\{", block)
    lyric_starts = [m.start() for m in re.finditer(r"\\(?:addlyrics|lyricmode|lyricsto\s*\"?[\w-]*\"?)\s*\{", block)]
    if not lyric_starts:
        return None
    language = re.search(r'\\language\s+"\w+"', block)
    language = language.group(0) + " " if language else ""
    if relative:
        head = block[relative.start(): relative.end() - 1]
        body, _ = braced(block, relative.end() - 1)
        notes, bpm, _ = melody(language + head + " { " + body + " }")
    else:
        notes, bpm, at = [], 100, 0
        while (at := block.find("{", at)) != -1 and at < lyric_starts[0]:
            body, end = braced(block, at)
            # a block of settings (`\header {`, `\layout {`) is no tune
            if not re.search(r"\\(?:header|layout|paper|midi|context|with)\s*$", block[:at]):
                found, tempo, _ = melody(language + "{ " + body + " }")
                if len(found) > len(notes):
                    notes, bpm = found, tempo
            at = end + 1
    words = []
    for start in lyric_starts:
        text, _ = braced(block, start)
        words = syllables(text)
        if english(words):
            break
        words = []
    if re.search(r"melismaBusyProperties\s*=\s*#'\(\)", block):  # slurs set no melisma: a syllable each note
        notes = [[p, b, tie, False, False, brk] for p, b, tie, _, _, brk in notes]
    return build(notes, words, bpm, title)


def build(notes: list, words: list, bpm: int, title: str, found: str = "wikipedia") -> dict | None:
    """A catalogue song from a tune (`melody`'s notes) and its syllables (`syllables`' form), one syllable a note
    save the notes tied or slurred to the one before and those `_` holds; a line ends at a `\\break`, a rest of a beat
    or more, or every 16 beats. None when nothing is sung."""
    if not notes or not words:
        return None
    lines, line, wi, last_word, tied, in_slur = [], [], 0, None, False, False
    beats = 0.0
    for pitch, beat, tie, slur_start, slur_end, brk in notes:
        if pitch is None:
            if line:
                line.append({"rest": True, "beats": beat})
            if beat >= 1 and line:
                lines.append(line)
                line, beats = [], 0.0
            continue
        if tied or in_slur:
            line.append({"word": last_word or "la", "pitch": name(pitch), "beats": beat, "continue": True})
        else:
            if wi >= len(words):
                break
            word, starts = words[wi]
            wi += 1
            if word == "_" and last_word is None:  # a note held before any word is sung: left silent
                line.append({"rest": True, "beats": beat})
            elif word == "_":
                line.append({"word": last_word, "pitch": name(pitch), "beats": beat, "continue": True})
            else:
                note = {"word": word, "pitch": name(pitch), "beats": beat}
                if not starts:
                    note["continue"] = True
                line.append(note)
                last_word = word
        beats += beat
        tied = tie
        in_slur = (in_slur or slur_start) and not slur_end
        if brk or beats >= 16:
            lines.append(line)
            line, beats = [], 0.0
    if line:
        lines.append(line)
    for l in lines:  # a line starts with a sung note and ends with one
        while l and l[0].get("rest"):
            l.pop(0)
    lines = [l for l in lines if any("word" in n for n in l)]
    joined = []  # a word's notes stay on its line, and a line of less than a bar goes with the line before
    for l in lines:
        if joined:
            lead = next((i for i, n in enumerate(l) if not n.get("continue")), len(l))
            joined[-1], l = joined[-1] + l[:lead], l[lead:]
            if l and sum(n["beats"] for n in joined[-1]) < 4:
                joined[-1], l = joined[-1] + l, []
        if l:
            joined.append(l)
    lines = joined
    if not lines:
        return None
    return {"title": title, "bpm": max(40, min(240, bpm)), "found": found, "lines": [{"notes": l} for l in lines]}


def plain(text: str) -> str:
    return " ".join("".join(c for c in text.lower() if c.isalnum() or c == " ").split())


def close(wanted: str, title: str) -> bool:
    """Whether a page's title names the song asked: near enough (the app's own 0.8), or the name whole within it."""
    a, b = plain(wanted), plain(re.sub(r"\s*\([^)]*\)\s*$", "", title))
    return bool(a and b) and (difflib.SequenceMatcher(None, a, b).ratio() >= 0.8
                              or (len(a) > 6 and f" {a} " in f" {b} ") or (len(b) > 6 and f" {b} " in f" {a} "))


def find(wanted: str, timeout: float = 3.0, deadline: float | None = None,
         known_free: bool = False, links: dict | None = None) -> tuple[dict | None, str]:
    """The song `wanted` names, from the Wikipedia article on it, or None and why. Each request waits at most
    `timeout`, and none starts or runs past `deadline` (monotonic) when one is given. `known_free`: MusicBrainz shows
    the song free to sing (`names.py`), which counts only when the article gives no year of its own (`free`). `links`, when
    given, gets the article's other editions ({language: title}) under "pages" and whether it shows the song free
    under "free", for `others`."""

    def wait() -> float:
        if deadline is None:
            return timeout
        left = deadline - time.monotonic()
        if left < 0.3:
            raise TimeoutError("out of time")
        return min(timeout, left)

    hits = get({"action": "query", "list": "search", "srsearch": f"{wanted} song", "srlimit": 2}, wait())
    for hit in hits.get("query", {}).get("search", []):
        page = get({"action": "parse", "page": hit["title"], "prop": "wikitext|categories|langlinks",
                    "redirects": 1}, wait())
        parse = page.get("parse") or {}
        text = parse.get("wikitext") or ""
        categories = [c.get("category", "") for c in parse.get("categories", [])]
        if links is not None and "pages" not in links and close(wanted, parse.get("title") or hit["title"]):
            links["pages"] = {l["lang"]: l["title"] for l in parse.get("langlinks", []) if l.get("title")}
            links["free"] = free(text, categories, known_free)
            links["title"] = parse.get("title") or hit["title"]
        blocks = re.findall(r"<score[^>]*>(.*?)</score>", text, re.S)
        if not blocks:
            continue
        if not free(text, categories, known_free):
            return None, "that song isn't free to sing"
        for block in blocks:
            song = song_of(block, parse.get("title") or hit["title"])
            if song:
                return song, "found"
    return None, "no tune with words found for it"


# Other editions whose article on an English song often carries its tune with the English words (seen 30 Dec: Simple
# English, French, Swedish and Spanish for Old MacDonald, Japanese and Chinese for Yankee Doodle, Simple English and
# Italian for The Wheels on the Bus, German and Afrikaans for Amazing Grace), in the order they are tried.
EDITIONS_MOST = 4  # editions asked at most: one request each
EDITIONS = ("simple", "fr", "ja", "de", "sv", "zh", "it", "es", "pt", "af", "nl", "yue", "ko")


def others(links: dict, deadline: float) -> tuple[dict | None, str]:
    """The song from another edition of Wikipedia's article on it (`find`'s `links`): the first `<score>` there with
    English words under its tune. Only when the English article shows the song free (or MusicBrainz did); one
    request an edition, the first EDITIONS_MOST that have the article, none past `deadline`."""
    if not links.get("pages"):
        return None, "no tune with words found for it"
    if not links.get("free"):
        return None, "that song isn't free to sing"
    for lang in [lang for lang in EDITIONS if links["pages"].get(lang)][:EDITIONS_MOST]:
        title = links["pages"][lang]
        left = deadline - time.monotonic()
        if left < 0.5:
            raise TimeoutError("out of time")
        url = f"https://{lang}.wikipedia.org/w/api.php?" + urllib.parse.urlencode(
            {"action": "parse", "page": title, "prop": "wikitext", "redirects": 1, "format": "json", "formatversion": 2})
        with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": AGENT}), timeout=min(3.0, left)) as r:
            text = (json.load(r).get("parse") or {}).get("wikitext") or ""
        for block in re.findall(r"<score[^>]*>(.*?)</score>", text, re.S):
            song = song_of(block, links.get("title") or title)
            if song:
                return dict(song, found=f"wikipedia-{lang}"), "found"
    return None, "no tune with words found for it"
