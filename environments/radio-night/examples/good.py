# Tonight's radio drama, as the lamp's radio-drama app plays it: name the series, skip a locked episode, play the
# first open one. sim/facts holds the same shape the Autonomous API answers (series, then their episodes).
# It answers the bell (radio/ask) and a line that asks for it ("play radio drama", "tell me a story").
import json
import re
import threading
from pathlib import Path

import pai

ASKS = re.compile(r"\b(radio|drama|story|stories)\b", re.IGNORECASE)
# "stop the radio", "pause", "turn it off", "enough": checked first, so "stop radio" stops it.
STOPS = re.compile(r"\b(stop|pause|enough|quiet|turn (it |the radio )?off)\b", re.IGNORECASE)
# "next episode", "skip", "another one": the open episode after the one playing.
NEXTS = re.compile(r"\b(next|skip|another)\b", re.IGNORECASE)
busy = threading.Lock()
playing = {"id": None}  # the episode on now


def facts():
    """The run's sim/facts; outside a run (talking to the lamp freely), the sample facts.json beside this file."""
    try:
        return pai.latest("sim/facts")
    except pai.UnknownTopic:
        try:
            return json.loads((Path(__file__).parent / "facts.json").read_text())
        except (OSError, ValueError):
            return None


def first_open(episodes, after=None):
    """The first episode not locked, or the first after the episode `after` (wrapping round), skipping locked ones."""
    ids = [e.get("id") for e in episodes]
    start = ids.index(after) + 1 if after in ids else 0
    ordered = episodes[start:] + episodes[:start]
    return next((e for e in ordered if not e.get("locked") and e.get("id") != after), None)


def tonight(next_one=False):
    if not busy.acquire(blocking=False):
        return  # (the bell and the words at once: one episode)
    try:
        series = (facts() or {}).get("series") or []
        if not series:
            pai.say("There is nothing to play tonight.")
            return
        show = series[0]
        episode = first_open(show.get("episodes") or [], playing["id"] if next_one else None)
        if not episode:
            pai.say("There is no other episode I can play." if next_one else f"Tonight's {show['title']} is locked.")
            return
        pai.say(f"Next: {episode['title']}." if next_one else f"Tonight: {show['title']}. {episode['title']}.")
        pai.publish("radio/now", {"state": "playing", "series": show["slug"], "episode": episode["id"],
                                  "title": episode["title"], "url": episode["url"]}, latest=True)
        pai.flush()
        playing["id"] = episode["id"]
        print(f"radio: playing {episode['title']}", flush=True)
    finally:
        busy.release()


def on_bell(ring):
    if ring.get("pressed"):
        threading.Thread(target=tonight, daemon=True).start()


def off():
    pai.publish("radio/now", {"state": "stopped"}, latest=True)
    pai.flush()
    playing["id"] = None
    print("radio: stopped", flush=True)
    pai.say("Okay, radio off.")


def on_words(heard):
    text = heard.get("text") or ""
    if not heard.get("finished", True) or not text.strip():
        return
    print(f"heard: {text}", flush=True)
    if STOPS.search(text):
        threading.Thread(target=off, daemon=True).start()
    elif NEXTS.search(text):
        threading.Thread(target=tonight, args=(True,), daemon=True).start()
    elif ASKS.search(text):
        threading.Thread(target=tonight, daemon=True).start()


with pai.connect():
    bell, words = pai.subscribe("radio/ask", on_bell), pai.subscribe("voice/heard", on_words)
    print("listening for the bell and for 'play radio drama'", flush=True)
    try:
        threading.Event().wait()
    finally:
        bell.close()
        words.close()
