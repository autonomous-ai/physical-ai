"""More places a song not among its own is looked up by name, after Wikipedia (`wiki.py`), each giving the tune with its
words under it, one syllable a note, in a form read here:

- `sister(name, deadline)`: English Wikisource (old songbooks, all public domain by its policy) and Wikibooks' Songbook
  (free-licensed pages), searched for a page by that name with a LilyPond `<score>` that has words, read as
  `wiki.song_of` reads Wikipedia's. A Wikibooks page is taken only when MusicBrainz already dates the song before 1930
  (`known_free`) or the page shows it free to sing as `wiki.free` asks of an article (a category of traditional,
  folk or nursery songs, its first lines say so, or its score's composer is "trad.").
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


def plain(text: str) -> str:
    return " ".join("".join(c for c in text.lower() if c.isalnum() or c == " ").split())


def close(wanted: str, title: str) -> bool:
    """Whether a page's title names the song asked: near enough (the app's own 0.8), or the name whole within it."""
    a, b = plain(wanted), plain(title)
    return bool(a and b) and (difflib.SequenceMatcher(None, a, b).ratio() >= 0.8
                              or (len(a) > 6 and f" {a} " in f" {b} ") or (len(b) > 6 and f" {b} " in f" {a} "))


SISTERS = (("wikisource", "https://en.wikisource.org/w/api.php"), ("wikibooks", "https://en.wikibooks.org/w/api.php"))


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
            lead = re.sub(r"<score.*?</score>", "", text, flags=re.S)[:3000]
            if site == "wikibooks" and not (known_free or wiki.free(text, categories)
                                            or wiki.FREE_CATEGORIES.search(lead)
                                            or re.search(r'composer\s*=\s*"trad', text, re.I)):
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
        for file, title in re.findall(r"new_window\('Lyrics/([^'/]+)\.html'\)\">([^<]+)</a>", page):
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
