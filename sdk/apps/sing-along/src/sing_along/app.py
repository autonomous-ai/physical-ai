"""Sing along: the lamp joins in with music playing in the room, humming its own la-la tune in the music's key and on
its beat, swaying to it. A draft (DESIGN.md beside it).

Two tools for the model (`tools.json`): `sing_along` and `stop_singing_along`. Whether to join in is never decided
here: the model calls `sing_along` when it judges the moment right (a person's ask, or the lamp's own pick once the
contract line in DESIGN.md is in). This app only does it, as well as it can:

- the key and the tempo come from a sense's fact (the proposed door event `music.beat`, fresh) or else from the call's
  own `key` and `bpm`, which the model read from `world/state`; nothing here listens to the room;
- what it sings is made in `harmony` from those two facts alone, never from the music's notes or words (copyright,
  DESIGN.md); words only for a song of the sing app's own public-domain catalog that the person named;
- with a beat's time known its first note is sent so it lands on the next downbeat (`beat.Grid`), and each line after
  follows the one before as the sing app chains them; without one it starts at once, in tempo but not in phase;
- it stops at a touch on the head (`pet`, `hold`), at `stop_singing_along`, at a line the lamp cut short, or when its
  phrases are sung. One run is one go: the lamp joins again only when the model asks again.

Singing reuses the sing app's singer (`sing.app.Singer`: one task, a stop ends it whole, clips cut per line, levelled
to the lamp's cap, uploaded and played), and its route, key and voice from the unit's environment."""

import asyncio
import json
import os
import sys
import time
import urllib.error
from pathlib import Path

try:
    from sing import app as singing
except ImportError:  # in the repository: the sing app beside this one
    sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "sing" / "src"))
    from sing import app as singing

from sing_along import beat, harmony

# From the `sound` ask to the speaker, measured on the lamp (DESIGN.md, "Latency"); until it is, 0 and said so.
PLAY_LATENCY_S = float(os.environ.get("SING_ALONG_LATENCY_MS", "0")) / 1000
# How long a `music.beat` fact is true: the proposed topic's lifespan, as `ears/classes` lasts 1.5 s. Plumbing.
FACT_LASTS_S = 1.5
# Phrases when the call names none: one short verse.
PHRASES = 4


def log(line: str) -> None:
    print(f"sing-along: {line}", file=sys.stderr, flush=True)


def queue_in_key(score: dict) -> dict:
    """Queue at the singing server like `sing.app.queue`, but with `transpose` 0: the server would otherwise fit the
    tune to the voice and move it out of the music's key. `harmony` already writes it in the voice's range."""
    body = {"voice": singing.VOICE, "score": score, "steps": singing.STEPS, "transpose": 0}
    return json.load(singing.request("POST", "/v1/songs", body, timeout=3.5))


class InTime(singing.Singer):
    """The sing app's singer, its first line sent so it is heard on a downbeat, and a sway with each line."""

    def __init__(self, lamp, clock=time.monotonic):
        super().__init__(lamp)
        self.clock = clock
        self.grid: beat.Grid | None = None
        self.bpm: float | None = None  # sways in tempo even when the beat's phase isn't known
        self.onset: float | None = None
        self.line_s = 0.0
        self.sways = 0

    def begin(self, grid: beat.Grid | None, line_s: float, bpm: float | None = None) -> None:
        self.grid, self.onset, self.line_s = grid, None, line_s
        self.bpm = grid.bpm if grid is not None else bpm

    async def play(self, name: str) -> None:
        if self.grid is not None and self.onset is None:
            self.onset = self.grid.next_onset(self.clock(), PLAY_LATENCY_S)
            wait = beat.send_at(self.onset, PLAY_LATENCY_S) - self.clock()
            if wait > 0:
                await asyncio.sleep(wait)
        if self.bpm:
            asyncio.ensure_future(self.sway())
        await super().play(name)

    async def sway(self) -> None:
        """A sway for this line, on its beat. The body may refuse (talk, a hand, asleep): said, and the song goes on."""
        frames, step_ms = beat.sway(self.bpm, round(self.line_s * self.bpm / 60))
        if not frames:
            return
        self.sways += 1
        try:
            # a move needs the body's lease (docs/control.md `no_lease`): held for this line's sway only, and let go
            async with self.lamp.lease("body", why="swaying to the music"):
                await self.lamp.move(frames, step_ms, wait=True)
        except Exception as error:
            log(f"sway: {type(error).__name__}")


class App:
    """The app's answers to the lamp: a tool's call, a touch, a sound's end, the music's beat."""

    def __init__(self, lamp, clock=time.monotonic):
        self.lamp = lamp
        self.clock = clock
        self.singer = InTime(lamp, clock)
        self.music: dict | None = None
        self.music_at = 0.0

    def on_music(self, event: dict) -> None:
        """The proposed `music.beat` (DESIGN.md): `bpm`, `beat_at_us`, `bar_at_us`, `beats_per_bar`, `key`, the
        newest kept with when it came."""
        self.music, self.music_at = dict(event), self.clock()

    def fresh_music(self) -> dict:
        if self.music and self.clock() - self.music_at <= FACT_LASTS_S:
            return self.music
        return {}

    async def on_call(self, event: dict) -> None:
        call, name, args = event.get("call"), event.get("name"), event.get("args") or {}
        try:
            await self.lamp.answer(call, **await self.answer_of(name, args))
        except Exception as error:
            log(f"call: {type(error).__name__}")

    async def answer_of(self, name: str, args: dict) -> dict:
        singer = self.singer
        if name == "stop_singing_along":
            return {"result": {"stopped": singer.stop("asked")}}
        if name != "sing_along":
            return {"error": "no such tool"}
        if not (singing.API and singing.KEY and singing.VOICE):
            return {"error": "singing isn't set up on this lamp yet"}
        fact = self.fresh_music()
        key = str(fact.get("key") or args.get("key") or "")
        bpm = fact.get("bpm") or args.get("bpm")
        try:
            bpm = float(bpm) if bpm else None
        except (TypeError, ValueError):
            bpm = None
        if bpm is not None and not 40 <= bpm <= 240:
            bpm = None
        beats_per_bar = int(fact.get("beats_per_bar") or 4)
        grid = None
        if bpm and fact.get("beat_at_us"):
            bar = fact.get("bar_at_us")
            grid = beat.Grid(bpm, fact["beat_at_us"] / 1e6, beats_per_bar, bar / 1e6 if bar else None)
        count = max(1, min(8, int(args.get("phrases") or PHRASES)))

        score, words = None, None
        wanted = str(args.get("song") or "").strip()
        if wanted:
            songs = {**singing.catalog(), **singing.FOUND}
            found = singing.find(songs, wanted)
            if found:  # one of its own public-domain songs (or the owner's): its words, at the music's tempo
                song = songs[found]
                lines, tempo = singing.fitted(song["lines"], round(bpm or song["bpm"]))
                score = {"title": song["title"], "bpm": tempo, "lines": [{"notes": ln["notes"]} for ln in lines]}
                words = song["title"]
        if score is None:
            if not key or harmony.parse_key(key) is None or not bpm:
                return {"error": "the music's key and tempo aren't known, so it can't join in in tune"}
            lines = harmony.phrases(key, count, beats_per_bar=beats_per_bar, seed=f"{key}{bpm}{self.clock()}")
            score = {"title": "sing-along", "bpm": round(bpm), "lines": lines}
        line_s = beat.phrase_seconds(2, score["bpm"], beats_per_bar)

        stops = singer.stops
        singer.queuing += 1
        try:
            queued = await asyncio.to_thread(queue_in_key if words is None else singing.queue, score)
        except urllib.error.HTTPError as error:
            log(f"queue: {error.code}")
            return {"error": "this month's singing is used up" if error.code == 402 else
                    "the singing server refused it"}
        except Exception as error:
            log(f"queue: {type(error).__name__}")
            return {"error": "the singing server can't be reached now"}
        finally:
            singer.queuing -= 1
        if singer.stops != stops:
            asyncio.get_running_loop().run_in_executor(None, singing.cancel, queued["id"])
            return {"result": {"stopped": True, "now": "it was stopped before it began"}}
        singer.begin(grid if words is None else None, line_s, score["bpm"])
        singer.start(singer.sing(score, queued))
        log(f"joining in: {len(score['lines'])} lines at {score['bpm']} bpm, "
            f"{'on the beat' if grid else 'in tempo, phase unknown'}, {'words' if words else 'humming'}")
        if words:
            return {"result": {"singing": words, "now": "its singing voice sings that song's words with the music",
                               "your_reply": "nothing, or a word at most: it is singing"}}
        if wanted:
            heard = f"'{wanted[:80]}' is not one of its public-domain songs, so it hums a tune of its own"
        else:
            heard = "it hums a la-la tune of its own"
        return {"result": {"humming": True, "key": key, "bpm": round(bpm), "on_the_beat": grid is not None,
                           "now": f"{heard} in the music's key, and sways",
                           "your_reply": "nothing: it is joining in"}}

    async def on_touch(self, event: dict) -> None:
        if event.get("kind") in ("pet", "hold"):
            self.singer.stop(f"touch {event.get('kind')}")


async def main() -> None:
    from lampos import Lamp

    if not (singing.API and singing.KEY):
        log(f"no singing server set for the {singing.ROUTE} route")
    if not PLAY_LATENCY_S:
        log("SING_ALONG_LATENCY_MS not set: the first note is sent for the downbeat with no allowance for the speaker")
    async with await Lamp.connect_app() as lamp:
        app = App(lamp)
        lamp.on("app.call", app.on_call)
        for event, handler in (("touch", app.on_touch), ("done", app.singer.on_done), ("music.beat", app.on_music)):
            try:
                await lamp.on(event, handler)
                app.singer.hears_done |= event == "done"
            except Exception as error:  # `music.beat` is proposed, not built: without it, the call's key and bpm
                log(f"no {event}: {type(error).__name__}: {error}")
        log("ready")
        await lamp.wait_closed()


if __name__ == "__main__":
    asyncio.run(main())
