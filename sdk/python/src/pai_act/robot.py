"""The robot as an act's function has it: each thing asked is one line to ``pai-act``."""

from __future__ import annotations

import asyncio
import itertools
from collections.abc import Callable
from typing import Any

from .motion import STEP_MS, Library, counts

LIGHT = "light"


class End(str):
    """How something asked ended: ``did``, or ``cut``, ``dropped`` or ``failed`` with ``why``."""

    why: str | None

    def __new__(cls, went: str, why: str | None = None) -> End:
        end = super().__new__(cls, went)
        end.why = why
        return end


class NotDone(Exception):
    """The body was taken from the act (a move ``cut`` or ``dropped``), so the act ends there too; or none
    of its moves was made. ``ident`` is the ask it was, for ``pai-act`` to end the act for the same reason."""

    def __init__(self, why: str, ident: str | None = None) -> None:
        super().__init__(why)
        self.ident = ident


class Robot:
    """What an act asks of the body, the light and the voice. A move, a gesture, a look and a sound are
    waited for with ``await``, or go on beside the act's next lines; an act is over when all of them are."""

    def __init__(self, library: Library, send: Callable[[dict[str, Any]], None]) -> None:
        self.library = library
        self._send = send
        self._ids = itertools.count(1)
        self._going: dict[str, asyncio.Future[End]] = {}
        self._begins: dict[str, asyncio.Future[float]] = {}
        self._body: asyncio.Task[None] | None = None
        self._voice: asyncio.Task[End] | None = None  # the sound asked last
        self._sounds: list[asyncio.Task[End]] = []
        self._made = 0  # moves played whole
        self._missed: NotDone | None = None  # the last one that failed

    # ---- the body
    def move(self, *poses: Any, hold: float = 0.3, pace: float = 1.0) -> asyncio.Task[None]:
        """Through ``poses`` in their order and back to standing: names of the library, or degrees."""
        moves = self.library.moves(list(poses), hold=hold, pace=pace)
        return self._next([self._drawn(frames, STEP_MS) for frames in moves])

    def play(self, name: str, *, size: float = 1.0, speed: float = 1.0) -> asyncio.Task[None]:
        """A recorded move of the library by its name: how far it goes, and how quickly."""
        ask = self._drawn(*self.library.recording(name, size=size, speed=speed))
        ask["drawn"]["path"] = "straight"  # as recorded, not smoothed as drawn poses are
        return self._next([ask])

    def draw(self, poses: list[dict[str, float]], step_ms: int = STEP_MS) -> asyncio.Task[None]:
        """A move drawn whole: the degrees of each joint every ``step_ms``, from standing to standing."""
        return self._next([self._drawn([counts(pose) for pose in poses], step_ms)])

    def gesture(self, name: str, **args: Any) -> asyncio.Task[None]:
        """One of the body's own moves by its name: how it stands and sits, and where it looks. Any other
        is a recording to ``play`` or a move to ``draw``."""
        return self._next([{"action": {"kind": "body", "what": name, "args": args}}])

    async def begins(self, move: asyncio.Task[None]) -> float | None:
        """Until the body begins ``move``: the loop's own time then, for what goes by that move's clock. Another
        thing the head does first may hold it up. None for a move that ended without beginning."""
        begins = self._begins[move.get_name()]
        await asyncio.wait({move, begins}, return_when=asyncio.FIRST_COMPLETED)
        return begins.result() if begins.done() else None

    # ---- the light
    def light(
        self,
        colour: str,
        *,
        pixels: list[tuple[int, int, int]] | None = None,
        frames: list[list[tuple[int, int, int]]] | None = None,
        step_ms: int = 100,
        beside: asyncio.Task[None] | None = None,
        **args: Any,
    ) -> None:
        """The act's light, until its next one or its end: a colour by name with its ``level``,
        ``pattern`` or ``fade_ms``, or all 32 ``pixels`` with the colour nearest to them. ``frames`` is a
        light over time: 2 to 101 pictures ``step_ms`` apart, each one colour or all 32 pixels, blended
        from one to the next. ``beside`` a move it begins as that move begins, and otherwise now."""
        if pixels is not None:
            args["pixels"] = [list(pixel) for pixel in pixels]
        ask = {"id": LIGHT, "action": {"kind": "light", "what": colour, "args": args}}
        if frames is not None:
            ask["drawn"] = {"step_ms": step_ms, "frames": [[list(pixel) for pixel in one] for one in frames]}
        self._send(ask if beside is None else ask | {"with": beside.get_name()})

    # ---- the voice
    def say(self, words: str, *, beside: asyncio.Task[None] | None = None) -> asyncio.Task[End]:
        """The robot's own voice says ``words`` as they stand: ``"[sleepy, soft] Mrrrow?"``. What is in ``[]``
        tells the voice how, and a voice that can't take it leaves it out. ``beside`` a move it begins as that
        move begins, and otherwise now, after the act's sound before it. Waited for, it gives how it ended.
        One that is left out, as while the robot answers somebody, never ends the act.

        Write the words out in the call: the robot reads them from the file and has them made ahead."""
        return self._sounding({"what": words}, beside)

    def sound(self, name: str, *, beside: asyncio.Task[None] | None = None) -> asyncio.Task[End]:
        """One of the robot's own sounds with no words: ``"hm"``, a soft "hm?", ``"waking"``, a sleepy one, or
        ``"breath"``, a long breath out. As with ``say``, ``beside`` a move or now, and one that is left out never ends the act."""
        return self._sounding({"what": name, "args": {"sound": name}}, beside)

    def _sounding(self, what: dict[str, Any], beside: asyncio.Task[None] | None) -> asyncio.Task[End]:
        before = self._voice if beside is None else None
        sound = asyncio.create_task(self._said(before, str(next(self._ids)), what, beside))
        self._voice = sound
        self._sounds.append(sound)
        return sound

    async def _said(self, before: asyncio.Task[End] | None, ident: str, what: dict[str, Any], beside: Any) -> End:
        if before is not None:
            await asyncio.shield(before)
        going = self._going[ident] = asyncio.get_running_loop().create_future()
        ask = {"id": ident, "action": {"kind": "talk"} | what}
        self._send(ask if beside is None else ask | {"with": beside.get_name()})
        return await going

    # ---- how it goes
    @staticmethod
    def _drawn(frames: list[list[int]], step_ms: int) -> dict[str, Any]:
        return {"action": {"kind": "body", "what": "drawn"}, "drawn": {"step_ms": step_ms, "frames": frames}}

    def _next(self, asks: list[dict[str, Any]]) -> asyncio.Task[None]:
        """One body: what is asked while it moves comes after that."""
        asks = [{"id": str(next(self._ids))} | ask for ask in asks]
        self._begins[asks[0]["id"]] = asyncio.get_running_loop().create_future()
        # Named by its first ask, for a light beside it.
        self._body = asyncio.create_task(self._in_turn(self._body, asks), name=asks[0]["id"])
        return self._body

    async def _in_turn(self, before: asyncio.Task[None] | None, asks: list[dict[str, Any]]) -> None:
        if before is not None:
            await asyncio.shield(before)
        for ask in asks:
            going = self._going[ask["id"]] = asyncio.get_running_loop().create_future()
            self._send(ask)
            end = await going
            if end == "did":
                self._made += 1
                continue
            missed = NotDone(f"{end}: {end.why}" if end.why else str(end), ask["id"])
            if end != "failed":
                raise missed
            self._missed = missed  # tried, and not made: the act goes on

    def began(self, ident: str) -> None:
        """``pai-act`` says that the body plays the move asked as ``ident`` from now."""
        begins = self._begins.get(ident)
        if begins is not None and not begins.done():
            begins.set_result(asyncio.get_running_loop().time())

    def ended(self, ident: str, end: End) -> None:
        """``pai-act`` says how the thing asked as ``ident`` ended."""
        going = self._going.pop(ident, None)
        if going is not None and not going.done():
            going.set_result(end)

    async def over(self) -> None:
        """Until the last thing asked of the body and of the voice has ended."""
        if self._body is not None:
            await self._body
        for sound in self._sounds:
            await sound
        if self._missed is not None and not self._made:
            raise self._missed
