#!/usr/bin/env python3
"""A day's memory for a count on the talk's model, as `pai-mind` tells it. A question with an empty
memory isn't the lamp's: there it copies none of its old answers (the PM, 26 Dec 2026).

    from full_day import full
    system = full(system)                   # as `pai-mind` tells it today
    system = full(system, answers=False)    # with nothing the lamp said itself

`python3 -B full_day.py` prints what it puts in, and how long it is.
"""

import datetime
import json
import pathlib
import re

DAY = json.loads(pathlib.Path(__file__).with_name("day.json").read_text())
# The words around it are `prompt_remembering`'s and `Remembered::told`'s (`os/crates/mind/src`).
RECALLED = (
    "\n\nWhat memory holds that may bear on this line, oldest first. These are from everyone who has "
    "talked with you. A line says whose it is when that is known; a name in one that isn't from the "
    "person here now may be somebody else's:"
)
MOMENT = "\n\nThe moment, from the lamp's own senses and body"
LATELY = "What was said and what happened lately"
# The day ends here, whatever the clock of the request said.
CLOCK = re.compile(r"It is \d+:\d\d [^.]*\. Said aloud: [^.]*\.")
NOW = "It is 19:30 in the evening, Saturday 26 December 2026. Said aloud: half past seven in the evening."


def day_said(at):
    """A day with the ones around it, as `time::said_day` tells it."""
    day = datetime.date.fromisoformat(at[:10])
    said = lambda d: f"{d:%A} {d.day} {d:%B %Y}"
    one = datetime.timedelta(days=1)
    return f"on {said(day)} (the day before was {said(day - one)}; the day after was {said(day + one)}):"


def line(entry, answers=True):
    """One entry, as `recalled_line` tells it. None when nothing of it is left without the lamp's own words."""
    whose = {"this": "the person here now", "other": entry.get("name")}.get(entry.get("speaker"))
    if entry["kind"] == "kept":
        return f"kept (number {entry['id']})" + (f", from {whose}" if whose else "") + f": {entry['text']}"
    heard, said = entry.get("heard"), entry.get("said")
    if not heard:
        return f"you said: {said}" if answers else None
    then = f" (you answered then: {said})" if said and answers else ""
    return f"{whose or 'they'} said: {heard}{then}"


def recalled(answers=True):
    text, under = "", None
    for entry in DAY["entries"]:
        told, day = line(entry, answers), day_said(entry["at"])
        if told is None:
            continue
        text += f"\n- {day}" if day != under else ""
        text += f"\n  - {told}"
        under = day
    return RECALLED + text


def pages():
    days = "\n".join(f"{day}:\n{text}" for day, text in DAY["last_days"])
    return (
        f"\n\nThe last days, as you wrote them down:\n{days}"
        f"\n\nToday so far, as you wrote it down:\n{DAY['today']}"
    )


def full(system, answers=True):
    """`system`, the talk's own text, with the pages before the moment and what is recalled after the
    time, before what was said lately. Its clock says when the day ends."""
    if len(CLOCK.findall(system)) != 1:
        raise ValueError("not the talk's request: its clock isn't told once")
    system = CLOCK.sub(NOW, system)
    for mark in (MOMENT, LATELY):
        if system.count(mark) != 1:
            raise ValueError(f"not the talk's request: {mark!r} stands in it {system.count(mark)} times")
    system = system.replace(MOMENT, pages() + MOMENT)
    before, lately = system.split(LATELY)
    return before.rstrip("\n") + recalled(answers) + "\n\n" + LATELY + lately


if __name__ == "__main__":
    print(pages() + recalled())
    print(f"\n{len(DAY['entries'])} entries, {len(recalled().encode())} bytes; pages, {len(pages().encode())} bytes")
