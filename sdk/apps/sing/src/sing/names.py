"""The song a spoken name means, from MusicBrainz (https://musicbrainz.org/doc/MusicBrainz_API): its title as written,
the latest of its writers' years known, and whether that shows it free to sing.

`resolve(wanted, timeout)` searches MusicBrainz's works for the name, keeps those whose title or alias is the name
asked (near enough), takes the most recorded of them, and when time is left looks it up once for its writers'
relations (composer, lyricist, writer, librettist), whose dates give the year: the latest of them, since a tune
of 1893 with words of 1955 is protected by its words. Free is True when that year is before
1930 (the same line as `wiki.FREE_BEFORE`), False when it is 1930 or later (a modern work, likely still protected),
None when no date is known or when a work of that name is a traditional song. The writers' deaths are not looked up:
one more request each would not fit the time. MusicBrainz asks for a named client and at most one request a second;
both are kept here."""

import difflib
import json
import re
import threading
import time
import urllib.parse
import urllib.request

API = "https://musicbrainz.org/ws/2"
AGENT = "lamp-sing/0.1 ( https://github.com/autonomous-ai/physical-ai )"
FREE_BEFORE = 1930
WRITERS = ("composer", "lyricist", "writer", "librettist")
# MusicBrainz's special-purpose artist "[traditional]": a work it wrote is a traditional song.
TRADITIONAL = "9be7f096-97ec-4615-8957-8d40b5dcbc41"
_lock = threading.Lock()
_last = [0.0]  # when the last request went, monotonic: at most one a second


def _get(path: str, params: dict, deadline: float) -> dict | None:
    """One request, sent no sooner than a second after the last one and only if it can end before `deadline`."""
    with _lock:
        start = max(time.monotonic(), _last[0] + 1.0)
        if deadline - start < 0.2:
            return None
        time.sleep(max(0.0, start - time.monotonic()))
        _last[0] = time.monotonic()
    url = f"{API}/{path}?" + urllib.parse.urlencode({**params, "fmt": "json"})
    request = urllib.request.Request(url, headers={"User-Agent": AGENT, "Accept": "application/json"})
    try:
        with urllib.request.urlopen(request, timeout=max(0.1, deadline - time.monotonic())) as r:
            return json.load(r)
    except Exception:  # busy (503), slow or unreachable: no answer
        return None


def _year(work: dict) -> int | None:
    """The latest year among the writers' relations: the last part written decides whether the whole is free."""
    years = [int(m.group(0)) for r in work.get("relations", []) if r.get("type") in WRITERS
             for d in (r.get("begin"), r.get("end")) if d and (m := re.match(r"\d{4}", d))]
    return max(years) if years else None


def _plain(text: str) -> str:
    return " ".join("".join(c for c in text.lower() if c.isalnum() or c == " ").split())


def _close(work: dict, wanted: str) -> bool:
    """Whether the work goes by the name asked: its title or an alias near enough (the app's own match, 0.8)."""
    names = [work.get("title") or "", *(a.get("name") or "" for a in work.get("aliases") or [])]
    return bool(difflib.get_close_matches(_plain(wanted), [_plain(n) for n in names], n=1, cutoff=0.8))


def _resolve(wanted: str, deadline: float) -> dict | None:
    found = _get("work", {"query": wanted, "limit": 5}, deadline)
    works = [w for w in (found or {}).get("works") or [] if _close(w, wanted)]
    if not works:
        return None
    # Of the works by that name, the one most recorded and written about: the one people mean.
    work = max(works, key=lambda w: (len(w.get("relations") or []), w.get("score", 0)))
    year = _year(work)
    if year is None and work.get("id"):
        whole = _get(f"work/{work['id']}", {"inc": "artist-rels"}, deadline)
        year = _year(whole or {})
    free = None if year is None else year < FREE_BEFORE
    # A name a traditional song also goes by is not called protected for another work's date.
    if free is False and any(r.get("artist", {}).get("id") == TRADITIONAL
                             for w in works for r in w.get("relations") or []):
        free = None
    return {"title": work.get("title") or wanted, "year": year, "free": free}


def resolve(wanted: str, timeout: float = 1.5) -> dict | None:
    """{title, year, free} for the work `wanted` names, or None when MusicBrainz gives none within `timeout` (a
    hard bound: the requests go on in a thread of their own and their late answer is dropped)."""
    deadline = time.monotonic() + timeout
    out: list = []
    worker = threading.Thread(target=lambda: out.append(_resolve(wanted, deadline)), daemon=True)
    worker.start()
    worker.join(max(0.0, deadline - time.monotonic()))
    return out[0] if out else None
