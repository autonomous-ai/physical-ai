"""Sing: the lamp sings a short song when asked, through its own speaker.

Three tools for the model (`tools.json`): `sing` sings one of the songs in `songs/` (all public domain) by its name,
or a random one, and which part: the whole song, its chorus or verse, or its first or last lines; `sing_own` sings a
short song the model makes up on any theme, its words alone, the tune made here (`compose`); `stop_singing` stops.
The answer goes back at once (a call must be answered within 4.5 s). The song is then queued at the singing server
whole, its stream is cut into one clip per line, and each clip is kept on the lamp (`sound.upload`) and played
(`sound`) while the next one comes, so the first sound comes once the first line is sung (about 2.5 s). A stream of
its own (`speaker.stream`) is refused on brain-v3, so clips it is.

It stops at a touch on the head, at `stop_singing`, at a line the lamp cut short (its own stop: each `sound`'s `done`
says `cut_short` or `dropped`), or when the song ends. Looking a song up, queueing it and singing it are one task
(`Singer`), so a stop holds from the moment it comes, a look-up under way too. A stop cancels the song at the server,
so the lines not yet sung are not paid for.

Where it sings (`ROUTE`): the Autonomous AI relay with the lamp's own key, or the singing server itself as first
tried. Its address, key and voice come from the unit's environment (`entry.env`, on the lamp only), never from this
package."""

import asyncio
import difflib
import json
import math
import os
import sys
import threading
import time
import urllib.error
import urllib.request
import uuid
from pathlib import Path

RATE = 24_000
WRITE_BYTES = 4_800  # 100 ms of the stream read at a time
STEPS = int(os.environ.get("SING_STEPS", "32"))  # the server's steps: fewer is faster and rougher; 32 is its own
# The key: the server fits the song to the voice unless `SING_TRANSPOSE` names semitones. The notes as written
# (C4 to A4) were too high for this voice, heard at the test lamp, 30 Dec.
TRANSPOSE = os.environ.get("SING_TRANSPOSE", "")
# Where it sings. `relay` (the default): the Autonomous AI relay's singing, with the lamp's own key
# (`SING_RELAY_API`, `SING_RELAY_KEY`). `direct`, kept as it was first tried: the singing server itself, with a key
# of its own (`SING_API`, `SING_KEY`). The paths after the base are the same on both.
ROUTE = os.environ.get("SING_ROUTE", "relay")
if ROUTE == "direct":
    API, KEY = os.environ.get("SING_API", ""), os.environ.get("SING_KEY", "")
else:
    API = os.environ.get("SING_RELAY_API", "https://campaign-api.autonomous.ai/api/v1/ai/v1/singing")
    KEY = os.environ.get("SING_RELAY_KEY", "")
# The sung voice; with none set, the first the server lists.
VOICE = os.environ.get("SING_VOICE", "")
SONGS = Path(__file__).with_name("songs")
PARTS = ("whole", "chorus", "verse", "first_lines", "last_lines")


def log(line: str) -> None:
    print(f"sing: {line}", file=sys.stderr, flush=True)


# The owner's own songs, converted from sheets they have the rights to; on the lamp only, never in git.
MINE = Path(os.environ.get("SING_MINE", "/var/lib/pai-apps/sing/mine"))


CACHE_MOST = 200  # songs found kept on the lamp, the newest


def cache_dir() -> Path | None:
    """Where songs found are kept through restarts: `found/` in the unit's own state folder, which systemd names in
    `STATE_DIRECTORY` (`StateDirectory=paiapp-%i`, docs/apps.md "On the lamp"); None (no cache) without it."""
    state = os.environ.get("STATE_DIRECTORY", "").split(":")[0]
    return Path(state) / "found" if state else None


def cached() -> list[Path]:
    """The cache's song files, newest first, at most CACHE_MOST."""
    folder = cache_dir()
    try:
        paths = sorted(folder.glob("[!.]*.json"), key=lambda p: p.stat().st_mtime, reverse=True) if folder else []
    except OSError:
        return []
    return paths[:CACHE_MOST]


def catalog() -> dict:
    """The songs it has: its own, the owner's, then those found before (the cache); a file that can't be read is
    left out and said."""
    songs = {}
    for folder in (SONGS, MINE, None):
        try:
            paths = sorted(folder.glob("[!.]*.json")) if folder else cached()[::-1]
        except OSError:
            continue
        for path in paths:
            try:
                song = json.loads(path.read_text())
                if song.get("title") and song.get("lines") and song.get("bpm"):
                    songs[path.stem] = song
            except (OSError, ValueError, AttributeError):
                log(f"a song file can't be read: {path.name}")
    return songs


def plain(text: str) -> str:
    return " ".join("".join(c for c in text.lower() if c.isalnum() or c == " ").split())


def find(songs: dict, name: str) -> str | None:
    """The catalog song a name means: its title, file name or another name it goes by, near enough."""
    names = {}
    for key, song in songs.items():
        for alias in [song.get("title", ""), key.replace("-", " "), *song.get("also", [])]:
            names[plain(alias)] = key
    hit = difflib.get_close_matches(plain(name), list(names), n=1, cutoff=0.8)
    return names[hit[0]] if hit else None


def syllables(word: str) -> int:
    """About how many syllables a written English word has: its groups of vowels, a silent final e left out."""
    w = "".join(c for c in word.lower() if c.isalpha())
    if not w:
        return 0
    groups, before = 0, False
    for c in w:
        vowel = c in "aeiouy"
        groups += vowel and not before
        before = vowel
    if w.endswith("e") and not w.endswith(("le", "ee")) and groups > 1:
        groups -= 1
    return max(1, groups)


# The tune's notes: C major's five-note scale over an octave and a bit, so any two sound well together.
SCALE = ["C4", "D4", "E4", "G4", "A4", "C5", "D5"]


def compose(lines: list[str], seed: str) -> list:
    """A tune for words alone: one note a syllable, a line that rises and falls back, quavers and crotchets, and a
    long last note that comes home (the scale's C, or G at the end of an odd line), so it sounds like a phrase."""
    import random

    rng = random.Random(seed)
    tune = []
    for n, text in enumerate(lines):
        words = [w for w in text.replace("-", " ").split() if any(c.isalpha() for c in w)]
        notes = []
        step = rng.choice([1, 2, 2, 3])
        count = sum(syllables(w) for w in words) or 1
        at = 0
        for w in words:
            word = "".join(c for c in w if c.isalpha() or c == "'")
            for i in range(syllables(w)):
                # rise to the middle of the line, then fall back
                arc = round(4 * (1 - abs(2 * at / max(1, count - 1) - 1))) if count > 1 else 2
                step = max(0, min(len(SCALE) - 1, arc + rng.choice([-1, 0, 0, 1])))
                beats = rng.choice([0.5, 0.5, 1, 1])
                note = {"word": word, "pitch": SCALE[step], "beats": beats}
                if i:
                    note["continue"] = True
                notes.append(note)
                at += 1
        if not notes:
            continue
        notes[-1]["pitch"] = "C4" if n % 2 else "G4"
        notes[-1]["beats"] = 2
        tune.append({"notes": notes})
    if tune:
        tune[-1]["notes"][-1]["pitch"] = "C4"
    return tune


def parse_score(text: str) -> list:
    """A song the model wrote, line by line ('/' between lines): a line of notes as word:pitch:beats (a word of
    several syllables written syl-la-ble with a pitch and a beat each, `dia-mond:F4,F4:1,1`), or a line of words
    alone, which gets a tune of its own (`compose`)."""
    lines = []
    for spec in [part.strip() for part in text.split("/") if part.strip()]:
        tokens = spec.split()
        if not all(token.count(":") == 2 for token in tokens):
            lines.extend(compose([spec], seed=spec))
            continue
        notes = []
        for token in tokens:
            word, pitches, beats = token.split(":")
            pitches, parts = pitches.split(","), word.split("-")
            try:
                beats = [float(b) for b in beats.split(",")]
            except ValueError:
                beats = []
            # a beat is a length the server sings: more than nothing and at most two bars
            if not len(parts) == len(pitches) == len(beats) or not all(0 < b <= 8 for b in beats):
                lines.extend(compose([spec.replace(":", " ")], seed=spec))
                notes = []
                break
            whole = "".join(parts)
            for i, (pitch, beat) in enumerate(zip(pitches, beats)):
                note = {"word": whole, "pitch": pitch, "beats": beat}
                if i:
                    note["continue"] = True
                notes.append(note)
        if notes:
            lines.append({"notes": notes})
    if not lines:
        raise ValueError("no words")
    return lines


def pick(lines: list, part: str, count: int | None) -> tuple[list, str | None]:
    """The lines of `part`, or why there are none."""
    if part in ("chorus", "verse"):
        first = next((i for i, line in enumerate(lines) if line.get("part", "verse") == part), None)
        if first is None:
            return [], f"this song has no {part}"
        run = []
        for line in lines[first:]:
            if line.get("part", "verse") != part:
                break
            run.append(line)
        return run, None
    if part == "first_lines":
        return lines[: max(1, count or 2)], None
    if part == "last_lines":
        return lines[-max(1, count or 2):], None
    return lines, None


LONGEST_LINE_S = 28.0  # a clip is at most 30 s on the lamp


def fitted(lines: list, bpm: int) -> tuple[list, int]:
    """The lines and a tempo at which each line is at most LONGEST_LINE_S: a quicker tempo first, up to the server's
    300, then a line too long even so split in two, and again."""
    beats = lambda line: sum(n["beats"] for n in line["notes"])
    longest = max(beats(line) for line in lines)
    need = math.ceil(longest * 60 / LONGEST_LINE_S)
    bpm = min(300, max(20, bpm, need if need > bpm else bpm))
    out, todo = [], list(lines)
    while todo:
        line = todo.pop(0)
        if beats(line) * 60 / bpm <= LONGEST_LINE_S or len(line["notes"]) < 2:
            out.append(line)
            continue
        half = len(line["notes"]) // 2
        first, second = dict(line, notes=line["notes"][:half]), dict(line, notes=line["notes"][half:])
        if second["notes"][0].get("continue"):  # a word's own notes stay with its first
            second["notes"][0] = {k: v for k, v in second["notes"][0].items() if k != "continue"}
        todo[:0] = [first, second]
    return out, bpm


# Songs found on Wikipedia while it runs, by their file-like key: found once, sung again at once.
FOUND: dict = {}
# What `score_of` says of a name that is none of its songs: to be looked up.
LOOK_UP = "look it up"
LOOKUP_S = 9.0  # the whole lookup: MusicBrainz's name, then the free sources (`look_up`)
NAMES_S = 1.5  # MusicBrainz's part of it


def keep(song: dict, wanted: str) -> str:
    """Keep a song found under its `found-<title>` key, with the name it was asked by among its `also`: in FOUND, and
    in the cache when there is one (a write that fails is said, and the song is kept in FOUND alone). The cache
    keeps the newest CACHE_MOST."""
    key = "found-" + plain(song["title"]).replace(" ", "-")[:80]
    folder = cache_dir()
    before = FOUND.get(key)
    if before is None and folder is not None:
        try:  # found before the last restart: its names are kept too
            before = json.loads((folder / f"{key}.json").read_text())
        except (OSError, ValueError):
            pass
    also = sorted({*(before or {}).get("also", []), *song.get("also", []), plain(wanted)} - {""})
    FOUND[key] = song = dict(song, also=also)
    if folder is None:
        return key
    try:
        folder.mkdir(parents=True, exist_ok=True)
        part = folder / f".{key}.part"
        part.write_text(json.dumps(song))
        part.replace(folder / f"{key}.json")
        for old in sorted(folder.glob("[!.]*.json"), key=lambda p: p.stat().st_mtime, reverse=True)[CACHE_MOST:]:
            old.unlink(missing_ok=True)
    except OSError as error:
        log(f"cache: {type(error).__name__}")
    return key


TITLE_SKIP = {"the", "a", "an", "of", "in", "on", "to", "and", "is", "o", "oh", "ye", "go", "had", "my", "be"}


def sings_its_title(song: dict, names: list[str]) -> bool:
    """Whether a found song's words carry the name asked (any of `names`): a song of the same name and other words
    (a 1919 "Jingle Bells" of "Santa Claus is coming soon") is not the one asked. The name's words, less the small
    ones, must be among the sung words (by their first four letters): all of them for a name of one or two such
    words, half for a longer one."""
    sung = {w[:4] for line in song["lines"] for n in line["notes"] if not n.get("continue")
            for w in plain(n.get("word", "")).split()}
    for name in names:
        words = [w for w in plain(name).split() if w not in TITLE_SKIP] or plain(name).split()
        have = sum(w[:4] in sung for w in words)
        if words and have >= (len(words) if len(words) <= 2 else (len(words) + 1) // 2):
            return True
    return False


def look_up(wanted: str, tell=None) -> tuple[dict | None, str, dict | None]:
    """The song a name means, not among its own: (the song or None, what came of it, MusicBrainz's answer or None).
    MusicBrainz first (`names.resolve`) for the title it is written under and its year: a work it dates 1930 or
    later is not fetched ("protected"). Then its own songs by that title or the name as said ("have"), then the free
    sources by that title and then the name as said ("found"), in four lanes at once, each asking its sources in
    turn: English Wikipedia (`wiki.find`) then Wikisource and Wikibooks (`sources.sister`); the English article's
    other editions (`wiki.others`, once `wiki.find` has named them); the Open Hymnal (`sources.hymnal`); John
    Chambers' ABC collection (`sources.jc`). The first song found whose words carry the name asked (`sings_its_title`) is taken.
    `tell(stage, title)`, when given, hears where the search is, so the lamp says it aloud rather than going quiet:
    `"sources"` as the free sources are asked (with the title MusicBrainz gave, or the name as said), and `"empty"` the
    first time a source comes back without the song while others still look."""
    import queue as queues

    from sing import names, sources, wiki

    deadline = time.monotonic() + LOOKUP_S
    try:
        resolved = names.resolve(wanted, NAMES_S)
    except Exception as error:
        log(f"names: {type(error).__name__}")
        resolved = None
    if resolved and resolved["free"] is False:
        return None, "protected", resolved
    queries = [resolved["title"]] if resolved else []
    if plain(wanted) not in [plain(q) for q in queries]:
        queries.append(wanted)
    songs = {**catalog(), **FOUND}
    for query in queries:
        key = find(songs, query)
        if key:
            return songs[key], "have", resolved
    known_free = bool(resolved and resolved["free"])
    not_found = "no tune with words found for it"
    links: dict = {}  # the English article's other editions, from `wiki.find`, for `wiki.others`
    linked = threading.Event()

    def english(query: str) -> tuple[dict | None, str]:
        try:
            return wiki.find(query, 4.0, deadline, known_free=known_free, links=links)
        finally:
            if query == queries[-1]:
                linked.set()

    def editions(query: str) -> tuple[dict | None, str]:
        if query != queries[-1] or not linked.wait(max(0.0, deadline - time.monotonic())):
            return None, not_found
        return wiki.others(links, deadline)

    lanes = [[("wikipedia", english), ("wikisource/wikibooks", lambda q: sources.sister(q, deadline, known_free))],
             [("wikipedia-others", editions)],
             [("openhymnal", lambda q: sources.hymnal(q, deadline))],
             [("jc-abc", lambda q: sources.jc(q, deadline, known_free))]]
    done: queues.Queue = queues.Queue()
    stop = threading.Event()

    def run(lane: list) -> None:
        why = not_found
        for source, finder in lane:
            for query in queries:
                if stop.is_set():
                    done.put((None, why))
                    return
                try:
                    song, said = finder(query)
                except Exception as error:  # a source slow, down or changed: the next is asked, while time is left
                    log(f"{source}: {type(error).__name__} {getattr(error, 'code', '')}".rstrip())
                    if deadline - time.monotonic() < 0.3:
                        done.put((None, why))
                        return
                    break
                if song and sings_its_title(song, [wanted, *queries]):
                    done.put((song, "found"))
                    return
                if song:
                    log(f"{source}: another song of that name, left")
                elif said != not_found:  # a page said it isn't free: kept as the answer unless another source has it
                    why = said
                    break
        done.put((None, why))

    if tell:
        tell("sources", queries[0])
    for lane in lanes:
        threading.Thread(target=run, args=(lane,), daemon=True).start()
    why = not_found
    for left in range(len(lanes) - 1, -1, -1):
        try:
            song, said = done.get(timeout=max(0.0, deadline - time.monotonic()) + 0.5)
        except queues.Empty:
            break
        if song:
            stop.set()
            return song, "found", resolved
        if said != not_found:
            why = said
        if tell and left == len(lanes) - 1 and left:  # the first empty answer, others still looking
            tell("empty", None)
    stop.set()
    return None, why, resolved


def score_of(args: dict) -> tuple[dict | None, str]:
    """The score to sing and its title, or None and why not (told to the model in a line)."""
    part = args.get("part") or "whole"
    if part not in PARTS:
        part = "whole"
    written = " / ".join(str(args[k]) for k in ("l1", "l2", "l3", "l4") if args.get(k))
    if written:
        try:
            lines = parse_score(written)
        except ValueError as error:
            return None, f"the score can't be read: {error}"
        title, bpm = str(args.get("title") or "a new song")[:60], int(args.get("bpm") or 100)
    else:
        songs = {**catalog(), **FOUND}
        if not songs:
            return None, "no songs on this lamp"
        name = str(args.get("song") or "").strip()
        key = find(songs, name) if name else sorted(songs)[int(time.time()) % len(songs)]
        if key is None:
            return None, LOOK_UP
        song = songs[key]
        lines, title, bpm = song["lines"], song["title"], song["bpm"]
    chosen, why = pick(lines, part, args.get("lines"))
    if why:
        return None, why
    chosen, bpm = fitted(chosen, min(300, max(20, int(bpm))))
    return {"title": title, "bpm": bpm, "lines": [{"notes": line["notes"]} for line in chosen]}, title


def request(method: str, path: str, body: dict | None = None, timeout: float = 120):
    headers = {"Authorization": f"Bearer {KEY}", "User-Agent": "lamp-sing/0.1"}
    data = None
    if body is not None:
        data = json.dumps(body).encode()
        headers["Content-Type"] = "application/json"
        headers["Idempotency-Key"] = uuid.uuid4().hex
    return urllib.request.urlopen(urllib.request.Request(API + path, data=data, headers=headers, method=method),
                                  timeout=timeout)


def queue(score: dict) -> dict:
    """Queue `score` at the server, in a few seconds or an error: before the call is answered, so a refusal (the
    month's seconds used up, the server down) is the call's answer."""
    body = {"voice": VOICE, "score": score, "steps": STEPS, **({"transpose": int(TRANSPOSE)} if TRANSPOSE else {})}
    return json.load(request("POST", "/v1/songs", body, timeout=3.5))


def cancel(song_id: str) -> None:
    """Cancel a song at the server, so its lines not yet sung are not paid for. One already done can't be."""
    try:
        request("DELETE", f"/v1/songs/{song_id}", timeout=10).read()
    except Exception as error:
        log(f"cancel: {type(error).__name__}")


class Singer:
    """One song at a time, and all of it one task: looking the song up, queueing it at the server and singing it. A
    stop (`stop_singing`, a hand on the head, a line of it the lamp cut) ends that task whole from the moment it
    comes, whatever stage it is at. Starting or stopping never waits on the server or the lamp: the old task is
    ended at once, and its cancel at the server goes on by itself."""

    def __init__(self, lamp):
        self.lamp = lamp
        self.task: asyncio.Task | None = None
        self.stops = 0  # each stop counts, so a call that queued a song meanwhile knows it was stopped
        self.calls = 0  # each call that asks for a song counts: only the newest one may start its song
        # The request ids of this song's `sound`s still owed their `done`, kept only while `hears_done` (the app's
        # `done` subscription took): without it no line is known to be owed. A stop or a new song clears them, so a
        # `done` lost on the way costs at most one more `lamp.stop()`, which ends nothing that isn't there.
        self.lines: set[int] = set()
        self.hears_done = False
        self.queuing = 0  # songs being queued at the server by a call, not yet started

    def stop(self, why: str) -> bool:
        """End the song, whatever stage it is at: looked up, queued, singing, or its last lines still waiting or
        playing on the lamp after `sing` has sent them all. True when there was something to stop."""
        self.stops += 1
        return self._end(why)

    def _end(self, why: str) -> bool:
        """`stop`'s work, without counting as a stop: a new song ends the last one this way, so a call still
        queueing its song is not told it was stopped (it is told a newer one was asked, by `calls`)."""
        playing, self.lines = bool(self.lines), set()
        task, self.task = self.task, None
        running = task is not None and not task.done()
        if running:
            task.cancel()
        if not (running or playing or self.queuing):
            return False
        log(f"stopped: {why}")
        asyncio.ensure_future(self._quiet())
        return True

    async def _quiet(self) -> None:
        try:  # ends the line that plays now, which this app asked for
            await self.lamp.stop()
        except Exception as error:
            log(f"stop: {type(error).__name__}")

    def start(self, job) -> None:
        """Run `job` (a coroutine: a look-up and its song, or a song queued) as the one song, the last one ended."""
        self._end("a new song")
        self.task = asyncio.ensure_future(job)
        self.task.add_done_callback(self._ended)

    @staticmethod
    def _ended(task: asyncio.Task) -> None:
        """A song's task that failed is said, not lost (a `say` or the cache refused, say)."""
        if not task.cancelled() and task.exception() is not None:
            error = task.exception()
            log(f"the song's task failed: {type(error).__name__}: {error}")

    def on_done(self, event: dict) -> None:
        """A `sound`'s end (`done`: `finished`, `cut_short` or `dropped`, docs/control.md). A line of this song
        that the lamp ended before its end (the lamp's own stop, its talk, a hand) ends the song, rather than the
        next line beginning."""
        if event.get("re") not in self.lines:
            return
        self.lines.discard(event.get("re"))
        if event.get("how") != "finished":
            self.stop(f"a line {event.get('how')}: {event.get('why')}")

    async def play(self, name: str) -> None:
        """Play a clip, its request id kept so its `done` is matched (`on_id` comes before it is sent)."""
        def owe(id_: int) -> None:
            if self.hears_done:
                self.lines.add(id_)
        await self.lamp.request("sound", name=name, on_id=owe)

    async def sing(self, score: dict, song: dict) -> None:
        """Cut the song's stream into one clip per line at the exact sample each line ends (the sung voice keeps
        exact time), bring each within the voice's loudness cap, keep it on the lamp and play it, the next line
        uploaded while this one plays. Any end before the last line cancels the song at the server."""
        t0 = time.monotonic()
        loop = asyncio.get_running_loop()
        lengths = [round(sum(n["beats"] for n in line["notes"]) * 60 / score["bpm"] * RATE) for line in score["lines"]]
        seconds = sum(lengths) / RATE
        clips: asyncio.Queue = asyncio.Queue()
        gone = threading.Event()

        def read() -> None:
            try:
                with request("GET", song["stream"]) as stream:
                    head = b""
                    while b"data" not in head or len(head) < head.index(b"data") + 8:
                        more = stream.read(1024)
                        if not more:
                            break
                        head += more
                    pcm = head[head.index(b"data") + 8:] if b"data" in head else b""
                    for n, length in enumerate(lengths):
                        while len(pcm) < length * 2 and not gone.is_set():
                            more = stream.read(WRITE_BYTES)
                            if not more:
                                break
                            pcm += more
                        line, pcm = pcm[: length * 2], pcm[length * 2:]
                        if gone.is_set() or len(line) < 2 * RATE // 100:  # less than 10 ms: nothing to play
                            break
                        loop.call_soon_threadsafe(clips.put_nowait, (n + 1, wav_of(line)))
            except Exception as error:
                log(f"stream: {type(error).__name__}")
            loop.call_soon_threadsafe(clips.put_nowait, None)

        loop.run_in_executor(None, read)
        sung, next_at, whole = 0.0, 0.0, False
        try:
            while (item := await clips.get()) is not None:
                n, (wav, ms) = item
                name = f"sing-{n % 2}"  # two names in turn: the one playing is never written over
                await self.lamp.upload_sound(name, wav)
                wait = next_at - time.monotonic()
                if wait > 0:
                    await asyncio.sleep(wait)
                # `sound` is played by the voice once its own words are said: no wait of ours
                if n == 1:
                    log(f"first sound at {time.monotonic() - t0:.2f} s")
                await self.play(name)
                next_at = time.monotonic() + ms / 1000 - 0.05
                sung += ms / 1000
            whole = sung >= seconds - 0.1
            wait = next_at - time.monotonic()
            if wait > 0:
                await asyncio.sleep(wait)
        except asyncio.CancelledError:
            raise
        except Exception as error:  # the server or the lamp refused: said in the log, and the rest let go
            log(f"the song ended: {type(error).__name__}")
        finally:
            gone.set()
            if not whole:
                loop.run_in_executor(None, cancel, song["id"])
            log(f"sang {sung:.1f} s of {seconds:.1f} s")


async def queued(score: dict) -> dict:
    """`queue` off the event loop. Ended while the server still answers (a stop), the song it queues is cancelled
    there once its id comes, so nothing stopped is sung or paid for."""
    loop = asyncio.get_running_loop()
    pending = loop.run_in_executor(None, queue, score)
    try:
        return await asyncio.shield(pending)
    except asyncio.CancelledError:
        def drop(done: asyncio.Future) -> None:
            if not done.cancelled() and done.exception() is None:
                loop.run_in_executor(None, cancel, done.result()["id"])
        pending.add_done_callback(drop)
        raise


class App:
    """The app's answers to the lamp: a tool's call (`app.call`), a touch, a sound's end."""

    def __init__(self, lamp):
        self.lamp = lamp
        self.singer = Singer(lamp)

    async def on_call(self, event: dict) -> None:
        call, name, args = event.get("call"), event.get("name"), event.get("args") or {}
        try:
            await self.lamp.answer(call, **await self.answer_of(name, args))
        except Exception as error:  # an answer that can't be sent is the lamp's to time out
            log(f"call: {type(error).__name__}")

    async def answer_of(self, name: str, args: dict) -> dict:
        """The call's answer, as `lamp.answer`'s keywords: `result` or `error`."""
        singer = self.singer
        if name == "stop_singing":
            return {"result": {"stopped": singer.stop("asked")}}
        if name not in ("sing", "sing_own"):
            return {"error": "no such tool"}
        if not (API and KEY and VOICE):
            return {"error": "singing isn't set up on this lamp yet"}
        if name == "sing":  # a name only: what it makes up goes by sing_own
            args = {k: args.get(k) for k in ("song", "part", "lines")}
        elif not any(args.get(k) for k in ("l1", "l2", "l3", "l4")):
            return {"error": "the song's lines go in l1 to l4"}
        score, said = score_of(args)
        if score is not None or said == LOOK_UP:
            singer.calls += 1  # this call is now the newest: one before it is not sung
        mine = singer.calls
        if score is None and said == LOOK_UP:
            singer.start(self.look_up_and_sing(dict(args), mine))
            return {"result": {"looking_up": str(args.get("song"))[:80],
                               "now": "it looks for that song's music, and the lamp's singing voice sings it once found",
                               "your_reply": "a short line that you're looking that song up, such as "
                                             "'Let me find that one, one moment'"}}
        if score is None:
            log("not sung: its reason told")
            return {"error": said[:200]}
        stops = singer.stops
        singer.queuing += 1
        try:
            song = await asyncio.to_thread(queue, score)
        except urllib.error.HTTPError as error:
            log(f"queue: {error.code}")
            why = "this month's singing is used up" if error.code == 402 else "the singing server refused it"
            return {"error": why}
        except Exception as error:
            log(f"queue: {type(error).__name__}")
            return {"error": "the singing server can't be reached now"}
        finally:
            singer.queuing -= 1
        if singer.stops != stops:  # a hand on the head while it was queued: not sung
            asyncio.get_running_loop().run_in_executor(None, cancel, song["id"])
            return {"result": {"stopped": True, "now": "it was stopped before it began"}}
        if singer.calls != mine:  # another song was asked for while this one was queued: that one is sung
            asyncio.get_running_loop().run_in_executor(None, cancel, song["id"])
            return {"result": {"replaced": True, "now": "a newer song was asked for meanwhile, and that one is sung"}}
        log(f"queued {len(score['lines'])} lines")
        singer.start(singer.sing(score, song))
        return {"result": {"singing": said, "lines": len(score["lines"]),
                           "now": "the lamp's singing voice is singing it, words and all, the moment you finish",
                           "your_reply": "a short lead-in, such as 'Let me take a breath... here goes!'"}}

    async def look_up_and_sing(self, args: dict, mine: int) -> None:
        """The song looked up (`look_up`), kept, queued and sung; or a line said when it isn't found or isn't free.
        It runs as the singer's one task, so a stop at any point ends it all (a look-up still running in its thread
        is left to time out and its answer dropped)."""
        lamp = self.lamp
        wanted = str(args.get("song") or "")
        t0 = time.monotonic()
        loop = asyncio.get_running_loop()
        told: list[asyncio.Future] = []
        ended = threading.Event()  # stopped: a stage the look-up's thread tells later is not said

        def said(future: asyncio.Future) -> None:
            if not future.cancelled() and future.exception() is not None:
                log(f"say: {type(future.exception()).__name__}")

        def say_soon(line: str) -> None:  # from the look-up's thread: sent on the loop, in order, none after a stop
            if not ended.is_set():
                told.append(asyncio.ensure_future(lamp.say(line)))
                told[-1].add_done_callback(said)

        def tell(stage: str, title: str | None) -> None:
            line = (f"Looking through my old songbooks for {title}." if stage == "sources"
                    else "Not there... still looking.")
            loop.call_soon_threadsafe(say_soon, line)

        try:
            song, how, resolved = await asyncio.to_thread(look_up, wanted, tell)
        except asyncio.CancelledError:
            ended.set()  # a stage told after this isn't sent; one sent already may still be said
            for future in told:
                future.cancel()
            raise
        except Exception as error:
            song, how, resolved = None, type(error).__name__, None
        year = resolved and resolved.get("year")
        named = "yes" if resolved else "no"
        log(f"looked up in {time.monotonic() - t0:.1f} s: {how} (named: {named}, year {year})")
        if self.singer.calls != mine:  # another song was asked for while this one was looked up: that one is sung
            return
        if how == "protected":
            await lamp.say("That one is still under copyright, so I can't sing it. "
                           "I can make up a song about it instead.")
            return
        if song is None:
            await lamp.say("I couldn't find the music for that one. I can make up a song about it instead.")
            return
        if how == "found":
            keep(song, wanted)
        score, said = score_of({**args, "song": song["title"]})
        if score is None:
            await lamp.say("I found it, but I can't sing that part of it.")
            return
        # Found: said at once, while the server readies the song, so the wait after "let me find that one" isn't
        # a silence. The voice plays the song's first line once this is said (`sound` waits for its words).
        pending = asyncio.ensure_future(queued(score))
        try:
            try:
                if self.singer.calls == mine:  # not for a song a newer ask has put aside already
                    await lamp.say("Found it! Let me take a breath.")
            except asyncio.CancelledError:
                raise
            except Exception as error:
                log(f"say: {type(error).__name__}")
            song_queued = await pending
        except asyncio.CancelledError:
            if not pending.done():
                pending.cancel()  # `queued` cancels at the server what it queued, once its id comes
            elif not pending.cancelled() and pending.exception() is None:  # queued already: cancelled there
                asyncio.get_running_loop().run_in_executor(None, cancel, pending.result()["id"])
            raise
        except Exception as error:
            log(f"queue: {type(error).__name__}")
            await lamp.say("I found it, but my singing voice isn't answering now.")
            return
        if self.singer.calls != mine:  # another song was asked for while this one was queued: that one is sung
            asyncio.get_running_loop().run_in_executor(None, cancel, song_queued["id"])
            return
        await self.singer.sing(score, song_queued)

    async def on_touch(self, event: dict) -> None:
        # A hand laid on the head (`pet`, `hold`) stops it. A `tap` alone doesn't: on the test lamp the head felt
        # taps nobody made while it sang and moved (30 Dec; the acts team's #13131 is that fault's mend).
        if event.get("kind") in ("pet", "hold"):
            self.singer.stop(f"touch {event.get('kind')}")


def wav_of(pcm: bytes) -> tuple[bytes, int]:
    """A clip of 16-bit mono at 24 kHz as loud as the voice's cap for a file sound lets it be: no sample past -12 dBFS
    and no 10 ms past -20 dBFS RMS (`pai_msgs::OwnSound::DBFS`). Each 10 ms is levelled toward just under that cap (a slow leveller, so quiet
    syllables come up and loud ones go down), then a hard ceiling keeps every window and sample within it. Returns
    its bytes and its length in ms."""
    import array
    import io
    import math
    import wave

    samples = array.array("h", pcm[: len(pcm) // 2 * 2])
    if sys.byteorder != "little":
        samples.byteswap()
    # A high-pass at about 200 Hz: the small speaker can't play below it, and what it can't play still counts
    # against the cap.
    a = math.exp(-2 * math.pi * 200 / RATE)
    prev_x = prev_y = 0.0
    passed = array.array("f", bytes(len(samples) * 4))
    for i, x in enumerate(samples):
        prev_y = a * (prev_y + x - prev_x)
        prev_x = x
        passed[i] = prev_y
    samples = passed
    window = RATE // 100
    target = 32767 * 10 ** (-20.8 / 20)  # a little under the cap's -20 dBFS
    ceiling_rms = 32767 * 10 ** (-20.3 / 20)
    ceiling_peak = 32767 * 10 ** (-12.3 / 20)
    most_gain = 10 ** (24 / 20)  # silence is not lifted into hiss
    rms = []
    for at in range(0, len(samples), window):
        chunk = samples[at: at + window]
        rms.append(math.sqrt(sum(x * x for x in chunk) / len(chunk)) if chunk else 0.0)
    gains, g = [], 1.0
    for r in rms:
        want = min(most_gain, target / r) if r > 1 else 1.0
        # quick to come down, slower to go up
        g = want if want < g else g + (want - g) * 0.15
        gains.append(g)
    out = array.array("h", bytes(len(samples) * 2))
    for i, g in enumerate(gains):
        at = i * window
        chunk = [x * g for x in samples[at: at + window]]
        if not chunk:
            continue
        r = math.sqrt(sum(x * x for x in chunk) / len(chunk))
        k = min(1.0, ceiling_rms / r if r else 1.0)
        pk = max(abs(x) for x in chunk) * k
        if pk > ceiling_peak:
            k *= ceiling_peak / pk
        for j, x in enumerate(chunk):
            out[at + j] = int(max(-32768, min(32767, x * k)))
    buf = io.BytesIO()
    with wave.open(buf, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(out.tobytes())
    return buf.getvalue(), len(samples) * 1000 // RATE


async def main() -> None:
    from lampos import Lamp

    global VOICE
    if not (API and KEY):
        log(f"no singing server set for the {ROUTE} route")
    elif not VOICE:
        try:
            voices = await asyncio.to_thread(lambda: json.load(request("GET", "/v1/voices", timeout=10)))
            VOICE = (voices.get("data") or [{}])[0].get("id", "")
            log(f"the {ROUTE} route's voice: {'found' if VOICE else 'none'}")
        except Exception as error:
            log(f"voices: {type(error).__name__}")
    async with await Lamp.connect_app() as lamp:
        app = App(lamp)
        lamp.on("app.call", app.on_call)
        for event, handler in (("touch", app.on_touch), ("done", app.singer.on_done)):
            try:
                await lamp.on(event, handler)
                app.singer.hears_done |= event == "done"
            except Exception as error:  # without it the song still plays; a stop by touch or by a cut line is lost
                log(f"no {event}: {type(error).__name__}: {error}")
        log(f"ready, {len(catalog())} songs")
        await lamp.wait_closed()


if __name__ == "__main__":
    asyncio.run(main())
