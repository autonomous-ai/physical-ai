"""More places a song not among its own is looked up by name, after Wikipedia (`wiki.py`), each giving the tune with its
words under it, one syllable a note, in a form read here:

- `sister(name, deadline)`: English Wikisource (old songbooks, all public domain by its policy) and Wikibooks' Songbook
  (free-licensed pages), searched for a page by that name with a LilyPond `<score>` that has words, read as
  `wiki.song_of` reads Wikipedia's. A Wikibooks page is taken only when it shows the song free to sing as `wiki.free` asks of an
  article: the latest year it gives before 1930, or with no year a sign of age (a category of traditional, folk or
  nursery songs among its categories or category links, its score's composer is "trad.", or MusicBrainz's `known_free`).
- `hymnal(name, deadline)`: the Open Hymnal Project (openhymnal.org, public-domain hymns and carols), one ABC file a
  hymn with its words (`abc.py`), found by its title in the site's index (kept while the app runs) and taken only
  when its own copyright line says public domain.

Each returns (song or None, why). No request starts or runs past `deadline` (monotonic); one request at a time."""

import difflib
import gzip
import html
import json
import re
import time
import urllib.parse
import urllib.request

from sing import abc, wiki

AGENT = "lamp-sing/0.1 (+https://github.com/autonomous-ai/physical-ai)"
NOT_FOUND = "no tune with words found for it"


def fetch(url: str, deadline: float, timeout: float = 4.0) -> bytes:
    left = deadline - time.monotonic()
    if left < 0.3:
        raise TimeoutError("out of time")
    request = urllib.request.Request(url, headers={"User-Agent": AGENT, "Accept-Encoding": "gzip"})
    with urllib.request.urlopen(request, timeout=min(timeout, left)) as r:
        data = r.read()
        return gzip.decompress(data) if r.headers.get("Content-Encoding") == "gzip" else data


plain, close = wiki.plain, wiki.close


SISTERS = (("wikisource", "https://en.wikisource.org/w/api.php"), ("wikibooks", "https://en.wikibooks.org/w/api.php"),
            # the German Wikibooks' songbook (Liederbuch) has English folk songs too, words and tune in LilyPond
            ("wikibooks-de", "https://de.wikibooks.org/w/api.php"))


def sister(wanted: str, deadline: float, known_free: bool = False) -> tuple[dict | None, str]:
    why = NOT_FOUND
    for site, api in SISTERS:
        def get(params: dict) -> dict:
            url = api + "?" + urllib.parse.urlencode({**params, "format": "json", "formatversion": 2})
            return json.loads(fetch(url, deadline))

        hits = get({"action": "query", "list": "search", "srnamespace": 0, "srlimit": 3,
                    "srsearch": f"{wanted} insource:/addlyrics|lyricsto|lyricmode/"})
        for hit in hits.get("query", {}).get("search", []):
            if not close(wanted, hit["title"].rsplit("/", 1)[-1]):
                continue
            parse = get({"action": "parse", "page": hit["title"], "prop": "wikitext|categories",
                         "redirects": 1}).get("parse") or {}
            text = parse.get("wikitext") or ""
            categories = [c.get("category", "") for c in parse.get("categories", [])]
            # the page's own category links count as its categories (a word in its text does not)
            categories += re.findall(r"\[\[\s*(?:Category|Kategorie)\s*:\s*([^\]|]+)", text, re.I)
            sign = bool(known_free or re.search(r'(?:composer|poet)\s*=\s*"trad', text, re.I))
            if site != "wikisource" and not wiki.free(text, categories, sign):
                why = "that song isn't free to sing"
                continue
            for block in re.findall(r"<score[^>]*>(.*?)</score>", text, re.S):
                song = wiki.song_of(block, hit["title"].rsplit("/", 1)[-1])
                if song:
                    return dict(song, found=site), "found"
    return None, why


HYMNAL = "https://openhymnal.org/"
_hymns: list[tuple[str, str]] = []  # its index, (title, file name), kept while it runs


def hymnal(wanted: str, deadline: float) -> tuple[dict | None, str]:
    if not _hymns:  # the index of every hymn by title (genindex.html, about 50 kB sent, 2 to 3 s)
        page = fetch(HYMNAL + "genindex.html", deadline, timeout=6.0).decode("utf-8", "replace")
        for file, title in re.findall(r"Lyrics/([^'\"/]+)\.html['\")]*>([^<]+)</a>", page):
            _hymns.append((html.unescape(title), file))
    names = {plain(title): file for title, file in _hymns}
    hit = difflib.get_close_matches(plain(wanted), list(names), n=1, cutoff=0.8)
    if not hit:
        return None, NOT_FOUND
    text = fetch(f"{HYMNAL}Abc/{names[hit[0]]}.abc", deadline).decode("utf-8", "replace")
    if not re.search(r"^C:.*copyright:\s*public domain", text, re.M | re.I):
        return None, "that song isn't free to sing"
    title = next((t for t, f in _hymns if f == names[hit[0]]), wanted)
    song = abc.song_of(text, title)
    return (song, "found") if song else (None, NOT_FOUND)


# John Chambers' ABC collection (trillian.mit.edu/~jc/music/abc/, open to robots there but for its search scripts):
# thousands of tunes in folders a kind each, a song with its words under the tune named with a "w" after its key
# (`Danny_Boy_Fw.abc`, `We_Wish_You_a_Merry_Christmas-G-16-wW.abc`). Its search is a script robots are kept from, so
# a folder's listing is read instead (1 to 65 kB each), the folders of songs in turn, each kept while it runs.
JC = "https://trillian.mit.edu/~jc/music/abc/"
JC_FOLDERS = ("song/", "xmas/song/", "Ireland/song/", "xmas/", "hymn/", "anthem/", "Scotland/song/", "England/song/")
_jc: dict[str, list[tuple[str, str, bool]]] = {}  # folder: [(title, file, has words)], kept while it runs
CODE = re.compile(r"^(?:[A-G](?:b|s)?m?)?[wW]*$|^\d+V?$")  # a key and words marks (`Fw`, `GWw`), a part count


def jc_title(file: str) -> tuple[str, bool]:
    """A file's title and whether its name marks words under the tune: `DannyBoy_Fw.abc` is ("Danny Boy", True)."""
    stem = file[:-4]
    title, _, rest = stem.partition("-")  # Title-Key-bars-verses
    title = re.sub(r"(?<=[a-z])(?=[A-Z])|(?<=^O)(?=[A-Z][a-z])", " ", title).replace("_", " ").split()
    codes = rest.split("-")
    while len(title) > 1 and CODE.match(title[-1]):
        codes.insert(0, title.pop())
    return " ".join(title), any("w" in c for c in codes if CODE.match(c) or re.fullmatch(r"\d*w\w*", c))


def jc(wanted: str, deadline: float, known_free: bool = False) -> tuple[dict | None, str]:
    why = NOT_FOUND
    for folder in JC_FOLDERS:
        if folder not in _jc:
            page = fetch(JC + folder, deadline).decode("utf-8", "replace")
            _jc[folder] = [(*jc_title(f), f) for f in dict.fromkeys(re.findall(r'href="([\w,.\-]+\.abc)"', page))]
        hits = [(title, f) for title, words, f in _jc[folder] if words and close(wanted, title)
                and difflib.SequenceMatcher(None, plain(wanted), plain(title)).ratio() >= 0.8]
        for title, file in hits[:2]:
            text = fetch(JC + folder + file, deadline).decode("utf-8", "replace")
            # free: its writers' (C:) latest year before 1930; with no year, MusicBrainz said so or its writer (C:)
            # or origin (O:) is traditional
            head = text.split("\nK:", 1)[0]
            writers = " ".join(re.findall(r"^C:(.*)$", head, re.M))
            years = [int(y) for y in re.findall(r"\b(1[5-9]\d\d|20\d\d)\b", writers)]
            trad = bool(re.search(r"^[CO]:.*\btrad", head, re.M | re.I))
            if not (max(years) < wiki.FREE_BEFORE if years else known_free or trad):
                why = "that song isn't free to sing"
                continue
            song = abc.song_of(text, title)
            if song:
                return dict(song, found="jc-abc"), "found"
    return None, why
