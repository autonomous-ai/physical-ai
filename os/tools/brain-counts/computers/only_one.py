#!/usr/bin/env python3
"""The original 14 find/open lines three times, with the winning form from forms.py.

Run this checkout with python3 -IB os/tools/brain-counts/computers/only_one.py
to inspect the questions offline. Add --run only in the allocated five minutes
with TALK, EXTRA and the same relay settings as forms.py. One model decision
per line. No computer is contacted. A clarification or retry is not a launch.
"""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import signal
import sys
import time

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "tasks")]
import forms
import on_a_computer as original
import which


def destination(message, places):
    calls = [call["function"] for call in message.get("tool_calls") or []
             if call["function"]["name"] == "start_agent_task"]
    if not calls:
        return "no work"
    if len(calls) > 1:
        return "multiple"
    on = json.loads(calls[0]["arguments"] or "{}").get("on")
    if not isinstance(on, str) or not on.strip():
        return "left out"
    if on == "not said":
        return "robot"
    if on == "another":
        return "no such computer"
    return forms.lands(on, places)


class SlotEnded(Exception):
    pass


def stop(*_):
    raise SlotEnded


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true")
    live = parser.parse_args().run
    if not live:
        os.environ.setdefault("TALK", "offline")
    places = list(original.PAIRED["one"])
    start = forms.start("list, and what it lacks", places)
    lines = [(kind, said, line) for kind, said, line in original.LINES if kind in ("find", "open")] * 3
    assert len(lines) == 42 and places == ["office"]
    if live:
        signal.signal(signal.SIGALRM, stop)
        signal.alarm(295)
    counts = Counter()
    previous_late = False
    failure = ""
    try:
        for n, (kind, said, line) in enumerate(lines, 1):
            body = which.ready(line, start)
            if not live:
                print(n, kind, line)
                continue
            try:
                message = which.ask(body, 60 if n == 1 else 20)
            except OSError as error:
                if not isinstance(getattr(error, "reason", error), TimeoutError):
                    raise
                which.USED["out of time"] += 1
                message = None
            landed = "timeout" if message is None else destination(message, places)
            counts[landed] += 1
            print(json.dumps(dict(n=n, kind=kind, explicit=said, words=line, went=landed,
                                  on=which.went(message) if message else None,
                                  answer=(message or {}).get("content")), ensure_ascii=False), flush=True)
            if message is None and previous_late:
                failure = "consecutive timeouts"
                break
            previous_late = message is None
            if previous_late and n < len(lines):
                time.sleep(60)
                which.ask({**body, "messages": [{"role": "user", "content": "Say yes."}],
                           "tools": [], "max_tokens": 5}, 20)
    except (SlotEnded, OSError, ValueError, KeyError) as error:
        failure = f"case {n}: {type(error).__name__} {getattr(error, 'code', '')}".strip()
    finally:
        if live:
            signal.alarm(0)
    if failure:
        print("Stopped:", failure)
    if live:
        print("To office:", counts["office"], "of 42. By destination:", dict(counts),
              "unscored:", 42 - counts.total(), "used:", which.USED)
    return 2 if failure or counts["timeout"] else 0


if __name__ == "__main__":
    sys.exit(main())
