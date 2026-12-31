#!/usr/bin/env python3
"""Which directions did the talker request for each feeling10 answer?

    python3 -B -I feeling_requested.py RUN

Recording Mac only. Keep predictions there and separate from the acoustic
reader. No words, sound, answer key or acoustic predictions needed. See
feeling_requested.md for the evidence required and what remains unknown.
"""
import argparse
import importlib.util
import lzma
from pathlib import Path
import re

spec = importlib.util.spec_from_file_location("own_sound", Path(__file__).with_name("own_sound.py"))
own = importlib.util.module_from_spec(spec)
spec.loader.exec_module(own)
own.V.TOPICS += ("act/request", "voice/phrase")
IDS = [f"feeling-{n:02}" for n in range(1, 11)]
FEELINGS = {"calm", "curious", "excited", "happy", "amused", "playful",
            "surprised", "scared", "shy", "sad", "sleepy", "confused"}


def direction(decision, events):
    """Use both the decision and its line. The same line can get another answer."""
    rows = [body for _, topic, body in events
            if topic == "mind/decision" and body.get("id") == decision]
    lines = {row.get("cause_id") for row in rows}
    if len(lines) != 1 or not all(row.get("cause") == "line" and row.get("said") is True
                                  and row.get("over") in (None, "whole") for row in rows):
        return "?"
    line = lines.pop()
    if not line or not any(row.get("over") == "whole" for row in rows):
        return "?"

    # A leading calm has an immediate feel act, but no voice mark. Numbered
    # phrases are tied to the line and the answer by the mark's full ID.
    immediate = decision + "-feel"
    numbered = re.compile(re.escape(decision) + r"-f([1-9][0-9]*)")
    requested, phrases = {}, set()
    for _, topic, body in events:
        if topic == "voice/phrase":
            mark = body.get("mark") or ""
            if numbered.fullmatch(mark):
                if body.get("of") != line or body.get("ended") is not None:
                    return "?"
                phrases.add(mark)
        if topic != "act/request":
            continue
        key = body.get("id", "")
        if key != immediate and not numbered.fullmatch(key):
            continue
        action = body.get("action", {})
        name = action.get("what")
        if (body.get("from") != "talk" or body.get("cause") != line
                or action.get("kind") != "feel" or name not in FEELINGS):
            return "?"
        when = body.get("when")
        if key == immediate:
            # A non-calm mark after the last word can also be immediate.
            if when is not None or name != "calm":
                return "?"
        elif name == "calm" and key == decision + "-f1":
            # Calm can end an earlier direction, never open the numbered marks.
            return "?"
        elif when != {"of": line, "mark": key}:
            return "?"
        if requested.setdefault(key, name) != name:
            return "?"

    # A repeated direction may have a phrase but no new act. It is also
    # possible that the act changing direction was lost. Never guess which.
    if phrases != requested.keys() - {immediate}:
        return "?"
    ordered = [f"{decision}-f{i+1}" for i in range(len(phrases))]
    if phrases != set(ordered):
        return "?"
    if immediate in requested:
        ordered.insert(0, immediate)
    return ",".join(requested[key] for key in ordered) or "?"


def read(run):
    events = list(own.V.rows(str(run)))
    for case, decision, ends, why in own.matched(run, IDS, events):
        whole = not why and decision and ends and all(end["ended"] == "whole" for end in ends.values())
        yield case, direction(decision, events) if whole else "?"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path)
    args = parser.parse_args()
    try:
        marks = list(read(args.run))
    except (OSError, lzma.LZMAError, EOFError, ValueError, TypeError, KeyError, AttributeError, IndexError):
        raise SystemExit("Incomplete or unreadable list. No count.") from None
    for case, mark in marks:
        print(case, mark)
