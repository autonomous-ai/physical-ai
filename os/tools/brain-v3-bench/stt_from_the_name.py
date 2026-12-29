#!/usr/bin/env python3
"""Somebody calls the lamp out of rest. Does the better reader have the words sooner if it listens live from the lamp's name on, or if the whole line is sent at its end, as today?

    stt_from_the_name.py SET_DIR --url WSS_URL --key-file PATH [--key-var NAME] [--auth Token] [--limit 40] [--name 1.0] [--quiet 0.2]

The forty calls of #13165 (8189952475). SET_DIR, the URL and the key are `stt_arm_deepgram.py`'s; the manifest may have a column `name_sure_s`, when the lamp was sure of its name, else `--name`.
Best are calls as the lamp's own microphone heard them, 1.5 to 5 s long. Each clip is played at the pace it was said, both ways in turn, which one first by turns, one at a time:

  whole  as today: all of it in one request, `--quiet` seconds behind the last word. A connection of its own each time; the lamp may have one kept, which saves it 0.14 s
  live   a connection is opened as the name is sure; what came before goes in one go as soon as it stands, the rest as it comes. Asked at `--quiet`, and once more wherever the answer stops short of the last word

Printed are counts and times, never a word: from the last word to the words that reach it, and how many have every word right (`words-right/words_right.py`), by the lamp's bars, set before any run:
  live is there 0.4 s sooner in the middle, no later at nine in ten, and at most 2 of 40 fewer right. One missed, and that way is closed for good.
"""
import argparse
import http.client
import io
import json
import statistics
import sys
import threading
import time
import urllib.parse
import wave
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "brain-counts/words-right"))
import stt_arm_deepgram as arm  # noqa: E402
import stt_common  # noqa: E402
from words_right import judge  # noqa: E402

RATE, STEP = 16000, int(16000 * arm.FRAME_S) * 2
# As near the last word as `pai-hear` counts for all of it.
COVERED_S, LISTEN_S, FEWEST = 0.05, 6.0, 38
WAYS = ("whole", "live")


def words_of(alternatives):
    return ((alternatives or [{}])[0].get("transcript") or "").strip()


def whole(url, headers, pcm, speech_end, quiet, name_at):
    """(the words, seconds from the last word until they were there)"""
    began = time.monotonic()
    time.sleep(speech_end + quiet)
    at = urllib.parse.urlsplit(url)
    query = [(key, value) for key, value in urllib.parse.parse_qsl(at.query) if key in ("model", "language", "smart_format", "keyterm")]
    clip = io.BytesIO()
    with wave.open(clip, "wb") as out:
        out.setnchannels(1), out.setsampwidth(2), out.setframerate(RATE)
        out.writeframes(pcm[:int((speech_end + quiet) * RATE) * 2])
    secure = at.scheme == "wss"
    there = (http.client.HTTPSConnection if secure else http.client.HTTPConnection)(at.hostname, at.port, timeout=LISTEN_S)
    try:
        there.request("POST", f"{at.path}?{urllib.parse.urlencode(query)}", clip.getvalue(), {**headers, "Content-Type": "audio/wav"})
        reply = there.getresponse()
        if reply.status != 200:
            raise ConnectionError(f"refused: {reply.status}")
        found = json.load(reply)
    finally:
        there.close()
    return words_of(found["results"]["channels"][0]["alternatives"]), time.monotonic() - began - speech_end


def live(url, headers, pcm, speech_end, quiet, name_at):
    began = time.monotonic()
    time.sleep(name_at)
    sock = arm.Socket(url, headers)
    got, state = threading.Condition(), {"covered": 0.0, "at": None, "closed": False, "asked": False}
    finals = []

    def ask():
        try:
            sock.send(json.dumps({"type": "Finalize"}).encode(), 0x1)
        except OSError:
            pass  # It closed first: the reader says so.

    def reader():
        while True:
            try:
                message = sock.receive()
            except (ConnectionError, OSError):
                message = None
            with got:
                if message is None:
                    state["closed"] = True
                    got.notify_all()
                    return
                reply = json.loads(message)
                if reply.get("type") != "Results" or not reply.get("is_final"):
                    continue
                state["covered"] = max(state["covered"], reply.get("start", 0.0) + reply.get("duration", 0.0))
                if words := words_of((reply.get("channel") or {}).get("alternatives")):
                    finals.append(words)
                if state["at"] is None and state["covered"] + COVERED_S >= speech_end:
                    state["at"] = time.monotonic()
                elif reply.get("from_finalize") and state["asked"] and state["at"] is None:
                    ask()
                got.notify_all()

    threading.Thread(target=reader, daemon=True).start()
    size = int((speech_end + quiet) * RATE) * 2
    pcm = pcm[:size].ljust(size, b"\0")
    try:
        for i in range(0, size, STEP):
            # A frame goes once it has been heard; those from before the connection stood are over, and go at once.
            time.sleep(max(0.0, began + (i + STEP) / 2 / RATE - time.monotonic()))
            sock.send(pcm[i:i + STEP], 0x2)
        with got:
            state["asked"] = True
        ask()
        with got:
            got.wait_for(lambda: state["closed"] or state["at"] is not None, LISTEN_S)
            return " ".join(finals), None if state["at"] is None else state["at"] - began - speech_end
    finally:
        sock.close()


def right(words, said):
    return bool(words) and judge(words, said)[0] == "right"


def verdict(clips):
    """The lines to print, from [{way: (right, seconds or None)}]."""
    told, spread = ["| | calls | every word right | there behind the last word, s: the middle | nine in ten | never whole |", "|---|---:|---:|---:|---:|---:|"], {}
    for way in WAYS:
        # Words that never reached the end have no time; they stand at the end of the row, or a way that fails would look quick.
        took = sorted(clip[way][1] if clip[way][1] is not None else LISTEN_S for clip in clips)
        never = sum(clip[way][1] is None for clip in clips)
        if not took:
            return ["no call was played: it proves nothing"]
        spread[way] = (sum(clip[way][0] for clip in clips), statistics.median(took), took[-(-9 * len(took) // 10) - 1])
        told.append(f"| {way} | {len(took)} | {spread[way][0]} | {spread[way][1]:.2f} | {spread[way][2]:.2f} | {never} |")
    (whole_right, whole_middle, whole_nine), (live_right, live_middle, live_nine) = spread["whole"], spread["live"]
    bars = {"0.4 s sooner in the middle": live_middle <= whole_middle - 0.4 + 1e-9, "no later at nine in ten": live_nine <= whole_nine + 1e-9, "at most 2 of 40 fewer right": (whole_right - live_right) * 40 <= 2 * len(clips)}
    told += ["", *(f"{name}: {'held' if held else 'MISSED'}" for name, held in bars.items())]
    return told + [f"too few calls for a verdict, {len(clips)} of {FEWEST}" if len(clips) < FEWEST else "HELD" if all(bars.values()) else "MISSED, and closed"]


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("set_dir")
    p.add_argument("--url", required=True)
    p.add_argument("--key-file", required=True)
    p.add_argument("--key-var")
    p.add_argument("--auth", default="Token")
    p.add_argument("--limit", type=int, default=40)
    p.add_argument("--name", type=float, default=1.0)
    p.add_argument("--quiet", type=float, default=0.2)
    a = p.parse_args(argv)
    headers = {"Authorization": f"{a.auth} {arm.read_key(a.key_file, a.key_var)}"}
    url = a.url + "?" + urllib.parse.urlencode(arm.QUERY + [("keyterm", "Hey Lamp")])
    clips = []
    for at, item in enumerate(stt_common.manifest(a.set_dir)[:a.limit]):
        with wave.open(str(Path(a.set_dir) / item["file"]), "rb") as w:
            if (w.getframerate(), w.getnchannels(), w.getsampwidth()) != (RATE, 1, 2):
                raise SystemExit(f"{item['file']}: not 16 kHz mono 16-bit")
            pcm = w.readframes(w.getnframes())
        end, name_at = float(item["speech_end_s"]), float(item.get("name_sure_s") or a.name)
        done = {}
        try:
            for way in WAYS if at % 2 else WAYS[::-1]:
                words, took = {"whole": whole, "live": live}[way](url, headers, pcm, end, a.quiet, min(name_at, end))
                done[way] = right(words, item["text"]), took
        except (ConnectionError, OSError, http.client.HTTPException) as error:
            # A service in trouble gets no more calls. No text of the error: it may repeat what was sent.
            print(f"stopped at call {at + 1}: {type(error).__name__}", file=sys.stderr)
            break
        clips.append(done)
    print("\n".join(verdict(clips)))


if __name__ == "__main__":
    main()
