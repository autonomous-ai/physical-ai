"""Radio drama, the smallest app that uses the `account` grant: it asks the lamp for the series list on the Autonomous
API, says the first title, then asks for the first open episode's play link.

The app holds no key and no account token. The lamp is the token: `lamp.account(method, path)` asks the lamp to make one
of the three fixed calls built-in apps may make (`docs/apps.md`, "Account calls"), and `pai-cloud` sends it with the
lamp's own key and `X-Lamp-App: radio-drama`: `GET /radio-drama/series`, `GET /radio-drama/series/<slug>` and
`POST /radio-drama/episodes/<id>/play`. Each call's status goes to the app's log (never a link or a body), so a lamp
test reads `journalctl -u pai-app@radio-drama`."""

import asyncio
import sys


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


async def call(lamp, method: str, path: str) -> dict:
    answer = await lamp.account(method, path)
    log(f"{method} {path.split('/')[1]}/{path.split('/')[2]}: {answer.get('status')}")
    return answer


async def main() -> None:
    """Connect on the app socket, say the first series once, ask for its first open episode's play link, and end when
    the lamp's connection ends (the unit restarts it)."""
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
                log(f"play link: {'yes' if body_of(played).get('url') else 'no'}")
            else:
                log("no open episode")
        await lamp.wait_closed()


if __name__ == "__main__":
    asyncio.run(main())
