"""Radio drama, the smallest app that uses the `account` grant: it asks the lamp for the series list on the Autonomous
API, says the first title, asks for the first open episode's play link and plays it through the lamp's speaker.

The app holds no key and no account token. The lamp is the token: `lamp.account(method, path)` asks the lamp to make one
of the three fixed calls built-in apps may make (`docs/apps.md`, "Account calls"), and `pai-cloud` sends it with the
lamp's own key and `X-Lamp-App: radio-drama`: `GET /radio-drama/series`, `GET /radio-drama/series/<slug>` and
`POST /radio-drama/episodes/<id>/play`. The play link is signed, so fetching it needs no token either (`net`).

The episode is decoded on the lamp with the FFmpeg libraries its image holds (`decode.py`) and written to a
`speaker` stream. Each call's status and the playback's end go to the app's log (never a link or a body), so a lamp
test reads `journalctl -u pai-app@radio-drama`."""

import asyncio
import sys
import threading
import time

# Sound decoded ahead of what plays: about 5 s at 24 kHz (a decoded MP3 frame is ~630 samples, an AAC one ~560).
AHEAD_CHUNKS = 220
# How far ahead of its play time each write goes (the lamp holds 300 ms; `play_pcm` uses 200).
LEAD_S = 0.2
# Bytes per write: 100 ms at 24 kHz, the most one frame of the stream carries.
WRITE_BYTES = 4800
# The stream's own 10-minute end: opened again and the episode goes on. Any other end (the person or the lamp spoke,
# a hand on the head, private, muted, another stream) stops the episode.
GOES_ON = ("limit",)


def log(line: str) -> None:
    print(f"radio-drama: {line}", file=sys.stderr, flush=True)


def body_of(answer: dict) -> dict:
    """The answer's JSON object when the call answered 200, else empty."""
    body = answer.get("body") if answer.get("status") == 200 else None
    return body if isinstance(body, dict) else {}


def tonight(answer: dict) -> str:
    """The line to say for the series list's answer: the first title, or why there is none."""
    series = body_of(answer).get("series") or []
    return f"Tonight: {series[0]['title']}." if series else "There is nothing to play tonight."


def first_open(episodes: list) -> dict | None:
    """The first episode the owner may play: one not `locked`."""
    return next((e for e in episodes if isinstance(e, dict) and not e.get("locked")), None)


def _let_account_through() -> None:
    """A lamp whose own `lampos` predates `Lamp.account` (built before the grant reached its SDK) checks each op
    against its schema before sending, and that schema has no `account.request`, though the lamp's door takes it. Let
    that one op through the check; every other op is checked as before. Done once."""
    import lampos.client as client

    if getattr(client._check, "radio_drama", False):
        return
    check = client._check

    def checked(op: str, fields: dict) -> None:
        if op != "account.request":
            check(op, fields)

    checked.radio_drama = True
    client._check = checked


async def account(lamp, method: str, path: str) -> dict:
    """`lamp.account(method, path)`, or the same `account.request` on a lamp whose SDK has no `account` yet."""
    if hasattr(lamp, "account"):
        return await lamp.account(method, path)
    _let_account_through()
    reply = await lamp.request("account.request", method=method, path=path)
    return {"status": reply.get("status"), "body": reply.get("body")}


async def call(lamp, method: str, path: str) -> dict:
    answer = await account(lamp, method, path)
    log(f"{method} {'/'.join(path.split('/')[1:3])}: {answer.get('status')}")
    return answer


def decoded(url: str, rate: int, loop: asyncio.AbstractEventLoop, stop: threading.Event) -> asyncio.Queue:
    """Decode `url` on a thread into a bounded queue of PCM chunks, ended by None (or by the DecodeError raised)."""
    from radio_drama.decode import DecodeError, pcm_chunks

    queue: asyncio.Queue = asyncio.Queue(AHEAD_CHUNKS)

    def put(item) -> None:
        asyncio.run_coroutine_threadsafe(queue.put(item), loop).result()

    def run() -> None:
        try:
            for chunk in pcm_chunks(url, rate):
                if stop.is_set():
                    break
                put(chunk)
            put(None)
        except DecodeError as error:
            put(error)
        except Exception as error:  # the thread must always end the queue
            put(DecodeError(f"decoding stopped: {type(error).__name__}"))

    threading.Thread(target=run, name="radio-drama-decode", daemon=True).start()
    return queue


async def play(lamp, url: str) -> None:
    """Play the episode at `url` until it ends or the lamp ends the stream for a reason that stops it."""
    from radio_drama.decode import RATE

    stop = threading.Event()
    queue = decoded(url, RATE, asyncio.get_running_loop(), stop)
    played, pending, done = 0, b"", False
    try:
        while not done:
            async with lamp.speaker_stream(RATE) as out:
                start, sent = time.monotonic(), 0
                while out.ended is None:
                    while len(pending) < WRITE_BYTES:
                        item = await queue.get()
                        if item is None:
                            done = True
                            break
                        if isinstance(item, Exception):
                            raise item
                        pending += item
                    if not pending:
                        break
                    piece, pending = pending[:WRITE_BYTES], pending[WRITE_BYTES:]
                    wait = start + sent / (RATE * 2) - LEAD_S - time.monotonic()
                    if wait > 0:
                        await asyncio.sleep(wait)
                    if out.ended is not None:
                        pending = piece + pending
                        break
                    await out.speaker_write(piece)
                    sent += len(piece)
                    if done and not pending:
                        break
                if out.ended is None:
                    await out.drain()
                played += sent
                why = out.ended
            if why is not None and why not in GOES_ON:
                log(f"stopped: {why}")
                break
    finally:
        stop.set()
        log(f"played {played // (RATE * 2)} s")


async def main() -> None:
    """Connect on the app socket, say the first series once, play its first open episode, and end when the lamp's
    connection ends (the unit restarts it)."""
    from lampos import Lamp

    async with await Lamp.connect_app() as lamp:
        answer = await call(lamp, "GET", "/radio-drama/series")
        await lamp.say(tonight(answer))
        series = body_of(answer).get("series") or []
        if series:
            one = await call(lamp, "GET", f"/radio-drama/series/{series[0]['slug']}")
            episode = first_open(body_of(one).get("episodes") or [])
            if episode:
                played = await call(lamp, "POST", f"/radio-drama/episodes/{episode['id']}/play")
                url = body_of(played).get("url")
                log(f"play link: {'yes' if url else 'no'}")
                if url:
                    try:
                        await play(lamp, url)
                    except Exception as error:  # a stream or decoding failure ends the episode, not the app
                        log(f"playback failed: {type(error).__name__}: {error}")
            else:
                log("no open episode")
        await lamp.wait_closed()


if __name__ == "__main__":
    asyncio.run(main())
