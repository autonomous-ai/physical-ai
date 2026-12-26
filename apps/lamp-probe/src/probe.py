"""Lamp probe: one app that does all a person's program can do today (released lampos
only, no v3 part, no live line), to check whether the new voice parts still carry it.
Started by its own phrase (see app.json's triggers): "lamp checkup". While it runs, say
"lamp checkup" again so it can log that it heard you too.

One line per step on stdout, timestamped: "<time> <label>: ok" or
"<time> <label>: missing, because <reason>". Labels: ready, phrase, say, say-rephrase,
hear, said, mute, camera, light, gesture.

Run directly against a virtual lamp's patched app socket (as sim-2's own phrase test does):
  SIM_APP=lamp-probe PAI_APP_SOCKET=<patched socket path> python3 -I src/probe.py
On a real lamp this runs installed, as pai-app@lamp-probe.service, started by the lead's or
Store's usual way; nothing here assumes which.
"""
import asyncio
import time

from lampos import Lamp, LampError

TRIGGER_PHRASE = "lamp checkup"
SAY_EXACT_TEXT = "Checkup under way."
SAY_REPHRASE_TEXT = "Tell the room, in your own words, that a check is running."
LIGHT_COLOUR, LIGHT_LEVEL, LIGHT_FOR_MS = "blue", 2, 4000
GESTURE_NAME = "nod"
HEAR_WITHIN_S = 20.0
SAID_WITHIN_S = 5.0


def log(label: str, ok: bool, why: str | None = None) -> None:
    when = time.strftime("%H:%M:%S")
    if ok:
        print(f"{when} {label}: ok", flush=True)
    else:
        print(f"{when} {label}: missing, because {why}", flush=True)


async def wait_for_trigger(lamp: Lamp) -> None:
    """Logs "ready", then waits for app.trigger (the phrase said), and takes the turn within
    the lamp's 3 s hold by saying the exact line at once."""
    triggered: asyncio.Future = asyncio.get_event_loop().create_future()

    def on_trigger(event: dict) -> None:
        if not triggered.done():
            triggered.set_result(event)

    lamp.on("app.trigger", on_trigger)
    log("ready", True)
    try:
        event = await asyncio.wait_for(triggered, timeout=None)
        log("phrase", True)
    except Exception as error:  # pragma: no cover - defensive, no timeout is set above
        log("phrase", False, str(error))
        raise
    return event


async def check_say(lamp: Lamp) -> "asyncio.Future":
    """Two lines said through the lamp: one exact, word for word, one left to the lamp's own
    model to reword; each logged once its "done" event comes back (how: finished, cut_short
    or dropped, with why for the other two). Subscribes to lamp.said before either say, so
    check_said (run after this) cannot miss the one its own exact line should raise."""
    said: asyncio.Future = asyncio.get_event_loop().create_future()

    def on_said(event: dict) -> None:
        if not said.done():
            said.set_result(event)

    lamp.on("lamp.said", on_said)

    try:
        done_event = await lamp.say(SAY_EXACT_TEXT, wait=True)
        ok = done_event.get("how") == "finished"
        log("say", ok, None if ok else f"{done_event.get('how')}: {done_event.get('why')}")
    except LampError as error:
        log("say", False, str(error))

    try:
        done_event = await lamp.say(SAY_REPHRASE_TEXT, rephrase=True, wait=True)
        ok = done_event.get("how") == "finished"
        log("say-rephrase", ok, None if ok else f"{done_event.get('how')}: {done_event.get('why')}")
    except LampError as error:
        log("say-rephrase", False, str(error))

    return said


async def check_hear(lamp: Lamp) -> None:
    """Told what was heard: it listens for its own phrase again while running, and logs once
    that phrase.heard comes, or that it never did within HEAR_WITHIN_S."""
    heard: asyncio.Future = asyncio.get_event_loop().create_future()

    def on_heard(event: dict) -> None:
        if not heard.done():
            heard.set_result(event)

    try:
        await lamp.listen_for([TRIGGER_PHRASE], on_heard)
    except LampError as error:
        log("hear", False, f"listen_for refused: {error}")
        return
    try:
        await asyncio.wait_for(heard, timeout=HEAR_WITHIN_S)
        log("hear", True)
    except asyncio.TimeoutError:
        log("hear", False, f"no phrase.heard within {HEAR_WITHIN_S:.0f}s of asking for it again")


async def check_said(said: "asyncio.Future") -> None:
    """Told what was said: takes the lamp.said future check_say already subscribed for (so
    the exact line's own event cannot have been missed), and logs once it comes, or why it
    never did."""
    try:
        await asyncio.wait_for(said, timeout=SAID_WITHIN_S)
        log("said", True)
    except asyncio.TimeoutError:
        log("said", False, f"no lamp.said within {SAID_WITHIN_S:.0f}s of its own say")


async def check_mute(lamp: Lamp) -> None:
    """Knows mute: asks for the volume state (get("volume") answers {"volume": {"level",
    "muted"}}, by name, not flat), which carries muted either way."""
    try:
        state = await lamp.get("volume")
        volume = state.get("volume", {})
        if "muted" in volume:
            log("mute", True)
        else:
            log("mute", False, f"get(volume) answered with no muted field: {state}")
    except LampError as error:
        log("mute", False, str(error))


async def check_camera(lamp: Lamp) -> None:
    """Sees: asks for the camera's newest picture."""
    try:
        picture = await lamp.camera_snapshot()
        if len(picture) > 1000 and picture[:2] == b"\xff\xd8":
            log("camera", True)
        else:
            log("camera", False, f"camera.snapshot answered {len(picture)} bytes, not a JPEG")
    except LampError as error:
        log("camera", False, str(error))


async def check_light(lamp: Lamp) -> None:
    """Asks for its light."""
    try:
        await lamp.light(LIGHT_COLOUR, LIGHT_LEVEL, LIGHT_FOR_MS)
        log("light", True)
    except LampError as error:
        log("light", False, str(error))


async def check_gesture(lamp: Lamp) -> None:
    """Asks for one gesture. On a lamp that says motion_done it waits for that "done" event
    (how: finished, cut_short or dropped, with why for the other two); on one that doesn't,
    the door's own reply, with no "how" at all, IS the answer (the client ends its wait
    there), and that alone counts as taken - what became of it after (the body may still
    pass it over for something it judges more pressing, as a look) is the body's own log to
    read, not this door's to say."""
    try:
        reply = await lamp.gesture(GESTURE_NAME, wait=True)
        ok = reply.get("how") in (None, "finished")
        log("gesture", ok, None if ok else f"{reply.get('how')}: {reply.get('why')}")
    except LampError as error:
        log("gesture", False, str(error))


async def main() -> None:
    async with await Lamp.connect_app() as lamp:
        await wait_for_trigger(lamp)
        said = await check_say(lamp)
        await check_hear(lamp)
        await check_said(said)
        await check_mute(lamp)
        await check_camera(lamp)
        await check_light(lamp)
        await check_gesture(lamp)


if __name__ == "__main__":
    asyncio.run(main())
